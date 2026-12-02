"""PicasaPy metaadat- és GPS-olvasójának mérőszkriptje GIF, BMP, TIFF és WEBP képekre."""

from __future__ import annotations

import sys

sys.dont_write_bytecode = True  # a segédmodulok importja előtt: ne keletkezzen `__pycache__`

import argparse
import os
import struct
import tempfile
import warnings
from pathlib import Path

import PIL
from formatumok_meres_gif_bmp import bmp_cases, gif_cases
from formatumok_meres_tiff import tiff_cases
from formatumok_meres_webp import webp_cases
from PIL import Image


def _rust_opt_str(val: str | None) -> str:
    return "None" if val is None else f'Some("{val}")'


def _rust_opt_u32(val: int | None) -> str:
    return "None" if val is None else f"Some({val})"


def _rust_gps(point: object) -> str:
    if point is None:
        return "None"
    return f"Some(({point.latitude!r}, {point.longitude!r}))"


def generate(picasapy_src: str) -> str:
    """Lefuttatja a PicasaPy olvasóját az összes mérőmintán, és Rust-forrást ad vissza."""
    sys.path.insert(0, picasapy_src)
    from picasapy.metadata.gps import gps_from_exif
    from picasapy.metadata.reader import read_file_metadata

    cases = gif_cases() + bmp_cases() + tiff_cases() + webp_cases()
    rows: list[str] = []
    with tempfile.TemporaryDirectory() as td:
        tmp_dir = Path(td)
        for name, suffix, data in cases:
            path = tmp_dir / f"{name}{suffix}"
            path.write_bytes(data)
            meta = read_file_metadata(path)
            gps = None
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                try:
                    with Image.open(path) as image:
                        gps = gps_from_exif(image.getexif())
                except (OSError, ValueError, SyntaxError, struct.error, Image.DecompressionBombError):
                    gps = None
            rows.append(
                f'    Meres {{ nev: "{name}", hex: "{data.hex()}", '
                f"keszitve: {_rust_opt_str(meta.taken_at)}, "
                f"tajolas: {meta.orientation}, "
                f"szelesseg: {_rust_opt_u32(meta.width)}, "
                f"magassag: {_rust_opt_u32(meta.height)}, "
                f"gps: {_rust_gps(gps)} }},"
            )

    lines = [
        "//! PicasaPy `read_file_metadata` és `gps_from_exif` futtatott mérési táblája GIF, BMP, TIFF és WEBP képekre.",
        "//!",
        f"//! Generáló Pillow-verzió: {PIL.__version__}.",
        "//! Előállítás: `PICASAPY_SRC=<forrás>/src python3 crates/pr-meta/tests/generate_formatumok_fixtures.py`.",
        "",
        "pub(crate) struct Meres {",
        "    pub(crate) nev: &'static str,",
        "    pub(crate) hex: &'static str,",
        "    pub(crate) keszitve: Option<&'static str>,",
        "    pub(crate) tajolas: u8,",
        "    pub(crate) szelesseg: Option<u32>,",
        "    pub(crate) magassag: Option<u32>,",
        "    pub(crate) gps: Option<(f64, f64)>,",
        "}",
        "",
        "#[rustfmt::skip]",
        "pub(crate) const MERES: &[Meres] = &[",
        *rows,
        "];",
        "",
    ]
    return "\n".join(lines)


def main() -> None:
    """Parancssori belépési pont a `formatumok_fixtures.rs` előállításához."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy-src", default=os.environ.get("PICASAPY_SRC", ""))
    parser.add_argument("--out", default=str(Path(__file__).resolve().parent / "data" / "formatumok_fixtures.rs"))
    args = parser.parse_args()
    if not args.picasapy_src:
        raise SystemExit("Hiányzó --picasapy-src vagy PICASAPY_SRC")
    output = generate(args.picasapy_src)
    Path(args.out).write_text(output, encoding="utf-8")


if __name__ == "__main__":
    main()
