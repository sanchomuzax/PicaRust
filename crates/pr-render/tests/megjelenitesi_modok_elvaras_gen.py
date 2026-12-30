"""A megjelenítési módok elvárásait állítja elő a PicasaPy futtatásával."""

from __future__ import annotations

import numpy as np

from picasapy.render.display_modes import apply_display_mode

MODOK = (
    "normal",
    "auto",
    "dither16",
    "bw",
    "lcd",
    "linear",
    "mac",
    "overflow",
    "projector",
    "sepia",
)
SZELESSEG = 33
MAGASSAG = 20


def bemenet() -> np.ndarray:
    keppontok = []
    for hely in range(SZELESSEG * MAGASSAG):
        keppontok.append(
            (
                (hely * 37 + 11) % 256,
                (hely * 91 + 7) % 256,
                (hely * 53 + 201) % 256,
            )
        )
    keppontok[0] = (255, 255, 255)
    keppontok[1] = (254, 255, 255)
    keppontok[2] = (255, 200, 10)
    keppontok[3] = (0, 0, 0)
    keppontok[4] = (250, 250, 250)
    keppontok[5] = (0, 128, 255)
    keppontok[624] = (250, 250, 250)
    keppontok[625] = (255, 255, 255)
    return np.array(keppontok, dtype=np.uint8).reshape((MAGASSAG, SZELESSEG, 3))


def main() -> None:
    print("# A PicasaPy apply_display_mode futtatott kimenete")
    print(
        "# Előállító parancs: PICASAPY_ROOT=<PicasaPy munkafa> "
        'PYTHONPATH="$PICASAPY_ROOT/src" '
        '"$PICASAPY_ROOT/.venv/bin/python" '
        "crates/pr-render/tests/megjelenitesi_modok_elvaras_gen.py > "
        "crates/pr-render/tests/megjelenitesi_modok_elvaras.csv"
    )
    print(f"# meret,{SZELESSEG},{MAGASSAG}")
    print("mod,bemenet_hex,kimenet_hex")
    kep = bemenet()
    bemenet_hex = kep.tobytes().hex()
    for mod in MODOK:
        kimenet = apply_display_mode(kep.copy(), mod)
        print(f"{mod},{bemenet_hex},{kimenet.tobytes().hex()}")


if __name__ == "__main__":
    main()
