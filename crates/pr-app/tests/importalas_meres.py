#!/usr/bin/env python3
"""A PicasaPy importpaneljének fej nélküli mérése (#309).

Futtatás a munkafa gyökeréből, a PicasaPy saját `.venv`-jével:

    PYTHONDONTWRITEBYTECODE=1 PICASAPY_ROOT=/ut/a/PicasaPy \\
        ~/Documents/PicasaPy/.venv/bin/python -B crates/pr-app/tests/importalas_meres.py [--check]

Kapcsoló nélkül a `tests/data/importalas_mintak.rs` beágyazott tábláit (a
`src/importalas_meres_tesztek.rs` bemenetét) írja újra, a `--check` kapcsolóval csak
összeveti őket a méréssel (eltérésnél 1 a kilépési kód). A
`PICASAPY_ROOT` hiányában a `~/Documents/PicasaPy` a mért fa. A kimenet első sora a mért commit.

A valódi `ImportSourceDialog.qml` fut a valódi `ImportSourceController` mögött, ideiglenes
forrás-, könyvtár- és célmappán; a duplikátumokat a valódi index adja. A háttérszálas munka
itt a hívó szálon fut. A fájlmásoló és a forrástörlő helyén rögzítő áll, így az látszik, mit
vinne el az import; a figyelmeztetést a `wipe_card_warning` és a vezérlő adja, a magyar
alakot a `picasapy_hu.qm` fordítással. Az ideiglenes fa a munkafa `.tmp/` mappájába kerül,
a táblákban a gyökerét `$` jelöli. A PicasaPy munkafájába a mérő nem ír.
"""

from __future__ import annotations

import contextlib
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

_MUNKAFA = Path(__file__).resolve().parents[3]
_RUST = _MUNKAFA / "crates/pr-app/tests/data/importalas_mintak.rs"
_FEJLEC = """\
// GENERÁLT FÁJL: a `tests/importalas_meres.py` írja a PicasaPy futtatott értékeiből, kézzel ne
// szerkeszd. A mezők jelentése a `src/importalas_meres_tesztek.rs` fejkommentjében áll.
"""
_NINCS_FORRAS = "(none selected)"
_SORTORES = "⏎"

# forráskulcs -> a forrás fájljai (relatív út); a `=` utáni rész a könyvtárban is meglévő kép
FAJLOK: dict[str, tuple[str, ...]] = {
    "kartya": (
        "DCIM/100CANON/IMG_1.jpg",
        "DCIM/100CANON/IMG_2.jpg=konyvtar",
        "DCIM/100CANON/IMG_3.jpg",
        "DCIM/100CANON/IMG_1.thm",
        "DCIM/101CANON/MVI_4.mp4",
        "DCIM/101CANON/IMG_5.jpg=konyvtar",
        "DCIM/101CANON/naplo.txt",
        "DCIM/101CANON/beallitas.dat",
    ),
    "egyes": (
        "DCIM/E_1.jpg=konyvtar",
        "DCIM/E_2.jpg",
        "DCIM/E_2.thm",
    ),
    "pendrive": ("P_1.jpg", "P_2.jpg=konyvtar"),
    "kisbetus": ("dcim/K_1.jpg",),
    "dcimfajl": ("DCIM", "D_1.jpg"),
    "ures": (),
    "fajlok": ("F_1.jpg", "F_2.jpg=konyvtar", "F_3.txt"),
}
HIANYZO = "hianyzo"
FAJLLISTAS = "fajlok"
MEGHAJTOK = (
    ("kartya", "EOS_DIGITAL"),
    ("pendrive", "PENDRIVE"),
    ("kisbetus", "KIS BETŰS"),
    ("dcimfajl", "FAJL"),
)

_ALAP = "cel:van mod:date meghajto:kartya"
JELENETEK: tuple[tuple[str, str], ...] = (
    ("kezdet", ""),
    ("kezi_nev", "cel:van meghajto:kartya nev:Nyaralás nev: nev:CON nev:.. nev:Nyár "
                 "cel:nincs cel:van"),
    ("datum_es_ma", "meghajto:kartya mod:date cel:van mod:today cel:nincs mod:manual"),
    ("kizaras", f"{_ALAP} mindkizar mod:manual nev:x mod:date mod:today mindbevon "
                "kizar:IMG_1.jpg bevon:IMG_1.jpg kizar:IMG_2.jpg"),
    ("auto_ki_be", f"{_ALAP} bevon:IMG_2.jpg auto:1 auto:0 kizar:IMG_5.jpg "
                   "kizar:IMG_3.jpg auto:1 auto:0 meghajto:kartya auto:1"),
    ("csillag_forgatas", f"{_ALAP} csillag:IMG_1.jpg forgat:IMG_1.jpg:1 forgat:IMG_1.jpg:1 "
                         "forgat:IMG_3.jpg:-1 forgat:IMG_1.jpg:-7 forgat:IMG_1.jpg:9 "
                         "csillag:IMG_1.jpg csillag:IMG_3.jpg meghajto:kartya"),
    ("lapozas", "meghajto:kartya lep:-1 lep:1 lep:1 lep:10 lep:1 lep:1 lep:1 lep:-2 "
                "mindkizar lep:1 meghajto:kartya"),
    ("kijeloles", f"{_ALAP} jelol:1 jelol:3 jelol:1 jelol:0 kizar:IMG_1.jpg keres:kijelolt "
                  "bevon:IMG_1.jpg keres:kijelolt keres:mind meghajto:kartya"),
    ("enter", f"{_ALAP} enter jelol:2 enter jelol:3 enter kizar:IMG_3.jpg enter "
              "kizar:MVI_4.mp4 enter"),
    ("kerdes_masolt", f"{_ALAP} utan:delete_copied keres:mind megse keres:mind igen"),
    ("kerdes_mind", f"{_ALAP} utan:delete_all keres:mind megse jelol:0 jelol:2 "
                    "keres:kijelolt igen"),
    ("kerdes_mind_auto_ki", "auto:0 cel:van mod:today meghajto:kartya utan:delete_all "
                            "keres:mind megse"),
    ("kerdes_egyes", "cel:van mod:date meghajto:egyes utan:delete_all keres:mind igen"),
    ("torolhetoseg", "cel:van mod:date utan:delete_all meghajto:pendrive keres:mind "
                     "mappa:kartya keres:mind elozmeny:kartya meghajto:kisbetus "
                     "meghajto:dcimfajl meghajto:kartya"),
    ("fajllista", "cel:van mod:date fajlok:fajlok utan:delete_all keres:mind"),
    ("ures_es_hiba", "cel:van mod:date meghajto:ures keres:mind mappa:hianyzo keres:mind "
                     "meghajto:kartya"),
    ("folyamat", f"{_ALAP} jelol:0 folyamat:1 keres:mind keres:kijelolt mod:manual nev:x "
                 "folyamat:0"),
    ("tiltott_keres", "mod:date meghajto:kartya keres:mind cel:van mod:manual keres:mind "
                      "keres:kijelolt enter nev:x keres:kijelolt keres:mind"),
    ("figyelmeztetes", "figyelmeztetes meghajto:kartya figyelmeztetes auto:0 figyelmeztetes "
                       "fajlok:fajlok figyelmeztetes meghajto:ures figyelmeztetes "
                       "meghajto:egyes figyelmeztetes"),
)

NEVEK: tuple[str, ...] = (
    "", " ", "   ", "Nyaralás", " Nyaralás ", "2026-12-04", ".", "..", "...", ". .", "a.",
    "a. ", "a .", " a", "a/b", "a\\b", "C:", "a<b", "a>b", 'a"b', "a|b", "a?b", "a*b", "CON",
    "con", "Con.txt", "con .txt", "con x", "conx", "aux", "NUL", "prn.x", "COM1", "com9",
    "COM0", "LPT1", "lpt9", "LPT10", "x.con", "prın", "a\tb", "a\nb", "a\x7fb",
    "a\x80b", "\x1f", "\x1fa\x1f", "\ta\t", "\x85", "\xa0", "\u3000", "\u2028", "\ufeff",
    "\ufeff\ufeff", "\ufeffa", "\ufeff ", "\u200b", "a\u200b", "\u180e", "con\xa0",
    "\xa0con", "CON\x1c", "a\u3000", "\ufeffCON", "\ufeff.", "CON\ufeff", "a.\ufeff",
)

_FIGY_DARABOK = ((False, True), (0, 5), (0, 1, 2, 12), (0, 1, 3))

FORDITASOK: tuple[tuple[str, str], ...] = (
    ("ImportSourceDestinationPanel",
     "Enter new folder title or choose existing folder to continue"),
    ("ImportSourceDestinationPanel", "Click Import All or Import Selected"),
    ("ImportSourceDestinationPanel", "Import into separate folders for each date taken"),
    ("ImportSourceDestinationPanel", "Import into folder with today's date"),
    ("ImportSourceDestinationPanel", "Import All"),
    ("ImportSourceDestinationPanel", "Import Selected"),
    ("ImportSourceDialog",
     "Are you sure you want to remove the imported files from your card? "
     "This cannot be undone."),
    ("ImportSourceDialog", "Remove Imported Files"),
    ("ImportSourceDialog", "Remove All Files"),
    ("ConfirmDialog", "Cancel"),
    ("ImportSourcePickerPanel", "Exclude Duplicates"),
)

_BUROK = """
import QtQuick
import QtQuick.Controls
import QtQuick.Window
import PicasaPy 1.0
Window {
    visible: true
    width: 1200
    height: 900
    QtObject {
        id: gazda
        property bool importPanelOpen: false
        function kilepes() {}
    }
    ImportSourceDialog { id: panel; hostWindow: gazda }
    property int nevHossz: panel.manualFolderName.length
    // a név kódonként érkezik: a Python-híd a kezdő U+FEFF jelet eldobná
    function nevBeirasa(kodok) { panel.manualFolderName = String.fromCharCode.apply(null, kodok) }
}
"""


def _commit(gyoker: Path) -> str:
    def git(*parameterek: str) -> subprocess.CompletedProcess:
        parancs = ["git", "--no-optional-locks", "-C", str(gyoker), *parameterek]
        return subprocess.run(parancs, capture_output=True, text=True)

    fej = git("rev-parse", "HEAD")
    if fej.returncode != 0:
        return "(nem git munkafa)"
    modositott = git("status", "--porcelain", "--", "src").stdout.strip()
    return fej.stdout.strip() + (" (módosított forrásfa)" if modositott else "")


def _jelek(szoveg: str) -> str:
    """Egy tábla mezője: a láthatatlan jelek, a `|` és a `\\` kódpontként."""
    return "".join(
        f"\\{{{ord(jel):x}}}" if jel in "\\|" or not jel.isprintable() else jel
        for jel in szoveg
    )


def _egy_sorban(szoveg: str) -> str:
    return szoveg.replace("\n", _SORTORES)


def _b(ertek) -> str:
    return "1" if ertek else "0"


def _lista(ertek) -> list:
    return ertek.toVariant() if hasattr(ertek, "toVariant") else list(ertek or [])


class _Fa:
    """Az ideiglenes forrásfa, a könyvtár indexe és a célmappa."""

    def __init__(self, gyoker: Path):
        from PIL import Image

        from picasapy.index import open_index, sync_tree

        self.gyoker = gyoker
        self.konyvtar = gyoker / "konyvtar"
        self.cel = gyoker / "cel"
        for mappa in (self.konyvtar, self.cel):
            mappa.mkdir()
        sorszam = 0
        for kulcs, fajlok in FAJLOK.items():
            (gyoker / kulcs).mkdir()
            for leiras in fajlok:
                nev, _, hova = leiras.partition("=")
                ut = gyoker / kulcs / nev
                ut.parent.mkdir(parents=True, exist_ok=True)
                sorszam += 1
                if ut.suffix == ".jpg":
                    szin = (sorszam * 37 % 256, sorszam * 91 % 256, sorszam * 53 % 256)
                    Image.new("RGB", (64 + sorszam, 48), szin).save(ut, "JPEG")
                else:
                    ut.write_bytes(f"nem kép {sorszam}".encode("utf-8"))
                if hova:
                    shutil.copy2(ut, self.konyvtar / ut.name)
        self.db = gyoker / "index.db"
        with open_index(self.db) as kapcsolat:
            sync_tree(kapcsolat, self.konyvtar)

    def ellenorizd_epseget(self) -> None:
        """A mérés a forrásfájlokhoz nem nyúlhat: egy eltűnt fájl hamis mérést adna."""
        hianyzik = [
            f"{kulcs}/{leiras.partition('=')[0]}"
            for kulcs, fajlok in FAJLOK.items()
            for leiras in fajlok
            if not (self.gyoker / kulcs / leiras.partition("=")[0]).is_file()
        ]
        if hianyzik:
            raise RuntimeError(f"Eltűnt forrásfájlok a mérés közben: {hianyzik}")

    def rovid(self, szoveg: str) -> str:
        return szoveg.replace(str(self.gyoker), "$")

    def fajllista(self) -> list[str]:
        return [str(self.gyoker / FAJLLISTAS / f.partition("=")[0]) for f in FAJLOK[FAJLLISTAS]]


class _Panel:
    """Egy friss vezérlő és importpanel, üres beállításokkal."""

    def __init__(self, picasapy: Path, fa: _Fa, nev: str, beallitasok=()):
        from PySide6.QtCore import QObject, QSettings, QUrl
        from PySide6.QtQml import QQmlComponent, QQmlEngine
        from PySide6.QtTest import QTest

        from picasapy.app.import_source_controller import ImportSourceController

        self.fa = fa
        self.esemeny = ""
        self.masolt: list[str] = []
        beallitas = QSettings(str(fa.gyoker / f"{nev}.ini"), QSettings.Format.IniFormat)
        for kulcs, ertek in beallitasok:
            beallitas.setValue(kulcs, ertek)
        self.vezerlo = ImportSourceController(None, lambda _m: None, fa.db, settings=beallitas)
        self.vezerlo._start_background = lambda munka, name="": munka()
        self._rogzits()
        self.motor = QQmlEngine()
        self.motor.addImportPath(str(picasapy / "src/picasapy/app/qml"))
        self.motor.rootContext().setContextProperty("importSourceController", self.vezerlo)
        self.komponens = QQmlComponent(self.motor)
        self.komponens.setData(_BUROK.encode("utf-8"), QUrl())
        self.ablak = self.komponens.create()
        if self.ablak is None:
            raise RuntimeError(f"A mérőablak nem jött létre: {self.komponens.errors()}")
        if not QTest.qWaitForWindowExposed(self.ablak):
            raise RuntimeError("A mérőablak nem jelent meg")
        self.panel = self.ablak.findChild(QObject, "importSourceDialog")
        self.kerdes = self.elem("importSourceConfirmRemoveDialog")
        self.porog()

    def _rogzits(self) -> None:
        """Import közben a másoló csak feljegyzi a fájlt, a forrástörlő nem töröl."""
        from picasapy.app import import_source_controller as modul

        eredeti = self.vezerlo._run_import

        def hamis_masolat(forras, mappa):
            self.masolt.append(Path(forras).name)
            return Path(mappa) / Path(forras).name

        def futtat(cel, mod, nev, utan, kijelolt):
            self.masolt = []
            mentett = (modul.copy_photo, modul._remove_source_file)
            modul.copy_photo, modul._remove_source_file = hamis_masolat, lambda _ut: None
            try:
                eredeti(cel, mod, nev, utan, kijelolt)
            finally:
                modul.copy_photo, modul._remove_source_file = mentett
            self.esemeny = f"indul:{mod}:{utan}:{_jelek(nev)}:{'+'.join(self.masolt)}"

        self.vezerlo._run_import = futtat

    def lezar(self) -> None:
        self.ablak.close()
        self.ablak.deleteLater()
        self.porog()

    def porog(self) -> None:
        from PySide6.QtCore import QCoreApplication

        for _ in range(5):
            QCoreApplication.processEvents()

    def elem(self, nev):
        from PySide6.QtCore import QObject

        talalat = self.ablak.findChild(QObject, nev)
        if talalat is None:
            raise RuntimeError(f"Hiányzik a vezérlőelem: {nev}")
        return talalat

    def hivd(self, objektum, nev, *ertekek) -> None:
        from PySide6.QtCore import Q_ARG, QMetaObject, Qt

        argumentumok = (Q_ARG("QVariant", e) for e in ertekek)
        if not QMetaObject.invokeMethod(
            objektum, nev, Qt.ConnectionType.DirectConnection, *argumentumok
        ):
            raise RuntimeError(f"A hívás nem futott le: {nev}")

    def _ut(self, nev: str) -> str:
        for elem in _lista(self.panel.property("previewItems")):
            if Path(elem["path"]).name == nev:
                return elem["path"]
        raise RuntimeError(f"Nincs ilyen jelölt: {nev}")

    def lepj(self, muvelet: str) -> None:
        self.esemeny = ""
        fajta, _, ertek = muvelet.partition(":")
        gyoker = self.fa.gyoker
        if fajta in ("meghajto", "mappa", "elozmeny"):
            self.hivd(self.panel, "useSourceFolder", str(gyoker / ertek), fajta == "meghajto")
        elif fajta == "fajlok":
            self.hivd(self.panel, "useSelectedFiles", self.fa.fajllista())
        elif fajta == "cel":
            self.panel.setProperty("destFolder", str(self.fa.cel) if ertek == "van" else "")
        elif fajta in ("nev", "mod", "utan"):
            tulajdonsag = {"nev": "manualFolderName", "mod": "namingMode", "utan": "afterCopying"}
            self.panel.setProperty(tulajdonsag[fajta], ertek)
        elif fajta == "auto":
            self.vezerlo.setAutoExclude(ertek == "1")
        elif fajta == "csillag":
            self.vezerlo.toggleStar(self._ut(ertek))
        elif fajta == "forgat":
            nev, _, delta = ertek.partition(":")
            self.vezerlo.rotateFile(self._ut(nev), int(delta))
        elif fajta in ("kizar", "bevon"):
            metodus = self.vezerlo.excludeFile if fajta == "kizar" else self.vezerlo.includeFile
            metodus(self._ut(ertek))
        elif fajta == "mindkizar":
            self.vezerlo.excludeAll()
        elif fajta == "mindbevon":
            self.vezerlo.includeAll()
        elif fajta == "lep":
            self.hivd(self.panel, "stepPreview", int(ertek))
        elif fajta == "jelol":
            ut = _lista(self.panel.property("previewItems"))[int(ertek)]["path"]
            self.hivd(self.panel, "togglePreviewSelection", ut, int(ertek))
        elif fajta == "folyamat":
            self.panel.setProperty("importing", ertek == "1")
        elif fajta in ("keres", "enter"):
            self._kerj({"mind": "requestImport", "kijelolt": "requestSelectedImport",
                        "": "activateDefaultImport"}[ertek])
        elif fajta in ("igen", "megse"):
            self._valaszolj(fajta == "igen")
        elif fajta == "figyelmeztetes":
            self.esemeny = f"figyelmeztetes:{_egy_sorban(self.vezerlo.wipeCardWarning())}"
        else:
            raise RuntimeError(f"Ismeretlen lépés: {muvelet}")
        self.porog()

    def _kerj(self, fuggveny: str) -> None:
        self.hivd(self.panel, fuggveny)
        self.porog()
        if self.kerdes.property("visible"):
            igen = self.kerdes.property("yesText")
            uzenet = _egy_sorban(self.kerdes.property("message"))
            self.esemeny = f"kerdes:{igen}:{uzenet}"

    def _valaszolj(self, igen: bool) -> None:
        if not self.kerdes.property("visible"):
            raise RuntimeError("Nincs nyitott kérdés")
        if igen:
            self.hivd(self.kerdes, "accept")
        else:
            self.hivd(self.elem("importSourceConfirmRemoveCancelButton"), "clicked")
        for _ in range(200):
            self.porog()
            if not self.kerdes.property("visible"):
                return
        raise RuntimeError("A kérdés nem zárult be")

    def _lathato_szoveg(self, nev: str) -> str:
        elem = self.elem(nev)
        return elem.property("text") if elem.property("visible") else ""

    def lenyomat(self) -> str:
        p = self.panel
        kijelolt = _lista(p.property("selectedPreviewPaths"))
        kepek = ",".join(
            Path(e["path"]).name + "="
            + ("D" if e["duplicate"] else "") + ("X" if e["excluded"] else "")
            + ("S" if e["starred"] else "") + ("K" if e["path"] in kijelolt else "")
            + str(int(e["rotation"]))
            for e in _lista(p.property("previewItems"))
        )
        gombok = "".join(
            _b(self.elem(nev).property("enabled"))
            for nev in ("importSourceStartButton", "importSourceSelectedButton",
                        "importSourcePreviousButton", "importSourceNextButton")
        )
        kizaro = self.elem("importSourceLargeExcludeButton")
        torlo = self.elem("importSourceAfterDeleteAllRadio")
        forras = self.elem("importSourcePathText").property("text")
        mezok = (
            self.elem("importSourceManualTipText").property("text"),
            gombok,
            f"{p.property('selectedIncludedCount')}/{p.property('selectedPreviewCount')}",
            str(p.property("selectedPreviewIndex")),
            kepek,
            f"{_b(torlo.property('enabled'))}:{p.property('effectiveAfterCopying')}",
            self._lathato_szoveg("importSourceDuplicateCountText"),
            self._lathato_szoveg("importSourceCountText"),
            _b(self.elem("importSourceEmptyText").property("visible")),
            self.fa.rovid(self._lathato_szoveg("importSourceErrorText")),
            "" if forras == _NINCS_FORRAS else self.fa.rovid(forras),
            kizaro.property("text") if kizaro.property("enabled") else "",
            self.esemeny,
        )
        return "|".join(mezok)


def _jelenet_tabla(picasapy: Path, fa: _Fa) -> str:
    sorok = []
    for nev, muveletek in JELENETEK:
        panel = _Panel(picasapy, fa, f"jelenet-{nev}")
        sorok.append(f"{nev}|kezdet|{panel.lenyomat()}")
        for muvelet in (m for m in muveletek.split(" ") if m):
            try:
                panel.lepj(muvelet)
            except RuntimeError as hiba:
                raise RuntimeError(f"{nev} / {muvelet}: {hiba}") from hiba
            sorok.append(f"{nev}|{muvelet}|{panel.lenyomat()}")
        panel.lezar()
    return "".join(sor + "\n" for sor in sorok)


def _forras_tabla(picasapy: Path, fa: _Fa) -> str:
    """`kulcs|DCIM|idegen fájlok|jelölt:másodpéldány,...`, illetve `kulcs|DCIM|hiba|üzenet`."""
    panel = _Panel(picasapy, fa, "forrasok")
    sorok = []
    for kulcs in (*FAJLOK, HIANYZO):
        panel.lepj(f"{'fajlok' if kulcs == FAJLLISTAS else 'mappa'}:{kulcs}")
        dcim = _b(panel.vezerlo.isDeletableSource(str(fa.gyoker / kulcs)))
        hiba = panel.panel.property("lastError")
        if hiba:
            sorok.append(f"{kulcs}|{dcim}|hiba|{fa.rovid(hiba)}")
            continue
        jeloltek = ",".join(
            f"{fa.rovid(e['path'])}:{_b(e['duplicate'])}"
            for e in _lista(panel.panel.property("previewItems"))
        )
        sorok.append(f"{kulcs}|{dcim}|{panel.vezerlo._unrecognized}|{jeloltek}")
    panel.lezar()
    return "".join(sor + "\n" for sor in sorok)


def _meghajto_tabla(picasapy: Path, fa: _Fa) -> str:
    """`kulcs|kötetnév|felirat a legördülőben|DCIM a gyökérben|törölhető meghajtóként`."""
    from picasapy.app import import_source_controller as modul

    eredeti = modul.discover_mounted_sources
    modul.discover_mounted_sources = lambda: [
        {"path": str(fa.gyoker / kulcs), "name": nev} for kulcs, nev in MEGHAJTOK
    ]
    try:
        panel = _Panel(picasapy, fa, "meghajtok")
        panel.vezerlo.refreshMountedSources()
        panel.porog()
        feliratok = _lista(panel.panel.property("mountedSourceOptions"))
        if len(feliratok) != len(MEGHAJTOK):
            raise RuntimeError(f"Nem a várt meghajtólista: {feliratok}")
        sorok = []
        for (kulcs, nev), opcio in zip(MEGHAJTOK, feliratok):
            dcim = panel.vezerlo.isDeletableSource(opcio["path"])
            panel.lepj(f"meghajto:{kulcs}")
            torolheto = panel.panel.property("sourceDeletable")
            sorok.append(f"{kulcs}|{nev}|{opcio['label']}|{_b(dcim)}|{_b(torolheto)}")
        panel.lezar()
    finally:
        modul.discover_mounted_sources = eredeti
    return "".join(sor + "\n" for sor in sorok)


def _nev_tabla(picasapy: Path, fa: _Fa) -> str:
    panel = _Panel(picasapy, fa, "nevek")
    sorok = []
    for nev in NEVEK:
        panel.hivd(panel.ablak, "nevBeirasa", [ord(jel) for jel in nev])
        panel.porog()
        if panel.ablak.property("nevHossz") != len(nev):
            raise RuntimeError(f"A panel nem a beírt nevet tartja: {nev!r}")
        sorok.append(f"{_jelek(nev)}|{_b(panel.panel.property('manualNameValid'))}")
    panel.lezar()
    return "".join(sor + "\n" for sor in sorok)


def _valasztas_tabla(picasapy: Path, fa: _Fa) -> str:
    """`tárolt almappa-mód|tárolt törlési mód|mód a panelen|törlési mód a panelen`; `-`: nincs."""
    esetek = [(m, None) for m in (None, "manual", "date", "today", "", "Date")]
    esetek += [(None, u) for u in ("leave", "delete_copied", "delete_all", "", "2")]
    esetek += [("today", "delete_all")]
    sorok = []
    for i, (mod, utan) in enumerate(esetek):
        parok = (("import/namingmode", mod), ("import/aftercopying", utan))
        panel = _Panel(picasapy, fa, f"valasztas-{i}",
                       tuple((k, e) for k, e in parok if e is not None))
        tarolt = "|".join("-" if e is None else e for e in (mod, utan))
        sorok.append(
            f"{tarolt}|{panel.panel.property('namingMode')}"
            f"|{panel.panel.property('afterCopying')}"
        )
        panel.lezar()
    return "".join(sor + "\n" for sor in sorok)


def _figyelmeztetesek() -> list[tuple[str, str]]:
    from picasapy.app.wipe_card_warning import WipeCardFacts, wipe_card_warning

    pasztazott, osszesek, masodok, idegenek = _FIGY_DARABOK
    return [
        (f"{_b(p)}|{o}|{m}|{i}",
         _egy_sorban(wipe_card_warning(WipeCardFacts(p, o, m, i))))
        for p in pasztazott for o in osszesek for m in masodok for i in idegenek
    ]


@contextlib.contextmanager
def _magyarul(picasapy: Path, ideiglenes: Path):
    """A magyar fordítás a mért fa `.ts` forrásából, ideiglenes `.qm` fájlba fordítva."""
    from PySide6.QtCore import QCoreApplication, QTranslator

    qm = ideiglenes / "picasapy_hu.qm"
    lrelease = Path(sys.executable).parent / "pyside6-lrelease"
    forras = picasapy / "src/picasapy/app/i18n/picasapy_hu.ts"
    parancs = [str(lrelease), str(forras), "-qm", str(qm), "-silent"]
    forditas = subprocess.run(parancs, capture_output=True, text=True)
    if forditas.returncode != 0:
        raise RuntimeError(f"A fordítás lefordítása sikertelen: {forditas.stderr}")
    fordito = QTranslator()
    if not fordito.load(str(qm)):
        raise RuntimeError("A magyar fordítás nem tölthető be")
    QCoreApplication.installTranslator(fordito)
    try:
        yield
    finally:
        QCoreApplication.removeTranslator(fordito)


def _figyelmeztetes_tablak(picasapy: Path, ideiglenes: Path) -> tuple[str, str]:
    """A figyelmeztetés (`tények|angol|magyar`) és a felületi feliratok fordításai."""
    from PySide6.QtCore import QCoreApplication

    angol = _figyelmeztetesek()
    with _magyarul(picasapy, ideiglenes):
        magyar = _figyelmeztetesek()
        forditasok = "".join(
            f"{kontextus}|{szoveg}|{QCoreApplication.translate(kontextus, szoveg)}\n"
            for kontextus, szoveg in FORDITASOK
        )
    sorok = "".join(f"{t}|{a}|{m}\n" for (t, a), (_, m) in zip(angol, magyar))
    return sorok, forditasok


def _mer(picasapy: Path, ideiglenes: Path) -> dict[str, str]:
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtGui import QGuiApplication

    import picasapy as csomag

    if not Path(csomag.__file__).resolve().is_relative_to(picasapy / "src"):
        raise RuntimeError(f"Nem a mért fából töltődött a csomag: {csomag.__file__}")
    alkalmazas = QGuiApplication.instance() or QGuiApplication([])
    (ideiglenes / "fa").mkdir()
    fa = _Fa(ideiglenes / "fa")
    figyelmeztetes, forditasok = _figyelmeztetes_tablak(picasapy, ideiglenes)
    tablak = {
        "PICASAPY_FORRASOK": _forras_tabla(picasapy, fa),
        "PICASAPY_MEGHAJTOK": _meghajto_tabla(picasapy, fa),
        "PICASAPY_JELENETEK": _jelenet_tabla(picasapy, fa),
        "PICASAPY_NEVEK": _nev_tabla(picasapy, fa),
        "PICASAPY_VALASZTASOK": _valasztas_tabla(picasapy, fa),
        "PICASAPY_FIGYELMEZTETES": figyelmeztetes,
        "PICASAPY_FORDITASOK": forditasok,
    }
    fa.ellenorizd_epseget()
    del alkalmazas
    return tablak


def _mert_fajl(tablak: dict[str, str]) -> str:
    return _FEJLEC + "".join(
        f'\npub const {nev}: &str = r###"{tartalom}"###;\n' for nev, tartalom in tablak.items()
    )


@contextlib.contextmanager
def _ideiglenes_mappa():
    """Ideiglenes mappa a munkafa `.tmp/` alatt, saját HOME-mal; a végén eltűnik."""
    szulo = _MUNKAFA / ".tmp"
    uj_szulo = not szulo.exists()
    szulo.mkdir(exist_ok=True)
    try:
        with tempfile.TemporaryDirectory(prefix="pr309-meres-", dir=szulo) as mappa:
            ideiglenes = Path(mappa).resolve()
            for valtozo in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME",
                            "TMPDIR"):
                (ideiglenes / valtozo.lower()).mkdir()
                os.environ[valtozo] = str(ideiglenes / valtozo.lower())
            os.environ["QT_QPA_PLATFORM"] = "offscreen"
            os.environ["QML_DISABLE_DISK_CACHE"] = "1"
            yield ideiglenes
    finally:
        if uj_szulo and not any(szulo.iterdir()):
            szulo.rmdir()


def main() -> int:
    alap = Path.home() / "Documents" / "PicasaPy"
    picasapy = Path(os.environ.get("PICASAPY_ROOT") or alap).resolve()
    print(f"PicasaPy commit: {_commit(picasapy)}")
    with _ideiglenes_mappa() as ideiglenes:
        tablak = _mer(picasapy, ideiglenes)
    uj = _mert_fajl(tablak)
    if "--check" in sys.argv[1:]:
        if not _RUST.is_file() or uj != _RUST.read_text(encoding="utf-8"):
            print("ELTÉR: a Rust teszt táblái nem egyeznek a méréssel.", file=sys.stderr)
            return 1
        print("A Rust teszt táblái egyeznek a méréssel.")
        return 0
    _RUST.write_text(uj, encoding="utf-8")
    print(f"Kiírva: {_RUST.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
