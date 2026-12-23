"""A #611 kameraadat-mérője: mit olvas és mit ír ki a PicasaPy különféle EXIF-típusokra.

Kézzel épített TIFF-blokkokat (egész, előjeles és többértékű mezőkkel) PNG `eXIf` darabjába
tesz, a PicasaPy saját olvasójával (`read_exif_details`, Pillow) beolvassa, és a hisztogramdoboz
kétoszlopos összefoglalóját (`camera_summary_text`, magyar fordítással) a TIFF-bájtokkal együtt
kiírja. A Rust-próba ugyanazokat a bájtokat olvassa be, és az oszlopokat ezzel veti össze.

A `meres.tsv` egy sora: név, bal oszlop, jobb oszlop (a sorok `|` jellel elválasztva), végül
a TIFF-blokk hexa alakban.

Használat:

    QT_QPA_PLATFORM=offscreen PYTHONDONTWRITEBYTECODE=1 \
      "$HOME/Documents/PicasaPy/.venv/bin/python" -B \
      crates/pr-app/tests/kamera_exif_picasapy.py \
      --picasapy "$HOME/Documents/PicasaPy" \
      --munka .tmp/kamera-exif-munka \
      --kimenet crates/pr-app/referencia/picasapy-kamera-exif
"""

from __future__ import annotations

import argparse
import shutil
import struct
import sys
from pathlib import Path

sys.dont_write_bytecode = True

BYTE, SHORT, LONG, RATIONAL = 1, 3, 4, 5
SBYTE, SSHORT, SLONG, SRATIONAL, FLOAT, DOUBLE = 6, 8, 9, 10, 11, 12
FORMATUM = {BYTE: "B", SHORT: "H", LONG: "I", SBYTE: "b", SSHORT: "h", SLONG: "i", FLOAT: "f", DOUBLE: "d"}

FOKUSZ, ZARIDO, REKESZ, ISO, FOKUSZ_35 = 0x920A, 0x829A, 0x829D, 0x8827, 0xA405


def ertek_bajtok(tipus: int, ertekek) -> bytes:
    if tipus == RATIONAL:
        return b"".join(struct.pack("<II", szamlalo, nevezo) for szamlalo, nevezo in ertekek)
    if tipus == SRATIONAL:
        return b"".join(struct.pack("<ii", szamlalo, nevezo) for szamlalo, nevezo in ertekek)
    return b"".join(struct.pack("<" + FORMATUM[tipus], ertek) for ertek in ertekek)


def ifd_bajtok(mezok, kezdet: int) -> bytes:
    """Egy IFD a hosszabb értékek adatterületével; a mezők tag szerint rendezve kerülnek ki."""
    mezok = sorted(mezok)
    adat_hely = kezdet + 2 + 12 * len(mezok) + 4
    fej = struct.pack("<H", len(mezok))
    adat = b""
    for tag, tipus, darab, bajtok in mezok:
        fej += struct.pack("<HHI", tag, tipus, darab)
        if len(bajtok) <= 4:
            fej += bajtok.ljust(4, b"\0")
        else:
            fej += struct.pack("<I", adat_hely + len(adat))
            adat += bajtok + (b"\0" if len(bajtok) % 2 else b"")
    return fej + struct.pack("<I", 0) + adat


def tiff_bajtok(exif_mezok, gyarto: bytes = b"NIKON CORPORATION\0", modell: bytes = b"NIKON D850\0") -> bytes:
    """Kis endián TIFF a gyártóval, a modellel és az EXIF IFD megadott mezőivel."""
    elso = [(0x010F, 2, len(gyarto), gyarto), (0x0110, 2, len(modell), modell)]
    # az EXIF IFD helye az első IFD hosszától függ: két menetben áll be
    proba = ifd_bajtok(elso + [(0x8769, LONG, 1, struct.pack("<I", 0))], 8)
    exif_hely = 8 + len(proba)
    elso_ifd = ifd_bajtok(elso + [(0x8769, LONG, 1, struct.pack("<I", exif_hely))], 8)
    exif_ifd = ifd_bajtok(
        [(tag, tipus, len(ertekek), ertek_bajtok(tipus, ertekek)) for tag, tipus, ertekek in exif_mezok],
        exif_hely,
    )
    return b"II*\0" + struct.pack("<I", 8) + elso_ifd + exif_ifd


def esetek():
    """(név, EXIF-mezők) párok; a név a Rust-próba hibaüzenetében jelenik meg."""
    lista = [
        ("alap_racionalis", [(FOKUSZ, RATIONAL, [(35, 1)]), (ZARIDO, RATIONAL, [(1, 125)]), (REKESZ, RATIONAL, [(28, 10)]), (ISO, SHORT, [100]), (FOKUSZ_35, SHORT, [24])]),
        ("elojeles_racionalis", [(FOKUSZ, SRATIONAL, [(67, 10)]), (ZARIDO, SRATIONAL, [(1, 60)]), (REKESZ, SRATIONAL, [(17, 10)])]),
        ("negativ_elojeles_racionalis", [(FOKUSZ, SRATIONAL, [(-67, 10)]), (ZARIDO, SRATIONAL, [(-1, 60)]), (REKESZ, SRATIONAL, [(-17, 10)])]),
        ("negativ_nevezo", [(FOKUSZ, SRATIONAL, [(67, -10)]), (ZARIDO, SRATIONAL, [(5, -2)]), (REKESZ, SRATIONAL, [(17, -10)])]),
        ("egesz_short", [(FOKUSZ, SHORT, [50]), (ZARIDO, SHORT, [2]), (REKESZ, SHORT, [8])]),
        ("egesz_long", [(FOKUSZ, LONG, [200]), (ZARIDO, LONG, [30]), (REKESZ, LONG, [11])]),
        ("egesz_byte", [(FOKUSZ, BYTE, [50]), (ZARIDO, BYTE, [2]), (REKESZ, BYTE, [8])]),
        ("elojeles_egesz", [(FOKUSZ, SLONG, [85]), (ZARIDO, SSHORT, [4]), (REKESZ, SBYTE, [4])]),
        ("negativ_egesz", [(FOKUSZ, SLONG, [-85]), (ZARIDO, SSHORT, [-4]), (REKESZ, SBYTE, [-4])]),
        ("lebegopontos", [(FOKUSZ, FLOAT, [6.5]), (ZARIDO, DOUBLE, [0.25]), (REKESZ, DOUBLE, [1.8])]),
        ("nulla_ertek", [(FOKUSZ, RATIONAL, [(0, 1)]), (ZARIDO, SHORT, [0]), (REKESZ, SRATIONAL, [(0, 5)]), (ISO, SHORT, [0]), (FOKUSZ_35, SHORT, [0])]),
        ("nulla_nevezo", [(FOKUSZ, RATIONAL, [(35, 0)]), (ZARIDO, SRATIONAL, [(1, 0)]), (REKESZ, RATIONAL, [(0, 0)])]),
        ("tobb_racionalis", [(FOKUSZ, RATIONAL, [(35, 1), (70, 1)]), (ZARIDO, RATIONAL, [(1, 125), (1, 60)]), (REKESZ, RATIONAL, [(28, 10), (4, 1)])]),
        ("tobb_egesz", [(FOKUSZ, SHORT, [50, 85]), (ZARIDO, SHORT, [2, 4]), (REKESZ, SHORT, [8, 11])]),
        ("tobb_iso", [(ISO, SHORT, [100, 200])]),
        ("harom_iso", [(ISO, SHORT, [400, 400, 800])]),
        ("iso_long", [(ISO, LONG, [102400])]),
        ("iso_egyjegyu", [(ISO, SHORT, [5])]),
        ("iso_racionalis", [(ISO, RATIONAL, [(100, 1)])]),
        ("iso_elojeles", [(ISO, SLONG, [-100])]),
    ]
    # záridők: 1 mp alatt tört, 1 mp-től egy tizedes; a kerekítés határesetei
    for nev, tort in [
        ("zarido_1_mp", (1, 1)),
        ("zarido_2_5_mp", (5, 2)),
        ("zarido_30_mp", (30, 1)),
        ("zarido_ketotod", (2, 5)),
        ("zarido_haromotod", (2, 3)),
        ("zarido_0_999", (999, 1000)),
        ("zarido_1_8000", (1, 8000)),
        ("zarido_1_05_mp", (105, 100)),
    ]:
        lista.append((nev, [(ZARIDO, RATIONAL, [tort])]))
    return lista


def mer(picasapy: Path, munka: Path, kimenet: Path) -> None:
    src = str(picasapy / "src")
    if src not in sys.path:
        sys.path.insert(0, src)
    from PIL import Image
    from PySide6.QtCore import QCoreApplication, QLocale, QTranslator

    from picasapy.app import formatting
    from picasapy.metadata.reader import read_exif_details

    alkalmazas = QCoreApplication.instance() or QCoreApplication(["kamera-exif-meres"])
    fordito = QTranslator()
    qm = picasapy / "src" / "picasapy" / "app" / "i18n" / "picasapy_hu.qm"
    if not fordito.load(str(qm)) or not alkalmazas.installTranslator(fordito):
        raise RuntimeError(f"a magyar fordítás nem tölthető be: {qm}")
    if formatting.fordit("ISO: %1") == "" or "Fókusz" not in formatting.fordit("Focal length: %1 mm"):
        raise RuntimeError("a magyar fordítás nem él a formázókban")

    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    sorok = []
    try:
        for nev, mezok in esetek():
            tiff = tiff_bajtok(mezok)
            ut = munka / f"{nev}.png"
            Image.new("RGB", (4, 4), (120, 60, 30)).save(ut, format="PNG", exif=tiff)
            reszletek = read_exif_details(ut)
            osszefoglalo = formatting.camera_summary_text(reszletek, QLocale(), formatting.fordit)
            cellak = [sor.split("\t") for sor in osszefoglalo.split("\n")] if osszefoglalo else []
            bal = "|".join(cella[0] for cella in cellak if cella[0])
            jobb = "|".join(cella[1] for cella in cellak if len(cella) > 1 and cella[1])
            for szoveg in (bal, jobb):
                if "\t" in szoveg or "\n" in szoveg:
                    raise RuntimeError(f"a(z) {nev} összefoglalója nem írható táblázatba")
            sorok.append(f"{nev}\t{bal}\t{jobb}\t{tiff.hex()}\n")
            print(
                f"{nev}: focal={reszletek.focal_mm!r} exposure={reszletek.exposure_seconds!r} "
                f"f={reszletek.f_number!r} iso={reszletek.iso!r} focal35={reszletek.focal_35mm!r} "
                f"-> bal={bal!r} jobb={jobb!r}"
            )
    finally:
        shutil.rmtree(munka, ignore_errors=True)
    (kimenet / "meres.tsv").write_text("".join(sorok), encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path.home() / "Documents" / "PicasaPy")
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-kamera-exif",
    )
    args = parser.parse_args()
    mer(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
