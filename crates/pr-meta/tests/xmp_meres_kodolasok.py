"""Az egybájtos kódlapok esetei és a kimondott eltérések a mérőszkripthez (PicaRust #244).

A PicasaPy `expat`-ja az ismeretlen kódolást a Python kódlapjától kéri: a definiálatlan bájt hibás
XML, az ismeretlen név `LookupError`.
"""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True

import struct

from xmp_meres_csomagok import Eset
from xmp_meres_kepek import KepEset
from xmp_meres_kozos import (
    PNG_XMP_KULCS,
    alap_png,
    png_darab,
    png_elso_idat,
    png_idat_elott,
    png_itxt,
    webp_xmp,
)
from xmp_meres_szerkezet import aux_objektiv_elem, csomag, mwg_lista, mwg_regio

DEKLARACIO = '<?xml version="1.0" encoding="{}"?>'
#: A Rust által is olvasott kódlapok: (Python modul, deklarált név, ékezetes személynév, további nevek).
KODLAPOK = (
    ("cp1250", "windows-1250", "Őrsi Űrnő Łódź",
     ("WINDOWS-1250", "cp1250", "CP1250", "windows_1250", "windows.1250", "Windows--1250", "windows-1250-")),
    ("cp1252", "windows-1252", "Zoë Œuvre Šárka", ("WINDOWS-1252", "cp1252", "windows_1252", "windows.1252")),
    ("iso8859_2", "iso-8859-2", "Árvíztűrő Łukasz",
     ("ISO-8859-2", "iso8859-2", "iso_8859-2", "latin2", "Latin2", "l2", "iso-ir-101", "csisolatin2",
      "iso.8859.2", "iso_8859_2_1987")),
    ("iso8859_15", "iso-8859-15", "Zoë Œuvre €", ("iso8859-15", "latin9", "l9", "iso_8859_15")),
    ("koi8_r", "koi8-r", "Анна Ёлкина", ("KOI8-R", "koi8_r", "cskoi8r")),
    ("mac_roman", "macroman", "Zoë Ærø ﬁ", ("mac-roman", "macintosh", "mac_roman", "MacRoman")),
)
#: A névfeloldás határai: (esetnév, deklarált név, a bájtok kódlapja, személynév).
NEVHATAROK = (
    ("ismeretlen_cswindows1250", "cswindows1250", "cp1250", "Őrnő"),
    ("ismeretlen_cp_kotojel_1250", "cp-1250", "cp1250", "Őrnő"),
    ("ismeretlen_x_windows_1250", "x-windows-1250", "cp1250", "Őrnő"),
    ("szamjeggyel_kezdodo_nev", "1250", "cp1250", "Őrnő"),
    ("koi8_ponttal", "koi8.r", "koi8_r", "Анна"),
    ("mac_ponttal", "mac.roman", "mac_roman", "Zoë"),
    ("nem_szoveges_kodek", "rot13", "ascii", "Anna"),
    ("tobbbajtos_shift_jis", "shift_jis", "ascii", "Anna"),
    ("tobbbajtos_gbk", "gbk", "ascii", "Anna"),
    ("latin1_pontos_alnev", "iso.8859.1", "latin-1", "Zoë"),
    ("latin1_vegyes_alnev", "iso_8859.1", "latin-1", "Zoë"),
    ("latin1_pontos_modulnev", "latin.1", "latin-1", "Zoë"),
    ("ascii_pontos_alnev", "us.ascii", "ascii", "Anna"),
    ("ascii_pontos_alnev_magas_bajt", "us.ascii", "latin-1", "Zoë"),
    ("utf8_alnev_ascii", "utf8", "ascii", "Anna"),
    ("utf8_alnev_magas_bajt", "utf8", "utf-8", "Zoë"),
    ("utf8_ponttal", "utf.8", "ascii", "Anna"),
)
#: A PicasaPy olvassa, a Rust nem: (esetnév, deklarált név, a bájtok kódlapja, személynév).
ELTERESEK = (
    ("elteres_windows_1251", "windows-1251", "cp1251", "Анна"),
    ("elteres_windows_1253", "windows-1253", "cp1253", "Άννα"),
    ("elteres_cp437", "cp437", "cp437", "Zoë"),
    ("elteres_iso_8859_16", "iso-8859-16", "iso8859_16", "Ștefan"),
    ("elteres_charmap", "charmap", "latin-1", "Zoë"),
    ("elteres_utf_8_sig", "utf-8-sig", "ascii", "Anna"),
)
_HELY = "QQ"


def _dokumentum(szemely: str, objektiv: str) -> str:
    regiok = mwg_lista(mwg_regio("attr", szemely), mwg_regio("elem", szemely + " 2"))
    return csomag(regiok + aux_objektiv_elem(objektiv)).decode("utf-8")


def _kodolt(nev: str, modul: str, szoveg: str) -> bytes:
    return (DEKLARACIO.format(nev) + szoveg).encode(modul)


def _magas_jelek(modul: str) -> tuple[str, list[int]]:
    """A 0x80..0xff bájtok jelei egymás után, valamint a definiálatlan bájtok."""
    szoveg = bytes(range(0x80, 0x100)).decode(modul, "replace")
    definialt = "".join(jel for jel in szoveg if jel != "�")
    return definialt, [0x80 + hely for hely, jel in enumerate(szoveg) if jel == "�"]


def _kodlap_esetei(modul: str, nev: str, szemely: str, tovabbi: tuple[str, ...]) -> list[Eset]:
    alap = _dokumentum(szemely, szemely + " 50mm")
    jelek, definialatlan = _magas_jelek(modul)
    minden = _dokumentum(f"x{jelek}x", f"x{jelek}x")
    helyes = _kodolt(nev, modul, _dokumentum(szemely, _HELY))
    elso_szo = szemely.split()[0]
    esetek: list[Eset] = [
        (f"kodlap_{modul}_nevek", _kodolt(nev, modul, alap)),
        (f"kodlap_{modul}_minden_magas_bajt", _kodolt(nev, modul, minden)),
        (f"kodlap_{modul}_bom8", b"\xef\xbb\xbf" + _kodolt(nev, modul, alap)),
        (f"kodlap_{modul}_utf8_bajtokkal", (DEKLARACIO.format(nev) + alap).encode("utf-8")),
        (f"kodlap_{modul}_utf16_le_bom", b"\xff\xfe" + (DEKLARACIO.format(nev) + alap).encode("utf-16-le")),
        (f"kodlap_{modul}_elemnev", _kodolt(nev, modul, alap.replace("rdf:Bag", f"rdf:{elso_szo}"))),
    ]
    esetek += [(f"kodlap_{modul}_nev_{masik}", _kodolt(masik, modul, alap)) for masik in tovabbi]
    for bajt in definialatlan:
        esetek.append((f"kodlap_{modul}_definialatlan_{bajt:02x}", helyes.replace(_HELY.encode(), bytes((bajt,)))))
    if definialatlan:
        esetek.append((f"kodlap_{modul}_definialatlan_a_megjegyzesben",
                       _kodolt(nev, modul, alap) + b"<!--" + bytes((definialatlan[0],)) + b"-->"))
    return esetek


def _nevvel(esetnev: str, nev: str, modul: str, szemely: str) -> Eset:
    return (esetnev, _kodolt(nev, modul, _dokumentum(szemely, szemely + " 50mm")))


def esetek() -> list[Eset]:
    lista: list[Eset] = []
    for modul, nev, szemely, tovabbi in KODLAPOK:
        lista += _kodlap_esetei(modul, nev, szemely, tovabbi)
    lista += [_nevvel(f"kodlap_{eset}", nev, modul, szemely) for eset, nev, modul, szemely in NEVHATAROK]
    return lista


def elteresek() -> list[Eset]:
    return [_nevvel(*eset) for eset in ELTERESEK]


def formatum_elteresek() -> list[KepEset]:
    """Más Pillow-formátum: a PicasaPy olvassa az XMP-t, a Rust csak JPEG-ből és PNG-ből."""
    xmp = csomag(mwg_lista(mwg_regio("attr", "Anna")) + aux_objektiv_elem("EF 50mm"))
    return [KepEset("elteres_webp_xmp", "webp", webp_xmp(xmp))]


def _hibas_kepkocka(alap: bytes) -> bytes:
    """APNG, amelynek első `fcTL` darabja nem a nulla sorszámot viseli."""
    vezerlo = png_darab(b"acTL", struct.pack(">II", 2, 0))
    return png_idat_elott(alap, vezerlo + png_darab(b"fcTL", struct.pack(">IIIIIHHBB", 5, 1, 1, 0, 0, 1, 10, 0, 0)))


def kep_elteresek() -> list[KepEset]:
    """Ép fejlécű, de hibás képadatú PNG: a Pillow itt elbukik, a Rust a képadatot nem ellenőrzi.

    A kibonthatatlan `IDAT`-nál a `load()` `OSError`-t, a hibás képkocka-sorszámnál a megnyitás
    `SyntaxError`-t ad.
    """
    alap = alap_png()
    hely = png_elso_idat(alap)
    hossz = int.from_bytes(alap[hely : hely + 4], "big")
    hibas = png_darab(b"IDAT", b"\x78\x9c\x01\x00\x00\xff\xff" + b"\x00" * 6)
    kep = alap[:hely] + hibas + alap[hely + 12 + hossz :]
    xmp = png_itxt(PNG_XMP_KULCS, csomag(mwg_lista(mwg_regio("attr", "Anna")) + aux_objektiv_elem("EF 50mm")))
    return [
        KepEset("elteres_png_hibas_kepadat", "png", png_idat_elott(kep, xmp)),
        KepEset("elteres_apng_hibas_kepkocka_sorszam", "png", png_idat_elott(_hibas_kepkocka(alap), xmp)),
    ]
