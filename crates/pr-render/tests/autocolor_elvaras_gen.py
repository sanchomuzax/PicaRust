"""A PicasaPy 0740144f teljes színláncának autocolor mérőprogramja."""

from __future__ import annotations

import csv
import logging
import sys
import warnings

import numpy as np

from picasapy.ini.filters import parse_filters
from picasapy.render.chain import apply_filters


_COMMIT = "0740144f550d87ebb29e5e62cfdb70683f141ad2"
_KORLAT = 1 << 24


def _minta(szelesseg: int, magassag: int) -> np.ndarray:
    index = np.arange(szelesseg * magassag, dtype=np.uint32).reshape(magassag, szelesseg)
    voros = np.array((128, 132, 132, 136, 136), dtype=np.uint8)[index % 5]
    return np.stack(
        (
            voros,
            np.full((magassag, szelesseg), 128, dtype=np.uint8),
            np.full((magassag, szelesseg), 128, dtype=np.uint8),
        ),
        axis=-1,
    ).astype(np.uint8)


def _kerekitesi_felezo(pozitiv: bool) -> np.ndarray:
    vorosek = (132, 136) if pozitiv else (124, 120)
    return np.array([[[vorosek[0], 128, 128], [vorosek[1], 128, 128]]], dtype=np.uint8)


def _kuszobkep(feletti: bool) -> np.ndarray:
    if feletti:
        szelesseg, magassag = 8192, 4784
        kozeppont = _KORLAT + 1
        elterest = 20_379_442
    else:
        szelesseg, magassag = 4096, 4096
        kozeppont = _KORLAT // 2
        elterest = _KORLAT // 2
    kep = np.zeros((magassag, szelesseg, 3), dtype=np.uint8)
    lapos = kep.reshape(-1, 3)
    eltolodas = 0 if feletti else 1
    lapos[:kozeppont] = (128 + 4 * eltolodas, 128, 128)
    lapos[kozeppont : kozeppont + elterest] = (136, 128, 128)
    return kep


def _rekesz_hatarok() -> np.ndarray:
    szinek = np.array(
        [
            [40, 31, 40],
            [40, 32, 32],
            [240, 224, 224],
            [240, 225, 240],
            [64, 128, 128],
            [65, 128, 128],
            [254, 127, 127],
            [253, 127, 127],
            [128, 128, 128],
        ],
        dtype=np.uint8,
    )
    return np.repeat(szinek, 8, axis=0).reshape(1, -1, 3)


def _ervenytelen_parok() -> np.ndarray:
    szinek = np.array([[40, 31, 40], [240, 225, 240]], dtype=np.uint8)
    return np.tile(szinek, (8, 1)).reshape(1, -1, 3)


def _szazalek_szorzo_hatar() -> np.ndarray:
    szinek = np.array(
        [
            [48, 65, 159],
            [49, 125, 76],
            [180, 42, 108],
            [85, 122, 106],
        ],
        dtype=np.uint8,
    )
    return np.tile(szinek, (2, 1)).reshape(1, -1, 3)


def _paratlan_zold_voros_hatar() -> np.ndarray:
    return np.array([[[65, 129, 129]]], dtype=np.uint8)


def _tavoli_rekesz_128() -> np.ndarray:
    tavoli = np.repeat(np.array([[18, 34, 34]], dtype=np.uint8), 128, axis=0)
    masik = np.repeat(np.array([[55, 34, 34]], dtype=np.uint8), 85, axis=0)
    return np.concatenate((tavoli, masik)).reshape(1, -1, 3)


def _esetek() -> list[tuple[str, str, str, np.ndarray, bool]]:
    return [
        ("kis_1xn", "autocolor=1;", "autocolor=1;", _minta(1, 20), True),
        ("paratlan_nem_negyzetes", "autocolor=1;", "autocolor=1;", _minta(5, 3), True),
        ("paros_nem_negyzetes", "autocolor=1;", "autocolor=1;", _minta(4, 7), True),
        ("fel_kerekites_pozitiv", "autocolor=1;", "autocolor=1;", _kerekitesi_felezo(True), True),
        ("fel_kerekites_negativ", "autocolor=1;", "autocolor=1;", _kerekitesi_felezo(False), True),
        ("rekesz_hatarok", "autocolor=1;", "autocolor=1;", _rekesz_hatarok(), True),
        ("ervenytelen_parok", "autocolor=1;", "autocolor=1;", _ervenytelen_parok(), True),
        (
            "szazalek_szorzo_hatar",
            "autocolor=1;",
            "autocolor=1;",
            _szazalek_szorzo_hatar(),
            True,
        ),
        (
            "paratlan_zold_voros_hatar",
            "autocolor=1;",
            "autocolor=1;",
            _paratlan_zold_voros_hatar(),
            True,
        ),
        (
            "tavoli_rekesz_128",
            "autocolor=1;",
            "autocolor=1;",
            _tavoli_rekesz_128(),
            True,
        ),
        ("zaroures_param", "autocolor=1,;", "autocolor=1,;", _minta(5, 3), True),
        (
            "hibas_arity_prefix",
            "autocolor=1,999;Invert=1;",
            "",
            _minta(5, 3),
            True,
        ),
        ("nagy_64", "autocolor=1;", "autocolor=1;", _minta(64, 64), True),
        ("pixelhatar_2pow24", "autocolor=1;", "autocolor=1;", _kuszobkep(False), False),
        ("pixelhatar_felett", "autocolor=1;", "autocolor=1;", _kuszobkep(True), False),
    ]


def _mintapontok(nev: str, kep: np.ndarray, teljes: bool) -> list[int]:
    pixelszam = kep.shape[0] * kep.shape[1]
    if teljes:
        return list(range(pixelszam))
    kozeppont = (_KORLAT + 1) if nev == "pixelhatar_felett" else (_KORLAT // 2)
    elterest = 20_379_442 if nev == "pixelhatar_felett" else (_KORLAT // 2)
    if nev == "pixelhatar_2pow24":
        return [0, kozeppont - 1, kozeppont, pixelszam - 1]
    return sorted(
        {
            0,
            kozeppont - 1,
            kozeppont,
            kozeppont + elterest - 1,
            kozeppont + elterest,
            pixelszam - 1,
        }
    )


def main() -> None:
    logging.disable(logging.CRITICAL)
    warnings.filterwarnings("ignore", category=RuntimeWarning)
    print(f"# Forrás: PicasaPy {_COMMIT}, parse_filters + apply_filters teljes lánc")
    print(
        "# Előállító parancs: mkdir -p .tmp/picasapy-0740144f && "
        "git -C \"$PICASAPY_REPO\" archive "
        f"{_COMMIT} src/picasapy | tar -x -C .tmp/picasapy-0740144f && "
        "PYTHONDONTWRITEBYTECODE=1 "
        "PYTHONPATH=.tmp/picasapy-0740144f/src python3 "
        "crates/pr-render/tests/autocolor_elvaras_gen.py > "
        "crates/pr-render/tests/autocolor_elvaras.csv"
    )
    print(
        "# Sor: P, eset, szélesség, magasság, index, bemeneti RGB hex, kimeneti RGB hex; "
        "a nagy képeknél a kiválasztott pontok teljes PicasaPy-kimenete szerepel."
    )
    print(
        "# A hibás aritású eset elvárása a PicaRust által megtartott üres láncelőtag "
        "PicasaPy-futtatása, a #165 szabálya szerint."
    )
    writer = csv.writer(sys.stdout, lineterminator="\n")
    for nev, rust_lanc, mert_lanc, bemenet, teljes in _esetek():
        print(f"# {nev}: Rust-lánc={rust_lanc!r}, mért PicasaPy-lánc={mert_lanc!r}")
        picasapy_ops = parse_filters(mert_lanc)
        kimenet = apply_filters(bemenet, picasapy_ops).image
        bemenet_lapos = bemenet.reshape(-1, 3)
        kimenet_lapos = kimenet.reshape(-1, 3)
        szelesseg = bemenet.shape[1]
        magassag = bemenet.shape[0]
        for index in _mintapontok(nev, bemenet, teljes):
            be = "".join(f"{int(csatorna):02x}" for csatorna in bemenet_lapos[index])
            ki = "".join(f"{int(csatorna):02x}" for csatorna in kimenet_lapos[index])
            writer.writerow(("P", nev, szelesseg, magassag, index, be, ki))


if __name__ == "__main__":
    main()
