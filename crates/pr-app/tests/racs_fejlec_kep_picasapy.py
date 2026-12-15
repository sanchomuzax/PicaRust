"""A képrács leírássorának PicasaPy-referenciaképe (#414)."""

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
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-fejlec",
    )
    args = parser.parse_args()

    eredeti_keptar = racs.keptar_keszit

    def keptar_keszit(gyoker: Path, picasapy: Path) -> None:
        eredeti_keptar(gyoker, picasapy)
        (gyoker / "2024-nyar" / ".picasa.ini").write_text(
            "[Picasa]\ndescription=Balatoni nyar\n[kep-0.jpg]\nstar=yes\n",
            encoding="utf-8",
        )

    racs.keptar_keszit = keptar_keszit
    ideiglenes_kimenet = args.munka.with_name(args.munka.name + "-kepek")
    racs.kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        ideiglenes_kimenet.resolve(),
    )
    args.kimenet.mkdir(parents=True, exist_ok=True)
    shutil.copy2(
        ideiglenes_kimenet / "picasapy-none.png",
        args.kimenet / "picasapy-fejlec.png",
    )
    shutil.rmtree(ideiglenes_kimenet)


if __name__ == "__main__":
    main()
