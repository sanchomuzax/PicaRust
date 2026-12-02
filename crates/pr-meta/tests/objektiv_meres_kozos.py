"""A pr-meta objektív-mérőszkript közös részei (PicaRust #220): Rust-literálok, szám- és fájlsegédek."""
from __future__ import annotations

import importlib.util
import os
import struct
import sys
from pathlib import Path

FAJLOK = {
    "tabla": "tabla.rs",
    "canon": "elvart_canon.rs",
    "nikon": "elvart_nikon.rs",
    "canon_leiras": "elvart_canon_leiras.rs",
    "nikon_leiras": "elvart_nikon_leiras.rs",
    "tartalek": "elvart_tartalek.rs",
}
LEIRAS = {
    "tabla": "a beágyazott Canon és Nikon objektívtábla a PicasaPy `objektiv_tabla.json` fájljából.",
    "canon": "a `canon_objektiv` elvárt értékei.",
    "nikon": "a `nikon_objektiv` és az elosztó (`objektiv_neve`) elvárt értékei.",
    "canon_leiras": "a `canon_talalat` elvárt értékei.",
    "nikon_leiras": "a `nikon_talalat`, a `nikon_visszafejt` és a sorozat-kulcs elvárt értékei.",
    "tartalek": "a tartalék leírás, a konstansok és a lenyomatok elvárt értékei.",
}
MAX_SOR = 800
MEZOK = ("gyujto_min", "gyujto_max", "rekesz_min", "rekesz_max")
STAT: dict[str, int] = {}


def betolt_modul():
    """A PicasaPy objektiv.py betöltése fájlból (a csomag `__init__`-je nem fut le)."""
    forras = os.environ.get("PICASAPY_SRC")
    if not forras:
        sys.exit("A PICASAPY_SRC környezeti változó hiányzik (a PicasaPy src könyvtára).")
    ut = Path(forras) / "picasapy" / "metadata" / "objektiv.py"
    spec = importlib.util.spec_from_file_location("picasapy_objektiv_meres", ut)
    modul = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = modul
    spec.loader.exec_module(modul)
    return modul


# -- Rust-literálok ---------------------------------------------------------------------------


def rs_str(szoveg: str) -> str:
    ki = ['"']
    for c in szoveg:
        o = ord(c)
        if c == '"':
            ki.append('\\"')
        elif c == "\\":
            ki.append("\\\\")
        elif 0x20 <= o < 0x7F:
            ki.append(c)
        else:
            ki.append("\\u{%x}" % o)
    ki.append('"')
    return "".join(ki)


def rs_opt_str(szoveg) -> str:
    return "None" if szoveg is None else f"Some({rs_str(szoveg)})"


def rs_opt_bits(bit) -> str:
    return "None" if bit is None else f"Some(0x{bit:08x})"


def rs_bool(ertek: bool) -> str:
    return "true" if ertek else "false"


def rs_talalat(talalat) -> str:
    return "None" if talalat is None else f"Some(({rs_str(talalat[0])}, {rs_bool(talalat[1])}))"


def rs_opt_int(ertek) -> str:
    return "None" if ertek is None else f"Some({ertek})"


def rs_bitek(bitek) -> str:
    return "[" + ", ".join(rs_opt_bits(b) for b in bitek) + "]"


def fejlec(mod: str, leiras: str) -> str:
    return (
        f"//! Generált fájl, NE szerkeszd kézzel: {leiras}\n"
        "//! Előállító parancs: `PICASAPY_SRC=\"$PICASAPY_SRC\" python3 "
        f"crates/pr-meta/tests/generate_objektiv.py {mod} > "
        f"crates/pr-meta/src/objektiv/{FAJLOK[mod]}`.\n"
        "//! A PICASAPY_SRC a PicasaPy `src` könyvtára; minden elvárt érték futtatott "
        "PicasaPy-kimenet.\n"
        "//! Ellenőrzés: `generate_objektiv.py --ellenoriz` (bájtra egyezik a lemezen levő "
        "fájlokkal).\n\n"
    )


def tomb(mod: str, nev: str, tipus: str, sorok: list[str], doc: str) -> list[str]:
    STAT[f"{mod} {nev}"] = len(sorok)
    return [f"/// {doc}", "#[rustfmt::skip]", f"pub(super) const {nev}: &[{tipus}] = &[", *sorok, "];", ""]


def lezar(mod: str, sorok: list[str]) -> str:
    szoveg = fejlec(mod, LEIRAS[mod]) + "\n".join(sorok).rstrip("\n") + "\n"
    if szoveg.count("\n") > MAX_SOR:
        sys.exit(f"{FAJLOK[mod]}: {szoveg.count(chr(10))} sor, a határ {MAX_SOR}")
    return szoveg


# -- számábrázolás ----------------------------------------------------------------------------


def bits_f32(bit: int) -> float:
    return struct.unpack("<f", struct.pack("<I", bit))[0]


def bits_f64(bit: int) -> float:
    return struct.unpack("<d", struct.pack("<Q", bit))[0]


def f64_bits(ertek: float) -> int:
    return struct.unpack("<Q", struct.pack("<d", ertek))[0]


def fnv(adat: bytes, allapot: int = 0xCBF29CE484222325) -> int:
    for bajt in adat:
        allapot = ((allapot ^ bajt) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return allapot


def py_hiv(fuggveny, *args, **kulcsok):
    """A PicasaPy-függvény hívása; a ValueError üzenete hibaként tér vissza."""
    try:
        return ("ok", fuggveny(*args, **kulcsok))
    except ValueError as hiba:
        return ("hiba", str(hiba))


def rs_vart(eredmeny) -> str:
    if eredmeny[0] == "hiba":
        return f"Vart::Hiba({rs_str(eredmeny[1])})"
    return "Vart::Nincs" if eredmeny[1] is None else f"Vart::Nev({rs_str(eredmeny[1])})"


def rs_bemenet(bemenet) -> str:
    kind, ertek = bemenet
    return f"Bemenet::Bajtok({rs_str(ertek)})" if kind == "B" else f"Bemenet::Szoveg({rs_str(ertek)})"


def py_bemenet(bemenet):
    return bytes.fromhex(bemenet[1]) if bemenet[0] == "B" else bemenet[1]


# -- a beágyazott tábla -----------------------------------------------------------------------
