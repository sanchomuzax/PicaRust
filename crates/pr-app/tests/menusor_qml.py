"""A QML-elemző és a felirat-kiértékelő a PicasaPy menüsor kinyerőjéhez (#213).

Szövegként dolgozik (nem tölt be Qt-t): tokenizálja a QML-t, objektumfát épít belőle, és a
`text:` meg `title:` kifejezéseket feltételes változatokká értékeli ki (`qsTr`, `+`, `?:`,
a menüsor `bar.<tulajdonság>` hivatkozásai). A `menusor_kinyero.py` (#213) és a
`helyimenu_kinyero.py` (#228) használja.
"""

from __future__ import annotations

import re
import sys
import unicodedata
from dataclasses import dataclass, field

sys.dont_write_bytecode = True

MENUSOR_FAJL = "PicasaMenuBar"

SZIMBOLUMOK = (
    "===", "!==", "&&", "||", "==", "!=", "<=", ">=", "=>", "?.", "??",
)
FOLYTATO_KULSO = {"?", ":", "&&", "||", "+", "-", "*", "/", ".", "==", "===", "!=", "!==", "<", ">", "<=", ">=", "??"}
KULCSSZAVAK = {"property", "readonly", "default", "required", "signal", "function", "component"}


class Hiba(Exception):
    """A kinyerés hibája: a QML szerkezete eltér a várttól."""


# --- tokenizáló -----------------------------------------------------------------------------


@dataclass(frozen=True)
class Tok:
    fajta: str  # szoveg, azon, szam, jel
    szoveg: str  # a sztring dekódolt tartalma, egyébként a token szövege
    sor: int
    kezdet: int
    veg: int


_ESCAPE = {"n": "\n", "t": "\t", "r": "\r", "b": "\b", "f": "\f", "v": "\v", "0": "\0"}


def _sztring(forras: str, i: int, sor: int) -> tuple[str, int, int]:
    idezo = forras[i]
    j = i + 1
    ertek: list[str] = []
    while j < len(forras) and forras[j] != idezo:
        c = forras[j]
        if c == "\\":
            j += 1
            e = forras[j]
            if e == "u":
                ertek.append(chr(int(forras[j + 1 : j + 5], 16)))
                j += 4
            elif e == "x":
                ertek.append(chr(int(forras[j + 1 : j + 3], 16)))
                j += 2
            else:
                ertek.append(_ESCAPE.get(e, e))
        else:
            if c == "\n":
                sor += 1
            ertek.append(c)
        j += 1
    if j >= len(forras):
        raise Hiba("lezáratlan sztring")
    return "".join(ertek), j + 1, sor


def tokenizal(forras: str) -> list[Tok]:
    tokenek: list[Tok] = []
    i, n, sor = 0, len(forras), 1
    while i < n:
        c = forras[i]
        if c == "\n":
            sor += 1
            i += 1
        elif c.isspace():
            i += 1
        elif forras.startswith("//", i):
            j = forras.find("\n", i)
            i = n if j < 0 else j
        elif forras.startswith("/*", i):
            j = forras.find("*/", i + 2)
            j = n if j < 0 else j + 2
            sor += forras.count("\n", i, j)
            i = j
        elif c in "\"'`":
            ertek, j, uj_sor = _sztring(forras, i, sor)
            if c == "`" and "${" in ertek:
                raise Hiba("sablonszöveg behelyettesítéssel nem támogatott")
            tokenek.append(Tok("szoveg", ertek, sor, i, j))
            sor, i = uj_sor, j
        elif c.isalpha() or c in "_$":
            j = i + 1
            while j < n and (forras[j].isalnum() or forras[j] in "_$"):
                j += 1
            tokenek.append(Tok("azon", forras[i:j], sor, i, j))
            i = j
        elif c.isdigit():
            m = re.compile(r"\d[\w.]*").match(forras, i)
            tokenek.append(Tok("szam", m.group(0), sor, i, m.end()))
            i = m.end()
        else:
            jel = next((s for s in SZIMBOLUMOK if forras.startswith(s, i)), c)
            tokenek.append(Tok("jel", jel, sor, i, i + len(jel)))
            i += len(jel)
    return tokenek


# --- QML-elemző -----------------------------------------------------------------------------


@dataclass
class Kif:
    """Egy kötés kifejezése: a tokenek és az eredeti forrás."""

    toks: list[Tok]
    src: str

    @property
    def normal(self) -> str:
        if not self.toks:
            return ""
        return re.sub(r"\s+", " ", self.src[self.toks[0].kezdet : self.toks[-1].veg]).strip()

    @property
    def sztring(self) -> str | None:
        """A kifejezés első tokenje, ha sztring (a `"x" + y` alakból is az `x`)."""
        return self.toks[0].szoveg if self.toks and self.toks[0].fajta == "szoveg" else None


@dataclass
class Obj:
    tipus: str
    sor: int
    props: dict[str, "Kif | Obj"] = field(default_factory=dict)
    gyerekek: list["Obj"] = field(default_factory=list)
    # a forrásszöveg karakterhelye: a `{` előtti típusnévtől a záró `}` utánig
    kezdet: int = 0
    veg: int = 0
    # a fájlon belüli `component Nev: Tipus { ... }` meghatározások (#228)
    komponensek: dict[str, "Obj"] = field(default_factory=dict)

    def kif(self, nev: str) -> Kif | None:
        ertek = self.props.get(nev)
        return ertek if isinstance(ertek, Kif) else None

    def igaz(self, nev: str) -> bool:
        kif = self.kif(nev)
        return kif is not None and kif.normal == "true"

    def logikai(self, nev: str, alap: bool) -> bool:
        kif = self.kif(nev)
        if kif is None:
            return alap
        if kif.normal not in ("true", "false"):
            raise Hiba(f"{self.tipus} (sor {self.sor}): a(z) {nev} nem szó szerinti logikai érték")
        return kif.normal == "true"


class Elemzo:
    def __init__(self, forras: str) -> None:
        self.src = forras
        self.t = tokenizal(forras)
        self.i = 0

    def _jel(self, szoveg: str) -> bool:
        return self.i < len(self.t) and self.t[self.i].szoveg == szoveg and self.t[self.i].fajta != "szoveg"

    def _kovetel(self, szoveg: str) -> Tok:
        if not self._jel(szoveg):
            honnan = self.t[self.i].sor if self.i < len(self.t) else "a fájl vége"
            raise Hiba(f"várt: {szoveg!r}, sor: {honnan}")
        self.i += 1
        return self.t[self.i - 1]

    def _ut(self, j: int) -> tuple[str, int]:
        """A `a.b.c` alakú útvonal a j. tokentől: (szöveg, a következő token indexe)."""
        nev = self.t[j].szoveg
        j += 1
        while j + 1 < len(self.t) and self.t[j].szoveg == "." and self.t[j + 1].fajta == "azon":
            nev += "." + self.t[j + 1].szoveg
            j += 2
        return nev, j

    def _kiegyensulyozott(self, j: int) -> int:
        """A j. token egy nyitó zárójel; a párja utáni index."""
        nyito = self.t[j].szoveg
        zaro = {"(": ")", "[": "]", "{": "}"}[nyito]
        melyseg = 0
        while j < len(self.t):
            if self.t[j].fajta == "jel":
                if self.t[j].szoveg == nyito:
                    melyseg += 1
                elif self.t[j].szoveg == zaro:
                    melyseg -= 1
                    if melyseg == 0:
                        return j + 1
            j += 1
        raise Hiba("nem záródó zárójel")

    def _uj_allitas(self, j: int) -> bool:
        """Új QML-állítás kezdődik-e a j. tokennél (a sor elején)."""
        t = self.t[j]
        if t.fajta == "jel":
            return t.szoveg == "}"
        if t.fajta != "azon":
            return False
        if t.szoveg in KULCSSZAVAK:
            return True
        _, k = self._ut(j)
        kovetkezo = self.t[k].szoveg if k < len(self.t) and self.t[k].fajta == "jel" else ""
        return kovetkezo == ":" or (kovetkezo == "{" and t.szoveg[0].isupper())

    def _ertek(self) -> "Kif | Obj":
        """A `:` utáni érték a következő állításig."""
        kezdet = self.i
        t = self.t[kezdet]
        if t.fajta == "azon" and t.szoveg[0].isupper():
            _, k = self._ut(kezdet)
            if k < len(self.t) and self.t[k].szoveg == "{" and self.t[k].fajta == "jel":
                self.i = kezdet
                return self.objektum()
        melyseg = 0
        j = kezdet
        while j < len(self.t):
            tok = self.t[j]
            # az új állítás ellenőrzése a mélység frissítése ELŐTT történik
            if (
                j > kezdet
                and melyseg == 0
                and tok.sor > self.t[j - 1].sor
                and tok.szoveg not in FOLYTATO_KULSO
                and self.t[j - 1].szoveg not in FOLYTATO_KULSO
                and self._uj_allitas(j)
            ):
                break
            if tok.fajta == "jel":
                if tok.szoveg in ("(", "[", "{"):
                    melyseg += 1
                elif tok.szoveg in (")", "]", "}"):
                    if melyseg == 0:
                        break
                    melyseg -= 1
                elif tok.szoveg == ";" and melyseg == 0:
                    break
            j += 1
        self.i = j
        return Kif(self.t[kezdet:j], self.src)

    def objektum(self) -> Obj:
        ut, k = self._ut(self.i)
        obj = Obj(ut, self.t[self.i].sor, kezdet=self.t[self.i].kezdet)
        self.i = k
        self._kovetel("{")
        while True:
            if self.i >= len(self.t):
                raise Hiba(f"nem záródó objektum: {obj.tipus} (sor {obj.sor})")
            t = self.t[self.i]
            if t.fajta == "jel" and t.szoveg == "}":
                obj.veg = t.veg
                self.i += 1
                return obj
            if t.fajta == "jel" and t.szoveg == ";":
                self.i += 1
            elif t.fajta == "azon" and t.szoveg in ("property", "readonly", "default", "required"):
                self._tulajdonsag(obj)
            elif t.fajta == "azon" and t.szoveg == "signal":
                self.i += 2
                if self._jel("("):
                    self.i = self._kiegyensulyozott(self.i)
            elif t.fajta == "azon" and t.szoveg == "component" and self._komponens_kovetkezik():
                self._komponens(obj)
            elif t.fajta == "azon" and t.szoveg == "function":
                self.i += 2
                self.i = self._kiegyensulyozott(self.i)
                self.i = self._kiegyensulyozott(self.i)
            elif t.fajta == "azon":
                self._allitas(obj)
            else:
                raise Hiba(f"váratlan token: {t.szoveg!r}, sor {t.sor}")

    def _komponens_kovetkezik(self) -> bool:
        """`component Nev: Tipus {` kezdődik-e az aktuális tokennél."""
        t, i = self.t, self.i
        return (
            i + 4 < len(t)
            and t[i + 1].fajta == "azon"
            and t[i + 2].szoveg == ":"
            and t[i + 3].fajta == "azon"
            and self._ut(i + 3)[1] < len(t)
            and t[self._ut(i + 3)[1]].szoveg == "{"
        )

    def _komponens(self, obj: Obj) -> None:
        nev = self.t[self.i + 1].szoveg
        self.i += 3  # `component`, a név és a `:`
        obj.komponensek[nev] = self.objektum()

    def _tulajdonsag(self, obj: Obj) -> None:
        while self.t[self.i].szoveg != "property":
            self.i += 1
        self.i += 2  # a `property` és a típus neve
        if self._jel("<"):  # `list<Foo>`
            while not self._jel(">"):
                self.i += 1
            self.i += 1
        nev = self.t[self.i].szoveg
        self.i += 1
        if self._jel(":"):
            self.i += 1
            obj.props[nev] = self._ertek()

    def _allitas(self, obj: Obj) -> None:
        ut, k = self._ut(self.i)
        kovetkezo = self.t[k].szoveg if k < len(self.t) and self.t[k].fajta == "jel" else ""
        if kovetkezo == ":":
            self.i = k + 1
            obj.props[ut] = self._ertek()
        elif kovetkezo == "{" and ut[0].isupper():
            obj.gyerekek.append(self.objektum())
        elif kovetkezo == "{":
            self.i = self._kiegyensulyozott(k)
        else:
            raise Hiba(f"váratlan állítás: {ut!r}, sor {self.t[self.i].sor}")


def gyoker_objektum(forras: str) -> Obj:
    """A fájl gyökéreleme; az importok, a `pragma` sorok és a megjegyzések kimaradnak."""
    elemzo = Elemzo(forras)
    while elemzo.t[elemzo.i].szoveg in ("import", "pragma"):
        elemzo.i += 1
        while elemzo.i < len(elemzo.t) and elemzo.t[elemzo.i].sor == elemzo.t[elemzo.i - 1].sor:
            elemzo.i += 1
    obj = elemzo.objektum()
    if elemzo.i != len(elemzo.t):
        raise Hiba("a fájl a gyökérelem után is tartalmaz tokent")
    return obj


# --- felirat-kiértékelés --------------------------------------------------------------------


def szlug(szoveg: str) -> str:
    alap = unicodedata.normalize("NFKD", szoveg).encode("ascii", "ignore").decode()
    return re.sub(r"[^a-z0-9]+", "-", alap.lower()).strip("-")[:48]


@dataclass(frozen=True)
class Resz:
    angol: str
    magyar: str


Ag = tuple[tuple[str, ...], tuple[Resz, ...]]  # (AND-elt feltételek, a felirat részei)


class Kiertekelo:
    """A `text:` és `title:` kifejezés kiértékelése feltételes változatokká."""

    def __init__(
        self,
        src: str,
        fordit: dict[tuple[str, ...], str],
        menusor_props: dict[str, Kif],
        elotag: str = "bar",
        ctx_fajl: str = MENUSOR_FAJL,
    ) -> None:
        """`fordit` kulcsa (környezet, forrás) vagy, `qsTr(forrás, megjegyzés)` esetén, (környezet,
        forrás, megjegyzés). Az `elotag.<tulajdonság>` hivatkozás a `menusor_props` kifejezésére
        oldódik fel, amely a `ctx_fajl` fájlhoz tartozik (a főmenüsornál `bar` és a menüsor fájlja)."""
        self.src = src
        self.fordit = fordit
        self.menusor = menusor_props
        self.elotag = elotag
        self.ctx_fajl = ctx_fajl

    def _normal(self, toks: list[Tok]) -> str:
        return re.sub(r"\s+", " ", self.src[toks[0].kezdet : toks[-1].veg]).strip() if toks else ""

    def _par_vege(self, toks: list[Tok], j: int) -> int:
        melyseg = 0
        for k in range(j, len(toks)):
            if toks[k].fajta == "jel" and toks[k].szoveg == "(":
                melyseg += 1
            elif toks[k].fajta == "jel" and toks[k].szoveg == ")":
                melyseg -= 1
                if melyseg == 0:
                    return k
        raise Hiba("nem záródó zárójel a feliratban")

    def _kibont(self, toks: list[Tok]) -> list[Tok]:
        while len(toks) >= 2 and toks[0].szoveg == "(" and toks[0].fajta == "jel" and self._par_vege(toks, 0) == len(toks) - 1:
            toks = toks[1:-1]
        return toks

    def _felsoszinten(self, toks: list[Tok], jel: str) -> list[int]:
        melyseg, talalatok = 0, []
        for k, t in enumerate(toks):
            if t.fajta != "jel":
                continue
            if t.szoveg in ("(", "[", "{"):
                melyseg += 1
            elif t.szoveg in (")", "]", "}"):
                melyseg -= 1
            elif t.szoveg == jel and melyseg == 0:
                talalatok.append(k)
        return talalatok

    def kiertekel(self, toks: list[Tok], ctx: str) -> list[Ag]:
        toks = self._kibont(toks)
        if not toks:
            raise Hiba("üres felirat")
        kerdojelek = self._felsoszinten(toks, "?")
        if kerdojelek:
            q = kerdojelek[0]
            feltetel = self._kibont(toks[:q])
            maradek = toks[q + 1 :]
            # a `:` párja: a beágyazott hármas kifejezések `?` jeleit számoljuk
            szint, beagyazott, vagas = 0, 0, None
            for k, t in enumerate(maradek):
                if t.fajta != "jel":
                    continue
                if t.szoveg in ("(", "[", "{"):
                    szint += 1
                elif t.szoveg in (")", "]", "}"):
                    szint -= 1
                elif szint == 0 and t.szoveg == "?":
                    beagyazott += 1
                elif szint == 0 and t.szoveg == ":":
                    if beagyazott == 0:
                        vagas = k
                        break
                    beagyazott -= 1
            if vagas is None:
                raise Hiba("hiányzó `:` a hármas kifejezésben")
            ide = self.kiertekel(maradek[:vagas], ctx)
            kulonben = self.kiertekel(maradek[vagas + 1 :], ctx)
            szoveg = self._normal(feltetel)
            return [((szoveg, *f), r) for f, r in ide] + kulonben
        ag: list[Ag] = [((), ())]
        darabok, kezdet = [], 0
        for p in self._felsoszinten(toks, "+"):
            darabok.append(toks[kezdet:p])
            kezdet = p + 1
        darabok.append(toks[kezdet:])
        for darab in darabok:
            uj: list[Ag] = []
            for f1, r1 in ag:
                for f2, r2 in self._elsodleges(darab, ctx):
                    uj.append((f1 + f2, r1 + r2))
            ag = uj
        return ag

    def _elsodleges(self, toks: list[Tok], ctx: str) -> list[Ag]:
        toks = self._kibont(toks)
        if not toks:
            raise Hiba("üres tag a feliratban")
        if self._felsoszinten(toks, "?") or self._felsoszinten(toks, "+"):
            # zárójelezett hármas kifejezés vagy összefűzés: `(a ? b : c) + "x"` (#228)
            return self.kiertekel(toks, ctx)
        if len(toks) == 1 and toks[0].fajta == "szoveg":
            return [((), (Resz(toks[0].szoveg, toks[0].szoveg),))]
        if toks[0].szoveg == "qsTr" and len(toks) >= 4 and toks[1].szoveg == "(" and toks[2].fajta == "szoveg" and toks[3].szoveg == ")":
            forras = toks[2].szoveg
            kulcs = (ctx, forras)
            k = 4
        elif (
            toks[0].szoveg == "qsTr"
            and len(toks) >= 6
            and toks[1].szoveg == "("
            and toks[2].fajta == "szoveg"
            and toks[3].fajta == "jel"
            and toks[3].szoveg == ","
            and toks[4].fajta == "szoveg"
            and toks[5].fajta == "jel"
            and toks[5].szoveg == ")"
        ):
            forras = toks[2].szoveg
            kulcs = (ctx, forras, toks[4].szoveg)
            k = 6
        else:
            kulcs = None
        if kulcs is not None:
            if kulcs not in self.fordit:
                raise Hiba(f"hiányzó magyar fordítás: {kulcs}")
            while k < len(toks):  # `.arg(...)` láncok: a hely marad `%1`
                if toks[k].szoveg == "." and toks[k + 1].szoveg == "arg" and toks[k + 2].szoveg == "(":
                    k = self._par_vege(toks, k + 2) + 1
                else:
                    raise Hiba(f"váratlan qsTr-folytatás: {self._normal(toks)}")
            return [((), (Resz(forras, self.fordit[kulcs]),))]
        if toks[0].fajta == "azon":
            nev = toks[0].szoveg
            k = 1
            while k + 1 < len(toks) and toks[k].szoveg == "." and toks[k + 1].fajta == "azon":
                nev += "." + toks[k + 1].szoveg
                k += 2
            alap = self.elotag + "."
            if k == len(toks) and nev.startswith(alap) and nev[len(alap) :] in self.menusor:
                # a feloldott kifejezés tokenei a hivatkozott tulajdonság fájljához tartoznak: ahhoz kell a szövege is
                kif = self.menusor[nev[len(alap) :]]
                return Kiertekelo(kif.src, self.fordit, self.menusor, self.elotag, self.ctx_fajl).kiertekel(
                    kif.toks, self.ctx_fajl
                )
            szoveg = f"<{self._normal(toks)}>"
            return [((), (Resz(szoveg, szoveg),))]
        raise Hiba(f"nem értelmezhető felirat: {self._normal(toks)}")
