"""A PicasaPy XML-olvasójának karakterosztályai és kódlapjai, MÉRVE (PicaRust #244).

Az `ElementTree`/expat elem- és attribútumnév-karakterei, a Python `float()` tizedes számjegyei
és a `str.strip()` szóközei: kódpontonként lefuttatva, tömör Rust-táblákká alakítva. A kódlapok a
Python álnevei és egybájtos dekódolói, ahogy az `expat` ismeretlen kódolásra a Pythontól kéri.
"""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True

import encodings.aliases
import xml.etree.ElementTree as ET

KOD_VEG = 0x110000
KEZDO_KOD = 0x80  # az ASCII tartományt a Rust-kód maga kezeli
#: A kódlapok, amelyeknek az álneveit a Rust is ismeri: (Rust-előtag, Python modulnév).
ALNEVES_KODLAPOK = (
    ("LATIN1", "latin_1"), ("ASCII", "ascii"), ("UTF8", "utf_8"), ("CP1250", "cp1250"),
    ("CP1252", "cp1252"), ("ISO8859_2", "iso8859_2"), ("ISO8859_15", "iso8859_15"),
    ("KOI8_R", "koi8_r"), ("MAC_ROMAN", "mac_roman"),
)
#: A saját táblával dekódolt egybájtos kódlapok. A `cp1250` nincs köztük: annak a táblája az
#: `iptc` modulé, itt nem másoljuk.
TABLAS_KODLAPOK = ("CP1252", "ISO8859_2", "ISO8859_15", "KOI8_R", "MAC_ROMAN")


def _elfogadja(szoveg: str) -> bool:
    try:
        ET.fromstring(szoveg.encode("utf-8"))
    except ET.ParseError:
        return False
    return True


def _tartomanyok(kodok: list[int]) -> list[tuple[int, int]]:
    tartomanyok: list[list[int]] = []
    for kod in kodok:
        if tartomanyok and tartomanyok[-1][1] == kod - 1:
            tartomanyok[-1][1] = kod
        else:
            tartomanyok.append([kod, kod])
    return [(elso, utolso) for elso, utolso in tartomanyok]


def _szamjegy_kezdetek() -> list[int]:
    """A `float()` által elfogadott nem ASCII tizedes számjegyek; tízes csoportok kezdőpontjai."""
    ertekek: dict[int, int] = {}
    for kod in range(KEZDO_KOD, KOD_VEG):
        try:
            ertek = float(chr(kod))
        except ValueError:
            continue
        if ertek in (0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0):
            ertekek[kod] = int(ertek)
    kezdetek = sorted(kod for kod, ertek in ertekek.items() if ertek == 0)
    for kezdet in kezdetek:
        for eltolas in range(10):
            if ertekek.get(kezdet + eltolas) != eltolas:
                raise SystemExit(f"nem egybefüggő számjegycsoport: U+{kezdet:04X}")
    if len(ertekek) != 10 * len(kezdetek):
        raise SystemExit("a számjegyek nem állnak tízes csoportokból")
    return kezdetek


def meres() -> dict[str, list]:
    nev_kezdet: list[int] = []
    nev_folytatas: list[int] = []
    szokoz: list[int] = []
    for kod in range(0, KOD_VEG):
        if 0xD800 <= kod <= 0xDFFF:
            continue
        jel = chr(kod)
        if (jel + "x").strip() == "x":
            szokoz.append(kod)
        if kod < KEZDO_KOD:
            continue
        if _elfogadja(f"<{jel}/>"):
            nev_kezdet.append(kod)
        if _elfogadja(f"<a{jel}/>"):
            nev_folytatas.append(kod)
    if not set(nev_kezdet) <= set(nev_folytatas):
        raise SystemExit("a névkezdő karakterek nem részhalmazai a névkarakterek")
    return {
        "NEV_KEZDET": _tartomanyok(nev_kezdet),
        "NEV_FOLYT": _tartomanyok(nev_folytatas),
        "SZAMJEGY_KEZDET": _szamjegy_kezdetek(),
        "PY_SZOKOZ": _tartomanyok(szokoz),
    }


def _tartomany_sorok(tartomanyok: list[tuple[int, int]]) -> list[str]:
    """Soronként egy pár, ahogy a `rustfmt` rendezi (a tábla a formázás-ellenőrzés alá esik)."""
    return [f"    (0x{elso:x}, 0x{utolso:x})," for elso, utolso in tartomanyok]


def _szam_sorok(kodok: list[int], szelesseg: int = 99) -> list[str]:
    """A számok soronként annyi, amennyi a `rustfmt` sorszélességébe (legfeljebb 99 jel) belefér."""
    sorok: list[str] = []
    jelenlegi = ""
    for kod in kodok:
        elem = f"0x{kod:x},"
        if jelenlegi and len(jelenlegi) + 1 + len(elem) > szelesseg:
            sorok.append(jelenlegi)
            jelenlegi = "    " + elem
        else:
            jelenlegi = f"{jelenlegi} {elem}" if jelenlegi else "    " + elem
    if jelenlegi:
        sorok.append(jelenlegi)
    return sorok


def magas_kodpontok(modul: str) -> list[int]:
    """A 0x80..0xff bájtok kódpontjai a CPython `expat_unknown_encoding_handler` lépése szerint.

    A 0xfffd (helyettesítő jel) definiálatlan bájtot jelent: az `expat` ott hibát ad.
    """
    szoveg = bytes(range(256)).decode(modul, "replace")
    if len(szoveg) != 256 or any(ord(szoveg[kod]) != kod for kod in range(128)):
        raise SystemExit(f"nem egybájtos, ASCII-alapú kódlap: {modul}")
    kodok = [ord(jel) for jel in szoveg[128:]]
    if any(kod > 0xFFFF for kod in kodok):
        raise SystemExit(f"a BMP-n kívüli jel: {modul}")
    return kodok


def kodlap_forras(kornyezet: str) -> str:
    """A `kodlap_tablak.rs` szövege (a modul a `rustfmt` alól kivett, ezért itt nincs tördelés)."""
    sorok = [
        "//! A Python kódlapjainak álnevei és egybájtos táblái, MÉRVE (generate_xmp_fixtures.py kodlapok).",
        f"//! Mérve a PicasaPy `.venv`-jében: {kornyezet}.",
        "//!",
        "//! Ne szerkeszd kézzel: a mérőszkript állítja elő, bájtra egyező kimenettel.",
        "",
    ]
    for elotag, modul in ALNEVES_KODLAPOK:
        alnevek = sorted(nev for nev, cel in encodings.aliases.aliases.items() if cel == modul)
        sorok.append(f"/// A Python `{modul}` álnevei (`encodings.aliases`).")
        sorok.append(f"pub(super) const {elotag}_ALNEVEK: &[&str] = &[")
        sorok += [f'    "{nev}",' for nev in alnevek]
        sorok += ["];", ""]
    modulok = dict(ALNEVES_KODLAPOK)
    for elotag in TABLAS_KODLAPOK:
        kodok = magas_kodpontok(modulok[elotag])
        sorok.append(f"/// A `{modulok[elotag]}` 0x80..0xff bájtjainak kódpontjai; 0xfffd: definiálatlan.")
        sorok.append(f"pub(super) const {elotag}_MAGAS: &[u16; 128] = &[")
        for kezdet in range(0, 128, 8):
            sorok.append("    " + " ".join(f"0x{kod:04x}," for kod in kodok[kezdet : kezdet + 8]))
        sorok += ["];", ""]
    return "\n".join(sorok)


def rust_forras(adatok: dict[str, list], kornyezet: str) -> str:
    sorok = [
        "//! Karakterosztály-táblák, a PicasaPy XML-olvasójából MÉRVE (generate_xmp_fixtures.py tablak).",
        f"//! Mérve a PicasaPy `.venv`-jében: {kornyezet}.",
        "//!",
        "//! Ne szerkeszd kézzel: a mérőszkript állítja elő, bájtra egyező kimenettel.",
        "",
        "/// Az elemnevek és attribútumnevek első karakterei az ASCII fölött: (első, utolsó) kódpont.",
        "pub(super) const NEV_KEZDET: &[(u32, u32)] = &[",
        *_tartomany_sorok(adatok["NEV_KEZDET"]),
        "];",
        "",
        "/// A nevek további karakterei az ASCII fölött: (első, utolsó) kódpont.",
        "pub(super) const NEV_FOLYT: &[(u32, u32)] = &[",
        *_tartomany_sorok(adatok["NEV_FOLYT"]),
        "];",
        "",
        "/// A `float()` által elfogadott nem ASCII tizedes számjegyek tízes csoportjainak első kódpontja.",
        "pub(super) const SZAMJEGY_KEZDET: &[u32] = &[",
    ]
    sorok += _szam_sorok(adatok["SZAMJEGY_KEZDET"])
    sorok += [
        "];",
        "",
        "/// A Python `str.strip()` és `float()` szóköz-karakterei: (első, utolsó) kódpont.",
        "pub(super) const PY_SZOKOZ: &[(u32, u32)] = &[",
        *_tartomany_sorok(adatok["PY_SZOKOZ"]),
        "];",
        "",
    ]
    return "\n".join(sorok)
