#!/usr/bin/env python3
"""A #994 mérése: az adatbázis tömörítésének ablaka a futó PicasaPy-ban, magyar felirattal.

Öt állapot képe és az elemek geometriája: tomor (nincs teendő), fut, kesz, megszakitva, hiba.
A tömörítést egy álvezérlő játssza el, az ablak a PicasaPy saját QML-je.

Futtatás (a repó gyökeréből):

  <venv>/bin/python -B crates/pr-app/tests/tomorites_kep_picasapy_994.py \\
      --picasapy <PicasaPy-forrás> \\
      --kimenet crates/pr-app/referencia/picasapy-tomorites-994
"""

import argparse
import os
import sys
from pathlib import Path

os.environ.update(
    QT_QPA_PLATFORM="offscreen",
    QT_QUICK_BACKEND="software",
    QT_QUICK_CONTROLS_STYLE="PicasaStyle",
    QT_QUICK_CONTROLS_FALLBACK_STYLE="Fusion",
    QML_DISABLE_DISK_CACHE="1",
)

from PySide6.QtCore import Property, QObject, QTranslator, QUrl, Signal, Slot  # noqa: E402
from PySide6.QtGui import QGuiApplication  # noqa: E402
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent  # noqa: E402


class Vezerlo(QObject):
    """A `compactController` helyén áll: nem tömörít, csak az állapotát váltja."""

    compactFinished = Signal(int)
    compactFailed = Signal(str)
    compactCancelled = Signal()
    runningChanged = Signal()

    def __init__(self, erdemes):
        super().__init__()
        self._fut = False
        self._erdemes = erdemes

    running = Property(bool, lambda self: self._fut, notify=runningChanged)

    def all_be(self, fut):
        self._fut = fut
        self.runningChanged.emit()

    @Slot(result=bool)
    def isWorthCompacting(self):
        return self._erdemes

    @Slot()
    def startCompact(self):
        self.all_be(True)

    @Slot()
    def cancelCompact(self):
        self.all_be(False)
        self.compactCancelled.emit()


def leiras(elem, sorok, melyseg=0):
    if not elem.isVisible():
        return
    if elem.property("text") or elem.objectName():
        hely = elem.mapToScene(elem.boundingRect().topLeft())
        betu, szin = elem.property("font"), elem.property("color")
        sorok.append(
            f"{' ' * melyseg} {elem.metaObject().className()[:22]} {elem.objectName()} "
            f"{round(hely.x(), 2)} {round(hely.y(), 2)} {round(elem.width(), 2)} "
            f"{round(elem.height(), 2)} {elem.property('text')!r} "
            f"{betu.family() + ' ' + str(betu.pixelSize()) if betu else ''} "
            f"{szin.name() if szin else ''}"
        )
    for gyerek in elem.childItems():
        leiras(gyerek, sorok, melyseg + 1)


def main():
    kapcsolok = argparse.ArgumentParser(description=__doc__)
    kapcsolok.add_argument("--picasapy", required=True, type=Path)
    kapcsolok.add_argument("--kimenet", required=True, type=Path)
    kapcsolo = kapcsolok.parse_args()
    forras = kapcsolo.picasapy / "src"
    sys.path.insert(0, str(forras))
    from picasapy.app import application_platform

    app = QGuiApplication([])
    application_platform._install_ui_font(app)
    fordito = QTranslator()
    if not fordito.load(str(forras / "picasapy/app/i18n/picasapy_hu.qm")):
        sys.exit("a magyar fordítás nem tölthető be")
    app.installTranslator(fordito)
    qml = forras / "picasapy/app/qml"
    kapcsolo.kimenet.mkdir(parents=True, exist_ok=True)
    sorok = [f"font {app.font().family()} {app.font().pixelSize()} {app.font().pointSize()}"]
    for nev in ("tomor", "fut", "kesz", "megszakitva", "hiba"):
        vezerlo = Vezerlo(nev != "tomor")
        motor = QQmlApplicationEngine()
        motor.addImportPath(str(qml))
        motor.rootContext().setContextProperty("compactController", vezerlo)
        elem = QQmlComponent(
            motor, QUrl.fromLocalFile(str(qml / "PicasaPy/CompactDatabaseDialog.qml"))
        )
        ablak = elem.create()
        if ablak is None:
            sys.exit(elem.errorString())
        ablak.open()
        for _ in range(20):
            app.processEvents()
        if nev == "kesz":
            vezerlo.all_be(False)
            vezerlo.compactFinished.emit(1)
        elif nev == "megszakitva":
            vezerlo.cancelCompact()
        elif nev == "hiba":
            vezerlo.all_be(False)
            vezerlo.compactFailed.emit("próbahiba")
        for _ in range(20):
            app.processEvents()
        kep = ablak.grabWindow()
        kep.save(str(kapcsolo.kimenet / f"{nev}.png"))
        sorok.append(f"## {nev} {kep.width()} {kep.height()} {ablak.title()}")
        leiras(ablak.contentItem(), sorok)
    (kapcsolo.kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
