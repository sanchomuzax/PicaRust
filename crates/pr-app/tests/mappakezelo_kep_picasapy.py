"""A #360 Mappakezelő PicasaPy-oldali offscreen képkészítője.

A PicasaPy `FolderManagerDialog.qml` ablakát (550x450) magyar felülettel, rögzített
állapotban rajzolja ki: egy gyökérsor (`keptar`) és egy figyelt mappa (`figyelt`). Két képet
készít, mert a fa és a figyelt lista kijelölése kizárja egymást (picasa-mappakezelo.md 14.4):
`fa` (a fa sora kijelölve) és `lista` (a figyelt lista sora kijelölve). A PicasaPy QML ugyanazt
az útvonalat mindkét oldalon kiemelné, ezért a két állapot útvonala különbözik, és a kép
egyik állapotban sem ütközik a specifikációval. A lemezhez nem nyúl; ugyanezeket az
állapotokat a `mappakezelo_kepernyokep_tesztek.rs` állítja be a PicaRust oldalán.

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python \
        crates/pr-app/tests/mappakezelo_kep_picasapy.py \
        --picasapy /ut/a/picasapy --kimenet crates/pr-app/referencia/picasapy-mappakezelo
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

SZELES, MAGAS = 550, 450
UTVONAL = "/meres/keptar"
FIGYELT = "/meres/figyelt"

QML = """
import QtQuick
import PicasaPy
FolderManagerDialog { }
"""

GEOMETRIA = (
    "folderManagerTree",
    "folderTreeRow:" + UTVONAL,
    "folderTreeArrow:" + UTVONAL,
    "folderTreeGlyph:" + UTVONAL,
    "folderManagerInstructions",
    "folderManagerStatePanel",
    "folderStateOption:once",
    "folderStateOption:always",
    "faceDetectionToggle",
    "folderManagerWatchedList",
    "folderManagerOkButton",
    "folderManagerHelpButton",
)


def _picasapy_src(picasapy: Path) -> Path:
    src = picasapy / "src"
    if (src / "picasapy").is_dir():
        return src
    if (picasapy / "picasapy").is_dir():
        return picasapy
    raise FileNotFoundError(f"Nem talalhato a picasapy csomag itt: {picasapy}")


def _bejar(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from _bejar(gyerek)


def kepet_keszit(picasapy: Path, kimenet: Path) -> None:
    src = _picasapy_src(picasapy)
    sys.path.insert(0, str(src))
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    kimenet.mkdir(parents=True, exist_ok=True)

    from picasapy.app import application as app_mod
    from PySide6.QtCore import Property, QObject, QPointF, Qt, QUrl, Slot
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlComponent, QQmlEngine

    class Vezerlo(QObject):
        @Property("QVariantList", constant=True)
        def watchedFolders(self):
            return [FIGYELT]

        @Property("QVariantList", constant=True)
        def faceExcludedFolders(self):
            return []

        @Slot(str, result=str)
        def folderManagerStateFor(self, _ut):
            return ""

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy"])
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar forditas nem toltheto be")

    motor = QQmlEngine()
    motor.addImportPath(str(src / "picasapy" / "app" / "qml"))
    vezerlo = Vezerlo()
    motor.rootContext().setContextProperty("controller", vezerlo)
    komponens = QQmlComponent(motor)
    komponens.setData(QML.encode("utf-8"), QUrl.fromLocalFile(str(src / "meres.qml")))
    ablak = komponens.create()
    if ablak is None:
        raise RuntimeError(komponens.errorString())

    def porog(masodperc: float) -> None:
        hatarido = time.monotonic() + masodperc
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            time.sleep(0.02)

    ablak.setProperty("rootPath", "/meres")
    ablak.setProperty("visible", True)
    porog(0.3)
    ablak.setProperty(
        "rootChildren", [{"name": "keptar", "path": UTVONAL, "hasChildren": True}]
    )
    ablak.setProperty("selectedPath", UTVONAL)
    porog(1.0)
    kep_fa = ablak.grabWindow()

    elemek = {e.objectName(): e for e in _bejar(ablak.contentItem()) if e.objectName()}
    for nev in GEOMETRIA:
        elem = elemek.get(nev)
        if elem is None:
            print(f"geometria {nev}: nincs")
            continue
        sarok = elem.mapToScene(QPointF(0, 0))
        print(
            f"geometria {nev}: x={sarok.x():.1f} y={sarok.y():.1f} "
            f"sz={elem.width():.1f} m={elem.height():.1f}"
        )
    ablak.setProperty("selectedPath", FIGYELT)
    porog(1.0)
    kep_lista = ablak.grabWindow()
    for nev, kep in (("fa", kep_fa), ("lista", kep_lista)):
        if (kep.width(), kep.height()) != (SZELES, MAGAS):
            raise RuntimeError(f"varatlan kepmeret: {kep.width()}x{kep.height()}")
        kep.save(str(kimenet / f"picasapy-mappakezelo-{nev}.png"))
    ablak.setProperty("visible", False)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", ".")),
        help="a PicasaPy forras vagy gyoker utvonala",
    )
    parser.add_argument("--kimenet", type=Path, required=True, help="kimeneti kepmappa")
    args = parser.parse_args()
    kepet_keszit(args.picasapy.expanduser().resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
