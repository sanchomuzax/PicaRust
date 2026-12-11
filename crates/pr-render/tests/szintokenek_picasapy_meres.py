"""A színtoken minták tényleges PicasaPy-besorolását méri.

Futtatás a PicaRust munkafából:
PYTHONPATH=$HOME/.local/share/picarust-merce/picasapy/src QT_QPA_PLATFORM=offscreen \
  $HOME/Documents/PicasaPy/.venv/bin/python crates/pr-render/tests/szintokenek_picasapy_meres.py
"""

from pathlib import Path

import numpy as np
from picasapy.color.classify import classify_image


MINTAFAJL = Path(__file__).with_name("szintokenek_mintak.tsv")


def main() -> None:
    for sor in MINTAFAJL.read_text(encoding="utf-8").splitlines():
        if not sor.strip():
            continue
        nev, pixel_lista = sor.split("|", maxsplit=1)
        pixelek = [
            [int(csatorna) for csatorna in pixel.split(",")]
            for pixel in pixel_lista.split(";")
        ]
        raszter = np.asarray([pixelek], dtype=np.uint8)
        print(f"{nev}|{' '.join(classify_image(raszter))}")


if __name__ == "__main__":
    main()
