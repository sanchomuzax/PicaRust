"""A #1007 kilépési kérdés ablakának PicasaPy-referenciája.

A valódi `exitConfirm` párbeszéd nyílik meg a PicasaPy főablakban
(1013x800, magyar felület, Open Sans), és csak a párbeszéd 332x134
képpontos területe mentődik, ahogy az `album_menu_kep_picasapy_971.py`
mintája is kivágást ment. A helyet a `geometria.txt` rögzíti.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/kilepesi_kerdes_kep_picasapy_1007.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-kilepesi-kerdes-1007 \\
        --kimenet crates/pr-app/referencia/picasapy-kilepesi-kerdes-1007
"""

from __future__ import annotations

import argparse
import os
import signal
import sys
import time
from pathlib import Path

signal.alarm(300)
sys.path.insert(0, str(Path(__file__).resolve().parent))
import athelyezes_kep_picasapy as ath

X, Y, SZEL, MAG = 341, 334, 332, 134


def _bejar(elem):
    yield elem
    for gyermek in elem.childItems():
        yield from _bejar(gyermek)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-kilepesi-kerdes-1007",
    )
    args = parser.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, _state, ablak, _keptar = ath._indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )
    ablak.resize(1013, 800)
    ath._var(qt_app, 10)
    loader = next(
        e for e in _bejar(ablak.contentItem()) if e.objectName() == "exitConfirmDialogLoader"
    )
    loader.askExit()
    hatarido = time.monotonic() + 15.0
    while loader.property("item") is None and time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.02)
    if loader.property("item") is None:
        raise RuntimeError("a kilépési kérdés nem nyílt meg")
    ath._var(qt_app, 10)
    kep = ablak.grabWindow().copy(X, Y, SZEL, MAG)
    if not kep.save(str(args.kimenet / "picasapy-kilepes-kerdes.png")):
        raise RuntimeError("nem menthető: picasapy-kilepes-kerdes.png")
    (args.kimenet / "geometria.txt").write_text(
        f"kilepes-kerdes {X} {Y} {SZEL} {MAG}\n", encoding="utf-8"
    )
    print(f"EXIT_IMAGE picasapy-kilepes-kerdes.png {SZEL}x{MAG} at ({X},{Y})", flush=True)
    os._exit(0)


if __name__ == "__main__":
    raise SystemExit(main())
