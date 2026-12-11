"""A #455 színindex-sávjának PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (magyar felülettel, 1000x680) 65 egyszínű
piros képpel, a besorolást az első képnél megállítja, `color:red` keresést indít, majd kiírja
a tájékoztató sáv, a szöveg és a két gomb helyét és méretét, és menti a sáv képét. A Rust
összevető (`a_sav_kepe_megfelel_a_picasapy_savjanak`) ezt a képet olvassa.

Használat:

    PICASAPY_ROOT=/ut/a/picasapy QT_QPA_PLATFORM=offscreen python3 \
        crates/pr-app/tests/szinindex_sav_picasapy.py \
        --munka .tmp/szinindex_munka --kimenet .meres/picasapy-szinindex
"""

from __future__ import annotations

import argparse
import os
import sys
import threading
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

SZELES, MAGAS = 1000, 680
DARAB = 65


def piros_keptar(gyoker: Path, _picasapy: Path) -> None:
    """A mérő képtára: csupa piros kép, mind a `color:red` találata lenne."""
    from PIL import Image

    mappa = gyoker / "szinek"
    mappa.mkdir(parents=True, exist_ok=True)
    for sorszam in range(DARAB):
        Image.new("RGB", (48, 36), (255, 0, 0)).save(mappa / f"szin-{sorszam:03}.png", "PNG")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    picasapy = Path(os.environ["PICASAPY_ROOT"])

    racs.keptar_keszit = piros_keptar
    _app, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, args.munka.resolve())

    from PySide6.QtCore import QObject, QPointF

    vezerlo = state.controller
    ablak.resize(SZELES, MAGAS)

    def porget(masodperc: float) -> None:
        veg = time.monotonic() + masodperc
        while time.monotonic() < veg:
            qt_app.processEvents()
            time.sleep(0.005)

    porget(2.0)

    import picasapy.index.colors as colors

    kapu = threading.Event()

    def megallit(_ut):
        kapu.wait(30)
        return None

    colors.compute_photo_color = megallit
    vezerlo.search("color:red")
    porget(0.8)

    def teglalap(nev: str) -> tuple[int, int, int, int]:
        elem = ablak.findChild(QObject, nev)
        hely = elem.mapToScene(QPointF(0, 0))
        adat = (int(hely.x()), int(hely.y()), int(elem.width()), int(elem.height()))
        print(nev, "x=%d y=%d w=%d h=%d" % adat)
        return adat

    sav = teglalap("errorBanner")
    for nev in ("errorBannerText", "errorBannerStopButton", "errorBannerCloseButton"):
        teglalap(nev)

    args.kimenet.mkdir(parents=True, exist_ok=True)
    kep = ablak.grabWindow()
    kep.save(str(args.kimenet / "picasapy-ablak.png"))
    kep.copy(*sav).save(str(args.kimenet / "picasapy-sav.png"))

    kapu.set()
    vezerlo.cancelColorIndex()
    porget(0.5)


if __name__ == "__main__":
    main()
