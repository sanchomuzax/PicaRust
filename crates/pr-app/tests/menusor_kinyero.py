#!/usr/bin/env python3
"""A PicasaPy főmenüsorának gépi kinyerője (#213).

Kiolvassa a `Picasa*Menu.qml` fájlokból a menüsort (sorrend, azonosító, felirat, gyorsbillentyű,
elválasztó, almenü, feltételek), a magyar feliratokat a `picasapy_hu.ts` fordításból veszi, és
Rust-táblát ír a szabványos kimenetre. A kimenete bájtra megegyezik a beágyazott táblával.

A PICASAPY_ROOT környezeti változó a PicasaPy munkafa gyökerét adja. Futtatás a PicaRust
munkafa gyökeréből; a szkript nem hoz létre fájlt, és nem hagy gyorsítótárat maga után:

    PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/menusor_kinyero.py | cmp - crates/pr-app/src/menusor_tabla.rs
    PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/menusor_kinyero.py --tsv | cmp - crates/pr-app/tests/data/menusor_kinyeres.tsv
    PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/menusor_kinyero.py --utkozesek

A `--tsv` a Rust tesztek független elvárásfájlját írja; a `--utkozesek` a menük közti azonos
gyorsbillentyűket méri meg a PicasaPy `Shortcut` elemeivel együtt.

A kinyerő szándékosan szigorú: ismeretlen QML-elem, hiányzó fordítás vagy a reguláris számlálótól
eltérő tételszám esetén hibával áll le, nem hagy ki semmit csendben.
"""

from __future__ import annotations

import os
import re
import shutil
import sys
import xml.etree.ElementTree as ET
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

from menusor_qml import MENUSOR_FAJL, Hiba, Kiertekelo, Kif, Obj, gyoker_objektum, szlug  # noqa: E402

QML_UT = Path("src/picasapy/app/qml/PicasaPy")
FORDITAS_UT = Path("src/picasapy/app/i18n/picasapy_hu.ts")
# A menüsor sorrendjét a PicasaMenuBar.qml gyerekei adják (Main.qml menuBar: MainMenuBar).
FOMENU_TIPUSOK = {
    "PicasaFileMenu": "PicasaFileMenu",
    "PicasaEditMenu": "PicasaEditMenu",
    "PicasaViewMenu": "PicasaViewMenu",
    "PicasaFolderMenu": "PicasaFolderMenu",
    "PicasaPictureMenu": "PicasaPictureMenu",
    "PicasaCreateMenu": "PicasaCreateMenu",
    "PicasaToolsMenu": "PicasaToolsMenu",
    "PicasaHelpMenu": "PicasaHelpMenu",
}
# Külön QML fájlban élő almenük: a típus neve egyben a fájl törzse is.
BEAGYAZOTT_MENUK = {"PicasaFolderViewMenu"}
PARANCS_TIPUSOK = {"MenuItem", "PicasaMenuItem"}
ALMENU_TIPUSOK = {"PicasaMenu", "Menu"}
# A menü testében megengedett, de a menüsorba nem kerülő elemek.
FIGYELMEN_KIVUL = {"ButtonGroup"}
TILTOTT_KOTOJELEK = "\u2014\u2013\u2212"  # nagykötőjel, félkötőjel és unicode mínusz


# --- menüfa ---------------------------------------------------------------------------------


@dataclass
class Csomopont:
    fajta: str  # Fomenu, Almenu, Parancs, Elvalaszto, Dinamikus
    azonosito: str = ""
    angol: str = ""
    magyar: str = ""
    gyorsbillentyu: str = ""
    allapot: str = "Elo"
    sajat: bool = False
    kapcsolhato: bool = False
    feltetel: str = ""
    valtozatok: list[tuple[str, str, str]] = field(default_factory=list)  # (feltétel, angol, magyar)
    forras: str = ""
    gyerekek: list["Csomopont"] = field(default_factory=list)


class Epito:
    def __init__(self, qml_gyoker: Path, fordit: dict[tuple[str, str], str]) -> None:
        self.qml = qml_gyoker
        self.fordit = fordit
        self.menusor_props = self._menusor_tulajdonsagai()
        self.szamlalo: dict[tuple[str, str, str], int] = defaultdict(int)
        self.fajlok: dict[str, str] = {}

    def olvas(self, torzs: str) -> str:
        if torzs not in self.fajlok:
            self.fajlok[torzs] = (self.qml / f"{torzs}.qml").read_text(encoding="utf-8")
        return self.fajlok[torzs]

    def _menusor_tulajdonsagai(self) -> dict[str, Kif]:
        forras = (self.qml / f"{MENUSOR_FAJL}.qml").read_text(encoding="utf-8")
        gyoker = gyoker_objektum(forras)
        return {nev: ertek for nev, ertek in gyoker.props.items() if isinstance(ertek, Kif)}

    def fomenuk(self) -> list[Csomopont]:
        forras = self.olvas(MENUSOR_FAJL)
        gyoker = gyoker_objektum(forras)
        sorrend = [g.tipus for g in gyoker.gyerekek if g.tipus in FOMENU_TIPUSOK]
        ismeretlen = [g.tipus for g in gyoker.gyerekek if g.tipus.endswith("Menu") and g.tipus not in FOMENU_TIPUSOK]
        if ismeretlen:
            raise Hiba(f"ismeretlen főmenü a menüsorban: {ismeretlen}")
        if len(sorrend) != 8:
            raise Hiba(f"a menüsor nyolc menüt vár, talált: {sorrend}")
        return [self._fomenu(torzs) for torzs in sorrend]

    def _fomenu(self, torzs: str) -> Csomopont:
        obj = gyoker_objektum(self.olvas(torzs))
        csomopont = self._menu(obj, torzs, "Fomenu")
        csomopont.forras = torzs
        return csomopont

    def _cim(self, obj: Obj, torzs: str, kulcs: str) -> tuple[str, str, list[tuple[str, str, str]], str]:
        kif = obj.kif(kulcs)
        if kif is None:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): nincs {kulcs}")
        kiertekelo = Kiertekelo(self.olvas(torzs), self.fordit, self.menusor_props)
        return self._felirat(kiertekelo, kif, torzs, obj)

    def _felirat(self, kiertekelo: Kiertekelo, kif: Kif, torzs: str, obj: Obj):
        agak = kiertekelo.kiertekel(kif.toks, torzs)
        if agak[-1][0]:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a felirat utolsó ága feltételes")
        cimkek = []
        for feltetelek, reszek in agak:
            angol = "".join(r.angol for r in reszek)
            magyar = "".join(r.magyar for r in reszek)
            angol, _, gy_a = angol.partition("\t")
            magyar, _, gy_m = magyar.partition("\t")
            if gy_a != gy_m:
                raise Hiba(f"{obj.tipus} (sor {obj.sor}): a gyorsbillentyű nem egyezik a fordításban")
            cimkek.append((" && ".join(feltetelek), angol, magyar, gy_a))
        gyorsbillentyuk = {c[3] for c in cimkek}
        if len(gyorsbillentyuk) != 1:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a változatok gyorsbillentyűje eltér: {gyorsbillentyuk}")
        alap = cimkek[-1]
        valtozatok = [(f, a, m) for f, a, m, _ in cimkek[:-1]]
        if any(not feltetel.strip() for feltetel, _, _ in valtozatok):
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a felirat változatának nincs feltétele")
        return alap[1], alap[2], valtozatok, alap[3]

    def _kulcs(self, obj: Obj, angol_szoveg: str) -> str:
        on = obj.kif("objectName")
        if on is not None and on.sztring:
            kulcs = on.sztring
        elif obj.kif("id") is not None:
            kulcs = obj.kif("id").normal
        else:
            kulcs = szlug(angol_szoveg)
        kulcs = kulcs.rstrip(":_-")
        if not kulcs:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): nem képezhető azonosító")
        return kulcs

    def _elso_sztring(self, obj: Obj) -> str:
        kif = obj.kif("text")
        if kif is None:
            return ""
        for t in kif.toks:
            if t.fajta == "szoveg":
                return t.szoveg
        return ""

    def _feltetel(self, obj: Obj) -> str:
        kif = obj.kif("visible")
        if kif is None or kif.normal == "true":
            return ""
        if kif.normal == "false":
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): állandóan rejtett tétel")
        if len(kif.toks) == 1 and kif.toks[0].fajta == "azon":
            feloldott = obj.kif(kif.toks[0].szoveg)
            if feloldott is not None:
                return f"{kif.normal}: {feloldott.normal}"
        return kif.normal

    def _menu(self, obj: Obj, torzs: str, fajta: str) -> Csomopont:
        angol, magyar, valtozatok, gy = self._cim(obj, torzs, "title")
        if gy:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a menücím nem hordozhat gyorsbillentyűt")
        on = obj.kif("objectName")
        if on is not None and on.sztring:
            azonosito = on.sztring
        elif obj.kif("id") is not None:
            azonosito = obj.kif("id").normal
        else:
            azonosito = szlug(angol)
        csomopont = Csomopont(
            fajta,
            azonosito.rstrip(":_-"),
            angol,
            magyar,
            valtozatok=valtozatok,
            feltetel=self._feltetel(obj),
        )
        for gyerek in obj.gyerekek:
            if gyerek.tipus not in FIGYELMEN_KIVUL:
                csomopont.gyerekek.append(self._gyerek(gyerek, torzs))
        return csomopont

    def _gyerek(self, obj: Obj, torzs: str) -> Csomopont:
        if obj.tipus in PARANCS_TIPUSOK:
            return self._parancs(obj, torzs)
        if obj.tipus == "MenuSeparator":
            return Csomopont("Elvalaszto")
        if obj.tipus in ALMENU_TIPUSOK:
            return self._menu(obj, torzs, "Almenu")
        if obj.tipus in BEAGYAZOTT_MENUK:
            cel = gyoker_objektum(self.olvas(obj.tipus))
            csomopont = self._menu(cel, obj.tipus, "Almenu")
            csomopont.forras = obj.tipus
            return csomopont
        if obj.tipus == "Instantiator":
            return self._dinamikus(obj, torzs)
        raise Hiba(f"ismeretlen menüelem: {obj.tipus} (sor {obj.sor}, {torzs})")

    def _parancs(self, obj: Obj, torzs: str) -> Csomopont:
        angol, magyar, valtozatok, gy = self._cim(obj, torzs, "text")
        alap = self._kulcs(obj, self._elso_sztring(obj))
        fajta_kulcs = (obj.tipus.lower(), torzs, alap)
        self.szamlalo[fajta_kulcs] += 1
        azonosito = alap if self.szamlalo[fajta_kulcs] == 1 else f"{alap}~{self.szamlalo[fajta_kulcs]}"
        if obj.tipus == "PicasaMenuItem":
            if obj.logikai("retired", False):
                allapot = "Nyugdijazott"
            elif obj.logikai("placeholder", True):
                allapot = "Helyfoglalo"
            else:
                allapot = "Elo"
        else:
            allapot = "Elo"
        return Csomopont(
            "Parancs",
            azonosito,
            angol,
            magyar,
            gy,
            allapot,
            obj.igaz("sajat"),
            obj.igaz("checkable"),
            self._feltetel(obj),
            valtozatok,
        )

    def _dinamikus(self, obj: Obj, torzs: str) -> Csomopont:
        modell = obj.kif("model")
        sablon = obj.props.get("delegate")
        if modell is None or not isinstance(sablon, Obj):
            raise Hiba(f"Instantiator (sor {obj.sor}): modell vagy sablon hiányzik")
        on = obj.kif("objectName")
        azonosito = on.sztring if on is not None and on.sztring else szlug(modell.normal)
        gyerek = self._parancs(sablon, torzs)
        return Csomopont("Dinamikus", azonosito, feltetel=modell.normal, gyerekek=[gyerek])


# --- kimenetek ------------------------------------------------------------------------------


def rust_sztring(szoveg: str) -> str:
    kimenet = ['"']
    for c in szoveg:
        if c == '"':
            kimenet.append('\\"')
        elif c == "\\":
            kimenet.append("\\\\")
        elif c in TILTOTT_KOTOJELEK or ord(c) < 0x20:
            kimenet.append(f"\\u{{{ord(c):x}}}")
        else:
            kimenet.append(c)
    kimenet.append('"')
    return "".join(kimenet)


def rust_csomopont(c: Csomopont, behuzas: int) -> list[str]:
    if c.fajta == "Elvalaszto":
        return [" " * behuzas + "ELVALASZTO,"]
    mezok = []
    if c.azonosito:
        mezok.append(f"azonosito: {rust_sztring(c.azonosito)}")
    if c.fajta != "Parancs":
        mezok.append(f"fajta: Fajta::{c.fajta}")
    if c.angol:
        mezok.append(f"angol: {rust_sztring(c.angol)}")
    if c.magyar:
        mezok.append(f"magyar: {rust_sztring(c.magyar)}")
    if c.gyorsbillentyu:
        mezok.append(f"gyorsbillentyu: {rust_sztring(c.gyorsbillentyu)}")
    if c.allapot != "Elo":
        mezok.append(f"allapot: Allapot::{c.allapot}")
    if c.sajat:
        mezok.append("sajat: true")
    if c.kapcsolhato:
        mezok.append("kapcsolhato: true")
    if c.feltetel:
        mezok.append(f"feltetel: {rust_sztring(c.feltetel)}")
    if c.valtozatok:
        elemek = ", ".join(
            f"Valtozat {{ feltetel: {rust_sztring(f)}, angol: {rust_sztring(a)}, magyar: {rust_sztring(m)} }}"
            for f, a, m in c.valtozatok
        )
        mezok.append(f"valtozatok: &[{elemek}]")
    if c.forras:
        mezok.append(f"forras: {rust_sztring(c.forras)}")
    hely = " " * behuzas
    if not c.gyerekek:
        return [hely + "Tetel { " + ", ".join(mezok + ["..ALAP"]) + " },"]
    sorok = [hely + "Tetel { " + ", ".join(mezok + ["gyerekek: &["])]
    for gyerek in c.gyerekek:
        sorok.extend(rust_csomopont(gyerek, behuzas + 4))
    sorok.append(hely + "], ..ALAP },")
    return sorok


def rust_tabla(fomenuk: list[Csomopont]) -> str:
    sorok = [
        "// Generálta a crates/pr-app/tests/menusor_kinyero.py; kézzel ne szerkeszd.",
        "use super::{Allapot, Fajta, Tetel, Valtozat, ALAP, ELVALASZTO};",
        "",
        "#[rustfmt::skip]",
        "pub(super) static FOMENUK: &[Tetel] = &[",
    ]
    for menu in fomenuk:
        sorok.extend(rust_csomopont(menu, 4))
    sorok.append("];")
    return "\n".join(sorok) + "\n"


TSV_FEJLEC = "szint\tfajta\tazonosito\tangol\tmagyar\tgyorsbillentyu\tallapot\tjelzok\tfeltetel\tforras"


def _mezo(szoveg: str) -> str:
    if "\t" in szoveg or "\n" in szoveg or "\r" in szoveg:
        raise Hiba(f"a mezőben tabulátor vagy sortörés van: {szoveg!r}")
    if any(c in szoveg for c in TILTOTT_KOTOJELEK):
        raise Hiba(f"nagykötőjel vagy mínusz a szövegben: {szoveg!r}")
    return szoveg


def tsv_tabla(fomenuk: list[Csomopont]) -> str:
    sorok = [TSV_FEJLEC]

    def bejar(c: Csomopont, szint: int, forras: str) -> None:
        forras = c.forras or forras
        jelzok = ",".join(j for j, be in (("sajat", c.sajat), ("kapcsolhato", c.kapcsolhato)) if be)
        sorok.append(
            "\t".join(
                _mezo(x)
                for x in (
                    str(szint),
                    c.fajta.lower(),
                    c.azonosito,
                    c.angol,
                    c.magyar,
                    c.gyorsbillentyu,
                    c.allapot.lower(),
                    jelzok,
                    c.feltetel,
                    forras,
                )
            )
        )
        for f, a, m in c.valtozatok:
            sorok.append("\t".join(_mezo(x) for x in (str(szint + 1), "valtozat", "", a, m, "", "", "", f, "")))
        for gyerek in c.gyerekek:
            bejar(gyerek, szint + 1, forras)

    for menu in fomenuk:
        bejar(menu, 0, "")
    return "\n".join(sorok) + "\n"


# --- ellenőrzések ---------------------------------------------------------------------------


def kommentmentes(forras: str) -> str:
    forras = re.sub(r"/\*.*?\*/", "", forras, flags=re.S)
    return re.sub(r"//[^\n]*", "", forras)


def fajl_szamok(csomopontok: list[Csomopont], forras: str) -> dict[str, int]:
    """A fájlban definiált tételek száma fajtánként (a beágyazott fájlok nélkül)."""
    darab = {"Parancs": 0, "Elvalaszto": 0, "Almenu": 0, "Dinamikus": 0}

    def bejar(c: Csomopont, ez: str) -> None:
        if c.forras and c.forras != ez:
            return
        if c.fajta in darab:
            darab[c.fajta] += 1
        for gyerek in c.gyerekek:
            bejar(gyerek, ez)

    for c in csomopontok:
        bejar(c, forras)
    return darab


def szamlalo_ellenorzes(epito: Epito, fomenuk: list[Csomopont]) -> None:
    """Független (reguláris) tételszámlálás: a fa nem hagyhat ki és nem találhat ki tételt."""

    def beagyazott(c: Csomopont) -> list[Csomopont]:
        talalt = []
        for gyerek in c.gyerekek:
            if gyerek.forras:
                talalt.append(gyerek)
            talalt.extend(beagyazott(gyerek))
        return talalt

    gyokerek = [(m.forras, m) for m in fomenuk]
    gyokerek += [(b.forras, b) for m in fomenuk for b in beagyazott(m)]
    for torzs, gyoker in gyokerek:
        forras = kommentmentes(epito.olvas(torzs))
        elvart = {
            "Parancs": len(re.findall(r"\b(?:Picasa)?MenuItem\s*\{", forras)),
            "Elvalaszto": len(re.findall(r"\bMenuSeparator\s*\{", forras)),
            # a gyökér maga is PicasaMenu: nem almenü
            "Almenu": len(re.findall(r"\b(?:Picasa)?Menu\s*\{", forras)) - 1,
            "Dinamikus": len(re.findall(r"\bInstantiator\s*\{", forras)),
        }
        tenyleges = fajl_szamok([gyoker], torzs)
        if torzs in BEAGYAZOTT_MENUK:
            # a beágyazott fájl gyökere a szülő fájl almenüje: a számláló nem látja külön
            tenyleges["Almenu"] -= 1
        if tenyleges != elvart:
            raise Hiba(f"{torzs}: tételszám eltérés, a fa: {tenyleges}, a reguláris számláló: {elvart}")


def forditasok(ut: Path) -> dict[tuple[str, str], str]:
    gyoker = ET.parse(ut).getroot()
    tabla: dict[tuple[str, str], str] = {}
    for kontextus in gyoker.findall("context"):
        nev = kontextus.findtext("name") or ""
        for uzenet in kontextus.findall("message"):
            forras = uzenet.findtext("source")
            fordit = uzenet.find("translation")
            if forras is None or fordit is None or not (fordit.text or "").strip():
                continue
            if fordit.get("type") in ("unfinished", "vanished", "obsolete"):
                continue
            tabla[(nev, forras)] = fordit.text
    return tabla


# --- gyorsbillentyű-ütközések mérése --------------------------------------------------------


def utkozes_meres(epito: Epito, fomenuk: list[Csomopont], qml_gyoker: Path) -> str:
    """Azonos szinten, különböző menükben ismétlődő gyorsbillentyűk és a `Shortcut` elemek száma."""
    csoportok: dict[tuple[int, str], list[str]] = defaultdict(list)

    def bejar(c: Csomopont, szint: int) -> None:
        if c.gyorsbillentyu:
            csoportok[(szint, c.gyorsbillentyu)].append(c.azonosito)
        for gyerek in c.gyerekek:
            bejar(gyerek, szint + 1)

    for menu in fomenuk:
        bejar(menu, 0)

    def normal(sorozat: str) -> str:
        return sorozat.replace("Enter", "Return")

    kotesek: dict[str, list[str]] = defaultdict(list)
    for fajl in sorted(qml_gyoker.parent.rglob("*.qml")):
        forras = kommentmentes(fajl.read_text(encoding="utf-8"))
        for m in re.finditer(r"\bShortcut\s*\{", forras):
            veg, melyseg = m.end(), 1
            while melyseg and veg < len(forras):
                melyseg += {"{": 1, "}": -1}.get(forras[veg], 0)
                veg += 1
            test = forras[m.end() : veg]
            kotes = re.search(r"\bsequences?\s*:\s*(\[[^\]]*\]|\"[^\"]*\")", test)
            for sorozat in re.findall(r'"([^"]+)"', kotes.group(1)) if kotes else []:
                kotesek[normal(sorozat)].append(fajl.name)
    sorok = ["szint\tgyorsbillentyu\ttetelek\tShortcut-elemek"]
    for (szint, gy), tetelek in sorted(csoportok.items()):
        if len(tetelek) > 1:
            sorok.append(f"{szint}\t{gy}\t{','.join(tetelek)}\t{len(kotesek.get(normal(gy), []))} ({','.join(kotesek.get(normal(gy), []))})")
    return "\n".join(sorok) + "\n"


# --- belépési pont --------------------------------------------------------------------------


def takarit() -> None:
    """A szkript maga után semmit nem hagy: a bájtkód-gyorsítótár sem marad a tests mappában."""
    cache = Path(__file__).resolve().parent / "__pycache__"
    if cache.is_dir() and all(p.name.startswith(("menusor_kinyero.", "menusor_qml.")) for p in cache.iterdir()):
        shutil.rmtree(cache, ignore_errors=True)


def main(argumentumok: list[str]) -> int:
    gyoker_kornyezet = os.environ.get("PICASAPY_ROOT")
    if not gyoker_kornyezet:
        print("A PICASAPY_ROOT környezeti változó a PicasaPy munkafa gyökerét adja.", file=sys.stderr)
        return 2
    gyoker = Path(gyoker_kornyezet)
    mod = argumentumok[0] if argumentumok else "--rust"
    if mod not in ("--rust", "--tsv", "--utkozesek"):
        print(f"ismeretlen kapcsoló: {mod}", file=sys.stderr)
        return 2
    try:
        epito = Epito(gyoker / QML_UT, forditasok(gyoker / FORDITAS_UT))
        fomenuk = epito.fomenuk()
        szamlalo_ellenorzes(epito, fomenuk)
        if mod == "--tsv":
            kimenet = tsv_tabla(fomenuk)
        elif mod == "--utkozesek":
            kimenet = utkozes_meres(epito, fomenuk, gyoker / QML_UT)
        else:
            kimenet = rust_tabla(fomenuk)
    except Hiba as hiba:
        print(f"kinyerési hiba: {hiba}", file=sys.stderr)
        return 1
    finally:
        takarit()
    sys.stdout.write(kimenet)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
