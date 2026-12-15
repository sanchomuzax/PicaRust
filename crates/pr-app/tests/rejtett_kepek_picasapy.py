#!/usr/bin/env python3
"""A #461 rejtett képrács és jelszókapu PicasaPy-referenciaképeit készíti."""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

from racs_kep_picasapy import kepeket_keszit


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", type=Path, default=Path(".tmp/picasapy-rejtett"))
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia/picasapy-rejtett",
    )
    args = parser.parse_args()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
        rejtett=True,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
