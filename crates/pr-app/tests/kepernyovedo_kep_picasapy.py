#!/usr/bin/env python3
"""A #996 mérése: a Képernyővédő ablaka a futó PicasaPy-ban, magyar felirattal.

Három állapot képe és az elemek geometriája (üres lista, mappás lista, albumos lista), valamint
a billentyűzetes kezelés mért sorrendje. A vezérlőt egy álvezérlő adja, az ablak a PicasaPy saját
QML-je.

Futtatás (a repó gyökeréből):

  <venv>/bin/python -B crates/pr-app/tests/kepernyovedo_kep_picasapy.py \\
      --picasapy <PicasaPy-forrás> \\
      --kimenet crates/pr-app/referencia/picasapy-kepernyovedo
"""

import argparse
import os
import signal
import sys
from pathlib import Path

signal.alarm(300)

os.environ.update(
    QT_QPA_PLATFORM="offscreen",
    QT_QUICK_BACKEND="software",
    QT_QUICK_CONTROLS_STYLE="PicasaStyle",
    QT_QUICK_CONTROLS_FALLBACK_STYLE="Fusion",
    QML_DISABLE_DISK_CACHE="1",
)

from PySide6.QtCore import (  # noqa: E402
    Property,
    QObject,
    QPoint,
    Qt,
    QUrl,
    Signal,
    Slot,
)
from PySide6.QtGui import QGuiApplication  # noqa: E402
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent  # noqa: E402
from PySide6.QtTest import QTest  # noqa: E402

GAZDA = """
import QtQuick
import QtQuick.Controls
import "PicasaPy"
ApplicationWindow {
    id: ablak
    width: 1000; height: 680; visible: true
    property alias parbeszed: parbeszed
    property int elonezet: 0
    ScreensaverDialog { id: parbeszed; saverController: alvezerlo; onPreviewRequested: ablak.elonezet += 1 }
}
"""


def forras(kulcs, fajta, nev, darab, valasztott):
    return {"key": kulcs, "kind": fajta, "name": nev, "count": darab, "selected": valasztott}


MAPPAK = [
    forras("folder:/tmp/meres/egy", "folder", "egy", 4, True),
    forras("folder:/tmp/meres/ketto", "folder", "ketto", 2, True),
]
ALBUMOS = MAPPAK + [
    forras("album:a1", "album", "Nyaralás", 3, False),
    forras("album:a2", "album", "Családi képek", 5, True),
    forras("photos:selected", "photos", "", 2, False),
]
HOSSZU = [forras(f"folder:/tmp/meres/{i}", "folder", f"mappa {i}", i + 1, i % 2 == 0) for i in range(14)]
ALLAPOTOK = {"ures": [], "mappak": MAPPAK, "albumos": ALBUMOS, "hosszu": HOSSZU}


class Vezerlo(QObject):
    valtozott = Signal()

    def __init__(self, sorok):
        super().__init__()
        self._sorok = sorok
        self.hivasok = []

    screensaverSources = Property("QVariantList", lambda s: s._sorok, notify=valtozott)
    screensaverEffect = Property(str, lambda s: "dissolve", notify=valtozott)
    screensaverSeconds = Property(int, lambda s: 3, notify=valtozott)
    screensaverShowCaptions = Property(bool, lambda s: True, notify=valtozott)
    screensaverIdleSupported = Property(bool, lambda s: False, notify=valtozott)
    screensaverIdleEnabled = Property(bool, lambda s: False, notify=valtozott)
    screensaverIdleAutostart = Property(bool, lambda s: True, notify=valtozott)
    screensaverIdleReason = Property(str, lambda s: "desktop", notify=valtozott)
    screensaverIdleDesktop = Property(str, lambda s: "GNOME", notify=valtozott)
    screensaverIdleMinutes = Property(int, lambda s: 10, notify=valtozott)

    @Slot()
    def refreshScreensaverIdle(self):
        self.valtozott.emit()

    @Slot(str, bool)
    def setScreensaverSource(self, kulcs, valasztott):
        self.hivasok.append(("forras", kulcs, valasztott))

    @Slot(str)
    def setScreensaverEffect(self, kulcs):
        self.hivasok.append(("hatas", kulcs))

    @Slot(int)
    def setScreensaverSeconds(self, mp):
        self.hivasok.append(("masodperc", mp))

    @Slot(bool)
    def setScreensaverShowCaptions(self, be):
        self.hivasok.append(("felirat", be))


def leiras(elem, sorok, melyseg=0):
    if not elem.isVisible():
        return
    osztaly = elem.metaObject().className()
    if elem.property("text") is not None or elem.objectName() or "Button" in osztaly:
        hely = elem.mapToScene(elem.boundingRect().topLeft())
        betu = elem.property("font")
        sorok.append(
            f"{' ' * melyseg}{osztaly[:28]} {elem.objectName()} "
            f"{round(hely.x(), 2)} {round(hely.y(), 2)} {round(elem.width(), 2)} "
            f"{round(elem.height(), 2)} {elem.property('text')!r}"
            + (f" {betu.family()} {betu.pixelSize()}" if betu is not None else "")
        )
    for gyerek in elem.childItems():
        leiras(gyerek, sorok, melyseg + 1)


def pump(app, db=30):
    for _ in range(db):
        app.processEvents()
        QTest.qWait(3)


ELOK = []


def nyit(app, motor, qml, sorok):
    vezerlo = Vezerlo(sorok)
    motor.rootContext().setContextProperty("alvezerlo", vezerlo)
    komponens = QQmlComponent(motor)
    komponens.setData(GAZDA.encode(), QUrl.fromLocalFile(str(qml / "gazda.qml")))
    ablak = komponens.create()
    ELOK.extend([komponens, vezerlo, ablak])
    if ablak is None:
        sys.exit(komponens.errorString())
    pump(app)
    parbeszed = ablak.findChild(QObject, "screensaverDialog")
    parbeszed.open()
    pump(app)
    return ablak, parbeszed, vezerlo


def fokusz(ablak):
    elem = ablak.activeFocusItem()
    if elem is None:
        return "-"
    nev = elem.objectName()
    szulo = elem
    while not nev and szulo.parentItem() is not None:
        szulo = szulo.parentItem()
        nev = szulo.objectName()
    return f"{elem.metaObject().className().split('_')[0]}:{nev}:{elem.property('text')!r}"


def billentyuk(app, motor, qml, sorok):
    ablak, parbeszed, vezerlo = nyit(app, motor, qml, ALBUMOS)
    sorok.append(f"## billentyuk nyitva fokusz={fokusz(ablak)}")
    for i in range(14):
        QTest.keyClick(ablak, Qt.Key.Key_Tab)
        pump(app, 5)
        sorok.append(f"tab {i + 1}: {fokusz(ablak)}")
    for nev in ("Space", "Down", "Right", "Up", "Left", "Return"):
        ablak2, parbeszed2, vezerlo2 = nyit(app, motor, qml, ALBUMOS)
        for tabok in range(1, 12):
            QTest.keyClick(ablak2, Qt.Key.Key_Tab)
            pump(app, 3)
            elott = fokusz(ablak2)
            hivas = len(vezerlo2.hivasok)
            QTest.keyClick(ablak2, getattr(Qt.Key, f"Key_{nev}"))
            pump(app, 5)
            sorok.append(
                f"{nev} a {tabok}. tabon ({elott}): hivas={vezerlo2.hivasok[hivas:]} "
                f"nyitva={parbeszed2.property('visible')} elonezet={ablak2.property('elonezet')}"
            )
            if not parbeszed2.property("visible"):
                break
            if nev == "Space":
                # a lenyíló a szóközre kinyílik: bezárjuk
                QTest.keyClick(ablak2, Qt.Key.Key_Escape)
                pump(app, 5)
                if not parbeszed2.property("visible"):
                    parbeszed2.open()
                    pump(app, 5)
        ablak2.close()
    ablak3, parbeszed3, _ = nyit(app, motor, qml, ALBUMOS)
    QTest.keyClick(ablak3, Qt.Key.Key_Return)
    pump(app, 5)
    sorok.append(f"Return fokusz nelkul: nyitva={parbeszed3.property('visible')}")


def tabbal(app, motor, qml, lepes, sorok_lista=ALBUMOS):
    ablak, parbeszed, vezerlo = nyit(app, motor, qml, sorok_lista)
    for _ in range(lepes):
        QTest.keyClick(ablak, Qt.Key.Key_Tab)
        pump(app, 3)
    return ablak, parbeszed, vezerlo


def tovabbi_meresek(app, motor, qml, sorok, kimenet):
    for lepes in range(0, 12):
        ablak, parbeszed, vezerlo = tabbal(app, motor, qml, lepes)
        elott = fokusz(ablak)
        QTest.keyClick(ablak, Qt.Key.Key_Space)
        pump(app, 8)
        sorok.append(
            f"Space tab={lepes} ({elott}): hivas={vezerlo.hivasok} "
            f"nyitva={parbeszed.property('visible')} elonezet={ablak.property('elonezet')} "
            f"utana={fokusz(ablak)}"
        )
        ablak.close()
    ablak, parbeszed, _ = tabbal(app, motor, qml, 0)
    for i in range(5):
        QTest.keyClick(ablak, Qt.Key.Key_Backtab, Qt.KeyboardModifier.ShiftModifier)
        pump(app, 3)
        sorok.append(f"shift-tab {i + 1}: {fokusz(ablak)}")
    ablak.close()
    # a fókuszgyűrűk képe (egy-egy a vezérlőfajtákra)
    for nev, lepes in (("fokusz-ok", 0), ("fokusz-jelolo", 2), ("fokusz-hatas", 7),
                       ("fokusz-csuszka", 8), ("fokusz-elonezet", 10)):
        ablak, parbeszed, _ = tabbal(app, motor, qml, lepes)
        hatter = parbeszed.property("background")
        sarok = hatter.mapToScene(hatter.boundingRect().topLeft())
        ablak.grabWindow().copy(
            round(sarok.x()), round(sarok.y()), round(hatter.width()), round(hatter.height())
        ).save(str(kimenet / f"{nev}.png"))
        ablak.close()
    ablak, parbeszed, vezerlo = tabbal(app, motor, qml, 7)
    QTest.keyClick(ablak, Qt.Key.Key_Space)
    pump(app, 20)
    ablak.grabWindow().save(str(kimenet / "lenyilo.png"))
    for billentyu in ("Down", "Down", "Return"):
        QTest.keyClick(ablak, getattr(Qt.Key, f"Key_{billentyu}"))
        pump(app, 8)
    sorok.append(f"lenyiloban Down Down Return: hivas={vezerlo.hivasok}")
    ablak.close()


def gordito_meres(app, motor, qml, sorok, kimenet):
    ablak, parbeszed, _ = nyit(app, motor, qml, HOSSZU)
    lista = ablak.findChild(QObject, "screensaverSourceList")
    hely = lista.mapToScene(lista.boundingRect().topRight())
    pont = QPoint(int(hely.x()) - 4, int(hely.y()) + 20)
    QTest.mouseMove(ablak, pont)
    pump(app, 30)
    hatter = parbeszed.property("background")
    sarok = hatter.mapToScene(hatter.boundingRect().topLeft())

    def kivag(nev):
        ablak.grabWindow().copy(
            round(sarok.x()), round(sarok.y()), round(hatter.width()), round(hatter.height())
        ).save(str(kimenet / f"{nev}.png"))

    kivag("gordito-ramutatva")
    flick = lista.property("contentItem")
    sorok.append(f"gordito lista x={hely.x() - 488} y={hely.y()} contentY={flick.property('contentY')}")
    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    for lepes in range(1, 11):
        QTest.mouseMove(ablak, pont + QPoint(0, 5 * lepes))
        pump(app, 2)
    sorok.append(f"gordito huzas 50 kepponttal: contentY={flick.property('contentY')}")
    kivag("gordito-huzva")
    QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont + QPoint(0, 50))
    pump(app, 5)
    ablak.close()
    ablak, parbeszed, _ = nyit(app, motor, qml, HOSSZU)
    lista = ablak.findChild(QObject, "screensaverSourceList")
    flick = lista.property("contentItem")
    for i in range(10):
        QTest.keyClick(ablak, Qt.Key.Key_Tab)
        pump(app, 3)
        sorok.append(f"gordito tab {i + 1}: {fokusz(ablak)} contentY={flick.property('contentY')}")
    ablak.close()


def main():
    kapcsolok = argparse.ArgumentParser(description=__doc__)
    kapcsolok.add_argument("--picasapy", required=True, type=Path)
    kapcsolok.add_argument("--kimenet", required=True, type=Path)
    kapcsolo = kapcsolok.parse_args()
    forras_utja = kapcsolo.picasapy / "src"
    sys.path.insert(0, str(forras_utja))
    from picasapy.app import application_platform

    app = QGuiApplication([])
    application_platform._install_ui_font(app)
    from picasapy.app import application_services

    if application_services._install_translator(app, "hu") is None:
        sys.exit("a magyar fordítás nem tölthető be")
    qml = forras_utja / "picasapy/app/qml"
    kapcsolo.kimenet.mkdir(parents=True, exist_ok=True)
    sorok = [f"font {app.font().family()} {app.font().pixelSize()} {app.font().pointSize()}"]
    motor = QQmlApplicationEngine()
    motor.addImportPath(str(qml))
    for nev, lista in ALLAPOTOK.items():
        ablak, parbeszed, _ = nyit(app, motor, qml, lista)
        hatter = parbeszed.property("background")
        sarok = hatter.mapToScene(hatter.boundingRect().topLeft())
        x, y = round(sarok.x()), round(sarok.y())
        sz, m = round(hatter.width()), round(hatter.height())
        kep = ablak.grabWindow()
        kep.copy(x, y, sz, m).save(str(kapcsolo.kimenet / f"{nev}.png"))
        sorok.append(f"## {nev} parbeszed x={x} y={y} sz={sz} m={m}")
        leiras(ablak.contentItem(), sorok)
        print(f"{nev}: {x} {y} {sz}x{m}", flush=True)
        ablak.close()
    billentyuk(app, motor, qml, sorok)
    tovabbi_meresek(app, motor, qml, sorok, kapcsolo.kimenet)
    gordito_meres(app, motor, qml, sorok, kapcsolo.kimenet)
    (kapcsolo.kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("kész", flush=True)
    os._exit(0)


if __name__ == "__main__":
    main()
