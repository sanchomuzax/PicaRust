"""PicasaPy 0740144f futtatott Fehérpont-elvárásainak előállítója."""

from __future__ import annotations

import random
from itertools import product

import numpy as np

from picasapy.ini.filters import parse_filters
from picasapy.render.autocolor_matrix import autocolor_matrix_16_16
from picasapy.render.chain import apply_filters


def _szinek() -> list[tuple[int, int, int]]:
    szinek = set(product((1, 254, 255), repeat=3))
    szinek.update(
        {
            (0, 0, 0),
            (0, 0, 255),
            (0, 255, 0),
            (255, 0, 0),
            (1, 1, 1),
            (254, 254, 254),
            (255, 255, 255),
        }
    )
    generator = random.Random(59)
    while len(szinek) < 256:
        szinek.add(tuple(generator.randrange(256) for _ in range(3)))
    return sorted(szinek)


def _matrix_sor(szin: tuple[int, int, int]) -> str:
    matrix = autocolor_matrix_16_16(*szin)
    egyutthatok = [str(int(ertek)) for ertek in matrix.reshape(-1)]
    return ",".join(("M", *(str(csatorna) for csatorna in szin), *egyutthatok))


def _lanc_sor(
    feherpont: tuple[int, int, int], bemenet: tuple[int, int, int]
) -> str:
    szin = "ff" + "".join(f"{csatorna:02x}" for csatorna in feherpont)
    lanc = parse_filters(f"whitept=1,{szin};")
    kep = np.asarray([[bemenet]], dtype=np.uint8)
    kimenet = apply_filters(kep, lanc).image[0, 0]
    adatok = (*feherpont, *bemenet, *(int(csatorna) for csatorna in kimenet))
    return ",".join(("P", *(str(adat) for adat in adatok)))


def main() -> None:
    print("# PICAPY_SRC a PicasaPy 0740144f-et tartalmazó klónra mutat")
    print(
        "# Előállító parancs: mkdir -p .tmp/picasapy-0740144f && git -C \"$PICAPY_SRC\" "
        "archive 0740144f | tar -x -C .tmp/picasapy-0740144f && "
        "PYTHONPATH=.tmp/picasapy-0740144f/src python3 "
        "crates/pr-render/tests/whitept_elvaras_gen.py > "
        "crates/pr-render/tests/whitept_elvaras.csv"
    )
    print("# Forrás: PicasaPy 0740144f, autocolor_matrix_16_16 és apply_filters")
    for szin in _szinek():
        print(_matrix_sor(szin))

    mintak = (
        ((255, 0, 0), (81, 139, 204)),
        ((0, 255, 0), (255, 17, 91)),
        ((0, 0, 255), (23, 199, 255)),
        ((1, 254, 255), (255, 0, 0)),
        ((254, 1, 255), (0, 255, 0)),
        ((255, 255, 1), (0, 0, 255)),
        ((17, 132, 241), (128, 128, 128)),
        ((255, 128, 1), (1, 254, 255)),
        ((254, 254, 254), (254, 1, 255)),
        ((1, 1, 1), (255, 255, 255)),
        ((254, 255, 1), (37, 81, 142)),
        ((1, 255, 254), (249, 193, 7)),
    )
    for feherpont, bemenet in mintak:
        print(_lanc_sor(feherpont, bemenet))


if __name__ == "__main__":
    main()
