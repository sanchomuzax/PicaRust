"""A mappakizárás előtti és utáni PicasaPy-képek előállítása szintetikus mintaképtárral."""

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
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-kizart",
    )
    args = parser.parse_args()

    eredeti_keptar = racs.keptar_keszit

    def keptar_keszit(gyoker: Path, picasapy: Path) -> None:
        from PIL import Image

        eredeti_keptar(gyoker, picasapy)
        kizart = gyoker / "2023-kizart"
        kizart.mkdir(parents=True, exist_ok=True)
        for sorszam, (meret, szin) in enumerate(
            [((320, 240), (30, 70, 120)), ((240, 320), (150, 90, 40))]
        ):
            kep = kizart / f"kizart-{sorszam}.jpg"
            Image.new("RGB", meret, szin).save(kep, "JPEG", quality=92)
            ido = 1_699_000_000 + sorszam * 60
            os.utime(kep, (ido, ido))

    racs.keptar_keszit = keptar_keszit
    args.kimenet.mkdir(parents=True, exist_ok=True)
    picasapy = args.picasapy.expanduser().resolve()
    allapotok = (
        ("elotte", ("2024-nyar", "2025-tel", "2023-kizart")),
        ("kizart", ("2024-nyar", "2025-tel")),
    )
    for allapot, gyokerek in allapotok:
        munka = args.munka / allapot
        kimenet = args.munka / f"{allapot}-kepek"
        racs.kepeket_keszit(
            picasapy,
            munka.resolve(),
            kimenet.resolve(),
            gyoker_mappa_nevek=gyokerek,
        )
        shutil.copy2(
            kimenet / "picasapy-none.png",
            args.kimenet / f"picasapy-{allapot}.png",
        )
        shutil.rmtree(kimenet)


if __name__ == "__main__":
    main()
