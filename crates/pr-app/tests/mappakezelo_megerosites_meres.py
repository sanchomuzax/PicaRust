#!/usr/bin/env python3
"""A PicasaPy Mappakezelő figyelmeztetéseinek és megerősítéseinek fej nélküli mérése (#335).

Futtatás a munkafa gyökeréből, a PicasaPy saját `.venv`-jével:

    PYTHONDONTWRITEBYTECODE=1 PICASAPY_ROOT=/ut/a/PicasaPy \\
        ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/mappakezelo_megerosites_meres.py [--check]

Kapcsoló nélkül a `tests/data/mappakezelo_megerosites_mintak.rs` beágyazott tábláit (a
`src/mappakezelo_megerosites_meres_tesztek.rs` bemenetét) írja újra, a `--check` kapcsolóval
csak összeveti őket a méréssel (eltérésnél 1 a kilépési kód). `PICASAPY_ROOT` hiányában a
`~/Documents/PicasaPy` a mért fa. A kimenet első sora a mért commit. A bemenő esetek (helyzetek,
jelenetek, útvonalak) a `mappakezelo_megerosites_esetek.py` fájlban vannak.

A valódi `FolderManagerDialog.qml` fut, a vezérlő a valódi mappa- és mentő mixinből
(`_LibraryFoldersMixin`, `FolderManagerSaveMixin`) és a valódi `ConfirmSettingsBridge`-ből áll.
Csak a lemezt, az indexet és a háttérszálat helyettesíti rögzítő: a mappalétezést a `MAPPAK`
halmaz, a hálózati útvonalat a `HALOZAT` előtag dönti el, a mentett listákat a mérő jegyzi fel.
Az ideiglenes fájlok (HOME, beállítások) a munkafa `.tmp/` mappájába kerülnek. A PicasaPy
munkafájába a mérő nem ír.
"""

from __future__ import annotations

import contextlib
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

from mappakezelo_megerosites_esetek import (  # noqa: E402
    FIGYELT,
    ARCOS_MAPPÁK,
    HALOZAT,
    HELYZETEK,
    JELENETEK,
    KIZART,
    KULCSOK,
    MAPPAK,
    MEGHAJTOK,
)

_MUNKAFA = Path(__file__).resolve().parents[3]
_RUST = _MUNKAFA / "crates/pr-app/tests/data/mappakezelo_megerosites_mintak.rs"
_FEJLEC = """\
// GENERÁLT FÁJL: a `tests/mappakezelo_megerosites_meres.py` írja a PicasaPy futtatott
// értékeiből, kézzel ne szerkeszd. A mezők jelentése a
// `src/mappakezelo_megerosites_meres_tesztek.rs` fejkommentjében áll.
"""
_SORTORES = "⏎"
# a nagykötőjel, a félkötőjel és a unicode mínusz kódpontként kerül a táblába
_TILTOTT_VONALAK = (0x2013, 0x2014, 0x2212)

KERDESEK = (
    "folderManagerDriveWarning",
    "folderManagerRemoveWatchedConfirm",
    "faceDetectionConfirm",
)
ERTESITES = "folderManagerRejectNotice"

_BUROK = """
import QtQuick
import QtQuick.Window
import PicasaPy 1.0
Window {
    visible: true
    width: 900
    height: 700
    FolderManagerDialog { id: panel }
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


def _mezo(szoveg: str) -> str:
    """Egy tábla mezője: a sortörés jele, a tiltott vonalak kódpontként."""
    szoveg = szoveg.replace("\n", _SORTORES)
    for kod in _TILTOTT_VONALAK:
        szoveg = szoveg.replace(chr(kod), f"\\{{{kod:x}}}")
    if "|" in szoveg:
        raise RuntimeError(f"Elválasztó jel a mezőben: {szoveg!r}")
    return szoveg


def _sor(*mezok) -> str:
    return "|".join(_mezo(str(m)) for m in mezok) + "\n"


def _b(ertek) -> str:
    return "1" if ertek else "0"


def _ertek(nyers):
    return nyers.toVariant() if hasattr(nyers, "toVariant") else nyers


def _lista(elemek) -> str:
    return ",".join(elemek)


def _parok(parok) -> str:
    return ",".join(f"{k}={v}" for k, v in parok)


def _vezerlo_osztaly():
    """A vezérlő a valódi mixinekből; a lemez, az index és a háttérszál rögzítő."""
    from PySide6.QtCore import Property, QObject, Signal, Slot

    from picasapy.app import library_controller_folders as mappak
    from picasapy.app.folder_manager_save_controller import FolderManagerSaveMixin

    mappak._is_directory = lambda ut: str(ut) in MAPPAK
    mappak.is_network_path = lambda ut: str(ut).startswith(HALOZAT)
    mappak.open_index = lambda _db: contextlib.nullcontext(None)
    mappak.remove_root = lambda _kapcsolat, _ut: None

    class Vezerlo(mappak._LibraryFoldersMixin, FolderManagerSaveMixin, QObject):
        statusChanged = Signal()
        syncFailed = Signal(str)
        watchedFolderRejected = Signal(str, str)

        def __init__(self, figyelt, kizart, tarolt=()):
            QObject.__init__(self)
            self._roots = list(figyelt)
            self._face_excluded_roots = list(kizart)
            self._face_excluded_resolved_roots = ()
            self._watched_file = None
            self._exclude_file = None
            self._db_path = None
            self._ensure_folder_manager_scan_state()
            for ut, allapot in tarolt:
                {"none": self._folder_scan_excluded, "once": self._folder_scan_scanned,
                 "always": self._folder_scan_included}[allapot].append(ut)
            self.hivasok: list[str] = []
            self.esemenyek: list[str] = []
            self.mentes: dict[str, tuple] = {}

        @Property(list, notify=statusChanged)
        def watchedFolders(self):
            return list(self._roots)

        @Property(list, notify=statusChanged)
        def faceExcludedFolders(self):
            return list(self._face_excluded_roots)

        @Slot()
        def beginFolderManagerSave(self):
            self.hivasok.append("begin")
            super().beginFolderManagerSave()

        @Slot(result="QVariantList")
        def commitFolderManagerSave(self):
            self.hivasok.append("commit")
            return super().commitFolderManagerSave()

        @Slot(str)
        def removeFolder(self, ut):
            self.hivasok.append(f"eltavolit {ut}")
            super().removeFolder(ut)

        @Slot(str)
        def addWatchedFolder(self, ut):
            self.hivasok.append(f"figyel {ut}")
            super().addWatchedFolder(ut)

        @Slot(str, str)
        def setFolderManagerState(self, ut, allapot):
            self.hivasok.append(f"allapot {ut} {allapot}")
            super().setFolderManagerState(ut, allapot)

        @Slot(str)
        def scanFolderOnce(self, ut):
            self.hivasok.append(f"egyszer {ut}")
            super().scanFolderOnce(ut)

        @Slot(str, bool)
        def setFaceDetectionEnabled(self, ut, be):
            self.hivasok.append(f"arc {ut} {_b(be)}")
            super().setFaceDetectionEnabled(ut, be)

        # -- a lemez, az index és a szál helyén álló rögzítők --

        def removeWatchedFolder(self, ut):
            gyoker = self._find_root(ut)
            if gyoker is not None:
                self._roots.remove(gyoker)

        def _accept_watched_folder(self, ut):
            self._roots.append(ut)
            self.esemenyek.append("elfogad")

        def _scan_folder_once(self, ut):
            self.esemenyek.append("elfogad")

        def _queue_network_folder_validation(self, ut, muvelet):
            self.esemenyek.append("hatter")

        def _jeloljuk_kizartnak(self, ut):
            self.esemenyek.append(f"jelol {ut}")

        def _save_watched_file(self, mappak_):
            self.mentes = {"figyelt": mappak_, "sirko": (), "kizarasfajl": None}

        def _save_tombstones(self, mappak_):
            self.mentes["sirko"] = mappak_

        def _save_exclude_file(self, mappak_):
            self.mentes["kizarasfajl"] = mappak_

        def _finish_folder_manager_save(self):
            pass

    return Vezerlo


def _porog() -> None:
    from PySide6.QtCore import QCoreApplication
    from PySide6.QtTest import QTest

    for _ in range(5):
        QCoreApplication.processEvents()
    QTest.qWait(10)


class _Dialogus:
    """A valódi Mappakezelő egy friss vezérlő és üres beállítások fölött."""

    def __init__(self, picasapy: Path, ideiglenes: Path, nev: str, figyelt, kizart,
                 tarolt=(), elnemitott=()):
        from PySide6.QtCore import QObject, QSettings, QUrl
        from PySide6.QtQml import QQmlComponent, QQmlEngine
        from PySide6.QtQuick import QQuickWindow

        from picasapy.app.confirm_settings_bridge import ConfirmSettingsBridge

        self.vezerlo = _vezerlo_osztaly()(figyelt, kizart, tarolt)
        fajl = str(ideiglenes / f"{nev}.ini")
        self.beallitas = ConfirmSettingsBridge(QSettings(fajl, QSettings.Format.IniFormat))
        for kulcs in elnemitott:
            self.beallitas.setSuppressed(kulcs, True)
        self.motor = QQmlEngine()
        self.motor.addImportPath(str(picasapy / "src/picasapy/app/qml"))
        kornyezet = self.motor.rootContext()
        kornyezet.setContextProperty("controller", self.vezerlo)
        kornyezet.setContextProperty("confirmSettings", self.beallitas)
        self.komponens = QQmlComponent(self.motor)
        self.komponens.setData(_BUROK.encode("utf-8"), QUrl())
        self.gazda = self.komponens.create()
        if self.gazda is None:
            raise RuntimeError(f"A mérőablak nem jött létre: {self.komponens.errors()}")
        self.ablak = self.gazda.findChild(QQuickWindow, "folderManagerDialog")
        self.sugo = self.gazda.findChild(QQuickWindow, "folderManagerHelpWindow")
        if self.ablak is None or self.sugo is None:
            raise RuntimeError("Hiányzik a Mappakezelő vagy a súgóablak")
        self.elnemitott_kulcsok = KULCSOK
        _porog()

    def lezar(self) -> None:
        self.sugo.close()
        self.ablak.close()
        self.gazda.close()
        self.gazda.deleteLater()
        _porog()

    def elem(self, nev):
        from PySide6.QtCore import QObject

        talalat = self.gazda.findChild(QObject, nev)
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
        _porog()

    def kattint(self, nev) -> None:
        from PySide6.QtCore import QMetaObject, Qt

        gomb = self.elem(nev)
        if not QMetaObject.invokeMethod(gomb, "clicked", Qt.ConnectionType.DirectConnection):
            raise RuntimeError(f"A kattintás nem futott le: {nev}")
        _porog()

    def _fokusz(self, ablak) -> None:
        from PySide6.QtTest import QTest

        ablak.requestActivate()
        _porog()
        if not QTest.qWaitForWindowActive(ablak):
            raise RuntimeError(f"Az ablak nem kapta meg a fókuszt: {ablak.objectName()}")

    def _esc(self, ablak) -> None:
        from PySide6.QtCore import Qt
        from PySide6.QtGui import QGuiApplication
        from PySide6.QtTest import QTest

        if QGuiApplication.focusWindow() != ablak:
            raise RuntimeError(f"Nem a várt ablakon a fókusz: {ablak.objectName()}")
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        _porog()

    def nyitott_kerdes(self) -> str:
        nyitott = [k for k in KERDESEK if self.elem(f"{k}Dialog").property("visible")]
        if len(nyitott) > 1:
            raise RuntimeError(f"Egyszerre több kérdés: {nyitott}")
        return nyitott[0] if nyitott else ""

    def nyit(self) -> None:
        self.hivd(self.ablak, "open")
        self._fokusz(self.ablak)

    def lepj(self, lepes: str) -> None:
        fajta, _, ertek = lepes.partition(" ")
        if fajta == "nyit":
            self.nyit()
        elif fajta == "valaszt":
            allapot, _, ut = ertek.partition(" ")
            self.hivd(self.ablak, "setState", ut, allapot)
        elif fajta == "arc":
            self.ablak.setProperty("selectedPath", ertek)
            _porog()
            sor = self.elem("faceDetectionToggle")
            if sor.property("enabled"):
                self.hivd(sor, "toggle")
        elif fajta in ("ok", "megse", "sugo", "bezar"):
            gomb = {"ok": "folderManagerOkButton", "megse": "folderManagerCancelButton",
                    "sugo": "folderManagerHelpButton",
                    "bezar": "folderManagerHelpCloseButton"}[fajta]
            if fajta != "bezar" and (self.nyitott_kerdes() or self.sugo.isVisible()):
                raise RuntimeError(f"Modális ablak mögötti kattintás: {fajta}")
            self.kattint(gomb)
            if fajta == "bezar" and self.ablak.isVisible():
                self._fokusz(self.ablak)
        elif fajta == "x":
            self.ablak.close()
            _porog()
        elif fajta == "esc":
            self._esc(self.ablak)
        elif fajta == "sugoesc":
            self._fokusz(self.sugo)
            self._esc(self.sugo)
        elif fajta.rstrip("!") in ("igen", "nem", "elvet"):
            self._valaszolj(fajta.rstrip("!"), fajta.endswith("!"))
        elif fajta == "ertesites":
            ok, _, ut = ertek.partition(" ")
            self.vezerlo.watchedFolderRejected.emit(ut, ok)
            _porog()
        elif fajta.rstrip("!") in ("ertok", "ertnem", "ertmegse"):
            self._zard_az_ertesitest(fajta.rstrip("!"), fajta.endswith("!"))
        else:
            raise RuntimeError(f"Ismeretlen lépés: {lepes}")

    def _valaszolj(self, valasz: str, ne_kerdezze: bool) -> None:
        kerdes = self.nyitott_kerdes()
        if not kerdes:
            raise RuntimeError("Nincs nyitott kérdés")
        self.elem(f"{kerdes}RememberCheck").setProperty("checked", ne_kerdezze)
        gomb = {"igen": "YesButton", "nem": "NoButton", "elvet": "CancelButton"}[valasz]
        self.kattint(f"{kerdes}{gomb}")
        if self.nyitott_kerdes() == kerdes:
            raise RuntimeError(f"A kérdés nem zárult be: {kerdes}")

    def _zard_az_ertesitest(self, gombnev: str, ne_kerdezze: bool) -> None:
        """Az elutasító ablak egyik látható gombja, igény szerint bepipált jelölővel."""
        if self._ertesites_mezo() == "-":
            raise RuntimeError("Nincs nyitott elutasító ablak")
        self.elem(f"{ERTESITES}RememberCheck").setProperty("checked", ne_kerdezze)
        gomb = {"ertok": "YesButton", "ertnem": "NoButton", "ertmegse": "CancelButton"}[gombnev]
        self.kattint(f"{ERTESITES}{gomb}")
        if self._ertesites_mezo() != "-":
            raise RuntimeError(f"Az elutasító ablak nem zárult be: {gombnev}")

    def _kerdes_mezo(self) -> str:
        kerdes = self.nyitott_kerdes() if self.ablak.isVisible() else ""
        if not kerdes:
            return "-"
        elem = self.elem(f"{kerdes}Dialog")
        ut = elem.property("pendingPath") or ""
        return f"{elem.property('decisionKey')};{ut};{elem.property('message')}"

    def _ertesites_mezo(self) -> str:
        elem = self.elem(ERTESITES)
        if not (self.ablak.isVisible() and elem.property("visible")):
            return "-"
        return elem.property("message")

    def lenyomat(self, lepes: str) -> tuple:
        v = self.vezerlo
        nyitva = self.ablak.isVisible()
        lathato = allapotok = arcok = "-"
        if nyitva:
            lathato = _lista(_ertek(self.ablak.property("visibleWatched")) or [])
            allapotok = _parok((_ertek(self.ablak.property("pendingStates")) or {}).items())
            arcok = _parok(
                (k, _b(e)) for k, e in (_ertek(self.ablak.property("pendingFaces")) or {}).items()
            )
        mentes = "-"
        if v.mentes:
            kizaras = v.mentes["kizarasfajl"]
            mentes = (f"figyelt={_lista(v.mentes['figyelt'])};sirko={_lista(v.mentes['sirko'])};"
                      f"kizarasfajl={'-' if kizaras is None else _lista(kizaras)}")
        hivasok = ";".join(v.hivasok) or "-"
        v.hivasok, v.mentes, v.esemenyek = [], {}, []
        tarolt = ""
        if lepes.startswith("arc "):
            tarolt = v.folderManagerStateFor(lepes.partition(" ")[2])
        return (
            _b(nyitva), _b(self.sugo.isVisible()), self._kerdes_mezo(), self._ertesites_mezo(),
            lathato, allapotok, arcok, hivasok, mentes,
            _lista(k for k in sorted(KULCSOK) if self.beallitas.isSuppressed(k)),
            _lista(v._roots), _lista(v._face_excluded_roots), tarolt,
        )


def _jelenet_tablak(picasapy: Path, ideiglenes: Path) -> tuple[str, str]:
    kezdetek, sorok = [], []
    for nev, figyelt, kizart, elnemitott, lepesek in JELENETEK:
        d = _Dialogus(picasapy, ideiglenes, f"jelenet-{nev}", figyelt, kizart,
                      elnemitott=elnemitott)
        kezdetek.append(_sor(nev, _lista(figyelt), _lista(kizart), _lista(elnemitott)))
        for lepes in lepesek:
            try:
                d.lepj(lepes)
            except RuntimeError as hiba:
                raise RuntimeError(f"{nev} / {lepes}: {hiba}") from hiba
            sorok.append(_sor(nev, lepes, *d.lenyomat(lepes), _lista(ARCOS_MAPPÁK)))
        d.lezar()
    return "".join(kezdetek), "".join(sorok)


def _meghajto_tabla(picasapy: Path, ideiglenes: Path) -> str:
    """`útvonal|teljes meghajtó|figyelmeztet figyelésre|figyelmeztet egyszeri keresésre`."""
    sorok = []
    for sorszam, ut in enumerate(MEGHAJTOK):
        d = _Dialogus(picasapy, ideiglenes, f"meghajto-{sorszam}", (), ())
        d.nyit()
        teljes = _kifejezes(d, "isWholeDrive", ut)
        d.hivd(d.ablak, "setState", ut, "once")
        egyszer = d.nyitott_kerdes()
        d.hivd(d.ablak, "setState", ut, "always")
        mindig = d.nyitott_kerdes()
        sorok.append(_sor(ut, _b(teljes), _b(mindig), _b(egyszer)))
        d.lezar()
    return "".join(sorok)


def _kifejezes(d: _Dialogus, fuggveny: str, *ertekek):
    """A párbeszéd QML-függvényének visszatérési értéke."""
    from PySide6.QtCore import Q_ARG, Q_RETURN_ARG, QMetaObject, Qt

    eredmeny = QMetaObject.invokeMethod(
        d.ablak, fuggveny, Qt.ConnectionType.DirectConnection, Q_RETURN_ARG("QVariant"),
        *[Q_ARG("QVariant", e) for e in ertekek],
    )
    return _ertek(eredmeny)


def _orokles_tablak(picasapy: Path, ideiglenes: Path) -> tuple[str, str]:
    """Helyzetek és útvonalanként: tárolt állapot, hatásos állapot, kizártság, kapcsoló."""
    helyzetek, sorok = [], []
    for nev, figyelt, kizart, tarolt, allapotok, arcok, utak in HELYZETEK:
        d = _Dialogus(picasapy, ideiglenes, f"helyzet-{nev}", figyelt, kizart, tarolt=tarolt)
        d.nyit()
        for ut, allapot in allapotok:
            d.hivd(d.ablak, "stageState", ut, allapot)
        for ut, be in arcok:
            d.hivd(d.ablak, "setFaceDetectionEnabled", ut, be)
        fuggo = _ertek(d.ablak.property("pendingFaces")) or {}
        if len(fuggo) != len(arcok):
            raise RuntimeError(f"{nev}: nem minden arckapcsoló került a függők közé: {fuggo}")
        helyzetek.append(_sor(nev, _lista(figyelt), _lista(kizart), _parok(tarolt),
                              _parok(allapotok), _parok((u, _b(b)) for u, b in arcok)))
        for ut in utak:
            d.ablak.setProperty("selectedPath", ut)
            _porog()
            sorok.append(_sor(
                nev, ut, d.vezerlo.folderManagerStateFor(ut) if ut else "",
                _kifejezes(d, "stateFor", ut), _b(_kifejezes(d, "facesExcludedFor", ut)),
                _b(_kifejezes(d, "parentFacesExcludedFor", ut)),
                _b(d.elem("faceDetectionToggle").property("enabled")),
            ))
        d.lezar()
    return "".join(helyzetek), "".join(sorok)


def _dontes_tablak() -> tuple[str, str]:
    """A vezérlő elutasítási döntése a figyelésre vételre és az egyszeri keresésre."""
    osztaly = _vezerlo_osztaly()
    figyelt = (FIGYELT, "/halo/figyelt", "/m335/eltunt")
    utak = ("", "   ", FIGYELT, f"{FIGYELT}/al", "/m335/uj", "/m335/rossz", "/m335/eltunt",
            "/halo/x", "/halo/figyelt", "/halo/rossz")
    dontesek, hatterek = [], []

    def eredmeny(vezerlo, jelzesek) -> str:
        if jelzesek:
            ut, ok = jelzesek[0]
            return f"elutasit:{ok}:{ut}"
        return vezerlo.esemenyek[0] if vezerlo.esemenyek else "kihagy"

    for kerelem, metodus in (("figyel", "addWatchedFolder"), ("egyszer", "scanFolderOnce")):
        for ut in utak:
            vezerlo = osztaly(figyelt, ())
            jelzesek: list = []
            vezerlo.watchedFolderRejected.connect(lambda u, o, j=jelzesek: j.append((u, o)))
            getattr(vezerlo, metodus)(ut)
            dontesek.append(_sor(
                kerelem, ut, _b(ut in figyelt), _b(ut.startswith(HALOZAT)), _b(ut in MAPPAK),
                eredmeny(vezerlo, jelzesek),
            ))
        # Az üres útvonal és a már figyelt jelző együtt is az üresútvonal-őrt éri el előbb.
        vezerlo = osztaly(("", *figyelt), ())
        jelzesek = []
        vezerlo.watchedFolderRejected.connect(lambda u, o, j=jelzesek: j.append((u, o)))
        getattr(vezerlo, metodus)("")
        dontesek.append(_sor(kerelem, "", "1", "0", "0", eredmeny(vezerlo, jelzesek)))
        muvelet = "watch" if kerelem == "figyel" else "once"
        for ut in ("", "/halo/x", "/halo/figyelt"):
            for mappa in (False, True):
                vezerlo = osztaly(figyelt, ())
                jelzesek = []
                vezerlo.watchedFolderRejected.connect(lambda u, o, j=jelzesek: j.append((u, o)))
                vezerlo._finish_network_folder_validation(ut, muvelet, mappa)
                hatterek.append(_sor(
                    kerelem, ut, _b(ut in figyelt), _b(mappa), eredmeny(vezerlo, jelzesek),
                ))
    return "".join(dontesek), "".join(hatterek)


def _sugo_szoveg(d: _Dialogus) -> str:
    def jarj(elem):
        for gyerek in elem.childItems():
            yield gyerek
            yield from jarj(gyerek)

    szovegek = [e.property("text") for e in jarj(d.sugo.contentItem())]
    hosszu = [s for s in szovegek if isinstance(s, str) and len(s) > 100]
    if len(hosszu) != 1:
        raise RuntimeError(f"Nem egyértelmű a súgó szövege: {hosszu}")
    return hosszu[0]


def _feliratok(picasapy: Path, ideiglenes: Path, nyelv: str) -> tuple[dict[str, str], str]:
    """A látható szövegek a futó párbeszédből, és a gombok táblája."""
    d = _Dialogus(picasapy, ideiglenes, f"feliratok-{nyelv}", (FIGYELT,), ())
    d.nyit()
    szovegek: dict[str, str] = {}
    gombok: list[str] = []

    def gombsor(elotag: str) -> None:
        for resz in ("YesButton", "NoButton", "CancelButton", "RememberCheck"):
            elem = d.elem(elotag + resz)
            gombok.append(_sor(elotag, resz, _b(elem.property("visible")), elem.property("text")))

    def kerdes() -> None:
        nev = d.nyitott_kerdes()
        elem = d.elem(f"{nev}Dialog")
        szovegek[f"kerdes.{elem.property('decisionKey')}"] = elem.property("message")
        gombsor(nev)
        d.kattint(f"{nev}CancelButton")

    d.hivd(d.ablak, "setState", "/", "always")
    for resz, kulcs in (("YesButton", "igen"), ("NoButton", "nem"),
                        ("CancelButton", "kerdes_megse"), ("RememberCheck", "ne_kerdezze")):
        szovegek[f"gomb.{kulcs}"] = d.elem(f"folderManagerDriveWarning{resz}").property("text")
    kerdes()
    d.hivd(d.ablak, "setState", FIGYELT, "none")
    kerdes()
    d.lepj(f"arc {FIGYELT}")
    d.lepj("ok")
    kerdes()
    for ok in ("mar-figyelt", "nem-mappa", "ures-utvonal"):
        d.lepj(f"ertesites {ok} %1")
        szovegek[f"elutasitas.{ok}"] = d.elem(ERTESITES).property("message")
        if ok == "mar-figyelt":
            szovegek["gomb.elutasitas_ok"] = d.elem(f"{ERTESITES}YesButton").property("text")
            gombsor(ERTESITES)
        d.lepj("ertok")
    for nev, kulcs in (("folderManagerOkButton", "ok"), ("folderManagerCancelButton", "megse"),
                       ("folderManagerHelpButton", "sugo"),
                       ("folderManagerHelpCloseButton", "bezar")):
        elem = d.elem(nev)
        szovegek[f"gomb.{kulcs}"] = elem.property("text")
        gombok.append(_sor("folderManagerDialog", nev, _b(elem.property("enabled")),
                           elem.property("text")))
    szovegek["sugo.cim"] = d.sugo.title()
    szovegek["sugo.szoveg"] = _sugo_szoveg(d)
    d.lezar()
    return szovegek, "".join(gombok)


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


def _szoveg_tablak(picasapy: Path, ideiglenes: Path) -> tuple[str, str]:
    angol, gombok = _feliratok(picasapy, ideiglenes, "en")
    with _magyarul(picasapy, ideiglenes):
        magyar, _ = _feliratok(picasapy, ideiglenes, "hu")
    return "".join(_sor(k, angol[k], magyar[k]) for k in angol), gombok


def _mer(picasapy: Path, ideiglenes: Path) -> dict[str, str]:
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtGui import QGuiApplication

    import picasapy as csomag

    if not Path(csomag.__file__).resolve().is_relative_to(picasapy / "src"):
        raise RuntimeError(f"Nem a mért fából töltődött a csomag: {csomag.__file__}")
    alkalmazas = QGuiApplication.instance() or QGuiApplication([])
    szovegek, gombok = _szoveg_tablak(picasapy, ideiglenes)
    helyzetek, orokles = _orokles_tablak(picasapy, ideiglenes)
    kezdetek, jelenetek = _jelenet_tablak(picasapy, ideiglenes)
    dontesek, hatterek = _dontes_tablak()
    tablak = {
        "PICASAPY_SZOVEGEK": szovegek,
        "PICASAPY_GOMBOK": gombok,
        "PICASAPY_MEGHAJTOK": _meghajto_tabla(picasapy, ideiglenes),
        "PICASAPY_HELYZETEK": helyzetek,
        "PICASAPY_OROKLES": orokles,
        "PICASAPY_DONTESEK": dontesek,
        "PICASAPY_HATTEREK": hatterek,
        "PICASAPY_KEZDETEK": kezdetek,
        "PICASAPY_JELENETEK": jelenetek,
    }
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
        with tempfile.TemporaryDirectory(prefix="pr335-meres-", dir=szulo) as mappa:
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
