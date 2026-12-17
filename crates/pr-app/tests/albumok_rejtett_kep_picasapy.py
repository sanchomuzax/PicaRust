#!/usr/bin/env python3
"""A #539 albumos hasábjának PicasaPy-referenciaképe, bekapcsolt Rejtett képekkel."""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

from racs_kep_picasapy import kepeket_keszit

ALBUM = "[.album:nyaralas]\nname=Nyaralás\ntoken=nyaralas\n"
# Az album két tagja látható mappában van, a harmadik a rejtett mappában.
TOVABBI_INI = {
    "2024-nyar": f"{ALBUM}[kep-1.jpg]\nalbums=nyaralas\n[kep-2.jpg]\nalbums=nyaralas\n",
    "2025-tel": f"{ALBUM}[tel-0.jpg]\nalbums=nyaralas\n",
}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", type=Path, default=Path(".tmp/picasapy-albumok-rejtett"))
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia/picasapy-albumok-rejtett",
    )
    args = parser.parse_args()
    kimenet = args.kimenet.resolve()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        kimenet,
        rejtett=True,
        tovabbi_ini=TOVABBI_INI,
    )
    (kimenet / "picasapy-rejtett-racs.png").replace(kimenet / "picasapy-albumok-rejtett.png")
    # A közös készítő a jelszókapu képét is kiírja, az ehhez a méréshez nem kell.
    (kimenet / "picasapy-jelszo-kapu.png").unlink()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
