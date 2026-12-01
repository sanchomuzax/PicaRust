"""A PicasaPy 0740144f teljes colorfix láncának elvárásait állítja elő."""

from __future__ import annotations

import math

import numpy as np

from picasapy.ini.filters import parse_filters
from picasapy.render.chain import apply_filters


def _kis_kep() -> np.ndarray:
    return np.array(
        [
            [[0, 0, 0], [1, 1, 1], [17, 132, 241], [81, 139, 204]],
            [[127, 128, 129], [128, 128, 128], [254, 254, 254], [255, 255, 255]],
        ],
        dtype=np.uint8,
    )


def _nagy_kep() -> np.ndarray:
    y, x = np.indices((19, 31), dtype=np.uint16)
    return np.stack(
        ((x * 37 + y * 13) % 256, (x * 11 + y * 29 + 1) % 256, (x * 17 + y * 7 + 255) % 256),
        axis=-1,
    ).astype(np.uint8)


def _futtat_lanc(kep: np.ndarray, lanc: str) -> np.ndarray:
    ops = parse_filters(lanc)
    eredmeny, _ = apply_filters(kep, ops)
    return eredmeny


def _teljes_lanc(kep: np.ndarray, parameterek: tuple[str, ...]) -> np.ndarray:
    mezok = "" if not parameterek else "," + ",".join(parameterek)
    return _futtat_lanc(kep, f"colorfix=1{mezok};")


def _hex(kep: np.ndarray) -> str:
    return kep.tobytes().hex()


def _teljes_lanc_esetek() -> list[tuple[str, tuple[str, ...], np.ndarray]]:
    kis = _kis_kep()
    nagy = _nagy_kep()
    i64_hatar = 2.0**55
    return [
        ("hianyzo_parameterek", (), kis),
        ("ures_mezok", ("", ""), kis),
        ("hianyzo_homerseklet", ("", "ffff0000"), kis),
        ("homerseklet_hibas_szinnel", ("0.25", "nothex"), kis),
        ("szin_rovid_4", ("0", "ffff"), kis),
        ("szin_rovid_5", ("0", "abcde"), kis),
        ("szin_6_jegy", ("0", "ff8000"), kis),
        ("szin_8_jegy", ("", "ffff8000"), kis),
        ("szin_8_jegy_utan_csonkitva", ("0", "ffff8000feed"), kis),
        ("szin_ures", ("", ""), kis),
        ("szin_nem_hex", ("", "nothex"), kis),
        ("szin_kettosponttal", ("", "#ff0000"), kis),
        ("szin_szokozokkel", ("0", "  ffff0000  "), kis),
        ("nulla_feherpont", ("0", "00000000"), kis),
        ("homerseklet_elony", ("0.25", "ff4010"), kis),
        ("homerseklet_hideg", ("-0.25", "ff4010"), kis),
        ("tartomany_felett", ("0.75", "xyz"), kis),
        ("tartomany_alatt", ("-0.75", "xyz"), kis),
        ("felso_felre_kerekitesi_hatarnal", ("0.123046875", "xyz"), kis),
        ("also_felre_kerekitesi_hatarnal", ("-0.123046875", "xyz"), kis),
        ("meleg_zold_hatar_felett", ("0.00390625", "xyz"), kis),
        ("meleg_zold_hatar_alatt", ("-0.00390625", "xyz"), kis),
        ("szam_hibas", ("nem-szam", "ff0000"), kis),
        ("nem_veges_nan", ("nan", "ff0000"), kis),
        ("nem_veges_inf", ("inf", "ff0000"), kis),
        ("nem_veges_minus_inf", ("-inf", "ff0000"), kis),
        ("tulfutas_inf", ("1e309", "ff0000"), kis),
        ("homerseklet_egyben_hex_szin", ("000010", "xyz"), kis),
        ("regi_sorrend_homerseklet_nelkul", ("ff4010",), kis),
        ("regi_sorrend_homerseklettel", ("ff4010", "0.25"), kis),
        ("regi_sorrend_masodik_mezo_hex", ("ffff0000", "123456"), kis),
        ("regi_sorrend_7_jegy_nem_szam", ("ff40100", "123456"), kis),
        ("regi_sorrend_szokozzel_az_elott", (" ff4010", "0.25"), kis),
        ("regi_sorrend_8_jegyu_szinnel", ("ffff4010", "0.25"), kis),
        ("ket_ervenyes_szin_elso_nyer", ("0.25", "ff0000", "00ff00"), kis),
        ("homerseklet_szokozokkel", (" 0.25 ", "xyz"), kis),
        ("homerseklet_csak_szokoz", ("   ", "ff0000"), kis),
        ("homerseklet_512", ("512", "xyz"), kis),
        ("homerseklet_minusz_512", ("-512", "xyz"), kis),
        ("homerseklet_123456", ("123456", "xyz"), kis),
        ("homerseklet_zold_hatar_8", ("0.03125", "xyz"), kis),
        ("homerseklet_i64_folotti_veges", ("1e30", "xyz"), kis),
        (
            "homerseklet_i64_felso_hatar_alatt",
            (repr(math.nextafter(i64_hatar, 0.0)), "xyz"),
            kis,
        ),
        ("homerseklet_i64_felso_hatar_folott", (repr(i64_hatar), "xyz"), kis),
        (
            "homerseklet_i64_also_hatar_felett",
            (repr(-i64_hatar), "xyz"),
            kis,
        ),
        (
            "homerseklet_i64_also_hatar_alatt",
            (repr(math.nextafter(-i64_hatar, -math.inf)), "xyz"),
            kis,
        ),
        ("nagy_kep_homerseklet_es_feherpont", ("0.35", "fff07f20"), nagy),
    ]


def _valtozo_aritasu_lanc_esetek() -> list[tuple[str, str, tuple[str, ...], np.ndarray]]:
    kis = _kis_kep()
    return [
        ("hianyzo_feherpontmezovel", "Invert=1", ("0.25",), kis),
        ("ures_zaro_mezovel", "Invert=1", ("0.25", ""), kis),
        ("felesleges_mezovel", "Invert=1", ("0.25", "ff0000", "extra"), kis),
    ]


def main() -> None:
    print("# PicasaPy 0740144f: parse_filters -> apply_filters, a colorfix teljes lánca")
    print(
        "# Előállító parancs: mkdir -p .tmp/picasapy-0740144f && git -C \"$PICAPY_SRC\" "
        "archive 0740144f src/picasapy | tar -x -C .tmp/picasapy-0740144f && "
        "PYTHONPATH=.tmp/picasapy-0740144f/src python3 "
        "crates/pr-render/tests/colorfix_elvaras_gen.py > "
        "crates/pr-render/tests/colorfix_elvaras.csv"
    )
    print("# Forrás: picasapy.ini.filters.parse_filters és picasapy.render.chain.apply_filters")
    print("# P,<eset>,<paraméterszám>,<mező0>,<mező1>,<mező2>,<szélesség>,<magasság>,<bemenet>,<kimenet>")
    print("# C,<eset>,<előtag>,<paraméterszám>,<mező0>,<mező1>,<mező2>,<szélesség>,<magasság>,<bemenet>,<kimenet>")
    print("# P: a colorfix teljes PicasaPy-lánca. C: változó aritású colorfix lépés a teljes PicasaPy-láncban.")

    for nev, parameterek, kep in _teljes_lanc_esetek():
        kimenet = _teljes_lanc(kep, parameterek)
        mezok = (*parameterek, "", "", "")[:3]
        print(
            ",".join(
                (
                    "P",
                    nev,
                    str(len(parameterek)),
                    *mezok,
                    str(kep.shape[1]),
                    str(kep.shape[0]),
                    _hex(kep),
                    _hex(kimenet),
                )
            )
        )

    for nev, elotag, parameterek, kep in _valtozo_aritasu_lanc_esetek():
        mezok = (*parameterek, "", "")[:3]
        szuro = ",".join(parameterek)
        lanc = f"{elotag};colorfix=1,{szuro};Invert=1;"
        kimenet = _futtat_lanc(kep, lanc)
        print(
            ",".join(
                (
                    "C",
                    nev,
                    elotag,
                    str(len(parameterek)),
                    mezok[0],
                    mezok[1],
                    mezok[2],
                    str(kep.shape[1]),
                    str(kep.shape[0]),
                    _hex(kep),
                    _hex(kimenet),
                )
            )
        )


if __name__ == "__main__":
    main()
