"""A #1000 Keresés almenüjének PicasaPy-képe (kép a rácsban, megőrzött eredetivel).

A rács első képe mellé eredetit tesz a `.picasaoriginals` mappába, megnyitja a kép helyi
menüjét, abból a Keresés almenüt, és az almenü paneljét menti (`photo-locate.png`) az
1000x680-as magyar PicasaPy offscreen futtatásból (`Open Sans` betűvel).

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/scripts/helyimenu_kereses_picasapy_1000.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-helyimenu-kereses-1000 \\
        --kimenet crates/pr-app/referencia/picasapy-helyimenu-kereses-1000
"""

from __future__ import annotations

import os
import signal

# a PicasaPy leállása beragadhat (agent #625): a korlát a szkripten belül él
signal.alarm(300)

import argparse
import shutil
import sys
import time
from pathlib import Path

_TESZTEK = Path(__file__).resolve().parents[1] / "tests"
sys.path.insert(0, str(_TESZTEK))
import helyimenu_szoveg_kep_picasapy_1086 as menuk
import racs_kep_picasapy as racs


def _eredetit_tesz(keptar: Path) -> None:
    """A rácsban látható minden kép mellé megőrzött eredeti (azonos fájlnévvel)."""
    for kep in sorted(keptar.rglob("*.jpg")):
        cel = kep.parent / ".picasaoriginals"
        cel.mkdir(exist_ok=True)
        shutil.copy2(kep, cel / kep.name)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT") or Path.home() / ".local/share/picarust-merce/picasapy"),
    )
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    kimenet = args.kimenet.resolve()
    kimenet.mkdir(parents=True, exist_ok=True)

    eredeti_keszit = racs.keptar_keszit

    def keptar_eredetikkel(keptar: Path, picasapy: Path) -> None:
        eredeti_keszit(keptar, picasapy)
        _eredetit_tesz(keptar)

    racs.keptar_keszit = keptar_eredetikkel

    app_mod, state, qt_app, ablak = menuk._elokeszit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )

    from PySide6.QtCore import Q_ARG, QMetaObject, QObject, QPointF, Qt
    from PySide6.QtTest import QTest

    if not QMetaObject.invokeMethod(
        ablak,
        "openPhotoContextMenu",
        Qt.ConnectionType.DirectConnection,
        Q_ARG("QVariant", 0),
        Q_ARG("QVariant", ablak.contentItem()),
        Q_ARG("QVariant", 310),
        Q_ARG("QVariant", 100),
    ):
        raise RuntimeError("a photoContextMenu nem nyitható meg")
    menu = menuk._varj(
        qt_app, lambda: ablak.findChild(QObject, "photoContextMenu"), "photoContextMenu"
    )
    menuk._varj(qt_app, lambda: menu.property("opened"), "photoContextMenu nyitva")
    menuk._varj(qt_app, lambda: menu.property("hasOriginalOnDisk"), "megőrzött eredeti")
    for _ in range(20):
        qt_app.processEvents()
        time.sleep(0.02)

    almenu = ablak.findChild(QObject, "contextMenuLocateMenu")
    if almenu is None:
        raise RuntimeError("hiányzik a contextMenuLocateMenu")
    # az almenüt nyitó sornak saját neve van (`_kossAlmenuTetelt`)
    sor = menuk._varj(
        qt_app,
        lambda: menu.findChild(QObject, "contextMenuLocateMenuTetel")
        or ablak.findChild(QObject, "contextMenuLocateMenuTetel"),
        "contextMenuLocateMenuTetel",
    )
    pont = sor.mapToScene(QPointF(sor.width() / 2, sor.height() / 2)).toPoint()
    ablaka = sor.window()
    menuk._ELTARTOTT.append(ablaka)
    QTest.mouseClick(ablaka, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    menuk._varj(qt_app, lambda: almenu.property("opened"), "contextMenuLocateMenu nyitva")
    menuk._ment_panelt(qt_app, ablak, almenu, kimenet, "photo-locate.png", True)
    sys.stdout.flush()
    # a PicasaPy leállító lépései nélkül
    os._exit(0)


if __name__ == "__main__":
    main()
