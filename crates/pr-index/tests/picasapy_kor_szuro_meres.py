"""A kor-szuro PicasaPy-kimenete Rust próbákhoz."""

from __future__ import annotations

import argparse
import datetime as dt
import json
import random
import struct
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.dont_write_bytecode = True

NAP_MIKRO = 86_400_000_000


def rust_szoveg(ertek: str) -> str:
    return json.dumps(ertek, ensure_ascii=False)


def rust_float(ertek: float) -> str:
    bitek = struct.unpack(">Q", struct.pack(">d", ertek))[0]
    return f"f64::from_bits(0x{bitek:016x})"


def idopont_sorok(datum: dt.datetime, behuzas: int, mezo: str, opcio: bool = False):
    eltolas = datum.utcoffset()
    eltolas_mikroszekundum = (
        None if eltolas is None else int(eltolas.total_seconds() * 1_000_000)
    )
    eltolas_rust = (
        "None"
        if eltolas_mikroszekundum is None
        else f"Some({eltolas_mikroszekundum})"
    )
    mikro = (
        (datum.hour * 60 + datum.minute) * 60 + datum.second
    ) * 1_000_000 + datum.microsecond
    pad = " " * behuzas
    burkolo = "Some(" if opcio else ""
    zaras = "})," if opcio else "},"
    return [
        f"{pad}{mezo}: {burkolo}Idopont {{",
        f"{pad}    datum_ordinal: {datum.toordinal()},",
        f"{pad}    mikroszekundum: {mikro},",
        f"{pad}    zonaeltolas_mikroszekundum: {eltolas_rust},",
        f"{pad}{zaras}",
    ]


def forditasok(ts_ut: Path) -> dict[str, str]:
    gyoker = ET.parse(ts_ut).getroot()
    forrasok = {
        "Pictures up to %d days old.",
        "Pictures up to %d weeks old.",
        "Pictures up to %d months old.",
        "Pictures up to %d years old.",
        "Date Range: ",
    }
    eredmeny = {}
    for uzenet in gyoker.iter("message"):
        forras = uzenet.findtext("source")
        if forras not in forrasok:
            continue
        forditas = uzenet.findtext("translation")
        if forditas is None:
            raise RuntimeError(f"Hiányzó fordítás: {forras!r}")
        eredmeny[forras] = forditas
    if set(eredmeny) != forrasok:
        raise RuntimeError("Nem található meg mind az öt hivatalos magyar felirat")
    return eredmeny


def csuszka_mintak():
    import math

    hatarok = {
        "hetek_napok": 30.0,
        "honapok_hetek": 70.0,
        "evek_honapok": 390.0,
    }
    mintak = [
        ("nincs_szures", 0.0, dt.datetime(2024, 3, 2, 12, 34, 56, 123456)),
        ("nagyon_kicsi", 1e-9, dt.datetime(2025, 1, 1, 0, 0, 0, 654321)),
        ("kozepe", 0.5, dt.datetime(2024, 3, 2, 12, 34, 56, 123456)),
        ("kozel_egy", 0.9, dt.datetime(2025, 5, 1, 1, 23, 45, 654321)),
        ("vegpont", 1.0, dt.datetime(2024, 3, 2, 12, 34, 56, 123456)),
        (
            "fix_idozona",
            1.0,
            dt.datetime(
                2025,
                1,
                1,
                0,
                30,
                0,
                123456,
                tzinfo=dt.timezone(dt.timedelta(hours=1)),
            ),
        ),
    ]
    for cimke, nap in hatarok.items():
        hatar_s = 1.0 - math.log2(nap - 1.0) / 13.0
        for oldal, eltol in (("kicsit_fele", -1e-8), ("kicsit_tul", 1e-8)):
            mintak.append(
                (
                    f"{cimke}_{oldal}",
                    hatar_s + eltol,
                    dt.datetime(2024, 3, 2, 12, 34, 56, 123456),
                )
            )
    return mintak


def felirat_mintak():
    return (
        ("csonkolas_29_9", 29.9),
        ("nap_hatar", 30.0),
        ("het_csonkolas", 69.9),
        ("het_hatar", 70.0),
        ("honap_csonkolas", 299.9),
        ("honap_12", 370.0),
        ("ev_hatar_alatt", 389.9),
        ("ev_hatar", 390.0),
        ("negativ_nap", -0.9),
    )


def vagopont_mintak():
    mintak = [
        ("tort_nap", 0.1, dt.datetime(2024, 3, 1, 0, 0, 0, 123456)),
        ("fel_nap", 0.5, dt.datetime(2024, 3, 1, 0, 0, 0, 123456)),
        ("leap_nap", 2.0, dt.datetime(2024, 3, 2, 12, 34, 56, 123456)),
        ("fel_mikro", 0.5 / NAP_MIKRO, dt.datetime(2024, 3, 1)),
        ("masfel_mikro", 1.5 / NAP_MIKRO, dt.datetime(2024, 3, 1)),
        ("minusz_fel_mikro", -0.5 / NAP_MIKRO, dt.datetime(2024, 3, 1)),
    ]
    most = dt.datetime.fromordinal(731645) + dt.timedelta(microseconds=11271727220)
    ellenpelda = 2.86818279671875
    mintak.append(("kerekitesi_ellenpelda", ellenpelda, most))

    generator = random.Random(235)
    talalatok = 0
    for _ in range(1_000_000):
        nap = generator.uniform(1.0, 8193.0)
        delta = dt.timedelta(days=nap)
        pythont_mikro = (
            delta.days * NAP_MIKRO + delta.seconds * 1_000_000 + delta.microseconds
        )
        regi_mikro = round(nap * NAP_MIKRO)
        if pythont_mikro == regi_mikro:
            continue
        talalatok += 1
        mintak.append((f"kerekitesi_{talalatok:02}", nap, most))
        if talalatok == 20:
            break
    if talalatok != 20:
        raise RuntimeError("Nem gyűlt össze 20 PicasaPy-től eltérő kerekítési minta")
    return tuple(mintak)


def tabla(picasapy_src: Path) -> str:
    sys.path.insert(0, str(picasapy_src / "src"))
    from picasapy.app.kor_szuro import felirat, napok, sav_felirat, vagopont

    hu = forditasok(picasapy_src / "src/picasapy/app/i18n/picasapy_hu.ts")

    def tr_en(forras: str) -> str:
        return forras

    def tr_hu(forras: str) -> str:
        return hu[forras]

    sorok = [
        "use pr_index::kor_szuro::Idopont;",
        "",
        "pub struct CsuszkaMinta {",
        "    pub nev: &'static str,",
        "    pub s: f64,",
        "    pub most: Idopont,",
        "    pub napok: Option<f64>,",
        "    pub vagopont: Option<Idopont>,",
        "    pub felirat_angol: Option<&'static str>,",
        "    pub felirat_magyar: Option<&'static str>,",
        "    pub sav_angol: Option<&'static str>,",
        "    pub sav_magyar: Option<&'static str>,",
        "}",
        "",
        "pub struct CsuszkaHibaMinta {",
        "    pub s: f64,",
        "    pub tipus: &'static str,",
        "}",
        "",
        "pub struct FeliratMinta {",
        "    pub nev: &'static str,",
        "    pub nap: f64,",
        "    pub angol: &'static str,",
        "    pub magyar: &'static str,",
        "    pub sav_angol: &'static str,",
        "    pub sav_magyar: &'static str,",
        "}",
        "",
        "pub struct VagopontMinta {",
        "    pub nev: &'static str,",
        "    pub nap: f64,",
        "    pub most: Idopont,",
        "    pub vagopont: Idopont,",
        "}",
        "",
        "pub const CSUSZKA_MINTAK: &[CsuszkaMinta] = &[",
    ]
    for nev, s, most in csuszka_mintak():
        nap = napok(s)
        if nap is None:
            felirat_mezok = (
                "        felirat_angol: None,",
                "        felirat_magyar: None,",
                "        sav_angol: None,",
                "        sav_magyar: None,",
            )
        else:
            felirat_mezok = (
                f"        felirat_angol: Some({rust_szoveg(felirat(nap, tr_en))}),",
                f"        felirat_magyar: Some({rust_szoveg(felirat(nap, tr_hu))}),",
                f"        sav_angol: Some({rust_szoveg(sav_felirat(nap, tr_en))}),",
                f"        sav_magyar: Some({rust_szoveg(sav_felirat(nap, tr_hu))}),",
            )
        sorok.extend(
            (
                "    CsuszkaMinta {",
                f"        nev: {rust_szoveg(nev)},",
                f"        s: {rust_float(s)},",
            )
        )
        sorok.extend(idopont_sorok(most, 8, "most"))
        nap_rust = "None" if nap is None else f"Some({rust_float(nap)})"
        sorok.append(f"        napok: {nap_rust},")
        if nap is None:
            sorok.append("        vagopont: None,")
        else:
            sorok.extend(
                idopont_sorok(vagopont(nap, most), 8, "vagopont", opcio=True)
            )
        sorok.extend(felirat_mezok)
        sorok.append("    },")
    sorok.extend(
        (
            "];",
            "",
            "pub const HIBAS_CSUSZKA_MINTAK: &[CsuszkaHibaMinta] = &[",
        )
    )
    for s in (-0.1, 1.0000001, float("nan"), float("inf"), float("-inf")):
        try:
            napok(s)
        except ValueError as hiba:
            sorok.extend(
                (
                    "    CsuszkaHibaMinta {",
                    f"        s: {rust_float(s)},",
                    f"        tipus: {rust_szoveg(type(hiba).__name__)},",
                    "    },",
                )
            )
        else:
            raise RuntimeError(f"A Python csúszka váratlanul elfogadta: {s}")
    sorok.extend(("];", "", "pub const FELIRAT_MINTAK: &[FeliratMinta] = &["))
    for nev, nap in felirat_mintak():
        en = felirat(nap, tr_en)
        hu_felirat = felirat(nap, tr_hu)
        sorok.extend(
            (
                "    FeliratMinta {",
                f"        nev: {rust_szoveg(nev)},",
                f"        nap: {rust_float(nap)},",
                f"        angol: {rust_szoveg(en)},",
                f"        magyar: {rust_szoveg(hu_felirat)},",
                f"        sav_angol: {rust_szoveg(sav_felirat(nap, tr_en))},",
                f"        sav_magyar: {rust_szoveg(sav_felirat(nap, tr_hu))},",
                "    },",
            )
        )
    sorok.extend(("];", "", "pub const VAGOPONT_MINTAK: &[VagopontMinta] = &["))
    for nev, nap, most in vagopont_mintak():
        sorok.extend(
            (
                "    VagopontMinta {",
                f"        nev: {rust_szoveg(nev)},",
                f"        nap: {rust_float(nap)},",
            )
        )
        sorok.extend(idopont_sorok(most, 8, "most"))
        sorok.extend(idopont_sorok(vagopont(nap, most), 8, "vagopont"))
        sorok.append("    },")
    sorok.extend(("];", ""))
    return "\n".join(sorok)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy-src", type=Path, required=True)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    meres = tabla(args.picasapy_src.resolve())
    beagyazott = Path(__file__).parent / "orak" / "picasapy_kor_szuro_minta.rs"
    if args.check:
        if beagyazott.read_text(encoding="utf-8") != meres:
            print("A mért kimenet eltér a beágyazott Rust táblától", file=sys.stderr)
            return 1
        return 0
    sys.stdout.write(meres)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
