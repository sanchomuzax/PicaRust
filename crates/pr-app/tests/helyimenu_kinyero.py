#!/usr/bin/env python3
"""A PicasaPy helyi menüinek gépi kinyerője (#228).

Kiolvassa a helyi (jobb gombos és előugró) menük `Menu` és `PicasaMenu` elemeit (sorrend,
azonosító, felirat, gyorsbillentyű, elválasztó, almenü, feltételek), a magyar feliratokat a
`picasapy_hu.ts` fordításból veszi, és Rust-táblát ír a szabványos kimenetre. A kimenete bájtra
megegyezik a beágyazott táblával. A QML-elemzőt és a felirat-kiértékelőt a #213 főmenü-kinyerővel
közösen használja (`menusor_qml.py`, `menusor_kinyero.py`).

A PICASAPY_ROOT környezeti változó a PicasaPy munkafa gyökerét adja. Futtatás a PicaRust
munkafa gyökeréből; a szkript nem hoz létre fájlt, és nem hagy gyorsítótárat maga után:

    PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/helyimenu_kinyero.py | cmp - crates/pr-app/src/helyimenu_tabla.rs
    PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/helyimenu_kinyero.py --tsv | cmp - crates/pr-app/tests/data/helyimenu_kinyeres.tsv
    PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/helyimenu_kinyero.py --forrasok

A `--tsv` a Rust tesztek független elvárásfájlját írja; a `--forrasok` a vizsgált QML fájlokat és
a kihagyottakat írja ki, indokkal.

A kinyerő szándékosan szigorú: ismeretlen QML-elem, hiányzó fordítás, egy fel nem dolgozott
menüfájl vagy a reguláris számlálótól eltérő tételszám esetén hibával áll le, nem hagy ki
semmit csendben.

Két olyan eset van, ahol a QML forrásrendje és a menü futásidejű sorrendje eltér, és a kinyerő a
futásidejűt adja: (1) a `Instantiator`, amely az `onObjectAdded` kezelőben `insertItem(N + index)`
helyre szúr be, a menü első N tétele után áll; (2) a `_kossAlmenuTetelt` hívások által futásidőben
kötött láthatóság a hívott almenü feltétele.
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

from menusor_kinyero import (  # noqa: E402
    BEAGYAZOTT_MENUK,
    FOMENU_TIPUSOK,
    FORDITAS_UT,
    PARANCS_TIPUSOK,
    QML_UT,
    TILTOTT_KOTOJELEK,
    Csomopont,
    Epito,
    kommentmentes,
    rust_sztring,
)
from menusor_qml import Hiba, Kiertekelo, Kif, Obj, gyoker_objektum, szlug  # noqa: E402

MENU_TIPUSOK = {"Menu", "PicasaMenu"}
DINAMIKUS_TIPUSOK = {"Instantiator", "Repeater"}
# A helyi menük fájljai a kimenet sorrendjében: előbb a feladat leírásának (Mérce) sorrendje,
# utána a menüt tartalmazó többi fájl. Egy fájl menüi forrásrendben követik egymást.
HELYI_FAJLOK = [
    "PhotoContextMenu",
    "FolderContextMenu",
    "FolderListContextMenu",
    "AlbumContextMenu",
    "PeopleAlbumContextMenu",
    "CollectionContextMenu",
    "TagContextMenu",
    "TrayContextMenu",
    "ViewerContextMenu",
    "RecentlyUpdatedContextMenu",
    "CollageContextMenus",
    "TextFieldContextMenu",
    "FolderHierarchyView",
    "ImportSourcePickerPanel",
    "ImportSourcePreview",
    "LightboxHeaderButtons",
    "MainWindowCommands",
    "PropertiesPanel",
    "TrayScratchPanel",
]
# A főmenüsor (#213) fájljai és az alapelemek: ezeket a másik kinyerő vagy senki nem vizsgálja.
FOMENU_FAJLOK = set(FOMENU_TIPUSOK) | BEAGYAZOTT_MENUK
ALAPELEM_FAJLOK = {"PicasaMenu", "PicasaMenuItem", "MenuItem"}
# Menü nevű, de menüelemet nem tartalmazó fájlok és az indokuk; a kinyerő a tényeket ellenőrzi.
KIHAGYOTT_FAJLOK = {
    "MainPhotoContextMenu": "a PhotoContextMenu példánya: saját menütétele nincs, csak a jelek bekötése",
    "FolderPaneMenus": "menüket befogadó tartó: az Album-, a Mappa-, a Gyűjtemény-, az Emberek-album és "
    "a Nemrég frissített menü példányait és a hozzájuk tartozó párbeszédeket tartalmazza",
    "PhotoViewerContextActions": "tartó: a ViewerContextMenu példányát tölti be késleltetve, saját tétele nincs",
    "CollageFormatMenu": "legördülő választólista (Rectangle, Flickable és sorok), nem Menu",
}
MENUELEM = re.compile(r"\b(?:Picasa)?Menu(?:Item)?\s*\{|\bMenuSeparator\s*\{")
# A menü testében megengedett, de a menübe nem kerülő elemek.
FIGYELMEN_KIVUL = {"ButtonGroup"}


# --- fordítások -----------------------------------------------------------------------------


def forditasok(ut: Path) -> dict[tuple[str, ...], str]:
    """(környezet, forrás) és, `qsTr(forrás, megjegyzés)` esetén, (környezet, forrás, megjegyzés)."""
    gyoker = ET.parse(ut).getroot()
    tabla: dict[tuple[str, ...], str] = {}
    for kontextus in gyoker.findall("context"):
        nev = kontextus.findtext("name") or ""
        for uzenet in kontextus.findall("message"):
            forras = uzenet.findtext("source")
            fordit = uzenet.find("translation")
            if forras is None or fordit is None or not (fordit.text or "").strip():
                continue
            if fordit.get("type") in ("unfinished", "vanished", "obsolete"):
                continue
            megjegyzes = uzenet.findtext("comment")
            kulcs = (nev, forras) if megjegyzes is None else (nev, forras, megjegyzes)
            tabla[kulcs] = fordit.text
    return tabla


# --- menüfa ---------------------------------------------------------------------------------


@dataclass
class HCsomopont(Csomopont):
    magyar_gyorsbillentyu: str = ""  # üres, ha megegyezik a `gyorsbillentyu` mezővel
    qml_id: str = ""  # az almenü QML `id`-je: a futásidőben kötött láthatóság ezzel találja meg


@dataclass
class HMenu:
    azonosito: str
    forras: str
    gyerekek: list[HCsomopont] = field(default_factory=list)


def menu_gyokerek(obj: Obj) -> list[Obj]:
    """A fájl menügyökerei forrásrendben: a legkülső `Menu` vagy `PicasaMenu` elemek."""
    talalt: list[Obj] = []

    def bejar(o: Obj) -> None:
        if o.tipus in MENU_TIPUSOK:
            talalt.append(o)
            return
        for gyerek in o.gyerekek:
            bejar(gyerek)
        for ertek in o.props.values():
            if isinstance(ertek, Obj):
                bejar(ertek)

    bejar(obj)
    return sorted(talalt, key=lambda o: o.kezdet)


def objektum_nevek(obj: Obj) -> set[str]:
    """Az objektumfa minden típusneve (a tartó fájlok ellenőrzéséhez)."""
    nevek = {obj.tipus}
    for gyerek in obj.gyerekek:
        nevek |= objektum_nevek(gyerek)
    for ertek in obj.props.values():
        if isinstance(ertek, Obj):
            nevek |= objektum_nevek(ertek)
    return nevek


class HelyiEpito(Epito):
    """A helyi menük felépítője; a #213 `Epito` kulcsképzését és láthatóságát használja újra."""

    def __init__(self, qml_gyoker: Path, fordit: dict[tuple[str, ...], str]) -> None:
        self.qml = qml_gyoker
        self.fordit = fordit
        self.szamlalo: dict[tuple[str, str, str], int] = defaultdict(int)
        self.fajlok: dict[str, str] = {}
        # az aktuális menügyökér: a `<id>.<tulajdonság>` hivatkozások feloldásához
        self.gyoker_id = ""
        self.gyoker_props: dict[str, Kif] = {}
        self.komponensek: dict[str, Obj] = {}

    # -- fájl és menügyökér --

    def fajl_menui(self, torzs: str) -> list[HMenu]:
        gyoker = gyoker_objektum(self.olvas(torzs))
        self.komponensek = gyoker.komponensek
        menuk = []
        for obj in menu_gyokerek(gyoker):
            menuk.append(self._gyoker_menu(obj, torzs))
        if not menuk:
            raise Hiba(f"{torzs}: a fájlban nincs menügyökér")
        return menuk

    def _gyoker_menu(self, obj: Obj, torzs: str) -> HMenu:
        id_kif = obj.kif("id")
        self.gyoker_id = id_kif.normal if id_kif is not None else ""
        self.gyoker_props = {nev: ertek for nev, ertek in obj.props.items() if isinstance(ertek, Kif)}
        on = obj.kif("objectName")
        if on is not None and on.sztring:
            azonosito = on.sztring
        elif id_kif is not None:
            azonosito = id_kif.normal
        else:
            raise Hiba(f"{torzs}: menügyökér azonosító nélkül (sor {obj.sor})")
        menu = HMenu(azonosito.rstrip(":_-"), torzs)
        menu.gyerekek = self._tetelek(obj, torzs)
        self._kossott_lathatosag(obj, torzs, menu)
        return menu

    # -- felirat --

    def _cim(self, obj: Obj, torzs: str, kulcs: str):
        kif = obj.kif(kulcs)
        if kif is None:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): nincs {kulcs}")
        elotag = self.gyoker_id or "\0"
        kiertekelo = Kiertekelo(self.olvas(torzs), self.fordit, self.gyoker_props, elotag, torzs)
        return self._felirat(kiertekelo, kif, torzs, obj)

    def _felirat(self, kiertekelo: Kiertekelo, kif: Kif, torzs: str, obj: Obj):
        """(angol, magyar, változatok, angol billentyű, magyar billentyű)."""
        agak = kiertekelo.kiertekel(kif.toks, torzs)
        if agak[-1][0]:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a felirat utolsó ága feltételes")
        cimkek = []
        for feltetelek, reszek in agak:
            angol = "".join(r.angol for r in reszek)
            magyar = "".join(r.magyar for r in reszek)
            angol, _, gy_a = angol.partition("\t")
            magyar, _, gy_m = magyar.partition("\t")
            if bool(gy_a) != bool(gy_m):
                raise Hiba(f"{obj.tipus} (sor {obj.sor}): a gyorsbillentyű csak az egyik nyelven áll")
            cimkek.append((" && ".join(feltetelek), angol, magyar, gy_a, gy_m))
        if len({(c[3], c[4]) for c in cimkek}) != 1:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a változatok gyorsbillentyűje eltér")
        alap = cimkek[-1]
        valtozatok = [(f, a, m) for f, a, m, _, _ in cimkek[:-1]]
        if any(not feltetel.strip() for feltetel, _, _ in valtozatok):
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a felirat változatának nincs feltétele")
        magyar_gy = "" if alap[4] == alap[3] else alap[4]
        return alap[1], alap[2], valtozatok, alap[3], magyar_gy

    # -- tételek --

    def _tetelek(self, obj: Obj, torzs: str) -> list[HCsomopont]:
        """A menü tételei futásidejű sorrendben (ld. a modul leírását)."""
        statikus: list[HCsomopont] = []
        dinamikusok: list[tuple[int, HCsomopont]] = []  # (a beszúrás helye a statikus sorban, csoport)
        for gyerek in obj.gyerekek:
            if gyerek.tipus in FIGYELMEN_KIVUL:
                continue
            if gyerek.tipus in DINAMIKUS_TIPUSOK:
                hely = self._beszuras(gyerek, obj, len(statikus))
                dinamikusok.append((hely, self._dinamikus(gyerek, torzs)))
            else:
                statikus.append(self._gyerek(gyerek, torzs))
        kimenet = list(statikus)
        for sorszam, (hely, csoport) in enumerate(dinamikusok):
            # a korábban beszúrt, nem későbbre szánt csoportok eltolják a statikus tételek helyét
            eltolas = sum(1 for korabbi, _ in dinamikusok[:sorszam] if korabbi <= hely)
            kimenet.insert(min(hely + eltolas, len(kimenet)), csoport)
        return kimenet

    def _beszuras(self, obj: Obj, menu: Obj, forrasrendi_hely: int) -> int:
        """A futásidejű csoport helye a menü statikus tételei között."""
        if obj.tipus == "Repeater":
            return forrasrendi_hely  # a Repeater a meglévő tételek mögé fűz
        kezelo = obj.kif("onObjectAdded")
        if kezelo is None:
            raise Hiba(f"Instantiator (sor {obj.sor}): nincs onObjectAdded kezelő")
        szoveg = kezelo.normal
        fejlec = re.match(r"function\s*\(\s*(\w+)\s*,\s*(\w+)\s*\)", szoveg)
        beszuras = re.search(r"\b(\w+)\.insertItem\(\s*(?:(\d+)\s*\+\s*)?(\w+)\s*,\s*(\w+)\s*\)", szoveg)
        if fejlec is None or beszuras is None:
            raise Hiba(f"Instantiator (sor {obj.sor}): az onObjectAdded nem insertItem hívás: {szoveg!r}")
        cel, eltolas, index, elem = beszuras.groups()
        if (index, elem) != fejlec.groups():
            raise Hiba(f"Instantiator (sor {obj.sor}): az insertItem nem a kezelő paramétereit használja")
        id_kif = menu.kif("id")
        if id_kif is None or id_kif.normal != cel:
            raise Hiba(f"Instantiator (sor {obj.sor}): az insertItem másik menübe szúr be: {cel}")
        return int(eltolas) if eltolas else 0

    def _gyerek(self, obj: Obj, torzs: str) -> HCsomopont:
        if obj.tipus in PARANCS_TIPUSOK:
            return self._parancs(obj, torzs)
        if obj.tipus == "MenuSeparator":
            return self._elvalaszto(obj)
        if obj.tipus in MENU_TIPUSOK:
            return self._almenu(obj, torzs)
        if obj.tipus in self.komponensek:
            return self._almenu(self._peldany(obj), torzs)
        raise Hiba(f"ismeretlen menüelem: {obj.tipus} (sor {obj.sor}, {torzs})")

    def _peldany(self, obj: Obj) -> Obj:
        """A fájlon belüli `component` sablon egy példánya: a sablon és a példány tulajdonságai."""
        sablon = self.komponensek[obj.tipus]
        if sablon.tipus not in MENU_TIPUSOK:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a sablon nem menü, hanem {sablon.tipus}")
        if obj.gyerekek:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a sablon példánya nem kaphat gyerekelemet")
        return Obj(
            sablon.tipus,
            obj.sor,
            props={**sablon.props, **obj.props},
            gyerekek=list(sablon.gyerekek),
            kezdet=obj.kezdet,
            veg=obj.veg,
        )

    def _elvalaszto(self, obj: Obj) -> HCsomopont:
        on = obj.kif("objectName")
        azonosito = on.sztring.rstrip(":_-") if on is not None and on.sztring else ""
        return HCsomopont("Elvalaszto", azonosito, feltetel=self._feltetel(obj))

    def _almenu(self, obj: Obj, torzs: str) -> HCsomopont:
        angol, magyar, valtozatok, gy, _ = self._cim(obj, torzs, "title")
        if gy:
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): a menücím nem hordozhat gyorsbillentyűt")
        on = obj.kif("objectName")
        if on is not None and on.sztring:
            azonosito = on.sztring
        elif obj.kif("id") is not None:
            azonosito = obj.kif("id").normal
        else:
            azonosito = szlug(angol)
        csomopont = HCsomopont(
            "Almenu",
            azonosito.rstrip(":_-"),
            angol,
            magyar,
            valtozatok=valtozatok,
            feltetel=self._feltetel(obj),
        )
        csomopont.gyerekek = self._tetelek(obj, torzs)
        csomopont.qml_id = obj.kif("id").normal if obj.kif("id") is not None else ""
        return csomopont

    def _parancs(self, obj: Obj, torzs: str) -> HCsomopont:
        angol, magyar, valtozatok, gy, magyar_gy = self._cim(obj, torzs, "text")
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
        return HCsomopont(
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
            magyar_gyorsbillentyu=magyar_gy,
        )

    def _dinamikus(self, obj: Obj, torzs: str) -> HCsomopont:
        modell = obj.kif("model")
        sablon = obj.props.get("delegate")
        if modell is None or not isinstance(sablon, Obj):
            raise Hiba(f"{obj.tipus} (sor {obj.sor}): modell vagy sablon hiányzik")
        gyerek = self._parancs(sablon, torzs)
        on = obj.kif("objectName")
        # elnevezetlen csoportnál a sablon azonosítója ad nevet (a modell kifejezésének szlugja
        # olvashatatlan lenne: `trayscratchpanel-traycontroller-trayscratchpanel`)
        azonosito = on.sztring.rstrip(":_-") if on is not None and on.sztring else f"{gyerek.azonosito}-csoport"
        return HCsomopont("Dinamikus", azonosito, feltetel=modell.normal, gyerekek=[gyerek])

    # -- futásidőben kötött láthatóság --

    def _kossott_lathatosag(self, gyoker: Obj, torzs: str, menu: HMenu) -> None:
        """A `_kossAlmenuTetelt` hívásai a hívott almenü tételének láthatóságát kötik."""
        forras = kommentmentes(self.olvas(torzs)[gyoker.kezdet : gyoker.veg])
        hivasok = len(re.findall(r"\b_kossAlmenuTetelt\s*\(", forras))
        definiciok = re.findall(r"function\s+_kossAlmenuTetelt\s*\(([^)]*)\)", forras)
        if not hivasok and not definiciok:
            return
        if len(definiciok) != 1:
            raise Hiba(f"{torzs}: egy _kossAlmenuTetelt meghatározást vártam, találtam: {len(definiciok)}")
        # a hívás három argumentumú (a feltétel a hívásban) vagy kétargumentumú (a feltétel a törzsben)
        if len(definiciok[0].split(",")) == 3:
            talalatok = re.findall(
                r"\b_kossAlmenuTetelt\s*\(\s*(\w+)\s*,\s*\"\w+\"\s*,\s*function\s*\(\s*\)\s*\{\s*return\s+(.+?)\s*\}\s*\)",
                forras,
                flags=re.S,
            )
        else:
            torzs_kif = re.search(
                r"tetel\.visible\s*=\s*Qt\.binding\(\s*function\s*\(\s*\)\s*\{\s*return\s+(.+?)\s*\}\s*\)",
                forras,
                flags=re.S,
            )
            if torzs_kif is None:
                raise Hiba(f"{torzs}: a _kossAlmenuTetelt törzsében nincs láthatósági kötés")
            hivott = re.findall(r"\bmenu\._kossAlmenuTetelt\s*\(\s*(\w+)\s*,\s*\"\w+\"\s*\)", forras)
            talalatok = [(az, torzs_kif.group(1)) for az in hivott]
        # a definíció és a hívások együtt: a definíció nem hívás, de a regex-számláló látja
        if len(talalatok) != hivasok - 1:
            raise Hiba(f"{torzs}: {hivasok - 1} _kossAlmenuTetelt hívásból {len(talalatok)} értelmezhető")
        almenuk = {}

        def gyujt(csomopontok: list[HCsomopont]) -> None:
            for c in csomopontok:
                if c.fajta == "Almenu" and c.qml_id:
                    almenuk[c.qml_id] = c
                gyujt(c.gyerekek)

        gyujt(menu.gyerekek)
        for az, kifejezes in talalatok:
            cel = almenuk.get(az)
            if cel is None:
                raise Hiba(f"{torzs}: a _kossAlmenuTetelt célja nem almenü: {az}")
            if cel.feltetel:
                raise Hiba(f"{torzs}: az almenünek már van feltétele: {az}")
            cel.feltetel = re.sub(r"\s+", " ", kifejezes).strip()


# --- kimenetek ------------------------------------------------------------------------------


def rust_csomopont(c: HCsomopont, behuzas: int) -> list[str]:
    hely = " " * behuzas
    if c.fajta == "Elvalaszto":
        if not c.azonosito and not c.feltetel:
            return [hely + "ELVALASZTO,"]
        mezok = []
        if c.azonosito:
            mezok.append(f"azonosito: {rust_sztring(c.azonosito)}")
        mezok.append("fajta: Fajta::Elvalaszto")
        if c.feltetel:
            mezok.append(f"feltetel: {rust_sztring(c.feltetel)}")
        return [hely + "Tetel { " + ", ".join(mezok + ["..ALAP"]) + " },"]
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
    if c.magyar_gyorsbillentyu:
        mezok.append(f"magyar_gyorsbillentyu: {rust_sztring(c.magyar_gyorsbillentyu)}")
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
    if not c.gyerekek:
        return [hely + "Tetel { " + ", ".join(mezok + ["..ALAP"]) + " },"]
    sorok = [hely + "Tetel { " + ", ".join(mezok + ["gyerekek: &["])]
    for gyerek in c.gyerekek:
        sorok.extend(rust_csomopont(gyerek, behuzas + 4))
    sorok.append(hely + "], ..ALAP },")
    return sorok


def rust_tabla(menuk: list[HMenu]) -> str:
    sorok = [
        "// Generálta a crates/pr-app/tests/helyimenu_kinyero.py; kézzel ne szerkeszd.",
        "use super::{Allapot, Fajta, HelyiMenu, Tetel, Valtozat, ALAP, ELVALASZTO};",
        "",
        "#[rustfmt::skip]",
        "pub(super) static MENUK: &[HelyiMenu] = &[",
    ]
    for menu in menuk:
        sorok.append(
            f"    HelyiMenu {{ azonosito: {rust_sztring(menu.azonosito)}, forras: {rust_sztring(menu.forras)}, tetelek: &["
        )
        for gyerek in menu.gyerekek:
            sorok.extend(rust_csomopont(gyerek, 8))
        sorok.append("    ] },")
    sorok.append("];")
    return "\n".join(sorok) + "\n"


TSV_FEJLEC = (
    "szint\tfajta\tazonosito\tangol\tmagyar\tgyorsbillentyu\tmagyar_gyorsbillentyu\tallapot\tjelzok\tfeltetel\tforras"
)


def _mezo(szoveg: str) -> str:
    if "\t" in szoveg or "\n" in szoveg or "\r" in szoveg:
        raise Hiba(f"a mezőben tabulátor vagy sortörés van: {szoveg!r}")
    if any(c in szoveg for c in TILTOTT_KOTOJELEK):
        raise Hiba(f"nagykötőjel vagy mínusz a szövegben: {szoveg!r}")
    return szoveg


def tsv_tabla(menuk: list[HMenu]) -> str:
    sorok = [TSV_FEJLEC]

    def bejar(c: HCsomopont, szint: int, forras: str) -> None:
        jelzok = ",".join(j for j, be in (("sajat", c.sajat), ("kapcsolhato", c.kapcsolhato)) if be)
        mezok = (
            str(szint),
            c.fajta.lower(),
            c.azonosito,
            c.angol,
            c.magyar,
            c.gyorsbillentyu,
            c.magyar_gyorsbillentyu,
            c.allapot.lower(),
            jelzok,
            c.feltetel,
            forras,
        )
        sorok.append("\t".join(_mezo(x) for x in mezok))
        for f, a, m in c.valtozatok:
            sorok.append("\t".join(_mezo(x) for x in (str(szint + 1), "valtozat", "", a, m, "", "", "", "", f, "")))
        for gyerek in c.gyerekek:
            bejar(gyerek, szint + 1, forras)

    for menu in menuk:
        sorok.append("\t".join(_mezo(x) for x in ("0", "helyimenu", menu.azonosito, "", "", "", "", "", "", "", menu.forras)))
        for gyerek in menu.gyerekek:
            bejar(gyerek, 1, menu.forras)
    return "\n".join(sorok) + "\n"


# --- ellenőrzések ---------------------------------------------------------------------------


def fa_szamok(csomopontok: list[HCsomopont]) -> dict[str, int]:
    darab = {"Parancs": 0, "Elvalaszto": 0, "Almenu": 0, "Dinamikus": 0}

    def bejar(c: HCsomopont) -> None:
        darab[c.fajta] += 1
        for gyerek in c.gyerekek:
            bejar(gyerek)

    for c in csomopontok:
        bejar(c)
    return darab


def regex_szamok(szoveg: str, gyokerben: bool) -> dict[str, int]:
    """Független (reguláris) tételszámlálás egy menü forrásszövegén; a gyökér nem almenü."""
    return {
        "Parancs": len(re.findall(r"\b(?:Picasa)?MenuItem\s*\{", szoveg)),
        "Elvalaszto": len(re.findall(r"\bMenuSeparator\s*\{", szoveg)),
        "Almenu": len(re.findall(r"\b(?:Picasa)?Menu\s*\{", szoveg)) - (1 if gyokerben else 0),
        "Dinamikus": len(re.findall(r"\b(?:Instantiator|Repeater)\s*\{", szoveg)),
    }


def szamlalo_ellenorzes(epito: HelyiEpito, torzs: str, gyokerek: list[Obj], menuk: list[HMenu]) -> None:
    """A fa nem hagyhat ki és nem találhat ki tételt: a reguláris számláló a menü szövegén mér."""
    forras = epito.olvas(torzs)
    for obj, menu in zip(gyokerek, menuk):
        szoveg = kommentmentes(forras[obj.kezdet : obj.veg])
        elvart = regex_szamok(szoveg, True)
        for nev, sablon in epito.komponensek.items():
            peldany = len(re.findall(rf"\b{re.escape(nev)}\s*\{{", szoveg))
            if peldany:
                sablon_szoveg = kommentmentes(forras[sablon.kezdet : sablon.veg])
                for kulcs, ertek in regex_szamok(sablon_szoveg, False).items():
                    elvart[kulcs] += peldany * ertek
        tenyleges = fa_szamok(menu.gyerekek)
        if tenyleges != elvart:
            raise Hiba(f"{menu.azonosito}: tételszám eltérés, a fa: {tenyleges}, a reguláris számláló: {elvart}")


def fajl_ellenorzes(qml_gyoker: Path) -> None:
    """Minden menüelemet tartalmazó QML fájl besorolt, és a kihagyottak indoka igaz."""
    ismert = set(HELYI_FAJLOK) | FOMENU_FAJLOK | ALAPELEM_FAJLOK
    for fajl in sorted(qml_gyoker.rglob("*.qml")):
        if MENUELEM.search(kommentmentes(fajl.read_text(encoding="utf-8"))) and fajl.stem not in ismert:
            raise Hiba(f"besorolatlan menüfájl: {fajl.relative_to(qml_gyoker)}")
    helyi = qml_gyoker / "PicasaPy"
    for torzs in KIHAGYOTT_FAJLOK:
        forras = (helyi / f"{torzs}.qml").read_text(encoding="utf-8")
        if MENUELEM.search(kommentmentes(forras)):
            raise Hiba(f"{torzs}: menüelemet tartalmaz, nem hagyható ki")
        gyoker = gyoker_objektum(forras)
        if torzs == "MainPhotoContextMenu" and gyoker.tipus != "PhotoContextMenu":
            raise Hiba(f"{torzs}: nem a PhotoContextMenu példánya, hanem {gyoker.tipus}")
        if torzs in ("FolderPaneMenus", "PhotoViewerContextActions") and not (
            objektum_nevek(gyoker) & {t for t in HELYI_FAJLOK if t.endswith("ContextMenu")}
        ):
            raise Hiba(f"{torzs}: nem tölt be helyi menüt")


def egyedi_azonositok(menuk: list[HMenu]) -> None:
    latott: dict[str, int] = defaultdict(int)

    def bejar(c: HCsomopont) -> None:
        if c.azonosito:
            latott[c.azonosito] += 1
        for gyerek in c.gyerekek:
            bejar(gyerek)

    for menu in menuk:
        latott[menu.azonosito] += 1
        for c in menu.gyerekek:
            bejar(c)
    ismetlodo = sorted(az for az, db in latott.items() if db > 1)
    if ismetlodo:
        raise Hiba(f"ismétlődő azonosítók: {ismetlodo}")


def forrasok_jelentes(epito: HelyiEpito, menuk_fajlonkent: dict[str, list[HMenu]]) -> str:
    sorok = ["fajl\tbesorolas\tmenuk\tindok"]
    for torzs in HELYI_FAJLOK:
        menuk = menuk_fajlonkent[torzs]
        sorok.append(f"{torzs}\thelyi menü\t{','.join(m.azonosito for m in menuk)}\t")
    for torzs, indok in KIHAGYOTT_FAJLOK.items():
        sorok.append(f"{torzs}\tkihagyva\t\t{indok}")
    for torzs in sorted(FOMENU_FAJLOK):
        sorok.append(f"{torzs}\tfőmenüsor (#213)\t\ta főmenüsor modelljében van")
    for torzs in sorted(ALAPELEM_FAJLOK):
        sorok.append(f"{torzs}\talapelem\t\tmenüelem-meghatározás, nem menü")
    szoveg = "\n".join(sorok) + "\n"
    if any(c in szoveg for c in TILTOTT_KOTOJELEK):
        raise Hiba("nagykötőjel vagy mínusz a jelentés szövegében")
    return szoveg


# --- belépési pont --------------------------------------------------------------------------


def takarit() -> None:
    """A szkript maga után semmit nem hagy: a bájtkód-gyorsítótár sem marad a tests mappában."""
    cache = Path(__file__).resolve().parent / "__pycache__"
    sajat = ("helyimenu_kinyero.", "menusor_kinyero.", "menusor_qml.")
    if cache.is_dir() and all(p.name.startswith(sajat) for p in cache.iterdir()):
        shutil.rmtree(cache, ignore_errors=True)


def kinyer(gyoker: Path) -> tuple[HelyiEpito, dict[str, list[HMenu]]]:
    qml_gyoker = gyoker / QML_UT
    epito = HelyiEpito(qml_gyoker, forditasok(gyoker / FORDITAS_UT))
    fajl_ellenorzes(qml_gyoker.parent)
    menuk_fajlonkent: dict[str, list[HMenu]] = {}
    for torzs in HELYI_FAJLOK:
        menuk = epito.fajl_menui(torzs)
        gyokerek = menu_gyokerek(gyoker_objektum(epito.olvas(torzs)))
        szamlalo_ellenorzes(epito, torzs, gyokerek, menuk)
        menuk_fajlonkent[torzs] = menuk
    egyedi_azonositok([m for torzs in HELYI_FAJLOK for m in menuk_fajlonkent[torzs]])
    return epito, menuk_fajlonkent


def main(argumentumok: list[str]) -> int:
    gyoker_kornyezet = os.environ.get("PICASAPY_ROOT")
    if not gyoker_kornyezet:
        print("A PICASAPY_ROOT környezeti változó a PicasaPy munkafa gyökerét adja.", file=sys.stderr)
        return 2
    mod = argumentumok[0] if argumentumok else "--rust"
    if mod not in ("--rust", "--tsv", "--forrasok"):
        print(f"ismeretlen kapcsoló: {mod}", file=sys.stderr)
        return 2
    try:
        epito, fajlonkent = kinyer(Path(gyoker_kornyezet))
        menuk = [m for torzs in HELYI_FAJLOK for m in fajlonkent[torzs]]
        if mod == "--tsv":
            kimenet = tsv_tabla(menuk)
        elif mod == "--forrasok":
            kimenet = forrasok_jelentes(epito, fajlonkent)
        else:
            kimenet = rust_tabla(menuk)
    except Hiba as hiba:
        print(f"kinyerési hiba: {hiba}", file=sys.stderr)
        return 1
    finally:
        takarit()
    sys.stdout.write(kimenet)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
