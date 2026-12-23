#!/usr/bin/env python3
"""A rögzített 640x640-es YuNet modellből szabad méretű változatot készít.

Használat: python3 yunet_dinamikus.py <forras.onnx> <cel.onnx>

A forrás a PicasaPy `face_detection_yunet_2023mar.onnx` fájlja, a cél a `yunet.onnx`.
A súlyokhoz és a csomópontokhoz nem nyúl, csak a tenzorok leírt alakját módosítja:

1. a bemenet magassága `mag`, szélessége `szel` nevű szabad méret lesz;
2. a kimenetek 1-től eltérő méretei `n` nevű szabad méretek lesznek;
3. a köztes tenzorok rögzített alakleírása (`value_info`) törlődik.

Mindkét fájl SHA-256 összege ellenőrzött, lásd a mappa `README.md` fájlját.
"""
from __future__ import annotations

import hashlib
import sys
from pathlib import Path

import onnx

FORRAS_SHA256 = "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4"
CEL_SHA256 = "dd43881986a2e5dc6974ad789fe588592ea3d7ae6e2c9de507156ee4398d19f0"


def atalakit(forras: bytes) -> bytes:
    modell = onnx.load_model_from_string(forras)
    bemenet = modell.graph.input[0].type.tensor_type.shape.dim
    bemenet[2].dim_param = "mag"
    bemenet[3].dim_param = "szel"
    for kimenet in modell.graph.output:
        for meret in kimenet.type.tensor_type.shape.dim:
            if meret.dim_value != 1:
                meret.dim_param = "n"
    del modell.graph.value_info[:]
    return modell.SerializeToString()


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    forras_ut, cel_ut = Path(argv[0]), Path(argv[1])
    forras = forras_ut.read_bytes()
    if hashlib.sha256(forras).hexdigest() != FORRAS_SHA256:
        print(f"a forras SHA-256 osszege nem egyezik: {forras_ut}", file=sys.stderr)
        return 1
    cel = atalakit(forras)
    osszeg = hashlib.sha256(cel).hexdigest()
    if osszeg != CEL_SHA256:
        print(f"a kimenet SHA-256 osszege nem egyezik: {osszeg}", file=sys.stderr)
        return 1
    cel_ut.write_bytes(cel)
    print(f"kesz: {cel_ut} ({len(cel)} bajt, sha256 {osszeg})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
