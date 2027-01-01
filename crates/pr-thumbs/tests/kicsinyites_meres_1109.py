#!/usr/bin/env python3
"""A bélyegkép kicsinyítésének várt értékei a futtatott PicasaPy-ból (#1109).

A mintakép képpontja minden esetben ((x*7+y*13)%256, (x*3+y*29)%256,
(x*17+y*5)%256). A kimenet a Rust próbák táblái alakjában
készül: a puszta Lanczos-4 mag (lanczos4_kicsinyites) és a bélyegkép-út
(picasa_kicsinyites: 2x alatt területi átlag, legalább 2x-nél területi
előszűrés, a cél a célméret kétszerese, majd a 16 csap magja felez) esetei.

A `--referencia <mappa>` kapcsolóval a fájlból induló mérés anyaga készül
el: a `nagy.jpg` és a `kozepes.jpg` minta a mappába, a PicasaPy
`ThumbnailCache` 144-es és 256-os kimenetének pontrácsa pedig a kimenetre,
a Rust próba táblái alakjában.

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből:

    PICASAPY_ROOT=<PicasaPy gyökér> python -B \\
        crates/pr-thumbs/tests/kicsinyites_meres_1109.py \\
        --referencia crates/pr-thumbs/referencia/picasapy-belyeg-1109
"""

from __future__ import annotations

import os
import signal
import sys
import tempfile
import textwrap

import numpy as np

# A PicasaPy leállása beragadhat: a mérés legfeljebb ennyi ideig fut.
signal.alarm(300)

#: A referencia mintái: név, szélesség, magasság.
MINTAK = (("nagy", 2400, 600), ("kozepes", 1200, 900))
SZINTEK = (144, 256)
#: A pontrács kezdete és lépése a bélyegképen (a Rust próba ugyanezt járja be).
RACS_KEZDET, RACS_LEPES = 3, 11


def fenykep_minta(szelesseg: int, magassag: int) -> np.ndarray:
    """Rácsról elcsúsztatott élek a világosságban, lassan változó szín.

    Az élek miatt a JPEG-lépték különbsége meglátszik. A szín azért lassú,
    mert a PicasaPy gyorstára 4:2:0, a miénk 4:4:4 mintavételű: finom
    színmintán ez a különbség 25 fokozat fölött van, és mindent elfedne.
    """
    x, y = np.meshgrid(np.arange(szelesseg), np.arange(magassag))
    alap = np.where(((x + 5) // 40 + (y + 3) // 40) % 2 == 0, 170, 80)
    alap = alap + np.where((x + 3) // 13 % 3 == 0, 25, -10)
    vizszintes = x * 80 // (szelesseg - 1) - 40
    fuggoleges = y * 80 // (magassag - 1) - 40
    return np.stack([alap + vizszintes, alap, alap + fuggoleges], axis=-1).astype(
        np.uint8
    )


def referencia(mappa: str) -> None:
    from picasapy.lazy_cv2 import cv2
    from picasapy.thumbs.cache import ThumbnailCache

    os.makedirs(mappa, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=mappa) as munka:
        tar = ThumbnailCache(os.path.join(munka, "tar"), size=max(SZINTEK))
        for nev, szelesseg, magassag in MINTAK:
            forras = os.path.join(mappa, f"{nev}.jpg")
            cv2.imwrite(
                forras,
                fenykep_minta(szelesseg, magassag),
                [cv2.IMWRITE_JPEG_QUALITY, 85],
            )
            adat = os.stat(forras)
            # előbb a kicsi: ha a 256-os már kész volna, abból vezetné le
            for szint in SZINTEK:
                ut = tar.get_or_create(forras, adat.st_mtime_ns, adat.st_size, szint)
                if ut is None:
                    raise RuntimeError(f"nincs bélyegkép: {nev} {szint}")
                kep = cv2.cvtColor(cv2.imread(str(ut)), cv2.COLOR_BGR2RGB)
                print(f"// {nev} {szint}: {kep.shape[1]}x{kep.shape[0]}")
                racs = kep[RACS_KEZDET::RACS_LEPES, RACS_KEZDET::RACS_LEPES]
                tabla(f"PICASAPY_{nev.upper()}_{szint}", racs)
                sys.stdout.flush()


def minta(szelesseg: int, magassag: int) -> np.ndarray:
    x, y = np.meshgrid(np.arange(szelesseg), np.arange(magassag))
    return np.stack(
        [(x * 7 + y * 13) % 256, (x * 3 + y * 29) % 256, (x * 17 + y * 5) % 256],
        axis=-1,
    ).astype(np.uint8)


def tabla(nev: str, kep: np.ndarray) -> None:
    ertekek = " ".join(f"{int(ertek)}," for ertek in kep.reshape(-1))
    print(f"const {nev}: &[u8] = &[")
    # a `rustfmt` tördelése: a sorok 99 oszlopig töltöttek
    print(
        textwrap.fill(
            ertekek, width=99, initial_indent="    ", subsequent_indent="    "
        )
    )
    print("];")


def main() -> int:
    gyoker = os.environ.get("PICASAPY_ROOT")
    if not gyoker:
        print("PICASAPY_ROOT nincs megadva", file=sys.stderr)
        return 2
    sys.path.insert(0, os.path.join(gyoker, "src"))
    if sys.argv[1:2] == ["--referencia"] and len(sys.argv) == 3:
        referencia(sys.argv[2])
        return 0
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
    kod = main()
    sys.stdout.flush()
    os._exit(kod)  # a PicasaPy leállító lépései nélkül
