"""A 477-es állapotsor PicasaPy-offscreen referenciáinak előállítója.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        PYTHONPATH=/ut/a/picasapy/src python3 crates/pr-app/tests/allapotsor_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/allapotsor-picasapy \
        --kimenet crates/pr-app/referencia/allapotsor-roviditett
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path


NYERS = (
    "AI > JonasBen_he_sits_on_a_ladder_above_the_clouds_with_a_fishing-ro"
    "_0291672e-b6c3-4582-8195-fdadc0a71328.png"
    "   2023. 05. 10. 16:30:05   896x1344 képpont   807 KB"
)


def _picasapy_src(picasapy: Path) -> Path:
    src = picasapy / "src"
    if (src / "picasapy").is_dir():
        return src
    if (picasapy / "picasapy").is_dir():
        return picasapy
    raise FileNotFoundError(f"Nem található a PicasaPy csomag itt: {picasapy}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()

    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QT_QUICK_BACKEND", "software")
    os.environ.setdefault("QML_DISABLE_DISK_CACHE", "1")

    from PySide6.QtCore import QUrl
    from PySide6.QtGui import QFontDatabase
    from PySide6.QtQuick import QQuickView
    from PySide6.QtWidgets import QApplication

    alkalmazas = QApplication(sys.argv)
    picasapy = args.picasapy.resolve()
    src = _picasapy_src(picasapy)
    qml = src / "picasapy/app/qml/PicasaPy/infosav.js"
    fonts = src / "picasapy/app/assets/fonts"
    for nev in ("OpenSans-Regular.ttf", "OpenSans-Bold.ttf"):
        azon = QFontDatabase.addApplicationFont(str(fonts / nev))
        if azon < 0 or "Open Sans" not in QFontDatabase.applicationFontFamilies(azon):
            raise RuntimeError(f"nem tölthető be a PicasaPy betűje: {nev}")

    args.munka.mkdir(parents=True, exist_ok=True)
    args.kimenet.mkdir(parents=True, exist_ok=True)
    qml_ut = args.munka / "allapotsor.qml"
    qml_ut.write_text(
        f'''import QtQuick
import "{qml.as_uri()}" as InfoSav

Rectangle {{
    id: gyoker
    width: 960
    height: 14
    color: "#568fb7"
    property string nyers: {json.dumps(NYERS, ensure_ascii=False)}
    property string rovid: InfoSav.lecsokkentve(gyoker.nyers, gyoker.width - 40,
        function(szoveg) {{ return infoMetrika.advanceWidth(szoveg) }})

    Text {{
        id: felirat
        x: 20
        width: gyoker.width - 40
        height: gyoker.height
        text: gyoker.rovid
        color: "white"
        font.family: "Open Sans"
        font.pixelSize: 12
        font.bold: true
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        clip: true
    }}

    FontMetrics {{
        id: infoMetrika
        font: felirat.font
    }}
}}
''',
        encoding="utf-8",
    )

    for szelesseg in (1920, 960, 680):
        ablak = QQuickView()
        ablak.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
        ablak.setSource(QUrl.fromLocalFile(str(qml_ut.resolve())))
        gyoker = ablak.rootObject()
        if gyoker is None:
            raise RuntimeError(f"nem épült fel a QML {szelesseg} px-en: {ablak.errors()}")
        gyoker.setWidth(szelesseg)
        ablak.setGeometry(0, 0, szelesseg, 14)
        ablak.show()
        alkalmazas.processEvents()
        kep = ablak.grabWindow()
        if kep.isNull() or (kep.width(), kep.height()) != (szelesseg, 14):
            raise RuntimeError(f"hibás PicasaPy-képméret: {kep.width()}x{kep.height()}")
        cel = args.kimenet / f"picasapy-{szelesseg}.png"
        if not kep.save(str(cel)):
            raise RuntimeError(f"nem menthető a kép: {cel}")
        print(f"PICASAPY_INFOSAV: {szelesseg}px | {gyoker.property('rovid')}")
        ablak.close()
        alkalmazas.processEvents()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
