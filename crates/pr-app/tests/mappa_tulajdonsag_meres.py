#!/usr/bin/env python3
"""A PicasaPy mappatulajdonság-párbeszédének és vezérlőjének fej nélküli mérése (#279).

Futtatás a PicasaPy saját környezetével, a munkafa gyökeréből:

    PYTHONDONTWRITEBYTECODE=1 ~/Documents/PicasaPy/.venv/bin/python \\
        crates/pr-app/tests/mappa_tulajdonsag_meres.py [--picasapy <mappa>] [--ellenoriz]

Kapcsoló nélkül újraírja a `tests/data/mappa_tulajdonsag_mintak.rs` és a
`tests/data/mappa_tulajdonsag_honapnevek.rs` táblát, az `--ellenoriz` kapcsolóval csak
összeveti a meglévőkkel (eltérésnél 1 a kilépési kód).

A valódi `FolderPropertiesDialog.qml` fut, a `FolderPane.qml` nyitó függvényével és a
`FolderPaneMenus.qml` bekötésével (a forrásból kivágva), a valódi `AppController` mögötte.
Minden fájlművelet ideiglenes mappában, ideiglenes HOME-mal történik.

Hónapneves rövid dátumalakot egyetlen Qt területi beállítás sem ad (a Windows egyéni
rövid dátuma igen), ezért a párbeszéd `_dateFormat` függvényében a területi mintát a
mérő cseréli le. A Windows-ágat a `to_local_path` platformfogantyújának és útvonaltípusának
cseréjével méri.
"""

from __future__ import annotations

import argparse
import contextlib
import json
import os
import re
import sys
import tempfile
import time
from pathlib import Path, PureWindowsPath
from types import SimpleNamespace

sys.dont_write_bytecode = True

from mappa_tulajdonsag_esetek import (  # noqa: E402
    DATUM_NAPOK,
    DATUM_SZOVEGEK,
    DATUM_TERULETEK,
    HONAPNEVES_ALAKOK,
    HONAPNEVES_NAPOK,
    HONAPNEVES_SZOVEGEK,
    NEVEK,
    NYITASOK,
    OK_ESETEK,
    ZENE_UTAK,
    ZENE_UTAK_WINDOWS,
)
from mappa_tulajdonsag_tabla import honapnev_tabla, tabla  # noqa: E402

_ADAT = Path(__file__).resolve().parent / "data"
_TABLA = _ADAT / "mappa_tulajdonsag_mintak.rs"
_HONAPNEV_TABLA = _ADAT / "mappa_tulajdonsag_honapnevek.rs"
_IDOKORLAT_MP = 10.0
_TERULETI_DATUMALAK = "Qt.locale().dateFormat(Locale.ShortFormat)"
_HONAPNEV_FUGGVENY = """
    function honapNevek() {
        var terulet = Qt.locale()
        var ki = [[], [], []]
        for (var h = 0; h < 12; ++h) {
            ki[0].push(terulet.monthName(h, Locale.ShortFormat))
            ki[1].push(terulet.monthName(h, Locale.LongFormat))
            ki[2].push(terulet.standaloneMonthName(h))
        }
        return JSON.stringify(ki)
    }"""


def _blokk(forras: str, minta: str, nev: str) -> str:
    """A `minta` illeszkedésétől a párja zárójelig tartó QML-részlet."""
    talalat = re.search(minta, forras)
    if talalat is None:
        raise RuntimeError(f"Hiányzik a forrásból: {nev}")
    kezdet = talalat.start()
    nyito = forras.index("{", kezdet)
    melyseg, allapot, idezo, i = 0, "kod", "", nyito
    while i < len(forras):
        jel, kovetkezo = forras[i], forras[i + 1] if i + 1 < len(forras) else ""
        if allapot == "sor":
            allapot = "kod" if jel == "\n" else allapot
        elif allapot == "blokk":
            if jel == "*" and kovetkezo == "/":
                allapot, i = "kod", i + 1
        elif allapot == "szoveg":
            if jel == "\\":
                i += 1
            elif jel == idezo:
                allapot = "kod"
        elif jel == "/" and kovetkezo in "/*":
            allapot, i = ("sor" if kovetkezo == "/" else "blokk"), i + 1
        elif jel in "'\"`":
            allapot, idezo = "szoveg", jel
        elif jel == "{":
            melyseg += 1
        elif jel == "}":
            melyseg -= 1
            if melyseg == 0:
                return forras[kezdet : i + 1]
        i += 1
    raise RuntimeError(f"Lezáratlan QML-részlet: {nev}")


def _cserelheto_datumalak(qml: Path) -> str:
    """A párbeszéd `_dateFormat` függvénye úgy, hogy a területi minta `probaMinta` lehessen."""
    eredeti = _blokk(
        (qml / "FolderPropertiesDialog.qml").read_text(encoding="utf-8"),
        r"function _dateFormat\(", "_dateFormat",
    )
    if eredeti.count(_TERULETI_DATUMALAK) != 1:
        raise RuntimeError("A `_dateFormat` területi mintája nem található a forrásban")
    csere = f"(probaMinta.length > 0 ? probaMinta : {_TERULETI_DATUMALAK})"
    return 'property string probaMinta: ""\n' + eredeti.replace(_TERULETI_DATUMALAK, csere)


def _burok_qml(picasapy: Path) -> str:
    qml = picasapy / "src/picasapy/app/qml/PicasaPy"
    nyito = _blokk(
        (qml / "FolderPane.qml").read_text(encoding="utf-8"),
        r"function openFolderDescription\(", "openFolderDescription",
    )
    bekotes = _blokk(
        (qml / "FolderPaneMenus.qml").read_text(encoding="utf-8"),
        r"FolderPropertiesDialog \{", "FolderPropertiesDialog bekötése",
    ).replace("{", "{\n" + _cserelheto_datumalak(qml) + "\n", 1)
    return "\n".join((
        "import QtQuick", "import QtQuick.Controls", "import QtQuick.Window",
        "import PicasaPy 1.0",
        "Window {",
        "    visible: true", "    width: 800", "    height: 600",
        "    QtObject { id: folderPane; function refreshCustomCollections() {} }",
        "    QtObject { id: paneMenus",
        "        property alias folderPropertiesDialog: folderPropertiesDialog }",
        _HONAPNEV_FUGGVENY, nyito, bekotes, "}",
    ))


@contextlib.contextmanager
def _windows_utak():
    """A PicasaPy útvonal-átalakítója a Windows-ágán, Windows útvonalszabályokkal."""
    from picasapy.app import formatting

    eredeti = (formatting._platform, formatting.Path)
    formatting._platform, formatting.Path = (lambda: "win32"), PureWindowsPath
    try:
        yield
    finally:
        formatting._platform, formatting.Path = eredeti


def _rogzito_osztaly():
    """A QML elé tett vezérlő: továbbhív a valódira, és lemezről visszaolvassa a hatást."""
    from PySide6.QtCore import QObject, Slot

    from picasapy.ini import load_or_empty, read_folder_date_override

    class Rogzito(QObject):
        def __init__(self, valodi):
            super().__init__()
            self.valodi = valodi
            self.hatasok = []

        def _kulcs(self, mappa, kulcs):
            szakasz = load_or_empty(Path(mappa) / ".picasa.ini").section("Picasa")
            return None if szakasz is None else szakasz.get(kulcs)

        @Slot(str, result=str)
        def folderDateOverride(self, p):
            return self.valodi.folderDateOverride(p)

        @Slot(str, result=str)
        def folderDescriptionOf(self, p):
            return self.valodi.folderDescriptionOf(p)

        @Slot(str, result=str)
        def folderLocationOf(self, p):
            return self.valodi.folderLocationOf(p)

        @Slot(str, result=bool)
        def folderMusicEnabled(self, p):
            return self.valodi.folderMusicEnabled(p)

        @Slot(str, result=str)
        def folderMusicFile(self, p):
            return self.valodi.folderMusicFile(p)

        @Slot(str, result=str)
        def localPathFromFileUrl(self, url):
            return self.valodi.localPathFromFileUrl(url)

        @Slot(str, str, result="QVariantMap")
        def renameFolder(self, p, nev):
            eredmeny = self.valodi.renameFolder(p, nev)
            if eredmeny.get("ok") and eredmeny["path"] != p:
                self.hatasok.append(("Atnevez", p, eredmeny["path"]))
            return eredmeny

        @Slot(str, result=bool)
        def setFolderNameOf(self, p):
            siker = self.valodi.setFolderNameOf(p)
            if siker:
                self.hatasok.append(("Nev", p, self._kulcs(p, "name")))
            return siker

        @Slot(str, str, result=bool)
        def setFolderLocationOf(self, p, hely):
            siker = self.valodi.setFolderLocationOf(p, hely)
            if siker:
                self.hatasok.append(("Hely", p, self._kulcs(p, "location")))
            return siker

        @Slot(str, str)
        def setFolderDescriptionOf(self, p, szoveg):
            self.valodi.setFolderDescriptionOf(p, szoveg)
            self.hatasok.append(("Leiras", p, self._kulcs(p, "description")))

        def _datum_iras(self, p, muvelet):
            irasok = []
            eredeti = self.valodi._ini_iras

            def figyelt(ut, valtoztat):
                irasok.append(ut)
                return eredeti(ut, valtoztat)

            self.valodi._ini_iras = figyelt
            try:
                muvelet()
            finally:
                del self.valodi._ini_iras
            if irasok:
                ini = load_or_empty(Path(p) / ".picasa.ini")
                self.hatasok.append(("Datum", p, read_folder_date_override(ini)))

        @Slot(str, str)
        def setFolderDate(self, p, iso):
            self._datum_iras(p, lambda: self.valodi.setFolderDate(p, iso))

        @Slot(str)
        def clearFolderDate(self, p):
            self._datum_iras(p, lambda: self.valodi.clearFolderDate(p))

        @Slot(str, bool, str)
        def setFolderMusic(self, p, be, fajl):
            self.valodi.setFolderMusic(p, be, fajl)
            self.hatasok.append(
                ("Zene", p, self._kulcs(p, "usemusic") == "1", self._kulcs(p, "music"))
            )

    return Rogzito


class _Meres:
    """Egy közös vezérlő és egy párbeszédablak a mérés idejére."""

    def __init__(self, picasapy: Path, gyoker: Path):
        from PySide6.QtCore import QSettings, QUrl
        from PySide6.QtGui import QGuiApplication
        from PySide6.QtQml import QQmlComponent, QQmlEngine
        from PySide6.QtTest import QTest

        import picasapy.app.application as alkalmazas
        from picasapy.app.controller import AppController
        from picasapy.app.thumbnail_provider import ThumbnailProvider
        from picasapy.index import open_index, sync_tree
        from picasapy.thumbs import ThumbnailCache

        self.app = QGuiApplication.instance() or QGuiApplication([])
        self.gyoker = gyoker
        self.konyvtar = gyoker / "konyvtar"
        self.konyvtar.mkdir()
        self.db = gyoker / "index.db"
        with open_index(self.db) as kapcsolat:
            sync_tree(kapcsolat, self.konyvtar)
        beallitas = QSettings(str(gyoker / "beallitas.ini"), QSettings.Format.IniFormat)
        bolyegkep = ThumbnailProvider(ThumbnailCache(gyoker / "bolyeg", size=32))
        self.vezerlo = AppController(
            self.db, (str(self.konyvtar),), bolyegkep, settings=beallitas
        )
        self.rogzito = _rogzito_osztaly()(self.vezerlo)
        self.motor = QQmlEngine()
        self.motor.addImportPath(str(alkalmazas._APP_DIR / "qml"))
        self.motor.rootContext().setContextProperty("controller", self.rogzito)
        komponens = QQmlComponent(self.motor)
        komponens.setData(_burok_qml(picasapy).encode("utf-8"), QUrl())
        self.ablak = komponens.create()
        if self.ablak is None:
            raise RuntimeError(f"A mérőablak nem jött létre: {komponens.errors()}")
        self.komponens = komponens
        if not QTest.qWaitForWindowExposed(self.ablak):
            raise RuntimeError("A mérőablak nem jelent meg")
        self.parbeszed = self.elem("folderPropertiesDialog", self.ablak)

    def lezar(self):
        self.vezerlo.shutdown()
        if not self.vezerlo.waitForBackgroundWorkers(30.0):
            raise RuntimeError("A háttérmunka nem állt le")

    def elem(self, nev, szulo=None):
        from PySide6.QtCore import QObject

        talalat = (szulo or self.parbeszed).findChild(QObject, nev)
        if talalat is None:
            raise RuntimeError(f"Hiányzik a vezérlőelem: {nev}")
        return talalat

    def varj(self, feltetel, mire):
        hatar = time.monotonic() + _IDOKORLAT_MP
        while time.monotonic() < hatar:
            self.app.processEvents()
            if feltetel():
                return
            time.sleep(0.005)
        raise RuntimeError(f"Időtúllépés: {mire}")

    def hivd(self, objektum, nev, *ertekek):
        from PySide6.QtCore import Q_ARG, Q_RETURN_ARG, QMetaObject, Qt

        return QMetaObject.invokeMethod(
            objektum, nev, Qt.ConnectionType.DirectConnection,
            Q_RETURN_ARG("QVariant"), *(Q_ARG("QVariant", e) for e in ertekek),
        )

    def kattints(self, nev):
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtTest import QTest

        gomb = self.elem(nev)
        self.varj(lambda: gomb.width() > 0 and gomb.height() > 0, nev)
        pont = gomb.mapToScene(QPointF(gomb.width() / 2, gomb.height() / 2)).toPoint()
        QTest.mouseClick(
            self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont
        )
        for _ in range(5):
            self.app.processEvents()

    def zard_el(self, objektum):
        from PySide6.QtCore import QMetaObject

        QMetaObject.invokeMethod(objektum, "close")
        self.varj(lambda: not objektum.property("visible"), "a felugró ablak bezárása")

    def nyisd(self, terulet, ut, alak=""):
        from PySide6.QtCore import QLocale

        QLocale.setDefault(QLocale(terulet))
        self.parbeszed.setProperty("probaMinta", alak)
        self.hivd(self.ablak, "openFolderDescription", ut)
        self.varj(lambda: self.parbeszed.property("opened"), "a párbeszéd megnyílása")
        for _ in range(5):
            self.app.processEvents()
        vart = re.sub("y+", "yyyy", alak or _minta(terulet), count=1)
        if self.hivd(self.parbeszed, "_dateFormat") != vart:
            raise RuntimeError(f"A párbeszéd nem a várt dátumalakot használja: {vart}")

    def zard(self):
        from PySide6.QtCore import QMetaObject

        hibaablak = self.elem("folderPropertiesRenameErrorDialog")
        QMetaObject.invokeMethod(hibaablak, "close")
        QMetaObject.invokeMethod(self.parbeszed, "close")
        self.varj(
            lambda: not self.parbeszed.property("visible")
            and not hibaablak.property("visible"),
            "a párbeszéd bezárása",
        )

    def alap(self, ut):
        v = self.vezerlo
        return {
            "utvonal": ut,
            "datum": v.folderDateOverride(ut),
            "leiras": v.folderDescriptionOf(ut),
            "helyszin": v.folderLocationOf(ut),
            "zene_be": v.folderMusicEnabled(ut),
            "zene_fajl": v.folderMusicFile(ut),
        }

    def mappa(self, eset, nev, ini, letezik=True):
        from support.jpeg_factory import make_jpeg

        from picasapy.index import open_index, sync_tree

        mappa = self.konyvtar / eset / nev
        mappa.parent.mkdir(parents=True)
        if letezik:
            mappa.mkdir()
            make_jpeg(mappa / "a.jpg")
            if ini is not None:
                (mappa / ".picasa.ini").write_text(ini, encoding="utf-8")
        with open_index(self.db) as kapcsolat:
            sync_tree(kapcsolat, self.konyvtar)
        return mappa

    def rovid(self, szoveg):
        """Az eset ideiglenes gyökerét `$` jelre cseréli."""
        if szoveg is None:
            return None
        return re.sub(re.escape(str(self.konyvtar)) + r"/[a-z]+\d+", "$", szoveg)


def _nyitas_meres(m: _Meres):
    for i, (nev, terulet, ut, ini, *probaalak) in enumerate(NYITASOK):
        alak = probaalak[0] if probaalak else ""
        if "\\" not in ut:
            mappa = m.mappa(f"ny{i}", ut.rstrip("/"), ini)
            ut = str(mappa) + ("/" if ut.endswith("/") else "")
        alap = m.alap(ut)
        m.nyisd(terulet, ut, alak)
        sor = {
            "nev": nev,
            "terulet": terulet,
            "minta": alak or _minta(terulet),
            "alap": alap,
            "mezo_nev": m.elem("folderPropertiesNameField").property("text"),
            "mezo_datum": m.elem("folderPropertiesDateField").property("text"),
            "mezo_leiras": m.elem("folderPropertiesDescription").property("text"),
            "mezo_helyszin": m.elem("folderPropertiesLocation").property("text"),
            "mezo_zene_be": m.elem("folderPropertiesUseMusic").property("checked"),
            "mezo_zene_fajl": m.elem("folderPropertiesMusicPath").property("text"),
            "zene_mezo_engedett": m.elem("folderPropertiesMusicPath").property("enabled"),
            "tallozas_engedett": m.elem(
                "folderPropertiesMusicBrowseButton").property("enabled"),
            "ok_engedett": m.elem("folderPropertiesOkButton").property("enabled"),
        }
        m.kattints("folderPropertiesDateCalendarButton")
        naptar = m.elem("folderPropertiesCalendar")
        m.varj(lambda: naptar.property("opened"), "a naptár megnyílása")
        sor["naptar_nap"] = naptar.property("isoDate")
        m.zard_el(naptar)
        m.zard()
        sor["alap"] = {**alap, "utvonal": m.rovid(alap["utvonal"])}
        yield sor


def _minta(terulet):
    from PySide6.QtCore import QLocale

    return QLocale(terulet).dateFormat(QLocale.FormatType.ShortFormat)


def _tallozas(m: _Meres, url, eset_gyoker: Path):
    """A fájlválasztó elfogadása; a `$`-os URL fájlját előbb létrehozza."""
    from PySide6.QtCore import QUrl

    cim = QUrl(url.replace("$", str(eset_gyoker)))
    fajl = Path(cim.toLocalFile())
    fajl.parent.mkdir(parents=True, exist_ok=True)
    fajl.write_bytes(b"zene")
    valaszto = m.elem("folderPropertiesMusicFileDialog")
    valaszto.setProperty("selectedFile", cim)
    valaszto.accepted.emit()
    if m.elem("folderPropertiesMusicPath").property("text") != str(fajl):
        raise RuntimeError("A fájlválasztó nem adta át a választott fájlt")


def _muvelet(m: _Meres, fajta, ertek, eset_gyoker: Path):

    mezok = {
        "nev": "folderPropertiesNameField", "datum": "folderPropertiesDateField",
        "hely": "folderPropertiesLocation", "leiras": "folderPropertiesDescription",
        "zenefajl": "folderPropertiesMusicPath",
    }
    if fajta in mezok:
        m.elem(mezok[fajta]).setProperty("text", ertek)
    elif fajta == "auto":
        m.kattints("folderPropertiesAutomaticDate")
    elif fajta == "naptar":
        m.elem("folderPropertiesCalendar").dateChosen.emit(ertek)
    elif fajta == "zene":
        m.elem("folderPropertiesUseMusic").setProperty("checked", ertek)
    elif fajta == "tallozas":
        _tallozas(m, ertek, eset_gyoker)
    else:
        raise RuntimeError(f"Ismeretlen művelet: {fajta}")
    m.app.processEvents()


def _hibaablak_cime(m: _Meres, hiba: str) -> str:
    """A megnyílt hibaablak címe; üres, ha nincs átnevezési hiba."""
    ablak = m.elem("folderPropertiesRenameErrorDialog")
    nyitva = ablak.property("visible")
    if nyitva != bool(hiba):
        raise RuntimeError(f"A hibaablak állapota nem egyezik a hibával: {hiba!r}")
    return ablak.property("title") if nyitva else ""


def _ok_meres(m: _Meres):
    for i, (nev, ini, kornyezet, muveletek, gomb) in enumerate(OK_ESETEK):
        letezik = kornyezet.get("letezik", True)
        terulet = kornyezet.get("terulet", "hu_HU")
        alak = kornyezet.get("datumalak", "")
        windows = kornyezet.get("windows", False)
        if "ut" in kornyezet:
            ut = kornyezet["ut"]
        else:
            mappa = m.mappa(f"ok{i}", "regi", ini, letezik)
            ut = str(mappa)
            for testver in kornyezet.get("foglalt", ()):
                (mappa.parent / testver).mkdir()
        regi_home = os.environ["HOME"]
        if kornyezet.get("rendszer"):
            os.environ["HOME"] = ut
        m.vezerlo._edit_controllers = (
            (SimpleNamespace(_image_path=f"{ut}/a.jpg"),)
            if kornyezet.get("szerkesztes") else ()
        )
        try:
            with _windows_utak() if windows else contextlib.nullcontext():
                alap = m.alap(ut)
                m.nyisd(terulet, ut, alak)
                for fajta, ertek in muveletek:
                    _muvelet(m, fajta, ertek, m.konyvtar / f"ok{i}")
                ok_engedett = m.elem("folderPropertiesOkButton").property("enabled")
                m.rogzito.hatasok = []
                m.kattints(
                    "folderPropertiesOkButton" if gomb == "ok"
                    else "folderPropertiesCancelButton"
                )
                hiba = m.parbeszed.property("renameError")
                if gomb == "megse" or (ok_engedett and not hiba and "ut" not in kornyezet):
                    m.varj(lambda: not m.parbeszed.property("opened"), f"{nev}: bezárás")
                nyitva = m.parbeszed.property("opened")
                hiba_cim = _hibaablak_cime(m, hiba)
                hatasok = tuple(
                    tuple(m.rovid(e) if isinstance(e, str) else e for e in hatas)
                    for hatas in m.rogzito.hatasok
                )
                m.zard()
        finally:
            os.environ["HOME"] = regi_home
            m.vezerlo._edit_controllers = ()
        yield {
            "nev": nev,
            "terulet": terulet,
            "minta": alak or _minta(terulet),
            "windows": windows,
            "alap": {**alap, "utvonal": m.rovid(ut)},
            "letezik": letezik,
            "rendszer": kornyezet.get("rendszer", False),
            "szerkesztes": kornyezet.get("szerkesztes", False),
            "foglalt": kornyezet.get("foglalt", ()),
            "muveletek": muveletek,
            "ok_gomb": gomb == "ok",
            "ok_engedett": ok_engedett,
            "hatasok": hatasok,
            "hiba": m.rovid(hiba),
            "hiba_cim": hiba_cim,
            "nyitva": nyitva,
        }


def _nev_meres(m: _Meres):
    testverek = {"Regi": ((), ("Regi",))}
    sorszam = 0
    for beirt in NEVEK:
        for foglalt in testverek.get(beirt, ((),)):
            sorszam += 1
            mappa = m.mappa(f"nv{sorszam}", "regi", None)
            for testver in foglalt:
                (mappa.parent / testver).mkdir()
            eredmeny = m.vezerlo.renameFolder(str(mappa), beirt)
            yield {
                "beirt": beirt,
                "foglalt": foglalt,
                "cel": eredmeny["name"] if eredmeny["ok"] else "",
                "hiba": "" if eredmeny["ok"] else m.rovid(eredmeny["error"]),
            }


def _datum_meres(m: _Meres):
    alakok, elemzesek = [], []
    mappa = str(m.mappa("dt0", "regi", None))
    for terulet in DATUM_TERULETEK:
        m.nyisd(terulet, mappa)
        minta = _minta(terulet)
        for iso in DATUM_NAPOK:
            alakok.append((minta, iso, m.hivd(m.parbeszed, "_isoToField", iso)))
        for szoveg in DATUM_SZOVEGEK:
            elemzesek.append((minta, szoveg, m.hivd(m.parbeszed, "_fieldToIso", szoveg)))
        m.zard()
    return alakok, elemzesek


def _honapnev_meres(m: _Meres):
    """Hónapneves próba-dátumalakok: kiírás, visszaolvasás, beírt szövegek, hónapnevek."""
    mappa = str(m.mappa("hn0", "regi", None))
    nevek, mintak = {}, []
    for terulet, alak in HONAPNEVES_ALAKOK:
        m.nyisd(terulet, mappa, alak)
        nevek[terulet] = json.loads(m.hivd(m.ablak, "honapNevek"))
        alakok = []
        for iso in HONAPNEVES_NAPOK:
            mezo = m.hivd(m.parbeszed, "_isoToField", iso)
            alakok.append((iso, mezo, m.hivd(m.parbeszed, "_fieldToIso", mezo)))
        elemzesek = [
            (szoveg, m.hivd(m.parbeszed, "_fieldToIso", szoveg))
            for szoveg in HONAPNEVES_SZOVEGEK
        ]
        mintak.append((terulet, alak, alakok, elemzesek))
        m.zard()
    return nevek, mintak


def _meres(picasapy: Path, gyoker: Path) -> dict[Path, str]:
    sys.path[:0] = [str(picasapy / "src"), str(picasapy / "tests")]
    m = _Meres(picasapy, gyoker)
    try:
        nyitasok = list(_nyitas_meres(m))
        okok = list(_ok_meres(m))
        nevek = list(_nev_meres(m))
        alakok, elemzesek = _datum_meres(m)
        honapnevek, honapmintak = _honapnev_meres(m)
        zeneutak = [(u, m.vezerlo.localPathFromFileUrl(u)) for u in ZENE_UTAK]
        with _windows_utak():
            windows_utak = [
                (u, m.vezerlo.localPathFromFileUrl(u)) for u in ZENE_UTAK_WINDOWS
            ]
        szurok = m.elem("folderPropertiesMusicFileDialog").property("nameFilters")
        szuro = ";".join(szurok if isinstance(szurok, list) else szurok.toVariant())
    finally:
        m.lezar()
    return {
        _TABLA: tabla(
            nyitasok, okok, nevek, alakok, elemzesek, zeneutak, windows_utak, szuro
        ),
        _HONAPNEV_TABLA: honapnev_tabla(honapnevek, honapmintak),
    }


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ertelmezo.add_argument("--picasapy", type=Path,
                           default=Path.home() / "Documents" / "PicasaPy")
    ertelmezo.add_argument("--ellenoriz", action="store_true")
    kapcsolok = ertelmezo.parse_args()
    picasapy = kapcsolok.picasapy.resolve()
    with tempfile.TemporaryDirectory(prefix="pr279-meres-") as ideiglenes:
        gyoker = Path(ideiglenes).resolve()
        for valtozo, mappa in (("HOME", "home"), ("XDG_CONFIG_HOME", "config"),
                               ("XDG_CACHE_HOME", "cache"), ("XDG_DATA_HOME", "data")):
            (gyoker / mappa).mkdir()
            os.environ[valtozo] = str(gyoker / mappa)
        os.environ["QT_QPA_PLATFORM"] = "offscreen"
        os.environ["QML_DISABLE_DISK_CACHE"] = "1"
        tablak = _meres(picasapy, gyoker)
    if kapcsolok.ellenoriz:
        elterok = [
            fajl.name for fajl, tartalom in tablak.items()
            if not fajl.exists() or fajl.read_text(encoding="utf-8") != tartalom
        ]
        print(f"ELTÉR a méréstől: {', '.join(elterok)}" if elterok
              else "A táblák egyeznek a méréssel.")
        return 1 if elterok else 0
    for fajl, tartalom in tablak.items():
        fajl.write_text(tartalom, encoding="utf-8")
        print(f"Kiírva: {fajl.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
