"""A tartalék leírás, a konstansok és az átfogó lenyomatok mérőszkriptje."""
from __future__ import annotations


from objektiv_meres_canon import rekesz_bitek
from objektiv_meres_kozos import (
    bits_f32,
    bits_f64,
    f64_bits,
    fnv,
    lezar,
    rs_bool,
    rs_str,
    tomb,
    MEZOK,
    STAT,
)


def tartalek_forras(M) -> str:
    esetek: dict[str, list[str]] = {"AGAK": [], "REKESZ": [], "GYUJTO": [], "HATAR": []}

    def felvesz(csoport: str, cimke: str, ertekek):
        bitek = [f64_bits(float(x)) for x in ertekek]
        szoveg = M._tartalek_leiras(*[bits_f64(b) for b in bitek])
        esetek[csoport].append(
            f"    Eset {{ cimke: {rs_str(cimke)}, bitek: [{', '.join(f'0x{b:016x}' for b in bitek)}], vart: {rs_str(szoveg)} }},"
        )

    alap = (35.0, 105.0, 3.5, 4.5)
    for maszk in range(16):
        felvesz("AGAK", f"maszk {maszk:04b}", [alap[j] if maszk >> j & 1 else 0.0 for j in range(4)])
    szamok = [
        1.0, 1.4, 1.7, 1.8, 2.0, 2.8, 3.5, 4.0, 5.6, 8.0, 9.5, 9.95, 9.96, 11.0, 16.0, 22.0, 32.0, 64.0, 99.4, 99.5, 99.6,
        100.0, 101.0, 125.0, 999.0, 1e4, 1e5, 1e10, 1e22, 3.4028234663852886e38, 0.5, 0.125, 0.375, 1.25, 2.75, 12.5,
        0.015625, 0.0625, 0.1, 0.01, 0.001, 0.0001, 0.00012345, 0.000099999, 0.000099, 1e-5, 2.5e-5, 1.2345e-10, 0.995, 0.9951,
        0.94999, 0.95, 1.7999999523162842, 4.0000004768371582, 5.599999904632568, 1.0000001, 19.5, 0.0049999, 0.00995,
    ]
    for x in szamok:
        felvesz("REKESZ", f"rekesz min {x!r}", [0.0, 0.0, x, 0.0])
    for x in (1.4142135381698608, 2.5, 99.5, 1e5, 0.0001):
        felvesz("REKESZ", f"rekesz tartomány {x!r}", [0.0, 0.0, x, x * 2])
    felvesz("REKESZ", "rekesz min és max szóköz nélkül gyújtó nélkül", [0.0, 0.0, 2.8, 5.6])
    felvesz("REKESZ", "gyújtó mm, rekesz max nélkül", [50.0, 0.0, 1.8, 0.0])
    for x in (35.0, 35.9999, 35.0000001, 0.5, 0.999, 1.0, 5.0, 24.99999, 1e10, 1e15, 1e22, 1e25, 1e30, 3.4028234663852886e38,
              123456789.0, 16777217.0, -0.5, -0.0000001, -3.7, -35.0):
        felvesz("GYUJTO", f"gyújtó min {x!r}", [x, 0.0, 0.0, 0.0])
    for x in (105.0, 105.9999, 1e10, 3.4028234663852886e38, -105.5):
        felvesz("GYUJTO", f"gyújtó tartomány {x!r}", [35.0, x, 0.0, 0.0])
    szamokat = [bits_f32(b) for b in (*range(0, 12), 0x80000000, 0x80000001, 0x80000008, 0x00800000, 0x3F800000, 0x7F800000, 0xFF800000, 0x7FC00000)]
    szamokat += [7.5 * 2.0**-149, 7.4 * 2.0**-149, 7.6 * 2.0**-149, 8 * 2.0**-149, 2.0**-1074, 1e-300, -1e-300, 2.0**-149 * 0.5,
                 2.0**-149 * 0.50000001, 7.49999999 * 2.0**-149, 8.5 * 2.0**-149]
    for x in szamokat:
        felvesz("HATAR", f"gyújtó min bitjei {f64_bits(x):#018x}", [x, 0.0, 0.0, 0.0])
        felvesz("HATAR", f"rekesz min bitjei {f64_bits(x):#018x}", [0.0, 0.0, x, 0.0])
    # Átfogó vizsgálatok: összegző FNV-1a lenyomat a PicasaPy kimenetéről (a kimenet túl nagy a felsoroláshoz).
    rekesz = fnv(b"".join(b.to_bytes(4, "little") for b in rekesz_bitek(M)))
    allapot, parok = 220, b""
    for _ in range(20000):
        allapot = (allapot * 6364136223846793005 + 1442695040888963407) & 0xFFFFFFFFFFFFFFFF
        a = (allapot >> 40) & 0xFFFF
        allapot = (allapot * 6364136223846793005 + 1442695040888963407) & 0xFFFFFFFFFFFFFFFF
        b = max(1, (allapot >> 40) & 0xFFFF)
        parok += M._bitminta(M._f32(a / b)).to_bytes(4, "little")
    gyujto_parok = fnv(parok)
    szoveg_rekesz = fnv(b"".join(M._tartalek_leiras(0.0, 0.0, M._f32(2.0 ** (e / 64)), 0.0).encode() + b"\n" for e in range(0x10000)))
    szoveg_gyujto = fnv(b"".join(M._tartalek_leiras(M._f32(e / 7), 0.0, 0.0, 0.0).encode() + b"\n" for e in range(0x10000)))
    szoveg_nikon = fnv(b"".join(
        M._tartalek_leiras(5 * M._nikon_g(b), 5 * M._nikon_g(b), M._nikon_g(b), M._nikon_g(b)).encode() + b"\n" for b in range(256)
    ))
    szoveg_nikon_egy = fnv(b"".join(
        M._tartalek_leiras(5 * M._nikon_g(b), 0.0, M._nikon_g(b), 0.0).encode() + b"\n" for b in range(256)
    ))
    tabla = M._tabla()
    canon_lenyomat = fnv(b"".join(
        r["lens_type"].to_bytes(2, "little") + b"".join(M._bitminta(r[k]).to_bytes(4, "little") for k in MEZOK) + r["nev"].encode() + b"\0"
        for r in tabla["canon"]
    ))
    nikon_lenyomat = fnv(b"".join(int(r["lens_id"].upper(), 16).to_bytes(8, "little") + r["nev"].encode() + b"\0" for r in tabla["nikon"]))
    STAT["lenyomat sorok"] = 1
    verziok = ", ".join(f"({rs_str(v.decode())}, {M._NIKON_VERZIOK[v][0]}, {rs_bool(M._NIKON_VERZIOK[v][1])})" for v in sorted(M._NIKON_VERZIOK))
    sorok: list[str] = [
        "pub(super) struct Eset {",
        "    pub(super) cimke: &'static str,",
        "    /// A négy f64 bitmintája: gyújtó min, gyújtó max, rekesz min, rekesz max.",
        "    pub(super) bitek: [u64; 4],",
        "    pub(super) vart: &'static str,",
        "}",
        "",
        "/// A PicasaPy konstansai (`ULP_TURES`, `_CANON_MIN_ELEM`, ...) futtatva kiolvasva.",
        f"pub(super) const ULP_TURES: u32 = {M.ULP_TURES};",
        f"pub(super) const CANON_MIN_ELEM: usize = {M._CANON_MIN_ELEM};",
        f"pub(super) const CANON_LENS_TYPE_MAX: i64 = {M._CANON_LENS_TYPE_MAX};",
        f"pub(super) const NIKON_LENS_TYPE_MAX: i64 = {M._NIKON_LENS_TYPE_MAX};",
        f"pub(super) const NIKON_P_HOSSZ: usize = {M._NIKON_P_HOSSZ};",
        f"pub(super) const NIKON_TITKOS_KEZDET: usize = {M._NIKON_TITKOS_KEZDET};",
        f"pub(super) const NIKON_D50_KULCS: u32 = {M._NIKON_D50_KULCS};",
        f"pub(super) const NIKON_ALAP_KULCS: u32 = {M._NIKON_ALAP_KULCS};",
        "/// A `LensData` verziói: előtag, a 7 bájt eltolása, titkosított-e (rendezve).",
        "#[rustfmt::skip]",
        f"pub(super) const NIKON_VERZIOK: &[(&str, usize, bool)] = &[{verziok}];",
        "",
        "/// A táblák lenyomata (FNV-1a 64): a PicasaPy táblájából számolva.",
        f"pub(super) const CANON_DARAB: usize = {len(tabla['canon'])};",
        f"pub(super) const NIKON_DARAB: usize = {len(tabla['nikon'])};",
        f"pub(super) const CANON_LENYOMAT: u64 = 0x{canon_lenyomat:016x};",
        f"pub(super) const NIKON_LENYOMAT: u64 = 0x{nikon_lenyomat:016x};",
        "",
        "/// Átfogó vizsgálatok lenyomata (FNV-1a 64) a PicasaPy kimenetéről.",
        "/// A rekesz: `_f32(2.0 ** (e / 64))` bitjei, e = 0..=65535, 4 bájt little endian.",
        f"pub(super) const REKESZ_LENYOMAT: u64 = 0x{rekesz:016x};",
        "/// A gyújtó: `_f32(a / b)` bitjei 20000 párra (LCG: x = x * 6364136223846793005 + 1442695040888963407, mod 2^64,",
        "/// kezdet 220, a = (x >> 40) & 0xFFFF, majd újabb lépés, b = max(1, (x >> 40) & 0xFFFF)).",
        f"pub(super) const GYUJTO_LENYOMAT: u64 = 0x{gyujto_parok:016x};",
        "/// A tartalék leírás szövege, soronként egy `\\n`-nel lezárva: rekesz min = `_f32(2 ** (e / 64))`, e = 0..=65535.",
        f"pub(super) const SZOVEG_REKESZ_LENYOMAT: u64 = 0x{szoveg_rekesz:016x};",
        "/// Gyújtó min = `_f32(e / 7)`, e = 0..=65535.",
        f"pub(super) const SZOVEG_GYUJTO_LENYOMAT: u64 = 0x{szoveg_gyujto:016x};",
        "/// A Nikon-ág: (5g, 5g, g, g), g = 2 ** (b / 24), b = 0..=255.",
        f"pub(super) const SZOVEG_NIKON_LENYOMAT: u64 = 0x{szoveg_nikon:016x};",
        "/// A Nikon-ág: (5g, 0, g, 0), g = 2 ** (b / 24), b = 0..=255.",
        f"pub(super) const SZOVEG_NIKON_EGY_LENYOMAT: u64 = 0x{szoveg_nikon_egy:016x};",
        "",
    ]
    docok = {
        "AGAK": "A négy mező nulla és nem nulla kombinációi (mind a 16 ág).",
        "REKESZ": "A `%.2g` formázás: kerekítés, kitevős alak, levágott nullák, döntetlenek.",
        "GYUJTO": "A gyújtó egészre csonkítása (`%d`), nagy és negatív értékekkel.",
        "HATAR": "A nem nulla próba 8 ULP-s határa f32 bitmintán, különleges értékekkel.",
    }
    for nev, sor in esetek.items():
        sorok += tomb("tartalek", nev, "Eset", sor, docok[nev])
    return lezar("tartalek", sorok)
