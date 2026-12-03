"""Közös segédek az XMP-mérőszkripthez (PicaRust #244).

A tesztképeket Pillow-val és kézzel épített szegmensekkel állítja elő, a PicasaPy olvasóját
(`read_exif_details`, `xmp_person_names`, `_xmp_aux_lens`) FUTTATJA rájuk, és a Rust-táblák
szövegét adja. Elvárt érték kézzel nem kerül a táblába.

A mérce környezete a PicasaPy saját `.venv`-je (Python 3.12.12, expat 2.6.3, Pillow 12.3.0): más
Python, expat vagy Pillow mást adhat, ezért ott a mérés el sem indul.
"""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True  # a PicasaPy fáját és a tests/ mappát sem szennyezi `__pycache__`

import io
import os
import platform
import struct
import warnings
import zlib
from dataclasses import dataclass
from pathlib import Path

import PIL
import pyexpat
from PIL import Image

GYOKER = Path(__file__).resolve().parents[3]
IDEIGLENES = GYOKER / ".tmp"

NS_RDF = "http://www.w3.org/1999/02/22-rdf-syntax-ns#"
NS_MWG = "http://www.metadataworkinggroup.com/schemas/regions/"
NS_ST = "http://ns.adobe.com/xap/1.0/sType/Area#"
NS_MPRI = "http://ns.microsoft.com/photo/1.2/t/RegionInfo#"
NS_MPREG = "http://ns.microsoft.com/photo/1.2/t/Region#"
NS_AUX = "http://ns.adobe.com/exif/1.0/aux/"
JPEG_XMP_ELOTAG = b"http://ns.adobe.com/xap/1.0/\x00"
PNG_XMP_KULCS = b"XML:com.adobe.xmp"
JPEG_APP1_MAX = 65535 - 2 - len(JPEG_XMP_ELOTAG)
MERCE_KORNYEZET = "Python 3.12.12, expat 2.6.3, Pillow 12.3.0"


@dataclass(frozen=True)
class PicasaPy:
    """A betöltött PicasaPy-olvasó függvények."""

    reszletek: object
    aux_objektiv: object
    szemelynevek: object


def kornyezet() -> str:
    """A futtató Python, expat és Pillow verziója, a táblák fejlécének alakjában."""
    expat = ".".join(str(resz) for resz in pyexpat.version_info)
    return f"Python {platform.python_version()}, expat {expat}, Pillow {PIL.__version__}"


def betolt() -> PicasaPy:
    """A PicasaPy olvasója; az `src` a `PYTHONPATH`-on vagy a `PICASAPY_SRC` változóban adható meg."""
    if kornyezet() != MERCE_KORNYEZET:
        raise SystemExit(
            f"A mérés a PicasaPy `.venv`-jében fut ({MERCE_KORNYEZET}); itt: {kornyezet()}."
        )
    forras = os.environ.get("PICASAPY_SRC")
    if forras:
        sys.path.insert(0, forras)
    try:
        from picasapy.metadata.reader import _xmp_aux_lens, read_exif_details
        from picasapy.metadata.xmp_people import xmp_person_names
    except ImportError as hiba:
        raise SystemExit(f"A PicasaPy `src` nincs a PYTHONPATH-on vagy a PICASAPY_SRC-ben: {hiba}") from hiba

    return PicasaPy(read_exif_details, _xmp_aux_lens, xmp_person_names)


# ---------------------------------------------------------------------------------------------
# Képek építése
# ---------------------------------------------------------------------------------------------


def alap_jpeg() -> bytes:
    puffer = io.BytesIO()
    Image.new("L", (1, 1), 0).save(puffer, "JPEG", quality=1, optimize=True)
    return puffer.getvalue()


def alap_png() -> bytes:
    puffer = io.BytesIO()
    Image.new("RGB", (1, 1), (180, 90, 40)).save(puffer, "PNG")
    return puffer.getvalue()


def jpeg_app1_xmp(xmp: bytes, elotag: bytes = JPEG_XMP_ELOTAG) -> bytes:
    adat = elotag + xmp
    return b"\xff\xe1" + struct.pack(">H", len(adat) + 2) + adat


def jpeg_szegmens(jelolo: int, adat: bytes) -> bytes:
    return bytes((0xFF, jelolo)) + struct.pack(">H", len(adat) + 2) + adat


def jpeg_soi_utan(jpeg: bytes, szegmensek: bytes) -> bytes:
    return jpeg[:2] + szegmensek + jpeg[2:]


def jpeg_sos_elott(jpeg: bytes, szegmensek: bytes) -> bytes:
    hely = jpeg.index(b"\xff\xda")
    return jpeg[:hely] + szegmensek + jpeg[hely:]


def jpeg_xmp(xmp: bytes) -> bytes:
    return jpeg_soi_utan(alap_jpeg(), jpeg_app1_xmp(xmp))


def png_darab(tipus: bytes, adat: bytes, crc: int | None = None) -> bytes:
    szamolt = zlib.crc32(tipus + adat) & 0xFFFFFFFF
    return struct.pack(">I", len(adat)) + tipus + adat + struct.pack(">I", szamolt if crc is None else crc)


def png_itxt_adat(
    kulcs: bytes, ertek: bytes, *, nyelv: bytes = b"", fordito: bytes = b"", tomor: bool = False,
    jelzo: int | None = None, modszer: int = 0, szint: int = 9, tartalom: bytes | None = None,
) -> bytes:
    """Az iTXt darab adata; a `jelzo`, a `modszer` és a `tartalom` kézzel felülírható (hibás minták)."""
    if tartalom is None:
        tartalom = zlib.compress(ertek, szint) if tomor else ertek
    jelzo_bajt = (1 if tomor else 0) if jelzo is None else jelzo
    return kulcs + b"\0" + bytes((jelzo_bajt, modszer)) + nyelv + b"\0" + fordito + b"\0" + tartalom


def png_itxt(kulcs: bytes, ertek: bytes, **kapcsolok) -> bytes:
    return png_darab(b"iTXt", png_itxt_adat(kulcs, ertek, **kapcsolok))


def png_elso_idat(png: bytes) -> int:
    hely = 8
    while hely < len(png):
        hossz = struct.unpack(">I", png[hely : hely + 4])[0]
        if png[hely + 4 : hely + 8] == b"IDAT":
            return hely
        hely += 12 + hossz
    raise ValueError("nincs IDAT")


def png_idat_elott(png: bytes, darabok: bytes) -> bytes:
    hely = png_elso_idat(png)
    return png[:hely] + darabok + png[hely:]


def png_iend_elott(png: bytes, darabok: bytes) -> bytes:
    hely = png.rindex(b"\0\0\0\0IEND")
    return png[:hely] + darabok + png[hely:]


def png_xmp(xmp: bytes) -> bytes:
    return png_idat_elott(alap_png(), png_itxt(PNG_XMP_KULCS, xmp))


def webp_xmp(xmp: bytes) -> bytes:
    """Veszteségmentes WebP a Pillow által írt XMP darabbal."""
    puffer = io.BytesIO()
    Image.new("RGB", (1, 1), (180, 90, 40)).save(puffer, "WEBP", lossless=True, xmp=xmp)
    return puffer.getvalue()


# ---------------------------------------------------------------------------------------------
# Mérés a PicasaPy olvasójával
# ---------------------------------------------------------------------------------------------


@dataclass(frozen=True)
class Meres:
    """Egy kép mért eredménye; `kivetel` esetén a PicasaPy kivételt dobott."""

    szemelyek: tuple[str, ...]
    objektiv: str | None
    kivetel: str | None = None


def meres_kepbol(picasapy: PicasaPy, kep: bytes, kiterjesztes: str, mappa: Path) -> Meres:
    """A PicasaPy végponttól végpontig olvasója: `read_exif_details` a lemezre írt képen."""
    ut = mappa / f"minta.{kiterjesztes}"
    ut.write_bytes(kep)
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", UserWarning)  # a sérült EXIF-minták figyelmeztetései
            reszletek = picasapy.reszletek(ut)
    except Exception as hiba:  # noqa: BLE001 - a PicasaPy kivételt dobó viselkedését is mérjük
        return Meres((), None, _kivetel_neve(hiba))
    finally:
        ut.unlink(missing_ok=True)
    return Meres(tuple(reszletek.xmp_people), reszletek.lens)


def meres_csomagbol(picasapy: PicasaPy, xmp: bytes) -> Meres:
    """A két XMP-függvény közvetlen hívása a csomag bájtjain."""
    try:
        return Meres(tuple(picasapy.szemelynevek(xmp)), picasapy.aux_objektiv(xmp))
    except Exception as hiba:  # noqa: BLE001
        return Meres((), None, _kivetel_neve(hiba))


def _kivetel_neve(hiba: Exception) -> str:
    """A kivétel típusa; a nem beépítetté a moduljával együtt (például `struct.error`)."""
    tipus = type(hiba)
    return tipus.__name__ if tipus.__module__ == "builtins" else f"{tipus.__module__}.{tipus.__name__}"


# ---------------------------------------------------------------------------------------------
# Rust-szöveg
# ---------------------------------------------------------------------------------------------

_TILTOTT_KOTOJELEK = {chr(kod) for kod in (0x2010, 0x2011, 0x2012, 0x2013, 0x2014, 0x2015, 0x2212)}


def rust_bajtok(adat: bytes) -> str:
    """Rust bájtsztring-literál; minden nem nyomtatható ASCII `\\xNN` alakú."""
    reszek = []
    for bajt in adat:
        jel = chr(bajt)
        if jel == '"':
            reszek.append('\\"')
        elif jel == "\\":
            reszek.append("\\\\")
        elif jel == "\n":
            reszek.append("\\n")
        elif jel == "\r":
            reszek.append("\\r")
        elif jel == "\t":
            reszek.append("\\t")
        elif 0x20 <= bajt < 0x7F:
            reszek.append(jel)
        else:
            reszek.append(f"\\x{bajt:02x}")
    return 'b"' + "".join(reszek) + '"'


def rust_szoveg(szoveg: str) -> str:
    """Rust szövegliterál; a nem nyomtatható és a tiltott kötőjel-karakterek `\\u{..}` alakúak."""
    reszek = []
    for jel in szoveg:
        if jel == '"':
            reszek.append('\\"')
        elif jel == "\\":
            reszek.append("\\\\")
        elif jel == "\n":
            reszek.append("\\n")
        elif jel == "\r":
            reszek.append("\\r")
        elif jel == "\t":
            reszek.append("\\t")
        elif jel.isprintable() and jel not in _TILTOTT_KOTOJELEK:
            reszek.append(jel)
        else:
            reszek.append(f"\\u{{{ord(jel):x}}}")
    return '"' + "".join(reszek) + '"'


def rust_szemelyek(szemelyek: tuple[str, ...]) -> str:
    return "&[" + ", ".join(rust_szoveg(nev) for nev in szemelyek) + "]"


def rust_objektiv(objektiv: str | None) -> str:
    return "None" if objektiv is None else f"Some({rust_szoveg(objektiv)})"


def rust_kivetel(kivetel: str | None) -> str:
    """A PicasaPy kivételének neve; ilyenkor a mért személynév-lista üres, az objektív hiányzik."""
    return "None" if kivetel is None else f"Some({rust_szoveg(kivetel)})"


def hex_szoveg(adat: bytes) -> str:
    return adat.hex()


def leghosszabb_ismetles(adat: bytes, kuszob: int = 200) -> tuple[int, int, int] | None:
    """A leghosszabb egybájtos ismétlődés `(kezdet, veg, hossz)`, ha legalább `kuszob` hosszú."""
    legjobb = (0, 0, 0)
    hely = 0
    while hely < len(adat):
        veg = hely
        while veg < len(adat) and adat[veg] == adat[hely]:
            veg += 1
        if veg - hely > legjobb[2]:
            legjobb = (hely, veg, veg - hely)
        hely = veg
    return legjobb if legjobb[2] >= kuszob else None
