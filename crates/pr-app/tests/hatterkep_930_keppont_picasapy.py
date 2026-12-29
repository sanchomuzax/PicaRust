"""A szerkesztett, tükrözött és EXIF-tájolású háttérkép képpontjai a futtatott PicasaPyból (#930).

A PicasaPy `write_background_bmp` függvénye készíti a BMP-t; a kiírt sor a Rust-próba várt értéke.
A rendszer háttérképét a szkript nem állítja át.
"""

import argparse
import shutil
import sys
import tempfile
from pathlib import Path

INI = (
    "[szerkesztett.tif]\nfilters=Invert=1;crop64=1,40004000c000c000;\n"
    "crop=rect64(40004000c000c000)\nflipped=flipped(2)\nrotate=rotate(1)\n"
)


def main() -> None:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--picasapy", type=Path, required=True)
    ertelmezo.add_argument("--forras", type=Path, required=True)
    args = ertelmezo.parse_args()
    sys.path.insert(0, str(args.picasapy.expanduser() / "src"))

    from PIL import Image

    from picasapy.app.wallpaper import write_background_bmp

    with tempfile.TemporaryDirectory(prefix="picarust-930-") as nev:
        mappa = Path(nev)
        kep = mappa / "szerkesztett.tif"
        shutil.copy(args.forras, kep)
        (mappa / ".picasa.ini").write_text(INI, encoding="utf-8")
        with Image.open(write_background_bmp(kep, mappa / "hatterek")) as bmp:
            rgb = bmp.convert("RGB")
            pontok = [rgb.getpixel((x, y)) for y in range(rgb.height) for x in range(rgb.width)]
            sys.stdout.write(f"{rgb.width}x{rgb.height} {pontok}\n")


if __name__ == "__main__":
    main()
