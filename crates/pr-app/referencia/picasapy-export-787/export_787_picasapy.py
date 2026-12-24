"""A #787 export-próbák mércéje: a PicasaPy VALÓDI exportja a próbák forrásképeire.

Futtatás a munkafa gyökeréből (a `<picasapy>` a mércepillanatkép mappája):

    TZ=Europe/Budapest <picasapy-venv>/bin/python \\
        crates/pr-app/referencia/picasapy-export-787/export_787_picasapy.py \\
        --picasapy <picasapy>

A szkript három dolgot ír a saját mappájába:

* `forras/`   a forrásképek (ezeket a Rust-próbák is ebből a mappából olvassák),
* `merce/`    ugyanezek a PicasaPy `export_photos` útján exportálva,
* `lanczos/`  a bélyegkép-kicsinyítés PicasaPy-kimenete (PNG).

A várt értéket sehol nem írjuk be kézzel: a próbák a `merce/` és a `lanczos/`
fájljait olvassák ki. A forrásfájlok módosítási ideje rögzített (`MTIME`), ezt a
Rust-próba is beállítja a másolaton, mert a git nem őrzi meg.
"""

from __future__ import annotations

import argparse
import os
import shutil
import struct
import sys
import time
from pathlib import Path

import cv2
import numpy as np

MTIME = 1_700_000_000
ITT = Path(__file__).resolve().parent
XMP_ID = b"http://ns.adobe.com/xap/1.0/\x00"


def szinatmenet(szel: int, mag: int) -> np.ndarray:
    """A Rust-próbák `kep()` mintája, BGR-ben."""
    x = np.arange(szel)[None, :].repeat(mag, axis=0)
    y = np.arange(mag)[:, None].repeat(szel, axis=1)
    r = (x * 255 // szel).astype(np.uint8)
    g = (y * 255 // mag).astype(np.uint8)
    b = np.full((mag, szel), 128, np.uint8)
    return np.dstack([b, g, r])


def zaj(szel: int, mag: int) -> np.ndarray:
    return np.random.RandomState(787).randint(0, 256, (mag, szel, 3), np.uint8)


def jpeg(kep: np.ndarray, minoseg: int = 90) -> bytes:
    jo, buf = cv2.imencode(".jpg", kep, [cv2.IMWRITE_JPEG_QUALITY, minoseg])
    assert jo
    return buf.tobytes()


def szegmens(marker: int, torzs: bytes) -> bytes:
    return bytes((0xFF, marker)) + struct.pack(">H", len(torzs) + 2) + torzs


def szegmensekkel(kep: bytes, szegmensek: list[bytes]) -> bytes:
    """A blokkok a vezető APP0 után."""
    pont = 4 + struct.unpack(">H", kep[4:6])[0]
    return kep[:pont] + b"".join(szegmensek) + kep[pont:]


def tabla(mezok: list[tuple[int, int, int, int]], kov: int, veg: str = "<") -> bytes:
    """IFD-tábla; a nagyvégű SHORT érték balra igazítva áll."""
    ki = struct.pack(veg + "H", len(mezok))
    for tag, tipus, db, ertek in mezok:
        ki += struct.pack(veg + "HHI", tag, tipus, db)
        if veg == ">" and tipus == 3 and db == 1:
            ki += struct.pack(">HH", ertek, 0)
        else:
            ki += struct.pack(veg + "I", ertek)
    return ki + struct.pack(veg + "I", kov)


def exif(tiff: bytes) -> bytes:
    return szegmens(0xE1, b"Exif\x00\x00" + tiff)


def le_kamera() -> list[bytes]:
    """Kisvégű kamerás kép: tájolás 6, GPS, MakerNote, Interop, IFD1, XMP."""
    ifd0 = tabla(
        [(0x010F, 2, 6, 74), (0x0112, 3, 1, 6), (0x0132, 2, 20, 80),
         (0x8769, 4, 1, 100), (0x8825, 4, 1, 206)],
        290,
    )
    exif_ifd = tabla(
        [(0x9003, 2, 20, 166), (0x927C, 7, 20, 186), (0xA002, 4, 1, 800),
         (0xA003, 4, 1, 600), (0xA005, 4, 1, 272)],
        0,
    )
    gps = tabla(
        [(0x0000, 1, 4, int.from_bytes(bytes((2, 3, 0, 0)), "little")),
         (0x0001, 2, 2, int.from_bytes(b"N\0\0\0", "little")),
         (0x0002, 5, 3, 248)],
        0,
    )
    szelesseg = b"".join(struct.pack("<I", v) for v in (47, 1, 30, 1, 0, 1))
    interop = tabla([(0x0001, 2, 4, int.from_bytes(b"R98\0", "little"))], 0)
    ifd1 = tabla([(0x0201, 4, 1, 320), (0x0202, 4, 1, 16)], 0)
    tiff = b"".join([
        b"II*\x00\x08\x00\x00\x00", ifd0, b"Canon\0", b"2020:01:02 03:04:05\0",
        exif_ifd, b"2019:08:09 10:11:12\0", b"CANON_MAKERNOTE_DATA", gps,
        szelesseg, interop, ifd1, b"OLD_CAMERA_THUMB",
    ])
    xmp = (
        '<x:xmpmeta xmlns:x="adobe:ns:meta/">'
        '<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
        '<rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" '
        'xmlns:exif="http://ns.adobe.com/exif/1.0/" '
        'xmlns:dc="http://purl.org/dc/elements/1.1/" '
        'xmp:ModifyDate="2020-01-02T03:04:05+01:00" exif:PixelXDimension="800" '
        'exif:Make="Canon" exif:DateTimeOriginal="2019:08:09 10:11:12">'
        "<dc:subject><rdf:Bag><rdf:li>utazas</rdf:li></rdf:Bag></dc:subject>"
        "</rdf:Description></rdf:RDF></x:xmpmeta>"
    ).encode()
    return [exif(tiff), szegmens(0xE1, XMP_ID + xmp)]


def be_kamera() -> list[bytes]:
    """Nagyvégű kamerás kép: tájolás 8, Interop nélkül."""
    ifd0 = tabla(
        [(0x010F, 2, 6, 62), (0x0112, 3, 1, 8), (0x0132, 2, 20, 68),
         (0x8769, 4, 1, 88)],
        0, ">",
    )
    exif_ifd = tabla([(0xA002, 4, 1, 640), (0xA003, 4, 1, 480)], 0, ">")
    tiff = b"".join([
        b"MM\x00*\x00\x00\x00\x08", ifd0, b"Nikon\0", b"2021:02:03 04:05:06\0",
        exif_ifd,
    ])
    return [exif(tiff)]


def csak_exif() -> list[bytes]:
    ifd0 = tabla([(0x0132, 2, 20, 38), (0x8769, 4, 1, 58)], 0)
    exif_ifd = tabla([(0x9003, 2, 20, 76)], 0)
    tiff = b"".join([
        b"II*\x00\x08\x00\x00\x00", ifd0, b"2020:01:02 03:04:05\0", exif_ifd,
        b"2018:07:06 05:04:03\0",
    ])
    return [exif(tiff)]


def makernote_64k(hossz: int) -> list[bytes]:
    """A 64 KiB-os APP1-határ közelébe érő MakerNote."""
    ifd0 = tabla(
        [(0x0131, 2, 9, 62), (0x0132, 2, 20, 72), (0x013B, 2, 9, 62),
         (0x8769, 4, 1, 92)],
        0,
    )
    exif_ifd = tabla(
        [(0x9000, 7, 4, int.from_bytes(b"0220", "little")),
         (0x927C, 7, hossz, 146), (0xA002, 4, 1, 640), (0xA003, 4, 1, 480)],
        0,
    )
    tiff = b"".join([
        b"II*\x00\x08\x00\x00\x00", ifd0, b"PicaTest\0\0",
        b"2020:01:02 03:04:05\0", exif_ifd, b"M" * hossz,
    ])
    return [exif(tiff)]


def forrasok() -> dict[str, bytes]:
    zajos = jpeg(zaj(640, 480), 75)
    atmenet640 = jpeg(szinatmenet(640, 480))
    return {
        "le_kamera.jpg": szegmensekkel(jpeg(szinatmenet(800, 600)), le_kamera()),
        "be_kamera.jpg": szegmensekkel(atmenet640, be_kamera()),
        "ures_meta.jpg": jpeg(szinatmenet(500, 375)),
        "csak_exif.jpg": szegmensekkel(atmenet640, csak_exif()),
        "hatar64k.jpg": szegmensekkel(zajos, makernote_64k(60_500)),
        "befer_64500.jpg": szegmensekkel(atmenet640, makernote_64k(64_500)),
        "tulmeretes_65100.jpg": szegmensekkel(atmenet640, makernote_64k(65_100)),
    }


def lanczos_mintak() -> dict[str, np.ndarray]:
    """A kicsinyítés bemenetei BGR-ben: sima átmenet és kockás-zajos minták."""
    mintak = {"atmenet_640x480": szinatmenet(640, 480)}
    for szel, mag in ((500, 375), (401, 301)):
        x = np.arange(szel)[None, :].repeat(mag, axis=0)
        y = np.arange(mag)[:, None].repeat(szel, axis=1)
        r = np.where((x // 32 + y // 32) % 2 == 0, 220, 40).astype(np.uint8)
        g = ((x * x // 7 + y * 13) % 256).astype(np.uint8)
        b = (y * 255 // mag).astype(np.uint8)
        mintak[f"kockas_{szel}x{mag}"] = np.dstack([b, g, r])
    return mintak


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--picasapy", required=True, type=Path)
    args = p.parse_args()
    sys.path.insert(0, str(args.picasapy / "src"))
    os.environ["TZ"] = "Europe/Budapest"
    time.tzset()

    from picasapy.export.export_models import ExportItem
    from picasapy.export.export_settings import ExportSettings
    from picasapy.export.exporter import export_photos
    from picasapy.metadata import exif_belyegkep

    forras, merce, lanczos = (ITT / n for n in ("forras", "merce", "lanczos"))
    for mappa in (forras, merce, lanczos):
        shutil.rmtree(mappa, ignore_errors=True)
        mappa.mkdir()

    kezi = {"be_kamera.jpg": "2024-11-12T13:14:15"}
    elemek = []
    for nev, adat in forrasok().items():
        (forras / nev).write_bytes(adat)
        os.utime(forras / nev, (MTIME, MTIME))
        elemek.append(ExportItem(source=forras / nev, taken_at_override=kezi.get(nev)))
    # a PicaRust alapbeállításának párja: Automatikus minőség, 480 px-es méretkorlát
    beallitas = ExportSettings(max_dimension=480, quality_automatic=True)
    jelentes = export_photos(elemek, merce, beallitas)
    assert not jelentes.failed, jelentes.reasons

    # a bemenetet a Rust-próba ugyanezzel az egész számos képlettel állítja elő
    for nev, kep in lanczos_mintak().items():
        kicsi = exif_belyegkep.kicsinyitett(kep)
        assert cv2.imwrite(str(lanczos / f"{nev}.png"), kicsi, [cv2.IMWRITE_PNG_COMPRESSION, 9])

    for ut in sorted(ITT.rglob("*")):
        if ut.is_file():
            print(f"{ut.stat().st_size:>8}  {ut.relative_to(ITT)}")
    print(f"cv2 {cv2.__version__}, numpy {np.__version__}, python {sys.version.split()[0]}")


if __name__ == "__main__":
    main()
