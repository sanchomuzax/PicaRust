"""A Canon-ág és a beágyazott tábla mérőszkriptje: tabla, canon_objektiv, canon_talalat."""
from __future__ import annotations

import math
import random
import sys
from collections import Counter

from objektiv_meres_kozos import (
    bits_f32,
    lezar,
    rs_bitek,
    rs_opt_str,
    rs_str,
    rs_talalat,
    tomb,
    MEZOK,
    STAT,
)

TOLTO_ELSO = 0xA5A5  # a Canon tömb első 22 eleme (a feloldó nem olvassa)
TOLTO_UTOLSO = 0x5A5A  # a Canon tömb 28. eleme utáni elemek


def tabla_forras(M) -> str:
    tabla = M._tabla()
    canon, nikon = tabla["canon"], tabla["nikon"]
    sorok = ["use super::{CanonRekord, NikonRekord};", ""]
    sorok += ["/// A Canon tábla: azonosító, a négyes f32 bitmintája, név (a PicasaPy táblájának sorrendjében).",
              "#[rustfmt::skip]", f"pub(super) static CANON: [CanonRekord; {len(canon)}] = ["]
    for r in canon:
        bitek = ", ".join(f"0x{M._bitminta(r[k]):08x}" for k in MEZOK)
        sorok.append(f"    CanonRekord {{ lens_type: {r['lens_type']}, bitek: [{bitek}], nev: {rs_str(r['nev'])} }},")
    sorok += ["];", ""]
    sorok += ["/// A Nikon tábla: a 8 bájtos azonosító (nagy bájtsorrend), név (a PicasaPy táblájának sorrendjében).",
              "#[rustfmt::skip]", f"pub(super) static NIKON: [NikonRekord; {len(nikon)}] = ["]
    for r in nikon:
        kulcs = r["lens_id"].upper()
        if len(kulcs) != 16 or int(kulcs, 16) < 0:
            sys.exit(f"rossz Nikon-kulcs a táblában: {kulcs}")
        sorok.append(f"    NikonRekord {{ kulcs: 0x{kulcs.lower()}, nev: {rs_str(r['nev'])} }},")
    sorok += ["];", ""]
    sorok += ["/// A visszafejtés két helyettesítő táblája (az exiftool `@xlat` tömbje).",
              "#[rustfmt::skip]", "pub(super) static NIKON_XLAT: [[u8; 256]; 2] = ["]
    for helyettesito in M._NIKON_XLAT:
        if len(helyettesito) != 256:
            sys.exit("a helyettesítő tábla nem 256 bájt")
        sorok.append("    [")
        for i in range(0, 256, 16):
            sorok.append("        " + ", ".join(f"0x{b:02x}" for b in helyettesito[i:i + 16]) + ",")
        sorok.append("    ],")
    sorok.append("];")
    return lezar("tabla", sorok)


# -- Canon: canon_objektiv --------------------------------------------------------------------


def canon_hiv(M, lens_type: int, bitek):
    return M.canon_objektiv(lens_type, *[None if b is None else bits_f32(b) for b in bitek])


def canon_forras(M) -> str:
    tabla = M._tabla()["canon"]
    bitek = [[M._bitminta(r[k]) for k in MEZOK] for r in tabla]
    esetek: dict[str, list[str]] = {"REKORDOK": [], "ULP": [], "HIANYZO": [], "ISMERETLEN": []}

    def felvesz(csoport: str, cimke: str, lens_type: int, b):
        vart = canon_hiv(M, lens_type, b)
        esetek[csoport].append(
            f"    Eset {{ cimke: {rs_str(cimke)}, lens_type: {lens_type}, bitek: {rs_bitek(b)}, vart: {rs_opt_str(vart)} }},"
        )

    for i, r in enumerate(tabla):
        felvesz("REKORDOK", f"rekord {i}", r["lens_type"], bitek[i])
    db = Counter(r["lens_type"] for r in tabla)
    nagy_tipus = max(db, key=lambda k: (db[k], -k))
    nagy = [i for i, r in enumerate(tabla) if r["lens_type"] == nagy_tipus]
    valasztek = sorted({0, 3, len(tabla) - 1, nagy[0], nagy[1], nagy[-1]})
    for i in valasztek:
        lt = tabla[i]["lens_type"]
        for f, mezo in enumerate(MEZOK):
            for d in (1, 7, 8, 9):
                for elojel in (1, -1):
                    uj = bitek[i][f] + elojel * d
                    if uj < 0:
                        continue
                    b = list(bitek[i])
                    b[f] = uj
                    felvesz("ULP", f"rekord {i} {mezo} {elojel * d:+d} ULP", lt, b)
        for d in (7, 8):
            for elojel in (1, -1):
                if any(x + elojel * d < 0 for x in bitek[i]):
                    continue
                b = [x + elojel * d for x in bitek[i]]
                felvesz("ULP", f"rekord {i} mind a négy {elojel * d:+d} ULP", lt, b)
    for i in valasztek:
        lt = tabla[i]["lens_type"]
        felvesz("HIANYZO", f"rekord {i} a nulla mezők hiányzók", lt, [None if x == 0 else x for x in bitek[i]])
        for f, mezo in enumerate(MEZOK):
            b = list(bitek[i])
            b[f] = None
            felvesz("HIANYZO", f"rekord {i} {mezo} hiányzik", lt, b)
        for f, mezo in enumerate(MEZOK):
            if bitek[i][f] == 0:
                for nev, kulonleges in (("negatív nulla", 0x80000000), ("NaN", 0x7FC00000), ("végtelen", 0x7F800000)):
                    b = list(bitek[i])
                    b[f] = kulonleges
                    felvesz("HIANYZO", f"rekord {i} {mezo} {nev}", lt, b)
        felvesz("HIANYZO", f"rekord {i} mind hiányzik", lt, [None] * 4)
        felvesz("HIANYZO", f"rekord {i} mind nulla", lt, [0] * 4)
        felvesz("HIANYZO", f"rekord {i} gyújtó min és max felcserélve", lt, [bitek[i][1], bitek[i][0], *bitek[i][2:]])
    for lt in (0, -1, 490, 65535, 65536, 99999, 2**31, 2**40, 2**62):
        felvesz("ISMERETLEN", f"ismeretlen azonosító {lt}", lt, bitek[0])
    felvesz("ISMERETLEN", "ismeretlen azonosító, hiányzó négyes", 99999, [None] * 4)
    sorok: list[str] = [
        "pub(super) struct Eset {",
        "    pub(super) cimke: &'static str,",
        "    pub(super) lens_type: i64,",
        "    pub(super) bitek: [Option<u32>; 4],",
        "    pub(super) vart: Option<&'static str>,",
        "}",
        "",
    ]
    docok = {
        "REKORDOK": "Minden Canon-rekord a saját négyesével (a bitminták a táblából).",
        "ULP": "A 8 ULP-s tűrés határa: 1, 7, 8 és 9 ULP eltérés mindkét irányba, mezőnként.",
        "HIANYZO": "Nullás, hiányos és különleges (NaN, végtelen, negatív nulla) mért értékek.",
        "ISMERETLEN": "Ismeretlen azonosítók.",
    }
    for nev, sor in esetek.items():
        sorok += tomb("canon", nev, "Eset", sor, docok[nev])
    return lezar("canon", sorok)


# -- Nikon: nikon_objektiv és az elosztó ------------------------------------------------------


def canon_tomb(hossz: int, e) -> list[int]:
    if hossz < 28:
        return [TOLTO_ELSO] * hossz
    return [TOLTO_ELSO] * 22 + list(e) + [TOLTO_UTOLSO] * (hossz - 28)


def rekesz_bitek(M) -> list[int]:
    return [M._bitminta(M._f32(2.0 ** (e / 64))) for e in range(0x10000)]


def canon_leiras_forras(M) -> str:
    tabla = M._tabla()["canon"]
    esetek: dict[str, list[str]] = {"REKORDOK": [], "TALALAT": [], "TARTALEK": [], "HATAR": []}

    def felvesz(csoport: str, cimke: str, hossz: int, e):
        e = list(e)
        talalat = M.canon_talalat(canon_tomb(hossz, e))
        allapot = "nincs" if talalat is None else "tablanev" if talalat[1] else "tartalek"
        STAT[f"canon_leiras {csoport} {allapot}"] = STAT.get(f"canon_leiras {csoport} {allapot}", 0) + 1
        esetek[csoport].append(
            f"    Eset {{ cimke: {rs_str(cimke)}, hossz: {hossz}, e: {e}, vart: {rs_talalat(talalat)} }},"
        )

    def legkozelebbi(ertek: float) -> int:
        return max(0, min(0xFFFF, round(64 * math.log2(ertek))))

    for i, r in enumerate(tabla):
        gmin, gmax, rmin, rmax = (r[k] for k in MEZOK)
        e24 = int(round(gmin))
        e23 = int(round(gmax)) if gmax else e24
        e26 = legkozelebbi(rmin) if rmin else 0
        e27 = legkozelebbi(rmax) if rmax else e26
        felvesz("REKORDOK", f"rekord {i} a legközelebbi egész értékekkel", 28, [r["lens_type"], e23, e24, 1, e26, e27])
    bitek_e = rekesz_bitek(M)
    helyen: dict[int, list[int]] = {}
    for e, b in enumerate(bitek_e):
        if e:
            helyen.setdefault(b, []).append(e)

    def rekesz_jeloltek(cel: int) -> list[int]:
        talalt = []
        for b in range(cel - 7, cel + 8):
            talalt += helyen.get(b, [])
        return talalt

    for i, r in enumerate(tabla):
        gmin, gmax, rmin, rmax = (M._bitminta(r[k]) for k in MEZOK)
        if r["gyujto_min"] != int(r["gyujto_min"]) or r["gyujto_max"] != int(r["gyujto_max"]):
            continue
        e26s = rekesz_jeloltek(rmin) if rmin else [0]
        if not e26s:
            continue
        e26 = e26s[0]
        if rmax:
            e27s = [e for e in rekesz_jeloltek(rmax) if e != e26]
            if not e27s:
                continue
            e27s = e27s[:1]
        else:
            e27s = sorted({0, e26})
        for e27 in e27s:
            for e25 in (1, 10):
                e24 = int(r["gyujto_min"]) * e25
                e23 = int(r["gyujto_max"]) * e25 if r["gyujto_max"] else e24
                if max(e23, e24) > 0xFFFF:
                    continue
                felvesz("TALALAT", f"rekord {i} pontos egyezés, e25={e25}, e27={e27}", 28, [r["lens_type"], e23, e24, e25, e26, e27])
                if e25 == 1 and e27 == e27s[0] and i % 3 == 0:
                    felvesz("TALALAT", f"rekord {i} eggyel nagyobb e24", 28, [r["lens_type"], e23, e24 + 1, e25, e26, e27])
                    felvesz("TALALAT", f"rekord {i} eggyel nagyobb e26", 28, [r["lens_type"], e23, e24, e25, e26 + 1, e27])
                    felvesz("TALALAT", f"rekord {i} másik azonosító", 28, [r["lens_type"] + 1, e23, e24, e25, e26, e27])
                    felvesz("TALALAT", f"rekord {i} azonosító nulla", 28, [0, e23, e24, e25, e26, e27])
                if e25 == 1 and e27 == e27s[0] and i % 11 == 0:
                    felvesz("TALALAT", f"rekord {i} 40 elemű tömb", 40, [r["lens_type"], e23, e24, e25, e26, e27])
    veletlen = random.Random(220)
    for n in range(70):
        e = [
            veletlen.choice([0, 1, 4, 5, 0xFFFE, 0xFFFF]),
            veletlen.choice([0, 35, 70, 105, 200, 0xFFFF]),
            veletlen.choice([0, 18, 35, 50, 70, 100, 0xFFFF]),
            veletlen.choice([0, 1, 1, 10, 1000]),
            veletlen.choice([0, 64, 100, 115, 140, 8191, 8192, 0xFFFF]),
            veletlen.choice([0, 64, 100, 115, 150, 8191, 8192, 0xFFFF]),
        ]
        felvesz("TARTALEK", f"véletlen {n}", 28, e)
    for cimke, e in [
        ("csak gyújtó, rekesz nélkül", [0, 0, 50, 1, 0, 0]),
        ("gyújtó tartomány, rekesz nélkül", [0, 105, 35, 1, 0, 0]),
        ("csak rekesz, gyújtó nélkül", [0, 0, 0, 1, 115, 0]),
        ("rekesz tartomány, gyújtó nélkül", [0, 0, 0, 1, 115, 140]),
        ("minden mező", [0, 105, 35, 1, 115, 140]),
        ("gyújtó max egyenlő a mínusszal", [0, 35, 35, 1, 115, 115]),
        ("nevező nulla", [0, 105, 35, 0, 115, 140]),
        ("gyújtó min nulla, max nem", [0, 105, 0, 1, 115, 140]),
        ("gyújtó max nulla", [0, 0, 35, 1, 115, 140]),
        ("rekesz max egyenlő a mínusszal", [0, 105, 35, 1, 115, 115]),
        ("rekesz max nulla", [0, 105, 35, 1, 115, 0]),
        ("rekesz min nulla, max nem", [0, 105, 35, 1, 0, 140]),
        ("túlcsorduló rekesz min (65535)", [0, 105, 35, 1, 0xFFFF, 140]),
        ("túlcsorduló rekesz max (65535)", [0, 105, 35, 1, 115, 0xFFFF]),
        ("a 2 a 128. hatványon (8192)", [0, 105, 35, 1, 8192, 140]),
        ("a legnagyobb véges f32 alatt (8191)", [0, 105, 35, 1, 8191, 0]),
        ("törtgyújtó (7/2)", [0, 0, 7, 2, 115, 0]),
        ("nagy gyújtó (65535/1)", [0, 0, 0xFFFF, 1, 115, 0]),
        ("lens_type 0xFFFE", [0xFFFE, 105, 35, 1, 115, 140]),
        ("lens_type 0xFFFF", [0xFFFF, 105, 35, 1, 115, 140]),
        ("lens_type 1", [1, 105, 35, 1, 115, 140]),
    ]:
        felvesz("TARTALEK", cimke, 28, e)
    for hossz in (0, 1, 22, 27):
        felvesz("HATAR", f"{hossz} elemű tömb", hossz, [1, 0, 50, 1, 115, 0])
    for hossz in (28, 29, 100):
        felvesz("HATAR", f"{hossz} elemű tömb, kitöltővel", hossz, [1, 0, 50, 1, 115, 0])
    sorok: list[str] = [
        "pub(super) struct Eset {",
        "    pub(super) cimke: &'static str,",
        "    /// A tömb hossza; 28 elemtől az `e` a 22. és 27. index közötti elemeket adja.",
        "    pub(super) hossz: usize,",
        "    pub(super) e: [u16; 6],",
        "    pub(super) vart: Option<(&'static str, bool)>,",
        "}",
        "",
        "/// A tömb első 22 eleme ennyi (a feloldó nem olvassa).",
        f"pub(super) const TOLTO_ELSO: u16 = 0x{TOLTO_ELSO:04x};",
        "/// A 28. elem utáni elemek ennyik.",
        f"pub(super) const TOLTO_UTOLSO: u16 = 0x{TOLTO_UTOLSO:04x};",
        "",
    ]
    docok = {
        "REKORDOK": "Minden Canon-rekordból a legközelebbi egész értékekkel épített tömb.",
        "TALALAT": "Táblanevet adó tömbök (pontos egyezés), és ezek szomszédos, nem egyező változatai.",
        "TARTALEK": "A tartalék leírás ágai: véletlen és kézzel választott mezőkombinációk.",
        "HATAR": "A tömb hossza: 28 elemnél kisebb tömbre nincs eredmény.",
    }
    for nev, sor in esetek.items():
        sorok += tomb("canon_leiras", nev, "Eset", sor, docok[nev])
    return lezar("canon_leiras", sorok)
