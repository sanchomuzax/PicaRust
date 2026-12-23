#!/usr/bin/env python3
"""A három hosszú effektlánc PicasaPy-kimenete a PicaRust összevetéséhez (#658).

A láncok a PicaRust effektkatalógusának csempebejegyzései a katalógus sorrendjében, három
egymást követő csoportra osztva: együtt minden csempe és Shift-változat szerepel bennük.
A forráskép a terheléses próba 300x200-as mintája.

Futtatás (a PicasaPy venv Pythonjával):
  PICASAPY_ROOT=<PicasaPy> PYTHONDONTWRITEBYTECODE=1 <PicasaPy>/.venv/bin/python -B \
      crates/pr-app/tests/hosszu_lanc_picasapy.py \
      --kimenet crates/pr-app/referencia/picasapy-hosszu-lanc
"""

from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image

GYOKER = Path(__file__).resolve().parents[3]
KATALOGUS = GYOKER / "crates/pr-app/src/effekt_katalogus.rs"
BEJEGYZES = re.compile(r'"([A-Za-z0-9_]+=1[^"]*;)"')
CSOPORTOK = 3


def bejegyzesek() -> list[str]:
    """A csempék alap- és Shift-bejegyzései a katalógus sorrendjében."""
    forras = KATALOGUS.read_text(encoding="utf-8")
    # a próbák a fájl végén vannak, azok láncai nem csempék
    return BEJEGYZES.findall(forras.split("#[cfg(test)]")[0])


def lancok() -> list[str]:
    osszes = bejegyzesek()
    darab = -(-len(osszes) // CSOPORTOK)
    return ["".join(osszes[kezdet : kezdet + darab]) for kezdet in range(0, len(osszes), darab)]


def probakep(szel: int, mag: int) -> np.ndarray:
    """Ugyanaz a minta, mint a `szerkeszto_terheles_tesztek.rs` `probakep` függvénye."""
    kep = np.zeros((mag, szel, 3), dtype=np.uint8)
    for y in range(mag):
        for x in range(szel):
            hullam = (x * 7 + y * 13) % 97
            kep[y, x, 0] = (x * 255 // szel) & 0xFF
            kep[y, x, 1] = ((y * 255 // mag) & 0xFF) ^ hullam
            kep[y, x, 2] = (128 + hullam) & 0xFF
    return kep


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--kimenet", type=Path, required=True)
    kapcsolok = ertelmezo.parse_args()
    sys.path.insert(0, os.path.join(os.environ["PICASAPY_ROOT"], "src"))
    from picasapy.ini.filters import parse_filters_prefix
    from picasapy.render.chain import apply_filters

    kapcsolok.kimenet.mkdir(parents=True, exist_ok=True)
    forras = probakep(300, 200)
    Image.fromarray(forras, "RGB").save(kapcsolok.kimenet / "forras.png")
    sorok = []
    for sorszam, lanc in enumerate(lancok(), start=1):
        muveletek = parse_filters_prefix(lanc)
        kep, kihagyott = apply_filters(forras, muveletek)
        nev = f"lanc-{sorszam}"
        Image.fromarray(np.ascontiguousarray(kep[:, :, :3]), "RGB").save(
            kapcsolok.kimenet / f"{nev}.png"
        )
        sorok.append(f"{nev}|{lanc}")
        print(
            f"{nev}: {len(muveletek)} lépés, {kep.shape[1]}x{kep.shape[0]}, "
            f"kihagyott: {list(kihagyott)}"
        )
    (kapcsolok.kimenet / "lancok.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
