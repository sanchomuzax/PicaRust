"""A gyorscímke-mérés futtatókörnyezete (#331).

A PicasaPy valódi `AppController`-ét és a két valódi QML-párbeszédet adja képernyő nélkül:
a mintakönyvtár valódi fájlokból, a PicasaPy saját szinkronjával kerül az indexbe, a gombokat
valódi egérkattintás nyomja meg. Minden írás a hívó ideiglenes mappájába megy.
"""

from __future__ import annotations

import contextlib
import os
import sys
import time
from collections.abc import Callable, Iterator
from pathlib import Path
from typing import Any

sys.dont_write_bytecode = True

KEPMERET = (40, 30)
VARAKOZAS_MP = 10.0
BEALLITAS_KULCSOK = {
    "mezok": "quickTags/labels",
    "foglalas": "quickTags/reserveRecentForTop2",
    "legutobbi": "quickTags/recentKeywords",
    "regi": "quickTags/autoFillFrequent",
}

ABLAK_QML = """import QtQuick
import QtQuick.Controls
import PicasaPy 1.0
ApplicationWindow {
    id: ablak
    width: 900
    height: 700
    visible: true
    QuickTagsConfigDialog { objectName: "quickTagsConfigDialog"; id: beallito }
    KeywordsDialog { id: cimkelista; controller: mertVezerlo }
    function nyisdBeallitot() { beallito.open() }
    function okGomb() { return beallito.standardButton(Dialog.Ok) }
    function megseGomb() { return beallito.standardButton(Dialog.Cancel) }
    function nyisdCimkelistat(sorok) {
        cimkelista.openFor(sorok, sorok.length > 0 ? sorok[0] : -1, {"name": "proba.jpg"})
    }
}
"""


def kornyezetet_keszit(ide: Path) -> None:
    """A felhasználói mappák helyett az ideiglenes mappát adja; a PySide6 előtt hívandó."""
    for nev in ("HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME"):
        mappa = ide / nev.lower()
        mappa.mkdir()
        os.environ[nev] = str(mappa)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"


def qt_alkalmazas(picasapy: Path) -> Any:
    """A kért PicasaPy-fát teszi importálhatóvá, és Qt-alkalmazást ad."""
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtGui import QGuiApplication

    import picasapy as csomag

    if not Path(csomag.__file__).resolve().is_relative_to(picasapy):
        raise RuntimeError(f"Nem a kért PicasaPy-fa töltődött be: {csomag.__file__}")
    return QGuiApplication.instance() or QGuiApplication([])


def feldolgoz() -> None:
    from PySide6.QtCore import QCoreApplication
    from PySide6.QtTest import QTest

    QCoreApplication.processEvents()
    QTest.qWait(1)
    QCoreApplication.processEvents()


def var(feltetel: Callable[[], bool], mit: str) -> None:
    hatarido = time.monotonic() + VARAKOZAS_MP
    while not feltetel():
        if time.monotonic() > hatarido:
            raise RuntimeError(f"Időtúllépés: {mit}")
        feldolgoz()


def _kepet_ir(ut: Path, cimkek: list[str]) -> None:
    from PIL import Image

    from picasapy.metadata.iptc_writer import write_iptc_keywords

    Image.new("RGB", KEPMERET, "gray").save(ut)
    if cimkek and not write_iptc_keywords(ut, tuple(cimkek)):
        raise RuntimeError(f"Nem írhatók IPTC-kulcsszavak: {ut.name}")


def konyvtarat_epit(gyoker: Path, kepek: tuple[tuple[str, Any], ...]) -> Path:
    """`kepek`: (relatív út, címkék). Lista: JPEG IPTC-kulcsszavakkal; szöveg: nem olvasható
    RAW-fájl, amelynek nyers `keywords=` értéke a `.picasa.ini`-be kerül."""
    konyvtar = gyoker / "kepek"
    konyvtar.mkdir()
    ini: dict[Path, list[str]] = {}
    for relativ, cimkek in kepek:
        ut = konyvtar / relativ
        ut.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(cimkek, str):
            ut.write_bytes(b"nem olvashato nyers fajl")
            ini.setdefault(ut.parent, []).append(f"[{ut.name}]\nkeywords={cimkek}\n")
        else:
            _kepet_ir(ut, list(cimkek))
    for mappa, szakaszok in ini.items():
        (mappa / ".picasa.ini").write_text("".join(szakaszok), encoding="utf-8")
    return konyvtar


def _beallitast_ir(ut: Path, tarolt: dict[str, Any]) -> Any:
    """A mintabeállítást lemezre írja, és friss `QSettings`-szel olvassa vissza."""
    from PySide6.QtCore import QSettings

    elozetes = QSettings(str(ut), QSettings.Format.IniFormat)
    # A kis mintaképek is jelenjenek meg a rácsban.
    elozetes.setValue("view/showOnlyBigImages", False)
    for nev, ertek in tarolt.items():
        if ertek is not None:
            elozetes.setValue(BEALLITAS_KULCSOK[nev], ertek)
    elozetes.sync()
    del elozetes
    return QSettings(str(ut), QSettings.Format.IniFormat)


@contextlib.contextmanager
def vezerlo(
    ide: Path, kepek: tuple[tuple[str, Any], ...], tarolt: dict[str, Any]
) -> Iterator[Any]:
    """Valódi `AppController` friss könyvtárral, indexszel és beállítással."""
    from picasapy.app.controller import AppController
    from picasapy.app.thumbnail_provider import ThumbnailProvider
    from picasapy.index import open_index, sync_tree
    from picasapy.thumbs import ThumbnailCache

    konyvtar = konyvtarat_epit(ide, kepek)
    index = ide / "index.db"
    with open_index(index) as conn:
        sync_tree(conn, konyvtar)
    beallitas = _beallitast_ir(ide / "beallitas.ini", tarolt)
    bolyeg = ThumbnailProvider(ThumbnailCache(ide / "belyegek", size=32))
    ctl = AppController(index, (str(konyvtar),), bolyeg, settings=beallitas)
    ctl._reload()
    feldolgoz()
    try:
        yield ctl
    finally:
        feldolgoz()
        # A törölt vezérlőre még jelző háttérszál zajos hibát írna a futás végén.
        if not ctl.waitForBackgroundWorkers(VARAKOZAS_MP):
            raise RuntimeError("Nem állt le minden háttérszál")
        feldolgoz()
        ctl.deleteLater()
        feldolgoz()


def konyvtar_cimkei(ctl: Any) -> list[list[str]]:
    """A teljes könyvtár képenkénti címkéi a PicasaPy `all_photos` sorrendjében, nyersen."""
    from picasapy.index import all_photos, open_index

    with open_index(ctl._db_path) as conn:
        return [nyers_cimkek(rekord.keywords) for rekord in all_photos(conn)]


def nyers_cimkek(ertek: str | None) -> list[str]:
    return ertek.split(",") if ertek else []


class Ablak:
    """A két párbeszédet gazdaként tartalmazó ablak, valódi kattintásokkal."""

    def __init__(self, picasapy: Path, ctl: Any) -> None:
        from PySide6.QtCore import QUrl
        from PySide6.QtQml import QQmlComponent, QQmlEngine

        qml = picasapy / "src/picasapy/app/qml"
        self.motor = QQmlEngine()
        self.motor.addImportPath(str(qml))
        gyoker = self.motor.rootContext()
        gyoker.setContextProperty("controller", ctl)
        gyoker.setContextProperty("mertVezerlo", ctl)
        self.komponens = QQmlComponent(self.motor)
        self.komponens.setData(ABLAK_QML.encode("utf-8"), QUrl())
        hibak = "; ".join(hiba.toString() for hiba in self.komponens.errors())
        self.ablak = None if self.komponens.isError() else self.komponens.create()
        if self.ablak is None:
            raise RuntimeError(f"A próbaablak nem hozható létre: {hibak}")
        var(self.ablak.isExposed, "az ablak megjelenése")

    def bezar(self) -> None:
        self.ablak.close()
        self.ablak.deleteLater()
        feldolgoz()
        self.motor.deleteLater()
        feldolgoz()

    def hiv(self, kifejezes: str) -> Any:
        from PySide6.QtQml import QQmlExpression

        kif = QQmlExpression(self.motor.rootContext(), self.ablak, kifejezes)
        ertek, _ = kif.evaluate()
        if kif.hasError():
            raise RuntimeError(f"QML-hiba: {kifejezes}: {kif.error().toString()}")
        feldolgoz()
        return ertek

    def elem(self, nev: str) -> Any:
        """Név szerinti elem a kirajzolt fában, ennek híján az objektumfában."""
        from PySide6.QtCore import QObject

        talalat = self._lathato(self.ablak.contentItem(), nev)
        talalat = talalat or self.ablak.findChild(QObject, nev)
        if talalat is None:
            raise RuntimeError(f"Nincs ilyen elem: {nev}")
        return talalat

    def van_elem(self, nev: str) -> bool:
        return self._lathato(self.ablak.contentItem(), nev) is not None

    def _lathato(self, gyoker: Any, nev: str) -> Any:
        for gyerek in gyoker.childItems():
            if gyerek.objectName() == nev:
                return gyerek
            talalat = self._lathato(gyerek, nev)
            if talalat is not None:
                return talalat
        return None

    def kattint(self, elem: Any) -> None:
        """Valódi bal kattintás az elem közepén; a letiltott elem nem reagál."""
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        var(lambda: elem.width() > 0 and elem.height() > 0, "kirajzolt kattintási cél")
        feldolgoz()
        pont = elem.mapToScene(elem.boundingRect().center()).toPoint()
        QTest.mouseClick(
            self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont
        )
        feldolgoz()

    def billentyu(self, elem: Any, jel: Any) -> None:
        from PySide6.QtTest import QTest

        elem.forceActiveFocus()
        feldolgoz()
        QTest.keyClick(self.ablak, jel)
        feldolgoz()
