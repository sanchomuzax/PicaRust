#!/usr/bin/env python3
"""A PicasaPy dátummódosítójának fej nélküli mérése (#304).

Futtatás a PicasaPy saját környezetével, a munkafa gyökeréből:

    PICASAPY_ROOT=/ut/a/PicasaPy ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/idobelyeg_meres.py [--check]

Kapcsoló nélkül újraírja a `src/idobelyeg_meres_tesztek.rs` mért tábláit (a két jelölősor
közét), a `--check` kapcsolóval csak összeveti a meglévőkkel (eltérésnél 1 a kilépési kód).

A mérés ideiglenes mappába mintaképtárat ír, a PicasaPy `sync_tree`-jével indexeli, majd a
valódi `AppController` `adjustTimestampPreview` és `adjustPhotoDates` hívását, valamint a
valódi `AdjustTimestampDialog.qml` párbeszédet futtatja. Egyetlen csere van: a képfájlt író
`timestamp_controller._write_photo_exif_date` helyett a kiszámított új idő feljegyzése fut, így
az érték a mikroszekundumokkal együtt mérhető, és a mintaképek nem változnak. A PicasaPy
munkafájába a mérő nem ír. Az időzóna rögzített (`Europe/Budapest`).
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import os
import sys
import tempfile
import time
from datetime import datetime
from pathlib import Path

sys.dont_write_bytecode = True

from idobelyeg_esetek import (  # noqa: E402
    ALAKOK,
    ELTERO_ALAKOK,
    ESETEK,
    JELENETEK,
    KEPEK,
    URES_FELVETELEK,
)

_CSOMAG = Path(__file__).resolve().parents[1]
_TESZT = _CSOMAG / "src/idobelyeg_meres_tesztek.rs"
_IDEIGLENES = _CSOMAG.parents[1] / ".tmp"
_KEZDET = "// <picasapy-meres>\n"
_VEG = "// </picasapy-meres>\n"
_IDOZONA = "Europe/Budapest"
_IDOKORLAT_MP = 10.0
_FORRASOK = (
    "src/picasapy/app/timestamp_controller.py",
    "src/picasapy/app/qml/PicasaPy/AdjustTimestampDialog.qml",
)
def _kodol(szoveg: str) -> str:
    """Táblamező: a nem nyomtatható és a tábla határoló jelei `{uXXXX}` alakban."""
    return "".join(
        jel
        if jel == " " or (jel.isprintable() and jel not in '|{}"')
        else f"{{u{ord(jel):04x}}}"
        for jel in szoveg
    )


def _sorok(sorok: list[str]) -> str:
    return "".join(sor + "\n" for sor in sorok)


def _fajlido_ns(helyi: str) -> int:
    ido = datetime.fromisoformat(helyi)
    return int(ido.replace(microsecond=0).timestamp()) * 1_000_000_000 + ido.microsecond * 1000


def _kepeket_ir(keptar: Path) -> None:
    import piexif
    from PIL import Image

    keptar.mkdir()
    for nev, exif, _felulirat, helyi in KEPEK:
        ut = keptar / nev
        if ut.suffix == ".jpg":
            ifd = {} if exif is None else {piexif.ExifIFD.DateTimeOriginal: exif.encode()}
            # a PicasaPy alapból csak a nagy képeket mutatja (60000 px² fölött)
            Image.new("RGB", (320, 240), (90, 120, 150)).save(
                ut, "JPEG", exif=piexif.dump({"Exif": ifd})
            )
        else:
            ut.write_bytes(b"\x00\x00\x00\x18ftypmp42" + b"\x00" * 64)
        ns = _fajlido_ns(helyi)
        os.utime(ut, ns=(ns, ns))


def _rogzito_osztaly():
    """A QML elé tett vezérlő: a valódit hívja, és feljegyzi az elfogadás bemenetét."""
    from PySide6.QtCore import QObject, Signal, Slot

    class Rogzito(QObject):
        timestampAdjustmentFinished = Signal()

        def __init__(self, meres):
            super().__init__()
            self.meres = meres
            self.elfogadas = None

        @Slot(int, result="QVariantMap")
        def adjustTimestampPreview(self, sor):
            return self.meres.vezerlo.adjustTimestampPreview(sor)

        @Slot(list, str, str, bool, result=bool)
        def adjustPhotoDates(self, sorok, jelenlegi, uj, relativ):
            sorok = [int(sor) for sor in sorok]
            eredmeny = self.meres.szamol(sorok, jelenlegi, uj, relativ)
            mod = "eltolas" if relativ else "azonos"
            self.elfogadas = f"{_kodol(jelenlegi)}>{_kodol(uj)}>{mod}>{eredmeny}"
            return eredmeny != "elutasit"

    return Rogzito


class Meres:
    """Egy közös vezérlő a mintaképtár fölött, és jelenetenként új párbeszédablak."""

    def __init__(self, picasapy: Path, gyoker: Path):
        from PySide6.QtCore import QSettings
        from PySide6.QtGui import QGuiApplication

        from picasapy.app import timestamp_controller
        from picasapy.app.controller import AppController
        from picasapy.app.thumbnail_provider import ThumbnailProvider
        from picasapy.index import open_index, sync_tree
        from picasapy.thumbs import ThumbnailCache

        if not Path(timestamp_controller.__file__).resolve().is_relative_to(picasapy):
            raise RuntimeError(f"Nem a mért PicasaPy töltődött be: {timestamp_controller.__file__}")
        self.app = QGuiApplication.instance() or QGuiApplication([])
        self.keptar = gyoker / "keptar"
        _kepeket_ir(self.keptar)
        self.adatbazis = adatbazis = gyoker / "index.db"
        with open_index(adatbazis) as kapcsolat:
            sync_tree(kapcsolat, self.keptar)
        self._kezi_datumokat_ir()
        beallitas = QSettings(str(gyoker / "beallitas.ini"), QSettings.Format.IniFormat)
        self.bolyegkep = ThumbnailProvider(ThumbnailCache(gyoker / "bolyeg", size=32))
        self.vezerlo = AppController(
            adatbazis, (str(self.keptar),), self.bolyegkep, settings=beallitas
        )
        self.vezerlo.selectFolder(str(self.keptar))
        self.irasok: list[tuple[str, datetime]] = []
        timestamp_controller._write_photo_exif_date = self._feljegyez
        self.rogzito = _rogzito_osztaly()(self)
        self.vezerlo.timestampAdjustmentFinished.connect(self.rogzito.timestampAdjustmentFinished)
        self.kezdeti = self._pillanatkep()
        self.sorszam = {foto.name[0]: sor for sor, foto in enumerate(self.vezerlo.photos.photos)}
        if len(self.sorszam) != len(KEPEK):
            raise RuntimeError(f"A rács nem a teljes mintaképtárat mutatja: {self.kezdeti}")

    def _kezi_datumokat_ir(self) -> None:
        """A mintaképtár kézi dátumai: a sikeres írás törli őket, ezért utána visszakerülnek."""
        from picasapy.index import all_photos, open_index, update_photo_fields

        with open_index(self.adatbazis) as kapcsolat:
            azonositok = {foto.name: foto.id for foto in all_photos(kapcsolat)}
            for nev, _exif, felulirat, _helyi in KEPEK:
                if felulirat is not None:
                    update_photo_fields(kapcsolat, azonositok[nev], taken_at_override=felulirat)

    def _feljegyez(self, ut, cel):
        self.irasok.append((Path(ut).name, cel))
        return Path(ut).stat()

    def _pillanatkep(self):
        return [(foto.name, foto.taken_at, foto.sort_mtime_ns) for foto in self.vezerlo.photos.photos]

    def sorok(self, nevek: str) -> list[int]:
        return [self.sorszam[nev] for nev in nevek]

    def varj(self, feltetel, mire: str) -> None:
        hatar = time.monotonic() + _IDOKORLAT_MP
        while time.monotonic() < hatar:
            self.app.processEvents()
            if feltetel():
                return
            time.sleep(0.005)
        raise RuntimeError(f"Időtúllépés: {mire}")

    def pihen(self) -> None:
        for _ in range(5):
            self.app.processEvents()

    def szamol(self, sorok: list[int], jelenlegi: str, uj: str, relativ: bool) -> str:
        """A valódi `adjustPhotoDates`; az eredmény `sor=új idő;...` vagy `elutasit`."""
        self.irasok = []
        indult = self.vezerlo.adjustPhotoDates(sorok, jelenlegi, uj, relativ)
        if not self.vezerlo.waitForBackgroundWorkers(30.0):
            raise RuntimeError("A háttérmunka nem állt le")
        self.pihen()
        if not indult:
            if self.irasok:
                raise RuntimeError("Elutasított hívás mégis írt")
            return "elutasit"
        nevek = [self.vezerlo.photos.photos[sor].name for sor in sorok]
        if [nev for nev, _ in self.irasok] != nevek:
            raise RuntimeError(f"Nem minden kép íródott: {self.irasok} vs {nevek}")
        self._kezi_datumokat_ir()
        self.vezerlo._refresh_view()
        self.pihen()
        if self._pillanatkep() != self.kezdeti:
            raise RuntimeError("A mérés megváltoztatta a mintaképtárat")
        return ";".join(f"{sor}={cel.isoformat()}" for sor, (_, cel) in zip(sorok, self.irasok))

    def elonezet(self, sor: int) -> str:
        try:
            adat = self.vezerlo.adjustTimestampPreview(sor)
        except Exception as hiba:  # noqa: BLE001 - a kivétel fajtája a mért érték
            return f"kivetel:{type(hiba).__name__}"
        if adat["thumbnailUrl"] != f"image://thumbs/{self.vezerlo.photos.photos[sor].id}":
            raise RuntimeError(f"Váratlan bélyegképcím: {adat['thumbnailUrl']}")
        return adat["dateTime"]

    def kep_tabla(self) -> str:
        sorok = []
        for sor, foto in enumerate(self.vezerlo.photos.photos):
            felvetel = "-" if foto.taken_at is None else _kodol(foto.taken_at)
            fajlido = datetime.fromtimestamp(foto.sort_mtime_ns / 1_000_000_000).isoformat()
            sorok.append(f"{sor}|{foto.name}|{felvetel}|{fajlido}|{self.elonezet(sor)}")
        return _sorok(sorok)

    def eset_tabla(self) -> str:
        sorok = []
        for nev, kepek, jelenlegi, uj, relativ in ESETEK:
            kijeloltek = sorted(self.sorok(kepek))
            if jelenlegi == "@":
                jelenlegi = self.elonezet(kijeloltek[0])
            mod = "eltolas" if relativ else "azonos"
            eredmeny = self.szamol(kijeloltek, jelenlegi, uj, relativ)
            lista = ",".join(map(str, kijeloltek))
            sorok.append(f"{nev}|{lista}|{_kodol(jelenlegi)}|{_kodol(uj)}|{mod}|{eredmeny}")
        return _sorok(sorok)

    def ures_tabla(self) -> str:
        """A fájlidőre esés üres és hiányzó felvételi időnél, közvetlen `_photo_datetime` hívás."""
        from types import SimpleNamespace

        from picasapy.app.timestamp_controller import _photo_datetime

        ns = self.vezerlo.photos.photos[self.sorszam["e"]].sort_mtime_ns
        fajlido = datetime.fromtimestamp(ns / 1_000_000_000).isoformat()
        sorok = []
        for felvetel in URES_FELVETELEK:
            ertek = _photo_datetime(SimpleNamespace(taken_at=felvetel, sort_mtime_ns=ns))
            mezo = "-" if felvetel is None else _kodol(felvetel)
            sorok.append(f"{mezo}|{fajlido}|{ertek.isoformat()}")
        return _sorok(sorok)

    def alak_tabla(self, alakok: tuple[str, ...]) -> str:
        sor = self.sorszam["a"]
        jelenlegi = self.elonezet(sor)
        sorok = []
        for szoveg in alakok:
            eredmeny = self.szamol([sor], jelenlegi, szoveg, False)
            sorok.append(f"{_kodol(szoveg)}|{eredmeny.removeprefix(f'{sor}=')}")
        return _sorok(sorok)


def _ures_bolyegkep():
    """Egyképpontos bélyegkép: a párbeszéd előnézeti képe itt nem mért elem."""
    from PySide6.QtGui import QImage
    from PySide6.QtQuick import QQuickImageProvider

    class Ures(QQuickImageProvider):
        def __init__(self):
            super().__init__(QQuickImageProvider.ImageType.Image)

        def requestImage(self, _azonosito, _meret, _kert):
            kep = QImage(1, 1, QImage.Format.Format_RGB32)
            kep.fill(0)
            return kep

    return Ures()


class Parbeszed:
    """A valódi `AdjustTimestampDialog.qml` egy saját ablakban."""

    def __init__(self, meres: Meres):
        from PySide6.QtCore import QObject, QUrl
        from PySide6.QtQml import QQmlComponent, QQmlEngine
        from PySide6.QtTest import QTest

        import picasapy.app.application as alkalmazas

        self.m = meres
        self.motor = QQmlEngine()
        self.kepszolgaltato = _ures_bolyegkep()
        self.motor.addImageProvider("thumbs", self.kepszolgaltato)
        self.motor.addImportPath(str(alkalmazas._APP_DIR / "qml"))
        self.motor.rootContext().setContextProperty("controller", meres.vezerlo)
        self.motor.rootContext().setContextProperty("rogzito", meres.rogzito)
        self.komponens = QQmlComponent(self.motor)
        self.komponens.setData(
            b"import QtQuick\nimport QtQuick.Controls\nimport PicasaPy 1.0\n"
            b"Window { visible: true; width: 900; height: 800\n"
            b"    AdjustTimestampDialog { timestampController: rogzito } }\n",
            QUrl(),
        )
        self.ablak = self.komponens.create()
        if self.ablak is None:
            raise RuntimeError(f"A mérőablak nem jött létre: {self.komponens.errors()}")
        if not QTest.qWaitForWindowExposed(self.ablak):
            raise RuntimeError("A mérőablak nem jelent meg")
        self.parbeszed = self.ablak.findChild(QObject, "adjustTimestampDialog")
        if self.parbeszed is None:
            raise RuntimeError("Hiányzik a párbeszéd")

    def lezar(self) -> None:
        self.ablak.close()
        self.ablak.deleteLater()
        self.m.pihen()

    def elem(self, nev: str):
        from PySide6.QtCore import QObject

        talalat = self.ablak.findChild(QObject, nev)
        if talalat is None:
            raise RuntimeError(f"Hiányzik a vezérlőelem: {nev}")
        return talalat

    def ertek(self, nev: str, tulajdonsag: str):
        return self.elem(nev).property(tulajdonsag)

    def kattints(self, elem) -> None:
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtTest import QTest

        self.m.varj(lambda: elem.width() > 0 and elem.height() > 0, elem.objectName())
        pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2)).toPoint()
        QTest.mouseClick(
            self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont
        )
        self.m.pihen()

    def nyisd(self, sorok: list[int]) -> bool:
        from PySide6.QtCore import Q_ARG, QMetaObject, Qt

        QMetaObject.invokeMethod(
            self.parbeszed, "openForRows", Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", sorok),
        )
        self.m.pihen()
        if not self.parbeszed.property("visible"):
            return False
        self.m.varj(lambda: self.parbeszed.property("opened"), "a párbeszéd megnyílása")
        return True

    def zard(self) -> None:
        from PySide6.QtCore import QMetaObject

        QMetaObject.invokeMethod(self.parbeszed, "close")
        self.m.varj(lambda: not self.parbeszed.property("visible"), "a párbeszéd bezárása")

    def cellak(self) -> list:
        racs = self.elem("adjustTimestampMonthGrid")
        return [
            elem for elem in racs.childItems()
            if elem.objectName().startswith("adjustTimestampCalendarDay_")
        ]

    def _naptarban(self, muvelet) -> None:
        naptar = self.elem("adjustTimestampCalendar")
        self.kattints(self.elem("adjustTimestampNewDate"))
        self.m.varj(lambda: naptar.property("opened"), "a naptár megnyílása")
        muvelet()
        if naptar.property("visible"):
            from PySide6.QtCore import QMetaObject

            QMetaObject.invokeMethod(naptar, "close")
        self.m.varj(lambda: not naptar.property("visible"), "a naptár bezárása")

    def _nap(self, datum: str) -> None:
        nev = f"adjustTimestampCalendarDay_{datum}"
        talalt = [elem for elem in self.cellak() if elem.objectName() == nev]
        if len(talalt) != 1:
            raise RuntimeError(f"A naptárban nincs ilyen nap: {datum}")
        self.kattints(talalt[0])

    def _beir(self, szoveg: str) -> None:
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        mezo = self.elem("adjustTimestampTime")
        self.kattints(mezo)
        QTest.keyClick(self.ablak, Qt.Key.Key_A, Qt.KeyboardModifier.ControlModifier)
        for jel in szoveg:
            billentyu = Qt.Key.Key_Colon if jel == ":" else getattr(Qt.Key, f"Key_{jel.upper()}")
            QTest.keyClick(self.ablak, billentyu)
        QTest.keyClick(self.ablak, Qt.Key.Key_Return)
        # a fókusz elvétele a beírást ugyanúgy lezárja, mint a párbeszédben a következő kattintás
        self.elem("adjustTimestampTime").setProperty("focus", False)
        self.m.pihen()

    def lepj(self, lepes: str, sorok: list[int]) -> None:
        from PySide6.QtCore import QMetaObject

        fajta, _, adat = lepes.partition(":")
        if fajta == "honap":
            gomb = "adjustTimestampNextMonth" if adat == "+1" else "adjustTimestampPreviousMonth"
            self._naptarban(lambda: self.kattints(self.elem(gomb)))
        elif fajta == "nap":
            self._naptarban(lambda: self._nap(adat))
        elif fajta == "lep":
            QMetaObject.invokeMethod(
                self.elem("adjustTimestampTime"), "increase" if adat == "+1" else "decrease"
            )
        elif fajta == "ido":
            self._beir(adat)
        elif fajta == "mod":
            nev = "adjustTimestampAbsolute" if adat == "abs" else "adjustTimestampRelative"
            self.kattints(self.elem(nev))
        elif fajta == "elfogad":
            self.m.rogzito.elfogadas = None
            self.kattints(self.elem("adjustTimestampAccept"))
            self.m.varj(lambda: self.m.rogzito.elfogadas is not None, "az elfogadás")
        elif fajta == "ujranyit":
            self.zard()
            if not self.nyisd(sorok):
                raise RuntimeError("Az újranyitás nem sikerült")
        else:
            raise RuntimeError(f"Ismeretlen lépés: {lepes}")
        self.m.pihen()

    def racs(self) -> str:
        """Az első cella dátuma, majd a 42 cella felirata; a tiltott cella `-` jelet kap."""
        cellak = self.cellak()
        if len(cellak) != 42:
            raise RuntimeError(f"A naptár nem 42 cellás: {len(cellak)}")
        elso = cellak[0].objectName().removeprefix("adjustTimestampCalendarDay_")
        feliratok = (
            elem.property("text") + ("" if elem.property("enabled") else "-") for elem in cellak
        )
        return f"{elso} {' '.join(feliratok)}"

    def allapot(self) -> str:
        eltolas = self.ertek("adjustTimestampRelative", "checked")
        if eltolas == self.ertek("adjustTimestampAbsolute", "checked"):
            raise RuntimeError("A két mód nem zárja ki egymást")
        racs = self.elem("adjustTimestampMonthGrid")
        return "|".join((
            self.parbeszed.property("title"),
            self.ertek("adjustTimestampCurrentDateField", "text"),
            self.ertek("adjustTimestampCurrentTimeField", "displayText"),
            self.ertek("adjustTimestampNewDate", "text"),
            self.ertek("adjustTimestampTime", "displayText"),
            "eltolas" if eltolas else "azonos",
            f"{racs.property('year')}-{racs.property('month') + 1}",
            self.racs(),
        ))


def _jelenet_tabla(m: Meres) -> str:
    sorok = []
    for nev, kepek, lepesek in JELENETEK:
        kijeloltek = m.sorok(kepek)
        lista = ",".join(map(str, kijeloltek))
        ablak = Parbeszed(m)
        try:
            m.rogzito.elfogadas = None
            if not ablak.nyisd(kijeloltek):
                sorok.append(f"{nev}|{lista}|{lepesek}|nem nyilik")
                continue
            allapot = ablak.allapot()
            for lepes in lepesek.split():
                if lepes == "elfogad":
                    allapot = ablak.allapot()
                ablak.lepj(lepes, kijeloltek)
                if lepes != "elfogad":
                    allapot = ablak.allapot()
            sorok.append(f"{nev}|{lista}|{lepesek}|{allapot}|{m.rogzito.elfogadas or '-'}")
        finally:
            ablak.lezar()
    return _sorok(sorok)


def _felirat_tabla(m: Meres) -> str:
    sorok = []
    for kulcs, kepek in (("cim_egy", "a"), ("cim_ketto", "ab"), ("cim_tizenegy", "abcdefghijk")):
        ablak = Parbeszed(m)
        try:
            if not ablak.nyisd(m.sorok(kepek)):
                raise RuntimeError(f"Nem nyílt meg: {kulcs}")
            sorok.append(f"{kulcs}|{len(kepek)}|{ablak.parbeszed.property('title')}")
            if kulcs == "cim_egy":
                for mod, nev in (
                    ("eltolas", "adjustTimestampRelative"),
                    ("azonos", "adjustTimestampAbsolute"),
                ):
                    sorok.append(f"{mod}|-|{ablak.ertek(nev, 'text')}")
        finally:
            ablak.lezar()
    return _sorok(sorok)


def _mer(picasapy: Path, gyoker: Path) -> dict[str, str]:
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtCore import QLocale

    QLocale.setDefault(QLocale.c())
    m = Meres(picasapy, gyoker)
    try:
        return {
            "PICASAPY_KEPEK": m.kep_tabla(),
            "PICASAPY_URES_FELVETEL": m.ures_tabla(),
            "PICASAPY_ESETEK": m.eset_tabla(),
            "PICASAPY_ALAKOK": m.alak_tabla(ALAKOK),
            "PICASAPY_ELTERO_ALAKOK": m.alak_tabla(ELTERO_ALAKOK),
            "PICASAPY_PARBESZED": _jelenet_tabla(m),
            "PICASAPY_FELIRATOK": _felirat_tabla(m),
        }
    finally:
        m.vezerlo.shutdown()
        if not m.vezerlo.waitForBackgroundWorkers(30.0):
            raise RuntimeError("A háttérmunka nem állt le")


def _rust_blokk(tablak: dict[str, str]) -> str:
    return "".join(
        f'const {nev}: &str = r###"{tabla}"###;\n' for nev, tabla in tablak.items()
    )


def _felosztas(forras: str) -> tuple[str, str, str]:
    elo, kezdet, maradek = forras.partition(_KEZDET)
    blokk, veg, utan = maradek.partition(_VEG)
    if not kezdet or not veg:
        raise RuntimeError(f"A Rust tesztben nincsenek meg a jelölősorok: {_TESZT}")
    return elo + kezdet, blokk, veg + utan


def main() -> int:
    elemzo = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    elemzo.add_argument("--check", action="store_true", help="csak összevetés")
    kapcsolok = elemzo.parse_args()
    gyoker_ertek = os.environ.get("PICASAPY_ROOT")
    if not gyoker_ertek:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    picasapy = Path(gyoker_ertek).resolve()
    for ut in _FORRASOK:
        print(f"{ut}: sha256 {hashlib.sha256((picasapy / ut).read_bytes()).hexdigest()}")
    os.environ["TZ"] = _IDOZONA
    time.tzset()
    _IDEIGLENES.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="idobelyeg-meres-", dir=_IDEIGLENES) as mappa:
        ideiglenes = Path(mappa)
        # a mérés ne olvassa és ne írja a felhasználó beállításait
        for valtozo in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
            os.environ[valtozo] = str(ideiglenes / valtozo.lower())
        os.environ["QT_QPA_PLATFORM"] = "offscreen"
        tablak = _mer(picasapy, ideiglenes)
    elo, regi, utan = _felosztas(_TESZT.read_text(encoding="utf-8"))
    uj = _rust_blokk(tablak)
    sorszam = {nev: tabla.count("\n") for nev, tabla in tablak.items()}
    print(f"Mért sorok: {sorszam}")
    if not kapcsolok.check:
        _TESZT.write_text(elo + uj + utan, encoding="utf-8")
        print(f"Kiírva: {_TESZT}")
        return 0
    if regi == uj:
        print("A PicasaPy-mérés egyezik a Rust teszt tábláival.")
        return 0
    elteres = difflib.unified_diff(regi.splitlines(), uj.splitlines(), "teszt", "mérés", lineterm="")
    print("\n".join(elteres), file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
