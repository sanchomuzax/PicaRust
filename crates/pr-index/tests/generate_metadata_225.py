"""A 225-ös tesztképek előállítása bájtkészletek tárolása nélkül."""

from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path


def _entry(tag: int, kind: int, count: int, value: int) -> bytes:
    raw = struct.pack("<HHI", tag, kind, count)
    if kind == 3 and count == 1:
        return raw + struct.pack("<H", value) + b"\0\0"
    return raw + struct.pack("<I", value)


def _ascii(value: str) -> bytes:
    encoded = value.encode("ascii") + b"\0"
    if len(encoded) != 20:
        raise ValueError("az EXIF-dátum hossza eltér a mintától")
    return encoded


def _gps_values(value: tuple[int, int, int]) -> bytes:
    return b"".join(struct.pack("<II", part, 1) for part in value)


def tiff_bytes(
    date_time: str | None = None,
    date_original: str = "2024:05:06 07:08:09",
    orientation: int = 6,
    latitude: tuple[str, tuple[int, int, int]] = ("S", (41, 24, 0)),
    longitude: tuple[str, tuple[int, int, int]] = ("W", (72, 30, 0)),
) -> bytes:
    main_entries: list[tuple[int, int, int, int]] = [(0x0112, 3, 1, orientation)]
    if date_time is not None:
        main_entries.append((0x0132, 2, 20, 0))
    main_entries.extend([(0x8769, 4, 1, 0), (0x8825, 4, 1, 0)])
    main_entries.sort()
    main_ifd_end = 8 + 2 + len(main_entries) * 12 + 4
    exif_ifd = main_ifd_end
    gps_ifd = exif_ifd + 2 + 12 + 4
    data_start = gps_ifd + 2 + 4 * 12 + 4
    date_time_offset = data_start
    date_original_offset = date_time_offset + (20 if date_time is not None else 0)
    gps_data_offset = date_original_offset + 20
    latitude_offset = gps_data_offset
    longitude_offset = latitude_offset + 24

    main_rows = []
    for tag, kind, count, value in main_entries:
        if tag == 0x0132:
            value = date_time_offset
        elif tag == 0x8769:
            value = exif_ifd
        elif tag == 0x8825:
            value = gps_ifd
        main_rows.append(_entry(tag, kind, count, value))
    main = struct.pack("<H", len(main_rows)) + b"".join(main_rows) + b"\0\0\0\0"

    original = _entry(0x9003, 2, 20, date_original_offset)
    exif = struct.pack("<H", 1) + original + b"\0\0\0\0"

    latitude_ref = latitude[0].encode("ascii") + b"\0"
    longitude_ref = longitude[0].encode("ascii") + b"\0"
    gps_rows = [
        _entry(1, 2, 2, int.from_bytes(latitude_ref.ljust(4, b"\0"), "little")),
        _entry(2, 5, 3, latitude_offset),
        _entry(3, 2, 2, int.from_bytes(longitude_ref.ljust(4, b"\0"), "little")),
        _entry(4, 5, 3, longitude_offset),
    ]
    gps = struct.pack("<H", len(gps_rows)) + b"".join(gps_rows) + b"\0\0\0\0"
    header = b"II*\0" + struct.pack("<I", 8)
    values = b""
    if date_time is not None:
        values += _ascii(date_time)
    values += _ascii(date_original)
    values += _gps_values(latitude[1]) + _gps_values(longitude[1])
    return header + main + exif + gps + values


def jpeg_bytes(
    exif: bytes | None,
    *,
    sof: bool = True,
    padding: int = 1,
    segment_gap: bytes = b"",
) -> bytes:
    jpeg = bytearray(b"\xff\xd8")
    if exif is not None:
        payload = b"Exif\0\0" + exif
        jpeg.extend(b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload)
    if sof:
        jpeg.extend(segment_gap)
        jpeg.extend(b"\xff\xc0\x00\x0b\x08\x00\x02\x00\x03\x01\x01\x11\x00")
    jpeg.extend(b"\xff\xda\x00\x08\x01\x01\x00\x00\x3f\x00")
    jpeg.extend(b"\0" * padding)
    jpeg.extend(b"\xff\xd9")
    return bytes(jpeg)


def png_chunk(kind: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def png_bytes(exif: bytes | None, *, exif_after_idat: bool = False) -> bytes:
    ihdr = struct.pack(">IIBBBBB", 3, 2, 8, 2, 0, 0, 0)
    png = bytearray(b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", ihdr))
    if exif is not None and not exif_after_idat:
        png.extend(png_chunk(b"eXIf", exif))
    idat_length = 15 if exif is not None else 21
    idat = zlib.compress(b"\0" * 20)
    png.extend(png_chunk(b"IDAT", idat + b"\0" * (idat_length - len(idat))))
    if exif is not None and exif_after_idat:
        png.extend(png_chunk(b"eXIf", exif))
    png.extend(png_chunk(b"IEND", b""))
    return bytes(png)


def large_png_bytes(
    exif: bytes,
    *,
    many_idat: bool,
    exif_after_idat: bool,
) -> bytes:
    width = 4_096
    height = 1_400
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    raw = (b"\0" + b"\0" * (width * 3)) * height
    compressed = zlib.compress(raw, level=0)
    png = bytearray(b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", ihdr))
    if not exif_after_idat:
        png.extend(png_chunk(b"eXIf", exif))
    idat_meretek = range(0, len(compressed), 8_192) if many_idat else (0,)
    if many_idat:
        for kezdet in idat_meretek:
            png.extend(png_chunk(b"IDAT", compressed[kezdet : kezdet + 8_192]))
    else:
        png.extend(png_chunk(b"IDAT", compressed))
    if exif_after_idat:
        png.extend(png_chunk(b"eXIf", exif))
    png.extend(png_chunk(b"IEND", b""))
    return bytes(png)


def generate(output: Path) -> None:
    output.mkdir(parents=True, exist_ok=True)
    exif = tiff_bytes()
    output.joinpath("dated.jpg").write_bytes(jpeg_bytes(exif))
    output.joinpath("dated.png").write_bytes(png_bytes(exif))
    output.joinpath("plain.jpg").write_bytes(jpeg_bytes(None, padding=606))
    output.joinpath("plain.png").write_bytes(png_bytes(None))
    output.joinpath("north-east.jpg").write_bytes(
        jpeg_bytes(tiff_bytes(latitude=("N", (51, 30, 0)), longitude=("E", (0, 7, 0))))
    )
    output.joinpath("two-dates.jpg").write_bytes(
        jpeg_bytes(
            tiff_bytes(
                date_time="2020:01:02 03:04:05",
                date_original="2022:03:04 05:06:07",
            )
        )
    )
    output.joinpath("sof-less-gps.jpg").write_bytes(jpeg_bytes(exif, sof=False))
    output.joinpath("after-idat.png").write_bytes(png_bytes(exif, exif_after_idat=True))
    output.joinpath("jpeg-garbage.jpg").write_bytes(
        jpeg_bytes(exif, segment_gap=b"\0")
    )
    output.joinpath("large-single-before-idat.png").write_bytes(
        large_png_bytes(exif, many_idat=False, exif_after_idat=False)
    )
    output.joinpath("large-many-after-idat.png").write_bytes(
        large_png_bytes(exif, many_idat=True, exif_after_idat=True)
    )


if __name__ == "__main__":
    sys.dont_write_bytecode = True
    generate(Path(sys.argv[1]))
