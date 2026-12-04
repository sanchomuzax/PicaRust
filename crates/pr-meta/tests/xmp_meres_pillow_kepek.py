"""Képformátum-minták közvetlen mérése a PicasaPy olvasójával (#263)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True

import struct

from xmp_meres_kepek import KepEset
from xmp_meres_kozos import (
    PNG_XMP_KULCS,
    alap_jpeg,
    alap_png,
    jpeg_soi_utan,
    jpeg_app1_xmp,
    meres_kepbol,
    png_idat_elott,
    png_itxt,
    rust_kivetel,
    rust_objektiv,
    rust_szemelyek,
    rust_szoveg,
    webp_xmp,
)
from xmp_meres_szerkezet import aux_objektiv_elem, csomag, mwg_lista, mwg_regio


def _xmp(nev: str = "Ada", objektiv: str = "Measured Lens") -> bytes:
    return csomag(mwg_lista(mwg_regio("attr", nev)) + aux_objektiv_elem(objektiv))


def _webp_darabok(kep: bytes) -> list[tuple[bytes, bytes]]:
    darabok = []
    hely = 12
    while hely < len(kep):
        tipus = kep[hely : hely + 4]
        hossz = struct.unpack_from("<I", kep, hely + 4)[0]
        adat = kep[hely + 8 : hely + 8 + hossz]
        darabok.append((tipus, adat))
        hely += 8 + hossz + (hossz & 1)
    if hely != len(kep):
        raise ValueError("hibás WebP RIFF-hossz")
    return darabok


def _webp_osszerak(darabok: list[tuple[bytes, bytes]]) -> bytes:
    tartalom = bytearray(b"WEBP")
    for tipus, adat in darabok:
        tartalom.extend(tipus)
        tartalom.extend(struct.pack("<I", len(adat)))
        tartalom.extend(adat)
        if len(adat) & 1:
            tartalom.append(0)
    return b"RIFF" + struct.pack("<I", len(tartalom)) + tartalom


def _webp_jelzo_nelkul(kep: bytes) -> bytes:
    darabok = _webp_darabok(kep)
    for index, (tipus, adat) in enumerate(darabok):
        if tipus == b"VP8X":
            darabok[index] = (tipus, bytes((adat[0] & ~0x04,)) + adat[1:])
            return _webp_osszerak(darabok)
    raise ValueError("hiányzik a VP8X darab")


def _webp_ket_xmp(kep: bytes) -> bytes:
    darabok = _webp_darabok(kep)
    masik = _xmp("Bela", "Second Lens")
    hely = next(index for index, (tipus, _) in enumerate(darabok) if tipus == b"XMP ")
    darabok.insert(hely + 1, (b"XMP ", masik))
    return _webp_osszerak(darabok)


def _klasszikus_tiff(
    xmp: bytes, *, nagy: bool = False, kep: bool = True, xmp_tipus: int = 2, tajolas: bool = True
) -> bytes:
    sorrend = ">" if nagy else "<"
    jelzo = b"MM\x00*" if nagy else b"II*\x00"
    ifd = 8
    darabok = [(256, 4, 1), (257, 4, 1), (258, 3, 8), (259, 3, 1), (262, 3, 1)]
    if kep:
        darabok.extend(((273, 4, 0), (274, 3, 1), (277, 3, 1), (278, 4, 1), (279, 4, 1)))
    if not tajolas:
        darabok = [darab for darab in darabok if darab[0] != 274]  # 274: Orientation
    darabok.append((700, xmp_tipus, 0))
    adatkezdet = ifd + 2 + 12 * len(darabok) + 4
    xmp_eltolas = adatkezdet
    kep_eltolas = xmp_eltolas + len(xmp) + 1
    bejegyzesek = bytearray()
    for cimke, tipus, ertek in darabok:
        if cimke == 700:
            darab = len(xmp) + 1
            ertek = xmp_eltolas
        elif cimke == 273:
            darab = 1
            ertek = kep_eltolas
        else:
            darab = 1
        if tipus == 3:
            nyers = struct.pack(sorrend + "H", ertek) + b"\x00\x00"
        else:
            nyers = struct.pack(sorrend + "I", ertek)
        bejegyzesek.extend(struct.pack(sorrend + "HHI", cimke, tipus, darab))
        bejegyzesek.extend(nyers)
    fejlec = jelzo + struct.pack(sorrend + "I", ifd)
    torzs = struct.pack(sorrend + "H", len(darabok)) + bejegyzesek + struct.pack(sorrend + "I", 0)
    return fejlec + torzs + xmp + b"\x00" + (b"\x00" if kep else b"")


def _bigtiff(xmp: bytes) -> bytes:
    sorrend = "<"
    ifd = 16
    darabok = [(256, 4, 1), (257, 4, 1), (258, 3, 8), (259, 3, 1), (262, 3, 1),
               (273, 4, 0), (274, 3, 1), (277, 3, 1), (278, 4, 1), (279, 4, 1), (700, 2, 0)]
    adatkezdet = ifd + 8 + 20 * len(darabok) + 8
    xmp_eltolas = adatkezdet
    kep_eltolas = xmp_eltolas + len(xmp) + 1
    bejegyzesek = bytearray()
    for cimke, tipus, ertek in darabok:
        darab = 1
        if cimke == 700:
            darab = len(xmp) + 1
            ertek = xmp_eltolas
        elif cimke == 273:
            ertek = kep_eltolas
        if tipus == 3:
            nyers = struct.pack(sorrend + "H", ertek) + b"\x00" * 6
        elif tipus == 4:
            nyers = struct.pack(sorrend + "I", ertek) + b"\x00" * 4
        else:
            nyers = struct.pack(sorrend + "Q", ertek)
        bejegyzesek.extend(struct.pack(sorrend + "HHQ", cimke, tipus, darab))
        bejegyzesek.extend(nyers)
    fejlec = b"II+\x00" + struct.pack("<HHQ", 8, 0, ifd)
    torzs = struct.pack("<Q", len(darabok)) + bejegyzesek + struct.pack("<Q", 0)
    return fejlec + torzs + xmp + b"\x00" + b"\x00"


def esetek() -> list[KepEset]:
    xmp = _xmp()
    webp = webp_xmp(xmp)
    ket_xmp = _webp_ket_xmp(webp)
    jpeg = jpeg_soi_utan(alap_jpeg(), jpeg_app1_xmp(xmp))
    png = png_idat_elott(alap_png(), png_itxt(PNG_XMP_KULCS, xmp))
    if len(xmp) > 670:
        raise ValueError("a párnázott PNG XMP-minta nem fér el 670 bájtban")
    tomoritett_xmp = xmp + b" " * (670 - len(xmp))
    tomoritett_png = png_idat_elott(
        alap_png(), png_itxt(PNG_XMP_KULCS, tomoritett_xmp, tomor=True)
    )
    ekezetes = _xmp("Éva", "Árnyék 50mm")
    return [
        KepEset("jpeg", "jpg", jpeg),
        KepEset("png", "png", png),
        KepEset("png_compressed", "png", tomoritett_png),
        KepEset("webp", "webp", webp),
        KepEset("webp_no_flag", "webp", _webp_jelzo_nelkul(webp)),
        KepEset("webp_two_xmp_chunks", "webp", ket_xmp),
        KepEset("tiff", "tif", _klasszikus_tiff(xmp, xmp_tipus=1)),
        KepEset("tiff_ascii", "tif", _klasszikus_tiff(xmp)),
        KepEset("tiff_big_endian", "tif", _klasszikus_tiff(xmp, nagy=True)),
        KepEset("tiff_bigtiff", "tif", _bigtiff(xmp)),
        KepEset("tiff_unopenable", "tif", _klasszikus_tiff(xmp, kep=False)),
        # A 2-es (ASCII) típust a Pillow `str`-ként adja: Orientation tag nélkül a `getexif()`
        # kivételt dob, taggel a PicasaPy a Latin-1 szöveget UTF-8-ra kódolja vissza.
        KepEset("tiff_ascii_utf8_no_orientation", "tif", _klasszikus_tiff(ekezetes, tajolas=False)),
        KepEset("tiff_ascii_utf8", "tif", _klasszikus_tiff(ekezetes)),
        KepEset("tiff_ascii_no_orientation", "tif", _klasszikus_tiff(xmp, tajolas=False)),
        KepEset(
            "tiff_undefined_utf8_no_orientation", "tif",
            _klasszikus_tiff(ekezetes, xmp_tipus=7, tajolas=False),
        ),
    ]


def tablazat(picasapy, mappa) -> tuple[dict[str, bytes], str, list[str]]:
    fajlok = {}
    sorok = [
        "// A generate_xmp_fixtures.py PicasaPy-mérése (#263). Ne szerkeszd kézzel.",
        "// Mérve a PicasaPy saját `.venv`-jében, Pillow 12.3.0-val.",
        "use crate::PillowXmp;",
        "",
        "pub(crate) const MINTAK: &[PillowXmp] = &[",
    ]
    kivetelek = []
    for eset in esetek():
        meres = meres_kepbol(picasapy, eset.kep, eset.kiterjesztes, mappa)
        fajlnev = f"xmp_pillow_{eset.nev}.bin"
        fajlok[fajlnev] = eset.kep
        sorok.append(
            f"    PillowXmp {{ nev: {rust_szoveg(eset.nev)}, kep: include_bytes!(\"{fajlnev}\"), "
            f"szemelyek: {rust_szemelyek(meres.szemelyek)}, objektiv: {rust_objektiv(meres.objektiv)}, "
            f"kivetel: {rust_kivetel(meres.kivetel)} }},"
        )
        if meres.kivetel:
            kivetelek.append(f"{eset.nev}: {meres.kivetel}")
    sorok.append("];\n")
    return fajlok, "\n".join(sorok), kivetelek
