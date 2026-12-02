"""A Nikon-ág mérőszkriptje: nikon_objektiv, objektiv_neve, nikon_talalat, nikon_visszafejt, sorozat-kulcs."""
from __future__ import annotations

import random
from collections import Counter

from objektiv_meres_kozos import (
    bits_f32,
    lezar,
    py_bemenet,
    py_hiv,
    rs_bemenet,
    rs_bitek,
    rs_opt_int,
    rs_opt_str,
    rs_str,
    rs_talalat,
    rs_vart,
    tomb,
    MEZOK,
    STAT,
)


def nikon_forras(M) -> str:
    tabla = M._tabla()["nikon"]
    kulcsok = [r["lens_id"].upper() for r in tabla]
    db = Counter(kulcsok)
    dupla = [i for i, k in enumerate(kulcsok) if db[k] > 1]
    esetek: dict[str, list[str]] = {"REKORDOK": [], "SZOVEG": [], "HOSSZ": [], "NEVE": []}

    def azon(csoport: str, cimke: str, bemenet):
        eredmeny = py_hiv(M.nikon_objektiv, py_bemenet(bemenet))
        esetek[csoport].append(
            f"    AzonEset {{ cimke: {rs_str(cimke)}, bemenet: {rs_bemenet(bemenet)}, vart: {rs_vart(eredmeny)} }},"
        )

    for i, k in enumerate(kulcsok):
        azon("REKORDOK", f"rekord {i}", ("B", k.lower()))
    valasztek = sorted(set(dupla) | set(range(0, len(tabla), 37)))
    for i in valasztek:
        k = kulcsok[i]
        azon("SZOVEG", f"rekord {i} kisbetűs", ("S", k.lower()))
        azon("SZOVEG", f"rekord {i} szóközös", ("S", " ".join(k[j:j + 2] for j in range(0, 16, 2))))
        azon("SZOVEG", f"rekord {i} szóközzel és soremeléssel körülvéve", ("S", "  \t" + k + "\n "))
        azon("SZOVEG", f"rekord {i} egységelválasztóval körülvéve", ("S", "\x1f" + k + "\x1f"))
    k0 = kulcsok[0]
    for cimke, szoveg in [
        ("ismeretlen azonosító", "FFFFFFFFFFFFFFFF"),
        ("nem hexa jegyek", "ZZZZZZZZZZZZZZZZ"),
        ("nem ASCII nagybetűsítés", "ß" * 8),
        ("teljes szélességű jegyek", "０" * 16),
        ("vegyes kis és nagybetű", k0[:8].lower() + k0[8:]),
        ("nullás szélesség nélküli szóköz a végén", k0 + "​"),
        ("fehér szóközök mindkét végén", "  " + k0 + "　\x85"),
        ("soremelés a közepén", k0[:8] + "\n" + k0[8:]),
        ("tabulátor a közepén", k0[:8] + "\t" + k0[8:]),
        ("sok szóköz", " ".join(k0)),
        ("0x előtag", "0x" + k0[:14]),
    ]:
        azon("SZOVEG", cimke, ("S", szoveg))
    for hossz in (0, 1, 7, 9, 16):
        azon("HOSSZ", f"{hossz} bájt", ("B", "ab" * hossz))
    for cimke, szoveg in [
        ("üres szöveg", ""), ("csak szóköz", "   "), ("1 bájt", "00"), ("7 bájt", "00" * 7),
        ("14 jegy", "A" * 14), ("15 jegy", "A" * 15), ("17 jegy", "A" * 17), ("18 jegy", "A" * 18), ("32 jegy", "A" * 32),
    ]:
        azon("HOSSZ", cimke, ("S", szoveg))

    def neve(cimke, make, lens_type, lens_id, bitek):
        kulcsok_py = {"lens_type": lens_type, "lens_id": None if lens_id is None else py_bemenet(lens_id)}
        for nev, b in zip(MEZOK, bitek):
            kulcsok_py[nev] = None if b is None else bits_f32(b)
        eredmeny = py_hiv(M.objektiv_neve, make, **kulcsok_py)
        lid = "None" if lens_id is None else f"Some({rs_bemenet(lens_id)})"
        esetek["NEVE"].append(
            f"    NeveEset {{ cimke: {rs_str(cimke)}, make: {rs_opt_str(make)}, lens_type: {rs_opt_int(lens_type)}, "
            f"lens_id: {lid}, bitek: {rs_bitek(bitek)}, vart: {rs_vart(eredmeny)} }},"
        )

    canon_bitek = [M._bitminta(M._tabla()["canon"][0][k]) for k in MEZOK]
    canon_tipus = M._tabla()["canon"][0]["lens_type"]
    nikon_id = ("B", k0.lower())
    for make in ["Canon", "CANON", "canon EOS 5D", "  Canon Inc.", "Canonical", "\x1fCanon\x1f", "Cano"]:
        neve(f"Canon azonosítóval, make {make!r}", make, canon_tipus, None, canon_bitek)
        neve(f"Canon azonosító nélkül, make {make!r}", make, None, nikon_id, canon_bitek)
    neve("Canon ismeretlen azonosítóval", "Canon", 99999, None, canon_bitek)
    neve("Canon hiányzó négyessel", "Canon", canon_tipus, None, [None] * 4)
    neve("Canon a Nikon-kulcs mellett is a lens_type-ot nézi", "Canon", canon_tipus, nikon_id, canon_bitek)
    for make in ["Nikon", "NIKON CORPORATION", "nikon", " Nikon", "NIKON", "\x1c\x1dNikon", "Nik"]:
        neve(f"Nikon bájtazonosítóval, make {make!r}", make, None, nikon_id, [None] * 4)
        neve(f"Nikon azonosító nélkül, make {make!r}", make, canon_tipus, None, canon_bitek)
    neve("Nikon szöveges azonosítóval", "Nikon", None, ("S", k0.lower()), [None] * 4)
    neve("Nikon ismeretlen azonosítóval", "Nikon", None, ("B", "ff" * 8), [None] * 4)
    neve("Nikon rövid azonosítóval hibát ad", "Nikon", None, ("B", "ab" * 3), [None] * 4)
    neve("Nikon hibás szöveges azonosítóval hibát ad", "NIKON", None, ("S", "AB"), [None] * 4)
    neve("Nikon a lens_type mellett is az azonosítót nézi", "Nikon", canon_tipus, nikon_id, canon_bitek)
    for make in [None, "", " ", "Sony", "Panasonic", "OLYMPUS CORPORATION", "Fujifilm"]:
        neve(f"más gyártó, make {make!r}", make, canon_tipus, nikon_id, canon_bitek)
    neve("rossz hosszú azonosító más gyártónál nem hiba", "Sony", None, ("B", "ab" * 3), [None] * 4)

    sorok: list[str] = [
        "pub(super) enum Vart {",
        "    Nev(&'static str),",
        "    Nincs,",
        "    Hiba(&'static str),",
        "}",
        "",
        "pub(super) enum Bemenet {",
        "    /// Bájtok, hexa jegyekkel írva.",
        "    Bajtok(&'static str),",
        "    Szoveg(&'static str),",
        "}",
        "",
        "pub(super) struct AzonEset {",
        "    pub(super) cimke: &'static str,",
        "    pub(super) bemenet: Bemenet,",
        "    pub(super) vart: Vart,",
        "}",
        "",
        "pub(super) struct NeveEset {",
        "    pub(super) cimke: &'static str,",
        "    pub(super) make: Option<&'static str>,",
        "    pub(super) lens_type: Option<i64>,",
        "    pub(super) lens_id: Option<Bemenet>,",
        "    pub(super) bitek: [Option<u32>; 4],",
        "    pub(super) vart: Vart,",
        "}",
        "",
    ]
    docok = {
        "REKORDOK": ("AzonEset", "Minden Nikon-rekord kulcsa bájtként."),
        "SZOVEG": ("AzonEset", "A Nikon-azonosító szövegként: kisbetű, szóköz, körülvevő fehér szóköz."),
        "HOSSZ": ("AzonEset", "Rossz hosszúságú azonosítók: a PicasaPy ValueError üzenete."),
        "NEVE": ("NeveEset", "Az elosztó: a gyártót a make mező dönti el."),
    }
    for nev, sor in esetek.items():
        sorok += tomb("nikon", nev, docok[nev][0], sor, docok[nev][1])
    return lezar("nikon", sorok)


# -- Canon: canon_talalat ---------------------------------------------------------------------


VERZIOK = (b"0100", b"0101", b"0201", b"0202", b"0203", b"0204")
SOROZATOK = (("12345", None), ("0", None), (None, "NIKON D50"), (None, "NIKON D800"), (" 777 ", None), ("abc", "Nikon D50"))
SZAMLALOK = (0, 1, 255, 256, 0x01020304, 0xFFFFFFFF, 123456)


def nikon_adat(M, verzio: bytes, p: bytes, extra: int = 3, hossz: int | None = None) -> bytes:
    eltolas, _ = M._NIKON_VERZIOK[verzio]
    nyers = verzio + bytes((0x11 + j) & 0xFF for j in range(eltolas - 4)) + p + bytes((0x70 + j) & 0xFF for j in range(extra))
    return nyers if hossz is None else nyers[:hossz]


def titkosit(M, nyers: bytes, sorozatszam, modell, szamlalo: int) -> bytes:
    return M.nikon_visszafejt(nyers, M._nikon_sorozat_kulcs(sorozatszam, modell), szamlalo)


def nikon_leiras_forras(M) -> str:
    tabla = M._tabla()["nikon"]
    kulcsok = [bytes.fromhex(r["lens_id"]) for r in tabla]
    db = Counter(k.hex().upper() for k in kulcsok)
    esetek: dict[str, list[str]] = {"REKORDOK": [], "VERZIOK": [], "KULCSOK": [], "TARTALEK": [], "VISSZAFEJT": [], "SOROZAT": []}

    def leiras(csoport, cimke, adat, lens_type, sorozatszam=None, szamlalo=None, modell=None):
        talalat = M.nikon_talalat(adat, lens_type, sorozatszam=sorozatszam, zarszamlalo=szamlalo, modell=modell)
        allapot = "nincs" if talalat is None else "tablanev" if talalat[1] else "tartalek"
        STAT[f"nikon_leiras {csoport} {allapot}"] = STAT.get(f"nikon_leiras {csoport} {allapot}", 0) + 1
        esetek[csoport].append(
            f"    Eset {{ cimke: {rs_str(cimke)}, adat: {rs_opt_str(None if adat is None else adat.hex())}, "
            f"lens_type: {rs_opt_int(lens_type)}, sorozatszam: {rs_opt_str(sorozatszam)}, "
            f"szamlalo: {rs_opt_int(szamlalo)}, modell: {rs_opt_str(modell)}, vart: {rs_talalat(talalat)} }},"
        )

    for i, k in enumerate(kulcsok):
        if i % 3 and db[k.hex().upper()] == 1:
            continue
        verzio = VERZIOK[i % 6]
        nyers = nikon_adat(M, verzio, k[:7])
        sorozatszam, modell = SOROZATOK[i % 6]
        szamlalo = SZAMLALOK[i % 7]
        titkos = M._NIKON_VERZIOK[verzio][1]
        adat = titkosit(M, nyers, sorozatszam, modell, szamlalo) if titkos else nyers
        leiras("REKORDOK", f"rekord {i} {verzio.decode()}", adat, k[7], sorozatszam, szamlalo if titkos else None, modell)
        if titkos and (i // 3) % 6 == 1:
            for cimke, uj in (
                ("más sorozatszám", dict(sorozatszam="99999", szamlalo=szamlalo, modell=modell)),
                ("más zárszámláló", dict(sorozatszam=sorozatszam, szamlalo=szamlalo ^ 1, modell=modell)),
                ("más modell", dict(sorozatszam=None, szamlalo=szamlalo, modell="NIKON D50" if modell != "NIKON D50" else "NIKON Z6")),
                ("nincs zárszámláló", dict(sorozatszam=sorozatszam, szamlalo=None, modell=modell)),
            ):
                leiras("KULCSOK", f"rekord {i} {verzio.decode()} {cimke}", adat, k[7], uj["sorozatszam"], uj["szamlalo"], uj["modell"])
    k0 = kulcsok[1]
    for verzio in VERZIOK:
        eltolas, titkos = M._NIKON_VERZIOK[verzio]
        for hossz in (eltolas + 6, eltolas + 7, eltolas + 8):
            adat = nikon_adat(M, verzio, k0[:7], extra=1, hossz=hossz)
            if titkos:
                adat = titkosit(M, adat, "12345", None, 7)
            leiras("VERZIOK", f"{verzio.decode()} {hossz} bájt (határ {eltolas + 7})", adat, k0[7], "12345", 7 if titkos else None)
    leiras("VERZIOK", "nincs adat", None, k0[7])
    leiras("VERZIOK", "üres adat", b"", k0[7])
    for cimke, adat in (("1 bájt", b"0"), ("3 bájt", b"010"), ("ismeretlen verzió 0102", b"0102" + bytes(20)),
                        ("ismeretlen verzió 0301", b"0301" + bytes(20)), ("ismeretlen verzió 9999", b"9999" + bytes(20)),
                        ("kisbetűs szemét", b"abcd" + bytes(20)), ("csak a verzió", b"0101")):
        leiras("VERZIOK", cimke, adat, k0[7])
    plain = nikon_adat(M, b"0101", k0[:7])
    for lens_type in (None, 0, -1, 1, 255, 256, 0xFFFE, 0xFFFF, 0x10000, 0x1FF, 0x100 + k0[7], 99999):
        leiras("VERZIOK", f"lens_type {lens_type}", plain, lens_type)
    random_p = random.Random(220)
    for n in range(36):
        p = bytes(random_p.choice([0, 1, 23, 24, 48, 96, 100, 127, 200, 255]) if n % 2 else random_p.randrange(256) for _ in range(7))
        leiras("TARTALEK", f"véletlen p {n}", nikon_adat(M, b"0101", p), random_p.choice([None, 0, 66, 255, 0x1FF]))
    for cimke, p in (("minden nulla", bytes(7)), ("minden 255", bytes([255] * 7)), ("gyújtó egyenlő", bytes([0, 0, 50, 50, 60, 60, 0])),
                     ("rekesz egyenlő", bytes([0, 0, 24, 48, 24, 24, 0])), ("a 24-es kerekítés", bytes([0, 0, 24, 24, 24, 24, 0]))):
        leiras("TARTALEK", cimke, nikon_adat(M, b"0101", p), None)
    visszafejt, sorozat = esetek["VISSZAFEJT"], esetek["SOROZAT"]
    for hossz in (0, 1, 4, 5, 6, 16, 64):
        nyers = bytes((n * 37 + 11) & 0xFF for n in range(hossz))
        for sk in (0, 1, 0x22, 0x60, 0xFF, 0x100, 0x1234, 0xFFFFFFFF):
            for szamlalo in (0, 1, 0xFF, 0x100, 0x01020304, 0x80000000, 0xFFFFFFFF):
                if (hossz * 7 + sk + szamlalo) % 5:
                    continue
                kimenet = M.nikon_visszafejt(nyers, sk, szamlalo)
                visszafejt.append(f"    VisszafejtEset {{ cimke: {rs_str(f'{hossz} bájt, kulcs {sk:#x}, számláló {szamlalo:#x}')}, "
                                  f"adat: {rs_str(nyers.hex())}, sorozat_kulcs: {sk:#x}, szamlalo: {szamlalo:#x}, vart: {rs_str(kimenet.hex())} }},")
    STAT["VISSZAFEJT"] = len(visszafejt)
    for sorozatszam, modell in [
        ("123456", None), ("0", None), ("000", None), (" 42 ", None), ("\t42\n", None), ("42\x1f", None), ("\x1f42", "NIKON D50"),
        (" 42　", None), ("256", None), ("255", None), ("4294967296", None), ("4294967295", None),
        ("99999999999999999999999999", None), ("007", "NIKON D50"), ("12a", None), ("1 2", None), ("-5", None), ("+5", None),
        ("4.5", None), ("abc", None), ("", None), (None, None), ("   ", None), ("​42", None),
        (None, "NIKON D50"), (None, "Nikon D50 "), (None, "D50"), (None, "NIKON D500"), (None, "NIKON  D50\t"), (None, "D50 x"),
        (None, "NIKON D50\x1f"), (None, "NIKON D50　"), (None, "nikon d50"), (None, "NIKON Z6"), (None, ""), (None, "   "),
        ("", "NIKON D50"), ("abc", "NIKON D50"), ("5", "NIKON D50"),
    ]:
        kulcs = M._nikon_sorozat_kulcs(sorozatszam, modell) & 0xFFFFFFFF
        sorozat.append(f"    SorozatEset {{ sorozatszam: {rs_opt_str(sorozatszam)}, modell: {rs_opt_str(modell)}, vart: {kulcs:#x} }},")
    STAT["SOROZAT"] = len(sorozat)
    sorok: list[str] = [
        "pub(super) struct Eset {",
        "    pub(super) cimke: &'static str,",
        "    /// A `LensData` bájtjai, hexa jegyekkel írva.",
        "    pub(super) adat: Option<&'static str>,",
        "    pub(super) lens_type: Option<i64>,",
        "    pub(super) sorozatszam: Option<&'static str>,",
        "    pub(super) szamlalo: Option<u32>,",
        "    pub(super) modell: Option<&'static str>,",
        "    pub(super) vart: Option<(&'static str, bool)>,",
        "}",
        "",
        "pub(super) struct VisszafejtEset {",
        "    pub(super) cimke: &'static str,",
        "    /// A bemenet bájtjai, hexa jegyekkel írva.",
        "    pub(super) adat: &'static str,",
        "    pub(super) sorozat_kulcs: u32,",
        "    pub(super) szamlalo: u32,",
        "    /// A visszafejtett bájtok, hexa jegyekkel írva.",
        "    pub(super) vart: &'static str,",
        "}",
        "",
        "pub(super) struct SorozatEset {",
        "    pub(super) sorozatszam: Option<&'static str>,",
        "    pub(super) modell: Option<&'static str>,",
        "    /// A kulcs alsó 32 bitje (a PicasaPy egész számot ad).",
        "    pub(super) vart: u32,",
        "}",
        "",
    ]
    docok = {
        "REKORDOK": ("Eset", "A Nikon-rekordok kulcsából épített `LensData`, mind a hat verzióval és titkosítással."),
        "VERZIOK": ("Eset", "A verziók hosszhatárai, hiányzó és ismeretlen adat, a lens_type határai."),
        "KULCSOK": ("Eset", "Ugyanaz a titkosított adat más kulcsokkal: nincs találat vagy szemét."),
        "TARTALEK": ("Eset", "A tartalék leírás a Nikon-ágon: p bájtok táblanév nélkül."),
        "VISSZAFEJT": ("VisszafejtEset", "A `nikon_visszafejt` közvetlen hívásai."),
        "SOROZAT": ("SorozatEset", "A `_nikon_sorozat_kulcs`: számjegyes sorozatszám, modell, fehér szóközök."),
    }
    for nev, sor in esetek.items():
        sorok += tomb("nikon_leiras", nev, docok[nev][0], sor, docok[nev][1])
    return lezar("nikon_leiras", sorok)


# -- a tartalék leírás, a számítások és a konstansok ------------------------------------------
