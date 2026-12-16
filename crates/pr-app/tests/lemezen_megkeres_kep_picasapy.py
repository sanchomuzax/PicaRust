"""A #527 PicasaPy-offscreen referenciája: a Fájl főmenü egy kijelölt képpel."""

from __future__ import annotations

import argparse
import os
import shutil
from pathlib import Path

import racs_kep_picasapy as racs

NEV = "picasapy-fajl-fomenu-kijelolt.png"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-lemezen-megkeres",
    )
    args = parser.parse_args()

    ideiglenes_kimenet = args.munka.with_name(args.munka.name + "-kepek")
    racs.kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        ideiglenes_kimenet.resolve(),
        menusor_measure=True,
        menusor_kijelolt=True,
    )
    args.kimenet.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ideiglenes_kimenet / NEV, args.kimenet / NEV)
    shutil.rmtree(ideiglenes_kimenet)


if __name__ == "__main__":
    main()
