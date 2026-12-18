"""A #552 vágási javaslatok PicasaPy-oldali elvárt értékei (`render/crop_suggest.py`).

A Rust-oldali teszt (`vagas_javaslat_tesztek.rs`) ugyanazokat az egész számos képleteket
építi fel, mint ez a szkript, és a kapott téglalapokat a PicasaPy lánc tényleges
lefuttatásából veszi, nem levezetésből.

Használat (a PicasaPy venv Pythonjával):

    PYTHONDONTWRITEBYTECODE=1 $HOME/Documents/PicasaPy/.venv/bin/python \
        crates/pr-app/tests/vagas_javaslat_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy

A kimenet soronként `ESET <név> <kulcs> <bal> <felső> <jobb> <alsó>`; a számok Python
`repr` alakúak (oda-vissza pontosak).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.dont_write_bytecode = True


def minta_kep(szel: int, mag: int):
    """Egész számos, felbontásfüggetlen próbakép: ég, két színes tömb és textúra.

    A Rust-teszt `minta_kep` függvénye ezt szó szerint tükrözi (ezrelékes határok,
    csak egész osztás és maradék).
    """
    import numpy as np

    kep = np.zeros((mag, szel, 3), dtype=np.uint8)
    for y in range(mag):
        for x in range(szel):
            xe = x * 1000 // szel
            ye = y * 1000 // mag
            if ye < 380:
                pixel = (120 + (x % 7) * 3, 170, 230 - (y % 5) * 4)
            elif 120 <= xe < 420 and 560 <= ye < 900:
                pixel = (200 + (y % 3) * 4, 60, 50)
            elif 620 <= xe < 900 and 480 <= ye < 800:
                pixel = (50, 170 + (x % 4) * 5, 70)
            else:
                t = (x * 7 + y * 13) % 23
                pixel = (90 + t, 100 + t * 2, 80 + t)
            kep[y, x] = pixel
    return kep


def eset_lista():
    """(név, szélesség, magasság, arcok, kért arány); az arcok relatív téglalapok."""
    arc = ((0.20, 0.10, 0.35, 0.40),)
    ketto = ((0.20, 0.10, 0.35, 0.40), (0.55, 0.15, 0.70, 0.45))
    return [
        ("kicsi-arc-nelkul-szabad", 96, 64, (), None),
        ("kicsi-arc-nelkul-16-9", 96, 64, (), 16 / 9),
        ("kicsi-arc-nelkul-4-3", 96, 64, (), 4 / 3),
        ("kicsi-arcos-szabad", 96, 64, arc, None),
        ("kicsi-arcos-3-2", 96, 64, arc, 1.5),
        ("kicsi-ket-arc-szabad", 96, 64, ketto, None),
        ("alvo-arc-nelkul-szabad", 64, 96, (), None),
        ("alvo-arc-nelkul-fekvo-arany", 64, 96, (), 1.5),
        ("nagy-arc-nelkul-szabad", 400, 300, (), None),
        ("nagy-arc-nelkul-3-2", 400, 300, (), 1.5),
        ("nagy-arcos-szabad", 400, 300, arc, None),
        ("nagy-alvo-nezet-4-3", 300, 400, (), 4 / 3),
    ]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--picasapy", required=True, help="a PicasaPy gyökere (src/ alatt a csomag)")
    args = ap.parse_args()
    sys.path.insert(0, str(Path(args.picasapy) / "src"))

    from picasapy.ini.rect64 import Rect64
    from picasapy.render.crop_suggest import suggest_crops

    for nev, szel, mag, arcok, arany in eset_lista():
        kep = minta_kep(szel, mag)
        arc_lista = tuple(
            Rect64(left=b, top=f, right=j, bottom=a) for (b, f, j, a) in arcok
        )
        for javaslat in suggest_crops(kep, faces=arc_lista, aspect=arany):
            r = javaslat.rect
            print(
                f"ESET {nev} {javaslat.key} "
                f"{r.left!r} {r.top!r} {r.right!r} {r.bottom!r}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
