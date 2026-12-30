#!/usr/bin/env python3
"""A #1206 mérése: az Import a Picasából ablak a futó PicasaPy-ban, magyar felirattal.

Négy állapot képe és az elemek geometriája, a program saját betűkészletével (`_install_ui_font`):
enélkül a Qt alapértelmezett, 16 képpontos betűje rajzolna, ami a korábbi, hibás mérce volt.
Az átvételt egy álvezérlő játssza el, az ablak a PicasaPy saját QML-je.

Futtatás (a repó gyökeréből):

  <venv>/bin/python -B crates/pr-app/tests/picasa_adatimport_kep_picasapy_1206.py \\
      --picasapy <PicasaPy-forrás> \\
      --kimenet crates/pr-app/referencia/picasapy-atvetel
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
    """A `picasaImportController` helyén áll: csak a jelzéseit adja."""

    importFinished = Signal(int, int, int, int, int, int, int)
    importFailed = Signal(str)
    noInstallationFound = Signal()
    runningChanged = Signal()

    def __init__(self):
        super().__init__()
        self._fut = False

    running = Property(bool, lambda self: self._fut, notify=runningChanged)

    def indul(self):
        self._fut = True
        self.runningChanged.emit()

    @Slot(result=str)
    def detectedDataFolder(self):
        return "/minta/Google/Picasa2/db3"


def leiras(elem, sorok, melyseg=0):
    if not elem.isVisible():
        return
    if elem.property("text") or elem.objectName():
        hely, szin = elem.mapToScene(elem.boundingRect().topLeft()), elem.property("color")
        sorok.append(
            f"{' ' * melyseg} {elem.objectName()} {hely.x():.2f} {hely.y():.2f} "
            f"{elem.width():.2f} {elem.height():.2f} {elem.property('text')!r} "
            f"{szin.name() if hasattr(szin, 'name') else ''}"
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
    sorok = [f"font {app.font().family()} {app.font().pointSize()} pont"]
    allapotok = {
        "": lambda vezerlo: None,
        "-kesz": lambda vezerlo: vezerlo.importFinished.emit(3, 12, 4, 2, 5, 1, 0),
        "-hiba": lambda vezerlo: vezerlo.importFailed.emit("próbahiba"),
        "-fut": lambda vezerlo: vezerlo.indul(),
    }
    for nev, lepes in allapotok.items():
        vezerlo = Vezerlo()
        motor = QQmlApplicationEngine()
        motor.addImportPath(str(qml))
        motor.rootContext().setContextProperty("picasaImportController", vezerlo)
        elem = QQmlComponent(
            motor, QUrl.fromLocalFile(str(qml / "PicasaPy/PicasaDataImportDialog.qml"))
        )
        ablak = elem.create()
        if ablak is None:
            sys.exit(elem.errorString())
        ablak.open()
        for _ in range(20):
            app.processEvents()
        lepes(vezerlo)
        for _ in range(20):
            app.processEvents()
        kep = ablak.grabWindow()
        kep.save(str(kapcsolo.kimenet / f"picasapy-data{nev}.png"))
        sorok.append(f"## data{nev} {kep.width()}x{kep.height()} {ablak.title()}")
        leiras(ablak.contentItem(), sorok)
    (kapcsolo.kimenet / "picasapy-data-geometria.txt").write_text(
        "\n".join(sorok) + "\n", encoding="utf-8"
    )


if __name__ == "__main__":
    main()
