"""A #988 PicasaPy-offscreen referenciája: a célmappa nélküli Beillesztés tájékoztató ablaka.

Csak a `celmappa-info.png` készül el, a többi áthelyezési referencia nem változik. Az ablak a
`operationInfoDialog`, a szöveg a `MainWindowCommands.qml` `beillesztAVagolaprol` üzenete.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-athelyezes/celmappa_info_picasapy.py \
        --munka .tmp/picasapy-celmappa-info
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))

import athelyezes_kep_picasapy as alap  # noqa: E402


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path, default=Path(__file__).resolve().parent)
    args = parser.parse_args()
    qt_app, _state, ablak, _keptar = alap._indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )

    from PySide6.QtCore import QObject
    from PySide6.QtQml import QQmlExpression, qmlContext

    def kifejezes(targy, szoveg: str):
        e = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = e.evaluate()
        if e.hasError():
            raise RuntimeError(e.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    verem = ablak.findChild(QObject, "mainWindowDialogStack")
    if verem is None:
        raise RuntimeError("nincs párbeszédverem")
    uzenet = "Ennek a műveletnek az elvégzéséhez ki kell jelölnie egy mappát vagy egy albumot."
    kifejezes(verem, f'showOperationInfo("{uzenet}")')
    alap._var(qt_app, 30)
    parbeszed = ablak.findChild(QObject, "operationInfoDialog")
    if parbeszed is None or not parbeszed.property("opened"):
        raise RuntimeError("a tájékoztató ablak nem nyílt meg")
    hatter = "background.mapToItem(null, 0, 0)"
    x = kifejezes(parbeszed, f"{hatter}.x")
    y = kifejezes(parbeszed, f"{hatter}.y")
    sz, m = kifejezes(parbeszed, "background.width"), kifejezes(parbeszed, "background.height")
    print(f"celmappa-info {x:.0f} {y:.0f} {sz:.0f} {m:.0f}", flush=True)
    if not ablak.grabWindow().save(str(args.kimenet / "celmappa-info.png")):
        raise RuntimeError("nem menthető: celmappa-info")
    os._exit(0)


if __name__ == "__main__":
    main()
