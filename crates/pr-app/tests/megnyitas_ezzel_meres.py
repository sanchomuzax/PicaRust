#!/usr/bin/env python3
"""A PicasaPy „Megnyitás ezzel” választásának futtatott mérése (#332).

A mérés ideiglenes XDG-fába valódi `mimeapps.list`, `mimeinfo.cache` és `.desktop` fájlokat ír,
a valódi `FileOpsController`-t, az `OpenWithDialog.qml`-t (valódi kattintásokkal) és a
`PhotoContextMenu.qml`-t futtatja. Az `open_with._popen` fogantyú helyére rögzítő lép, programot
nem indít. Egyetlen kivétel a `_kepinditas_tabla`: ott a valódi `subprocess.Popen` fut, és csak
a mérő saját képfájlját indíthatja, amelynek tartalma ártalmatlan jelzőszkript. A modell
bemenetét a PicasaPy saját beolvasója (`open_with._ini`) adja, így a tábla ugyanazt a társítási
tartalmat rögzíti, amelyet a PicasaPy lát. A MIME-típusok rendszertáblája rögzített mintafájl,
ezért a mérő gépének `mime.types` fájlja nem számít.

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből:

    PICASAPY_ROOT=/ut/a/PicasaPy ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/megnyitas_ezzel_meres.py [--check]

Kapcsoló nélkül a mért táblákat a `tests/data/megnyitas_ezzel_meres.rs` fájlba írja (ezt a
`src/megnyitas_ezzel_meres_tesztek.rs` illeszti be), a `--check` kapcsolóval csak összeveti a
meglévővel (eltérésnél 1 a kilépési kód).
A PicasaPy munkafájába nem ír.
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import mimetypes
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

from megnyitas_ezzel_esetek import (  # noqa: E402
    ADAT_HELYEK,
    ESETEK,
    EXEC_ESETEK,
    KEPET_INDITO_SOROK,
    KONFIG_HELYEK,
    MEDIA_KITERJESZTESEK,
    NATIV_KEP,
    PLATFORMOK,
    RENDSZERTABLA,
    TIPUS_UTAK,
    TOMORITETT_UTAK,
    VALASZTASOK,
    WINDOWS_UT,
    Eset,
    alap,
    bejegyzes,
)
from megnyitas_ezzel_felulet import Felulet  # noqa: E402

_GYOKER = Path(__file__).resolve().parents[3]
_IDEIGLENES = _GYOKER / ".tmp"
_TABLA = _GYOKER / "crates/pr-app/tests/data/megnyitas_ezzel_meres.rs"
_FEJLEC = """// A `megnyitas_ezzel_meres.py` futtatott PicasaPy-kimenete; kézzel nem szerkeszthető.
// A mezőket `|`, a listaelemeket (a mező végén is) `~` zárja, a különleges jelek `{uXXXX}`
// alakúak. A `@K` a mintaképek mappája.
"""
_QML = "src/picasapy/app/qml/PicasaPy"
_FORRASOK = (
    "src/picasapy/fileops/open_with.py",
    "src/picasapy/app/fileops_controller_open_mixin.py",
    f"{_QML}/OpenWithDialog.qml",
    f"{_QML}/PhotoContextMenu.qml",
    f"{_QML}/MainPhotoContextMenu.qml",
    f"{_QML}/MainWindowCommands.qml",
    "src/picasapy/app/i18n/picasapy_hu.ts",
)
#: A nem példányosított bekötő QML-ek mért szabályai: ha változnak, a mérő megáll.
_BEKOTESEK = (
    ("MainWindowCommands.qml", "fileOpsController.openWithApp(photoPath, selectedAppId)"),
    ("MainPhotoContextMenu.qml", "if (target.length === 0) return"),
    ("MainPhotoContextMenu.qml", "if (hostFileOpsController.hasNativeOpenWith())"),
    ("MainPhotoContextMenu.qml", "hostFileOpsController.openWithNative(target)"),
    ("MainPhotoContextMenu.qml", "hostOpenWithDialog.ensure().openFor(target)"),
    ("MainPhotoContextMenu.qml", "? hostFileOpsController.openWithChoices(ut) : []"),
)
_ISMERETLEN_PROGRAM = "nincs-a-listan.desktop"


def kodol(szoveg: str) -> str:
    """Táblamező: a nem nyomtatható, a határoló és a széleken álló szóköz `{uXXXX}` alakban."""
    utolso = len(szoveg) - 1
    reszek = []
    for hely, jel in enumerate(szoveg):
        marad = jel.isprintable() and jel not in '|;~{}"'
        if jel == " ":
            marad = 0 < hely < utolso
        reszek.append(jel if marad else f"{{u{ord(jel):04x}}}")
    return "".join(reszek)


def sor(*mezok: str) -> str:
    return "|".join(kodol(mezo) for mezo in mezok) + "\n"


def lista(elemek) -> str:
    """Listamező: minden elem után `~`, így az üres lista és az üres elem is megmarad."""
    return "".join(kodol(elem) + "~" for elem in elemek)


def listas_sor(mezok: tuple[str, ...], *listak) -> str:
    return "|".join([*(kodol(m) for m in mezok), *(lista(x) for x in listak)]) + "\n"


def jelzo(ertek) -> str:
    return "1" if ertek else "0"


class Rogzito:
    """Az `open_with._popen` helyén: rögzít, programot nem indít."""

    def __init__(self):
        self.hivasok: list[tuple[list[str], bool]] = []
        self.elbukott: list[tuple[list[str], bool]] = []
        self.hiba: OSError | None = None

    def __call__(self, argv, **kapcsolok):
        hivas = (list(argv), bool(kapcsolok.get("start_new_session", False)))
        if self.hiba is not None:
            self.elbukott.append(hivas)
            raise self.hiba
        self.hivasok.append(hivas)


class SajatKepIndito:
    """Valódi indítás, kizárólag a mérő saját képfájljára."""

    def __init__(self, kep: str):
        self.kep = kep
        self.folyamatok: list[subprocess.Popen] = []

    def __call__(self, argv, **kapcsolok):
        if argv[0] != self.kep:
            raise RuntimeError(f"A mérő mást nem indít: {argv}")
        folyamat = subprocess.Popen(argv, **kapcsolok)
        self.folyamatok.append(folyamat)
        return folyamat


class Meres:
    def __init__(self, picasapy: Path, gyoker: Path):
        from PySide6.QtCore import QSettings
        from PySide6.QtGui import QGuiApplication

        import picasapy.app.application as alkalmazas
        from picasapy.app.fileops_controller import FileOpsController
        from picasapy.fileops import open_with

        if not Path(open_with.__file__).resolve().is_relative_to(picasapy):
            raise RuntimeError(f"Nem a mért PicasaPy töltődött be: {open_with.__file__}")
        alkalmazas.allitsd_be_a_stilust()
        self.app = QGuiApplication.instance() or QGuiApplication([])
        alkalmazas._install_ui_font(self.app)
        self.picasapy = picasapy
        self.gyoker = gyoker
        self.open_with = open_with
        self.popen = Rogzito()
        open_with._popen = self.popen
        self.beallitas_fajl = gyoker / "beallitas.ini"
        self.beallitas = QSettings(str(self.beallitas_fajl), QSettings.Format.IniFormat)
        self.vezerlo = FileOpsController(settings=self.beallitas)
        self.hibak: list[tuple[str, str]] = []
        self.vezerlo.operationFailed.connect(lambda a, b: self.hibak.append((a, b)))

    # -- jelenetek --------------------------------------------------------

    def eloallit(self, eset: Eset) -> tuple[Path, str]:
        """A jelenet XDG-fája és képe; visszaadja a gyökerét és a kép útját."""
        gyoker = self.gyoker / "esetek" / eset.nev
        if not gyoker.exists():
            for hely, tartalom in eset.tarsitasok:
                mappa = gyoker / hely if hely in KONFIG_HELYEK else gyoker / hely / "applications"
                _ird(mappa / "mimeapps.list", tartalom)
            for hely, tartalom in eset.gyorsitotarak:
                _ird(gyoker / hely / "applications" / "mimeinfo.cache", tartalom)
            for hely, nev, tartalom in eset.bejegyzesek:
                _ird(gyoker / hely / "applications" / nev, tartalom)
            if eset.letezik:
                _ird(gyoker / "k" / eset.fajl, "kép")
        os.environ["XDG_CONFIG_HOME"] = str(gyoker / "ks")
        os.environ["XDG_CONFIG_DIRS"] = f"{gyoker / 'kr1'}:{gyoker / 'kr2'}"
        os.environ["XDG_DATA_HOME"] = str(gyoker / "as")
        os.environ["XDG_DATA_DIRS"] = f"{gyoker / 'ar1'}:{gyoker / 'ar2'}"
        os.environ["LANG"] = eset.lang
        return gyoker, str(gyoker / "k" / eset.fajl)

    def vissza(self, gyoker: Path, szoveg: str) -> str:
        return szoveg.replace(str(gyoker / "k"), "@K")

    def bemenet(self, eset: Eset) -> tuple[str, str]:
        """A társítások és a `.desktop` bejegyzések, ahogy a PicasaPy beolvassa őket."""
        ow = self.open_with
        fajlok = [
            *(("mimeapps", k / "mimeapps.list") for k in ow._konfigkonyvtarak()),
            *(("mimeapps", k / "applications" / "mimeapps.list") for k in ow._adatkonyvtarak()),
            *(("gyorsitotar", k / "applications" / "mimeinfo.cache") for k in ow._adatkonyvtarak()),
        ]
        tarsitasok = ""
        sorszamok = {"mimeapps": 0, "gyorsitotar": 0}
        for fajta, fajl in fajlok:
            parser = ow._ini(fajl)
            if parser is None:
                continue
            szakaszok = (
                (("alap", "Default Applications"), ("hozzaadott", "Added Associations"))
                if fajta == "mimeapps"
                else (("gyorsitotar", "MIME Cache"),)
            )
            for kulcs, szakasz in szakaszok:
                for tipus, ertek in parser.items(szakasz) if parser.has_section(szakasz) else ():
                    tarsitasok += sor(eset.nev, str(sorszamok[fajta]), kulcs, tipus, ertek)
            sorszamok[fajta] += 1
        bejegyzesek = ""
        for konyvtar in ow._adatkonyvtarak():
            for fajl in sorted((konyvtar / "applications").glob("*.desktop")):
                parser = ow._ini(fajl)
                mezok = (
                    parser["Desktop Entry"].items()
                    if parser is not None and parser.has_section("Desktop Entry")
                    else ()
                )
                bejegyzesek += listas_sor(
                    (eset.nev, fajl.name), [elem for par in mezok for elem in par]
                )
        return tarsitasok, bejegyzesek

    def listak(self, eset: Eset, ut: str) -> tuple[str, list[str]]:
        valasztek = self.vezerlo.openWithChoices(ut)
        teljes = self.open_with.apps_for_file(Path(ut))
        if eset.letezik and [a["id"] for a in valasztek] != [a.app_id for a in teljes]:
            raise RuntimeError(f"A vezérlő listája eltér: {eset.nev}")
        if not eset.letezik:
            teljes = []
        sorok = "".join(sor(eset.nev, a.app_id, a.name, a.exec_line) for a in teljes)
        return sorok, [a.app_id for a in teljes]

    def inditas(self, gyoker: Path, ut: str, azonosito: str) -> tuple[str, str, str]:
        """`ok` (argv), `hiba` (üzenet) vagy `kivetel` (típusnév); és az új munkamenet jele."""
        self.popen.hivasok.clear()
        self.hibak.clear()
        try:
            self.vezerlo.openWithApp(ut, azonosito)
        except ValueError as hiba:
            return "kivetel", lista([type(hiba).__name__]), "0"
        return self._eredmeny(gyoker)

    def valodi_inditas(self, gyoker: Path, ut: str, azonosito: str, jel: Path) -> tuple[str, str]:
        """`hiba` (üzenet), vagy `elindult` (argv), ha a kép tartalma programként lefutott."""
        indito = SajatKepIndito(ut)
        self.hibak.clear()
        self.open_with._popen = indito
        try:
            self.vezerlo.openWithApp(ut, azonosito)
        finally:
            self.open_with._popen = self.popen
        for folyamat in indito.folyamatok:
            folyamat.wait(timeout=30)
        if len(self.hibak) == 1 and not indito.folyamatok and not jel.exists():
            return "hiba", lista([self.vissza(gyoker, self.hibak[0][1])])
        if not self.hibak and len(indito.folyamatok) == 1 and jel.exists():
            argv = indito.folyamatok[0].args
            return "elindult", lista(self.vissza(gyoker, elem) for elem in argv)
        raise RuntimeError(f"Nem egyértelmű indítás: {self.hibak} {indito.folyamatok}")

    def _eredmeny(self, gyoker: Path) -> tuple[str, str, str]:
        if len(self.popen.hivasok) + len(self.hibak) != 1:
            raise RuntimeError(f"Nem egyértelmű eredmény: {self.popen.hivasok} {self.hibak}")
        if self.hibak:
            muvelet, uzenet = self.hibak[0]
            if muvelet != "open":
                raise RuntimeError(f"Váratlan hibás művelet: {muvelet}")
            return "hiba", lista([self.vissza(gyoker, uzenet)]), "0"
        argv, uj = self.popen.hivasok[0]
        return "ok", lista(self.vissza(gyoker, elem) for elem in argv), jelzo(uj)


def _ird(fajl: Path, tartalom: str) -> None:
    fajl.parent.mkdir(parents=True, exist_ok=True)
    fajl.write_text(tartalom, encoding="utf-8")


def _pillanatkep(gyoker: Path) -> dict[str, tuple[bytes, int]]:
    return {
        str(f.relative_to(gyoker)): (f.read_bytes(), f.stat().st_mtime_ns)
        for f in sorted(gyoker.rglob("*"))
        if f.is_file()
    }


def _tipus_tablak(ideiglenes: Path) -> dict[str, str]:
    mimetypes.knownfiles = []
    mimetypes.init()
    beepitett = "".join(
        sor(k, mimetypes.guess_type(f"/k/a.{k}")[0] or "") for k in MEDIA_KITERJESZTESEK
    )
    beepitett_utak = _tipus_sorok(TOMORITETT_UTAK)
    fajl = ideiglenes / "mime.types"
    _ird(fajl, "".join(f"{tipus}\t{' '.join(k)}\n" for tipus, k in RENDSZERTABLA))
    mimetypes.knownfiles = [str(fajl)]
    mimetypes.init()
    return {
        "PICASAPY_BEEPITETT": beepitett,
        "PICASAPY_BEEPITETT_UTAK": beepitett_utak,
        "PICASAPY_RENDSZERTABLA": "".join(
            sor(k, tipus) for tipus, kiterjesztesek in RENDSZERTABLA for k in kiterjesztesek
        ),
        "PICASAPY_TIPUSOK": _tipus_sorok((*TIPUS_UTAK, *TOMORITETT_UTAK)),
    }


def _tipus_sorok(utak: tuple[str, ...]) -> str:
    """Útvonal és a PicasaPy típusfelismerése (`mimetypes.guess_type`) a betöltött táblával."""
    return "".join(sor(ut, mimetypes.guess_type(ut)[0] or "") for ut in utak)


def _jelenet_tablak(m: Meres) -> dict[str, str]:
    tablak = {
        nev: "" for nev in (
            "PICASAPY_ESETEK", "PICASAPY_TARSITASOK", "PICASAPY_BEJEGYZESEK", "PICASAPY_LISTAK",
            "PICASAPY_VALASZTO", "PICASAPY_INDITASOK", "PICASAPY_MENU",
        )
    }
    felulet = Felulet(m.picasapy, m.vezerlo)
    for eset in ESETEK:
        gyoker, ut = m.eloallit(eset)
        tablak["PICASAPY_ESETEK"] += sor(
            eset.nev, m.vissza(gyoker, ut), eset.lang, jelzo(eset.letezik)
        )
        tarsitasok, bejegyzesek = m.bemenet(eset)
        tablak["PICASAPY_TARSITASOK"] += tarsitasok
        tablak["PICASAPY_BEJEGYZESEK"] += bejegyzesek
        sorok, azonositok = m.listak(eset, ut)
        tablak["PICASAPY_LISTAK"] += sorok

        felulet.nyisd_meg(ut)
        kijelolt, elo, ures, latszik, nevek = felulet.allapot()
        tablak["PICASAPY_VALASZTO"] += listas_sor(
            (eset.nev, str(kijelolt), jelzo(elo), jelzo(ures), jelzo(latszik)), nevek
        )
        m.popen.hivasok.clear()
        felulet.gomb("openWithCancelButton")
        if m.popen.hivasok:
            raise RuntimeError(f"A Mégse programot indított: {eset.nev}")

        for azonosito in (*azonositok, _ISMERETLEN_PROGRAM):
            fajta, ertek, uj = m.inditas(gyoker, ut, azonosito)
            tablak["PICASAPY_INDITASOK"] += "|".join(
                (kodol(eset.nev), kodol(azonosito), fajta, ertek, uj)
            ) + "\n"

        valasztek = m.vezerlo.openWithChoices(ut)
        tetelek, almenu = felulet.menu(valasztek, False)
        tablak["PICASAPY_MENU"] += listas_sor((eset.nev, "0"), tetelek, almenu)
    tetelek, almenu = felulet.menu([], True)
    tablak["PICASAPY_MENU"] += listas_sor(("", "1"), tetelek, almenu)
    felulet.lezar()
    return tablak


def _valasztas_tabla(m: Meres) -> str:
    """Valódi kattintás egy soron, majd az Open gombon; utána újranyitás."""
    felulet = Felulet(m.picasapy, m.vezerlo)
    esetek = {eset.nev: eset for eset in ESETEK}
    tabla = ""
    for nev, sorszam in VALASZTASOK:
        gyoker, ut = m.eloallit(esetek[nev])
        elotte = _pillanatkep(gyoker)
        felulet.nyisd_meg(ut)
        felulet.valaszd(sorszam)
        utana = felulet.kijelolt()
        m.popen.hivasok.clear()
        m.hibak.clear()
        felulet.gomb("openWithOpenButton")
        fajta, ertek, uj = m._eredmeny(gyoker)
        felulet.nyisd_meg(ut)
        ujranyitva = felulet.kijelolt()
        felulet.gomb("openWithCancelButton")
        m.beallitas.sync()
        valtozatlan = (
            _pillanatkep(gyoker) == elotte
            and not m.beallitas.allKeys()
            and not m.beallitas_fajl.exists()
        )
        tabla += "|".join(
            (kodol(nev), str(sorszam), str(utana), fajta, ertek, uj, str(ujranyitva),
             jelzo(valtozatlan))
        ) + "\n"
    felulet.lezar()
    return tabla


def _exec_tabla(m: Meres) -> str:
    tabla = ""
    for exec_sor, kep in EXEC_ESETEK:
        try:
            fajta, ertek = "ok", lista(m.open_with.exec_argv(exec_sor, Path(kep)))
        except ValueError as hiba:
            fajta, ertek = "kivetel", lista([str(hiba)])
        tabla += "|".join((kodol(exec_sor), kodol(kep), fajta, ertek)) + "\n"
    return tabla


def _kepinditas_tabla(m: Meres) -> str:
    """Ha az `Exec` sor nem nevez meg programot, a PicasaPy a képet indítaná programként. A
    vezérlő itt valódi indítással fut, nem futtatható és futtatható jogú képen is; a futtatható
    kép tartalma a mérő jelzőszkriptje."""
    tabla = ""
    for sorszam, exec_sor in enumerate(KEPET_INDITO_SOROK):
        for futtathato in (False, True):
            eset = Eset(
                f"kepinditas_{sorszam}_{jelzo(futtathato)}",
                "Kepek/kep.jpg",
                tarsitasok=(("ks", alap("image/jpeg=kodos.desktop;")),),
                bejegyzesek=(("as", "kodos.desktop", bejegyzes("Csak kód", exec_sor)),),
            )
            gyoker, ut = m.eloallit(eset)
            jel = gyoker / "elindult"
            Path(ut).write_text(f'#!/bin/sh\n: > "{jel}"\n', encoding="utf-8")
            Path(ut).chmod(0o755 if futtathato else 0o644)
            fajta, ertek = m.valodi_inditas(gyoker, ut, "kodos.desktop", jel)
            tabla += "|".join((kodol(exec_sor), jelzo(futtathato), fajta, ertek)) + "\n"
    return tabla


def _nativ_tablak(m: Meres) -> dict[str, str]:
    eredeti = m.open_with._platform
    rendszerek = ""
    for platform in PLATFORMOK:
        m.open_with._platform = lambda p=platform: p
        rendszerek += sor(platform, jelzo(m.vezerlo.hasNativeOpenWith()))
    m.open_with._platform = lambda: "win32"
    eset = Eset("nativ", NATIV_KEP)
    gyoker, ut = m.eloallit(eset)
    nativ = ""
    m.popen.elbukott.clear()
    for nev, cel, hiba in (
        ("letezo", ut, None),
        ("nem_letezo", str(gyoker / "k" / "eltunt.jpg"), None),
        ("inditasi_hiba", ut, OSError("nincs rundll32")),
    ):
        m.popen.hivasok.clear()
        m.hibak.clear()
        m.popen.hiba = hiba
        m.vezerlo.openWithNative(cel)
        fajta, ertek, uj = m._eredmeny(gyoker)
        nativ += "|".join((nev, kodol(m.vissza(gyoker, cel)), fajta, ertek, uj)) + "\n"
    # az elbukott indítás megkísérelt parancsa
    kiserlet = "".join(
        "|".join(("inditasi_hiba", lista(m.vissza(gyoker, e) for e in argv), jelzo(uj))) + "\n"
        for argv, uj in m.popen.elbukott
    )
    m.popen.hiba = None
    m.popen.hivasok.clear()
    m.open_with.open_with_dialog_windows(Path(WINDOWS_UT))
    argv, uj = m.popen.hivasok[0]
    nativ += "|".join(("windows_ut", kodol(WINDOWS_UT), "ok", lista(argv), jelzo(uj))) + "\n"
    m.open_with._platform = eredeti
    return {
        "PICASAPY_RENDSZEREK": rendszerek,
        "PICASAPY_NATIV": nativ,
        "PICASAPY_NATIV_KISERLET": kiserlet,
    }


def _magyar_forditas(m: Meres) -> Path:
    """A magyar `.qm` a PicasaPy fordítójával, a mérés ideiglenes mappájába."""
    from picasapy.app.i18n_build import lrelease_parancs

    parancs = lrelease_parancs()
    if parancs is None:
        raise RuntimeError("Nincs pyside6-lrelease")
    cel = m.gyoker / "picasapy_hu.qm"
    forras = m.picasapy / "src/picasapy/app/i18n/picasapy_hu.ts"
    subprocess.run(
        [parancs, "-silent", str(forras), "-qm", str(cel)], check=True, timeout=120
    )
    return cel


def _szoveg_tabla(m: Meres) -> str:
    """A feliratok a futó felületről és a vezérlőből, mindkét nyelven."""
    eset = next(e for e in ESETEK if e.nev == "ures_lista")
    nyelvek = []
    for forditas in (None, _magyar_forditas(m)):
        gyoker, ut = m.eloallit(eset)
        felulet = Felulet(m.picasapy, m.vezerlo, forditas)
        felulet.nyisd_meg(ut)
        feliratok = felulet.feliratok()
        felulet.gomb("openWithCancelButton")
        tetelek, almenu = felulet.menu([], False)
        nativ, _ = felulet.menu([], True)
        feliratok["menu_cim"] = tetelek[0].partition(":")[2]
        feliratok["menu_valaszto"] = almenu[-1].partition(":")[2]
        feliratok["menu_nativ"] = nativ[0].partition(":")[2]
        for kulcs, cel in (("inditasi_hiba", ut), ("nincs_fajl", f"{ut}.nincs")):
            fajta, ertek, _ = m.inditas(gyoker, cel, _ISMERETLEN_PROGRAM)
            if fajta != "hiba":
                raise RuntimeError(f"Hibaüzenet helyett: {fajta} {ertek}")
            feliratok[kulcs] = m.vissza(gyoker, m.hibak[0][1])
        felulet.lezar()
        nyelvek.append(feliratok)
    angol, magyar = nyelvek
    return "".join(sor(kulcs, angol[kulcs], magyar[kulcs]) for kulcs in angol)


def _mer(picasapy: Path, ideiglenes: Path) -> dict[str, str]:
    sys.path.insert(0, str(picasapy / "src"))
    for fajl, reszlet in _BEKOTESEK:
        if reszlet not in (picasapy / _QML / fajl).read_text(encoding="utf-8"):
            raise RuntimeError(f"Megváltozott bekötés: {fajl}: {reszlet}")
    m = Meres(picasapy, ideiglenes)
    tablak = _tipus_tablak(ideiglenes)
    tablak.update(_jelenet_tablak(m))
    tablak["PICASAPY_VALASZTASOK"] = _valasztas_tabla(m)
    tablak["PICASAPY_EXEC"] = _exec_tabla(m)
    tablak["PICASAPY_KEPINDITAS"] = _kepinditas_tabla(m)
    tablak.update(_nativ_tablak(m))
    tablak["PICASAPY_SZOVEGEK"] = _szoveg_tabla(m)
    return tablak


def _rust_fajl(tablak: dict[str, str]) -> str:
    return _FEJLEC + "".join(
        f'const {nev}: &str = r###"{tabla}"###;\n' for nev, tabla in tablak.items()
    )


def main() -> int:
    elemzo = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    elemzo.add_argument("--check", action="store_true", help="csak összevetés")
    kapcsolok = elemzo.parse_args()
    gyoker_ertek = os.environ.get("PICASAPY_ROOT")
    if not gyoker_ertek:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    picasapy = Path(gyoker_ertek).expanduser().resolve()
    for ut in _FORRASOK:
        print(f"{ut}: sha256 {hashlib.sha256((picasapy / ut).read_bytes()).hexdigest()}")
    _IDEIGLENES.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="megnyitas-meres-", dir=_IDEIGLENES) as mappa:
        ideiglenes = Path(mappa).resolve()
        # a mérés ne olvassa és ne írja a felhasználó beállításait
        for valtozo in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
            os.environ[valtozo] = str(ideiglenes / valtozo.lower())
        os.environ["QT_QPA_PLATFORM"] = "offscreen"
        os.environ["QML_DISABLE_DISK_CACHE"] = "1"
        tablak = _mer(picasapy, ideiglenes)
    uj = _rust_fajl(tablak)
    print(f"Mért sorok: { {nev: tabla.count(chr(10)) for nev, tabla in tablak.items()} }")
    if not kapcsolok.check:
        _TABLA.write_text(uj, encoding="utf-8")
        print(f"Kiírva: {_TABLA}")
        return 0
    regi = _TABLA.read_text(encoding="utf-8")
    if regi == uj:
        print("A PicasaPy-mérés egyezik a beágyazott táblákkal.")
        return 0
    elteres = difflib.unified_diff(regi.splitlines(), uj.splitlines(), "tábla", "mérés", lineterm="")
    print("\n".join(elteres), file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
