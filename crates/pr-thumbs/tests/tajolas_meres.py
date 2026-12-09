#!/usr/bin/env python3
"""A rács bélyegképének EXIF-tájolása a futtatott PicasaPy-ból (#399).

Mintaképek négy különböző színű negyeddel, mindegyik a nyolc EXIF-tájolás valamelyikével. A
bélyegképet a PicasaPy `ThumbnailCache.get_or_create` útja készíti a PicaRust 144 képpontos
szintjén. A tábla a kész bélyegkép méretét és a négy negyed közepének színét rögzíti (bal felső,
jobb felső, bal alsó, jobb alsó), ez együtt egyértelműen megadja az irányt.

A mintaképek bájtjai is a táblába kerülnek, így a Rust teszt ugyanazokat a fájlokat olvassa.

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből:

    PICASAPY_ROOT=<PicasaPy gyökér> python -B crates/pr-thumbs/tests/tajolas_meres.py \\
        > crates/pr-thumbs/tests/data/tajolas_picasapy_meres.rs

Bájtra összevetés a beágyazott táblával:

    PICASAPY_ROOT=<PicasaPy gyökér> python -B crates/pr-thumbs/tests/tajolas_meres.py \\
        --check crates/pr-thumbs/tests/data/tajolas_picasapy_meres.rs
"""

from __future__ import annotations

import argparse
import io
import os
import struct
import sys
import tempfile
import zlib
from pathlib import Path
from typing import NamedTuple

sys.dont_write_bytecode = True

#: A PicaRust bélyegképének leghosszabb oldala (`pr_thumbs::belyegkep::MERET`).
SZINT = 144
#: A négy negyed színe: bal felső, jobb felső, bal alsó, jobb alsó.
SZINEK = ((220, 30, 30), (30, 200, 30), (30, 30, 220), (230, 220, 40))
#: Szürke mintán ugyanez négy jól elkülönülő árnyalattal.
SZURKEK = (40, 100, 170, 235)

EXIF_TAJOLAS = 0x0112
TIFF_SHORT = 3
TIFF_LONG = 4


class Alap(NamedTuple):
    nev: str
    formatum: str  # "jpg" vagy "png"
    szin_mod: str  # "RGB" vagy "L"
    meret: tuple[int, int]


class Eset(NamedTuple):
    nev: str
    alap: str
    tajolas: int | None
    bajtsorrend: str = ">"
    tipus: int = TIFF_SHORT


ALAPOK = (
    # a 640x480 a PicasaPy-nál a felező, a PicaRustnál a DCT-léptékezett dekódolást is bejárja
    Alap("nagy", "jpg", "RGB", (640, 480)),
    Alap("kicsi", "jpg", "RGB", (40, 30)),
    Alap("szurke", "jpg", "L", (320, 240)),
    Alap("png", "png", "RGB", (320, 240)),
)

ESETEK = (
    *(Eset(f"nagy_{t}", "nagy", t) for t in range(1, 9)),
    *(Eset(f"kicsi_{t}", "kicsi", t) for t in range(1, 9)),
    *(Eset(f"szurke_{t}", "szurke", t) for t in range(1, 9)),
    *(Eset(f"png_{t}", "png", t) for t in range(1, 9)),
    Eset("exif_nelkul", "nagy", None),
    Eset("kis_vegu_6", "nagy", 6, bajtsorrend="<"),
    Eset("ervenytelen_0", "nagy", 0),
    Eset("ervenytelen_9", "nagy", 9),
    Eset("nagy_vegu_long_6", "nagy", 6, tipus=TIFF_LONG),
)


def tiff_blokk(eset: Eset) -> bytes:
    """Egyetlen Orientation bejegyzést tartalmazó TIFF-blokk."""
    sorrend = eset.bajtsorrend
    fej = b"MM\x00\x2a" if sorrend == ">" else b"II\x2a\x00"
    if eset.tipus == TIFF_SHORT:
        ertek = struct.pack(sorrend + "H", eset.tajolas) + b"\x00\x00"
    else:
        ertek = struct.pack(sorrend + "I", eset.tajolas)
    bejegyzes = struct.pack(sorrend + "HHI", EXIF_TAJOLAS, eset.tipus, 1) + ertek
    ifd = struct.pack(sorrend + "H", 1) + bejegyzes + b"\x00" * 4
    return fej + struct.pack(sorrend + "I", 8) + ifd


def beszurando(eset: Eset, alap: Alap) -> tuple[int, bytes]:
    """Az EXIF-szakasz és a helye az alapfájlban."""
    if alap.formatum == "jpg":
        tartalom = b"Exif\x00\x00" + tiff_blokk(eset) if eset.tajolas is not None else b""
        szakasz = b"\xff\xe1" + struct.pack(">H", len(tartalom) + 2) + tartalom
        return 2, szakasz if tartalom else b""
    if eset.tajolas is None:
        return 33, b""
    adat = tiff_blokk(eset)
    darab = struct.pack(">I", len(adat)) + b"eXIf" + adat
    # a 33 az aláírás (8) és az IHDR darab (25) vége
    return 33, darab + struct.pack(">I", zlib.crc32(b"eXIf" + adat))


def alap_bajtok(alap: Alap) -> bytes:
    from PIL import Image

    szeles, magas = alap.meret
    szinek = SZURKEK if alap.szin_mod == "L" else SZINEK
    kep = Image.new(alap.szin_mod, alap.meret, szinek[0])
    for sorszam, szin in enumerate(szinek):
        bal = (sorszam % 2) * szeles // 2
        fent = (sorszam // 2) * magas // 2
        kep.paste(szin, (bal, fent, bal + szeles // 2, fent + magas // 2))
    ki = io.BytesIO()
    if alap.formatum == "jpg":
        kep.save(ki, "JPEG", quality=90)
    else:
        kep.save(ki, "PNG")
    return ki.getvalue()


def negyedek(kep) -> list[tuple[int, int, int]]:
    """A négy negyed közepének RGB színe (a bemenet BGR tömb)."""
    magas, szeles = kep.shape[:2]
    pontok = [(szeles * x // 4, magas * y // 4) for y in (1, 3) for x in (1, 3)]
    return [tuple(int(c) for c in kep[y, x][::-1]) for x, y in pontok]


def merj(munka: Path) -> list[str]:
    import cv2
    from picasapy.thumbs.cache import ThumbnailCache

    alapok = {alap.nev: (alap, alap_bajtok(alap)) for alap in ALAPOK}
    tar = ThumbnailCache(munka / "tar", size=SZINT)
    sorok = []
    for eset in ESETEK:
        alap, bajtok = alapok[eset.alap]
        hely, szakasz = beszurando(eset, alap)
        forras = munka / f"{eset.nev}.{alap.formatum}"
        forras.write_bytes(bajtok[:hely] + szakasz + bajtok[hely:])
        adat = forras.stat()
        belyeg = tar.get_or_create(forras, adat.st_mtime_ns, adat.st_size)
        if belyeg is None:
            raise RuntimeError(f"A PicasaPy nem készített bélyegképet: {eset.nev}")
        kep = cv2.imread(str(belyeg), cv2.IMREAD_COLOR)
        magas, szeles = kep.shape[:2]
        szinek = ", ".join(f"[{r}, {g}, {b}]" for r, g, b in negyedek(kep))
        sorok.append(
            f'    MeresSor {{ eset: "{eset.nev}", alap: "{alap.nev}", '
            f'kiterjesztes: "{alap.formatum}", hely: {hely}, exif_hexa: "{szakasz.hex()}", '
            f"szelesseg: {szeles}, magassag: {magas}, negyedek: [{szinek}] }},"
        )
    return sorok


def tabla() -> str:
    gyoker = os.environ.get("PICASAPY_ROOT")
    if not gyoker:
        raise SystemExit("A PICASAPY_ROOT környezeti változó kötelező.")
    sys.path.insert(0, str(Path(gyoker) / "src"))
    with tempfile.TemporaryDirectory(prefix="tajolas-meres-") as munka:
        meres = merj(Path(munka))
    alapok = [
        f'    ("{alap.nev}", "{alap_bajtok(alap).hex()}"),' for alap in ALAPOK
    ]
    sorok = [
        "// A tajolas_meres.py állította elő a futtatott PicasaPy-ból (#399). Kézzel ne írd.",
        "pub struct MeresSor {",
        "    pub eset: &'static str,",
        "    pub alap: &'static str,",
        "    pub kiterjesztes: &'static str,",
        "    pub hely: usize,",
        "    pub exif_hexa: &'static str,",
        "    pub szelesseg: u32,",
        "    pub magassag: u32,",
        "    pub negyedek: [[u8; 3]; 4],",
        "}",
        "",
        "#[rustfmt::skip]",
        "pub const ALAPOK: &[(&str, &str)] = &[",
        *alapok,
        "];",
        "",
        "#[rustfmt::skip]",
        "pub const MERES: &[MeresSor] = &[",
        *meres,
        "];",
    ]
    return "\n".join(sorok) + "\n"


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--check", type=Path, help="bájtra összevetés ezzel a táblával")
    kapcsolok = ertelmezo.parse_args()
    eredmeny = tabla()
    if kapcsolok.check is None:
        sys.stdout.write(eredmeny)
        return 0
    if kapcsolok.check.read_text(encoding="utf-8") != eredmeny:
        sys.stderr.write(f"Eltér a beágyazott tábla: {kapcsolok.check}\n")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
