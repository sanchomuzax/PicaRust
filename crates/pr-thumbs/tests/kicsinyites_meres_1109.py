#!/usr/bin/env python3
"""A bélyegkép kicsinyítésének várt értékei a futtatott PicasaPy-ból (#1109).

A mintakép képpontja minden esetben ((x*7+y*13)%256, (x*3+y*29)%256,
(x*17+y*5)%256). A kimenet a Rust próbák táblái alakjában
készül: a puszta Lanczos-4 mag (lanczos4_kicsinyites) és a bélyegkép-út
(picasa_kicsinyites: 2x alatt területi átlag, legalább 2x-nél területi
előszűrés, a cél a célméret kétszerese, majd a 16 csap magja felez) esetei.

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből:

    PICASAPY_ROOT=<PicasaPy gyökér> python -B \\
        crates/pr-thumbs/tests/kicsinyites_meres_1109.py
"""

from __future__ import annotations

import os
import sys

import numpy as np


def minta(szelesseg: int, magassag: int) -> np.ndarray:
    x, y = np.meshgrid(np.arange(szelesseg), np.arange(magassag))
    return np.stack(
        [(x * 7 + y * 13) % 256, (x * 3 + y * 29) % 256, (x * 17 + y * 5) % 256],
        axis=-1,
    ).astype(np.uint8)


def tabla(nev: str, kep: np.ndarray) -> None:
    ertekek = [str(int(ertek)) for ertek in kep.reshape(-1)]
    sorok = [", ".join(ertekek[i : i + 12]) for i in range(0, len(ertekek), 12)]
    print(f"const {nev}: &[u8] = &[")
    for sor in sorok:
        print(f"    {sor},")
    print("];")


def main() -> int:
    gyoker = os.environ.get("PICASAPY_ROOT")
    if not gyoker:
        print("PICASAPY_ROOT nincs megadva", file=sys.stderr)
        return 2
    sys.path.insert(0, os.path.join(gyoker, "src"))
    from picasapy.resample import lanczos4_kicsinyites, picasa_kicsinyites

    # A puszta mag: három arány, nagyítás és egy képpontos cél.
    tabla("VART_MAG_8_6", lanczos4_kicsinyites(minta(16, 12), 8, 6))
    tabla("VART_MAG_4_3", lanczos4_kicsinyites(minta(16, 12), 4, 3))
    tabla("VART_MAG_5_4", lanczos4_kicsinyites(minta(16, 12), 5, 4))
    tabla("VART_MAG_NAGYITAS", lanczos4_kicsinyites(minta(4, 3), 6, 5))
    print("mag 1x1:", lanczos4_kicsinyites(minta(16, 12), 1, 1).reshape(-1).tolist())
    # A bélyegkép-út: 2x alatti, pontosan 2x-es és előszűrt eset, nagyítás.
    tabla("VART_UT_12_9", picasa_kicsinyites(minta(16, 12), 12, 9))
    tabla("VART_UT_8_6", picasa_kicsinyites(minta(16, 12), 8, 6))
    tabla("VART_UT_40_30", picasa_kicsinyites(minta(40, 30), 8, 6))
    tabla("VART_UT_NAGYITAS", picasa_kicsinyites(minta(4, 3), 6, 5))
    # A bekötött út teljes képen: pontosan 4x-es forrás és félre végződő célméret.
    from picasapy.cvimage import scale_down_picasa_mag

    for szelesseg, magassag in ((576, 432), (288, 201), (900, 700)):
        kicsi = scale_down_picasa_mag(minta(szelesseg, magassag), 144)
        pontok = [
            (x, y, *map(int, kicsi[y, x]))
            for y in range(0, kicsi.shape[0], 33)
            for x in range(0, kicsi.shape[1], 47)
        ]
        print(f"belyeg {szelesseg}x{magassag}: {kicsi.shape[1]}x{kicsi.shape[0]} {pontok}")
    print("ut 1x1:", picasa_kicsinyites(minta(40, 30), 1, 1).reshape(-1).tolist())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
