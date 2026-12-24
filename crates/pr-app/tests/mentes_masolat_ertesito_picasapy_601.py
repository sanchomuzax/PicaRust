"""A PicasaPy #601 mentési értesítőjének offscreen képe."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    gyoker = args.picasapy.resolve()
    sys.path.insert(0, str(gyoker / "src"))

    from PySide6.QtCore import QUrl
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlComponent, QQmlEngine

    import picasapy.app.application as alkalmazas

    if not Path(alkalmazas.__file__).resolve().is_relative_to(gyoker):
        raise RuntimeError(f"Nem a mért PicasaPy töltődött be: {alkalmazas.__file__}")
    alkalmazas.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication([])
    alkalmazas._install_ui_font(qt_app)

    motor = QQmlEngine()
    motor.addImportPath(str(alkalmazas._APP_DIR / "qml"))
    komponens = QQmlComponent(motor)
    komponens.setData(
        b'''import QtQuick\nimport PicasaPy 1.0\nWindow {
            visible: true; width: 247; height: 45; color: "transparent"
            NotifierCell {
                anchors.fill: parent; bent: true; cellIndex: 0
                title: "A m\xc3\xa1solat mentve"; payload: ""
                hint: "a megtekint\xc3\xa9shez kattintson ide"
                lifetimeMs: 6000
            }
        }''',
        QUrl(),
    )
    ablak = komponens.create()
    if ablak is None:
        raise RuntimeError("A PicasaPy értesítő QML nem épült fel: " + komponens.errorString())
    for _ in range(10):
        qt_app.processEvents()
    args.kimenet.parent.mkdir(parents=True, exist_ok=True)
    kep = ablak.grabWindow()
    if kep.isNull() or not kep.save(str(args.kimenet)):
        raise RuntimeError("A PicasaPy értesítő képe nem menthető")
    print(f"PicasaPy értesítő: {args.kimenet} {kep.width()}x{kep.height()}")
    ablak.close()
    motor.deleteLater()
    qt_app.processEvents()


if __name__ == "__main__":
    main()
