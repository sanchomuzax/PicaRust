"""A #460 főmenü és Keresés almenü PicasaPy-offscreen referenciája."""

from __future__ import annotations

import argparse
import os
import shutil
from pathlib import Path

import racs_kep_picasapy as racs


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-menu460",
    )
    args = parser.parse_args()

    ideiglenes_kimenet = args.munka.with_name(args.munka.name + "-kepek")
    racs.kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        ideiglenes_kimenet.resolve(),
        menusor_measure=True,
    )
    args.kimenet.mkdir(parents=True, exist_ok=True)
    for nev in ("picasapy-fajl-fomenu.png", "picasapy-kereses-almenu.png"):
        shutil.copy2(ideiglenes_kimenet / nev, args.kimenet / nev)
    shutil.rmtree(ideiglenes_kimenet)


if __name__ == "__main__":
    main()
