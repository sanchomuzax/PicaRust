"""Nagy JPEG és EXIF-forgatás dHash-mérése a PicasaPy `compute_dhash` útján (#630).

Futtatás a PicasaPy venv-jéből:

    python crates/pr-app/tests/dedup_dhash_nagy_picasapy.py \\
        --picasapy <PicasaPy gyökér> \\
        --kimenet crates/pr-app/referencia/picasapy-dedup-nagy

A minták determinisztikusak (nincs véletlen), a `meres.txt` a `fájl<TAB>dHash` sorokat adja.
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path

EXIF_TAJOLAS = 0x0112


def rajz(szeles: int, magas: int):
    """Sima, aszimmetrikus minta: a forgatás és a kicsinyítés is látszik a lenyomaton."""
    import numpy as np

    y, x = np.mgrid[0:magas, 0:szeles].astype(np.float64)
    u = x / szeles
    v = y / magas
    r = 120 + 100 * np.sin(2 * math.pi * (1.3 * u + 0.4 * v))
    g = 40 + 200 * u * (1 - v)
    b = 210 - 180 * v
    korong = ((u - 0.28) ** 2 + (v - 0.33) ** 2) < 0.04
    savok = (u > 0.62) & (v > 0.55)
    r = np.where(korong, 245, r)
    g = np.where(korong, 240, g)
    b = np.where(savok, 30, b)
    r = np.where(savok, 20, r)
    kep = np.dstack([r, g, b])
    return np.clip(kep, 0, 255).astype(np.uint8)


def mentes(tomb, ut: Path, tajolas: int | None) -> None:
    from PIL import Image

    kep = Image.fromarray(tomb, "RGB")
    if tajolas is None:
        kep.save(ut, "JPEG", quality=55)
        return
    exif = Image.Exif()
    exif[EXIF_TAJOLAS] = tajolas
    kep.save(ut, "JPEG", quality=55, exif=exif.tobytes())


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()

    gyoker = args.picasapy.expanduser().resolve()
    forras = gyoker / "src" if (gyoker / "src").is_dir() else gyoker
    sys.path.insert(0, str(forras))
    from picasapy.dedup.phash import compute_dhash

    args.kimenet.mkdir(parents=True, exist_ok=True)
    # páratlan méret: a redukált dekódolás felfelé kerekítése is mérve van
    mintak = {
        "nagy.jpg": (rajz(1611, 1207), None),
        "nagy_exif6.jpg": (rajz(1611, 1207), 6),
        "kozepes_exif3.jpg": (rajz(903, 601), 3),
        "kozepes_exif8.jpg": (rajz(903, 601), 8),
    }
    sorok = []
    for nev, (tomb, tajolas) in mintak.items():
        ut = args.kimenet / nev
        mentes(tomb, ut, tajolas)
        ertek = compute_dhash(ut)
        if ertek is None:
            raise SystemExit(f"a PicasaPy nem adott lenyomatot: {nev}")
        sorok.append(f"{nev}\t{ertek}")
    (args.kimenet / "meres.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
