from __future__ import annotations

import os
import struct
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, os.environ["PICASAPY_SRC"])
from picasapy.metadata.gps import format_geotag, parse_geotag
from picasapy.metadata.reader import read_file_metadata

JPEG_BASE = bytes.fromhex(
    "ffd8ffc0000b080002000301011100ffda0008010100003f0000ffd9"
)


def pack_u16(value: int, endian: str) -> bytes:
    return struct.pack(endian + "H", value)


def pack_u32(value: int, endian: str) -> bytes:
    return struct.pack(endian + "I", value)


def tiff_bytes(
    endian: str,
    latitude_ref: str | None,
    latitude: tuple[tuple[int, int], ...] | None,
    longitude_ref: str | None,
    longitude: tuple[tuple[int, int], ...] | None,
) -> bytes:
    order = "II" if endian == "<" else "MM"
    gps_values: list[tuple[int, int, int, bytes | tuple[tuple[int, int], ...]]] = []
    if latitude_ref is not None:
        gps_values.append((1, 2, len(latitude_ref.encode("ascii")) + 1, latitude_ref.encode("ascii") + b"\0"))
    if latitude is not None:
        gps_values.append((2, 5, len(latitude), latitude))
    if longitude_ref is not None:
        gps_values.append((3, 2, len(longitude_ref.encode("ascii")) + 1, longitude_ref.encode("ascii") + b"\0"))
    if longitude is not None:
        gps_values.append((4, 5, len(longitude), longitude))

    main_ifd = 8
    gps_ifd = main_ifd + 2 + 12 + 4
    gps_table_end = gps_ifd + 2 + 12 * len(gps_values) + 4
    entries = bytearray()
    payloads = bytearray()
    for tag, kind, count, value in gps_values:
        if kind == 2:
            raw = value
            assert isinstance(raw, bytes)
            inline = raw.ljust(4, b"\0")[:4]
        else:
            assert not isinstance(value, bytes)
            inline = pack_u32(gps_table_end + len(payloads), endian)
            for numerator, denominator in value:
                payloads.extend(pack_u32(numerator, endian))
                payloads.extend(pack_u32(denominator, endian))
        entries.extend(pack_u16(tag, endian))
        entries.extend(pack_u16(kind, endian))
        entries.extend(pack_u32(count, endian))
        entries.extend(inline)

    header = order.encode("ascii") + pack_u16(42, endian) + pack_u32(main_ifd, endian)
    primary = pack_u16(1, endian)
    primary += pack_u16(0x8825, endian) + pack_u16(4, endian) + pack_u32(1, endian)
    primary += pack_u32(gps_ifd, endian) + pack_u32(0, endian)
    gps = pack_u16(len(gps_values), endian) + bytes(entries) + pack_u32(0, endian)
    return header + primary + gps + bytes(payloads)


def jpeg_bytes(tiff: bytes | None) -> bytes:
    if tiff is None:
        return JPEG_BASE
    payload = b"Exif\0\0" + tiff
    segment = b"\xff\xe1" + struct.pack(">H", len(payload) + 2) + payload
    return JPEG_BASE[:2] + segment + JPEG_BASE[2:]


def rust_float(value: float) -> str:
    return repr(value)


def rust_coords(latitude: float | None, longitude: float | None) -> str:
    if latitude is None or longitude is None:
        return "None"
    return f"Some(({rust_float(latitude)}, {rust_float(longitude)}))"


def rust_pair(point) -> str:
    if point is None:
        return "None"
    return rust_coords(point.latitude, point.longitude)


def rust_string(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def emit_exif_cases(temp_dir: Path) -> None:
    samples = [
        ("north_west_ii", "<", "N", ((37, 1), (46, 1), (49, 1)), "W", ((122, 1), (25, 1), (9, 1))),
        ("south_east_mm", ">", "S", ((33, 1), (51, 1), (30, 1)), "E", ((151, 1), (12, 1), (30, 1))),
        ("north_east_ii", "<", "N", ((51, 1), (30, 1)), "E", ((0, 1), (7, 1))),
        ("south_west_mm", ">", "S", ((34, 1), (3, 1), (0, 1)), "W", ((118, 1), (14, 1), (0, 1))),
        ("missing_latitude_ref", "<", None, ((12, 1), (30, 1)), "E", ((44, 1), (15, 1))),
        ("bad_latitude_ref", ">", "Q", ((12, 1), (30, 1)), "W", ((44, 1), (15, 1))),
        ("missing_longitude_ref", ">", "S", ((12, 1), (30, 1)), None, ((44, 1), (15, 1))),
        ("bad_longitude_ref", "<", "N", ((12, 1), (30, 1)), "Q", ((44, 1), (15, 1))),
        ("lowercase_refs", "<", "s", ((12, 1), (30, 1)), "w", ((44, 1), (15, 1))),
        ("zero_denominator", ">", "N", ((12, 0), (30, 1)), "E", ((44, 1), (15, 1))),
        ("missing_seconds", "<", "N", ((12, 1), (30, 1)), "E", ((44, 1), (15, 1))),
        ("missing_minutes", ">", "N", ((12, 1),), "E", ((44, 1), (15, 1))),
        ("limits_90_180", ">", "N", ((90, 1), (0, 1)), "E", ((180, 1), (0, 1))),
        ("latitude_beyond_limit", "<", "N", ((90, 1), (1, 1)), "E", ((10, 1), (0, 1))),
        ("longitude_beyond_limit", ">", "N", ((10, 1), (0, 1)), "E", ((180, 1), (1, 1))),
        ("empty_gps_ifd", "<", None, None, None, None),
        ("no_exif", None, None, None, None, None),
    ]
    print("pub(crate) struct ExifCase {")
    print("    pub(crate) name: &'static str,")
    print("    pub(crate) jpeg_hex: &'static str,")
    print("    pub(crate) expected: Option<(f64, f64)>,")
    print("}\npub(crate) const EXIF_CASES: &[ExifCase] = &[")
    for name, endian, lat_ref, latitude, lon_ref, longitude in samples:
        tiff = None if endian is None else tiff_bytes(endian, lat_ref, latitude, lon_ref, longitude)
        path = temp_dir / f"{name}.jpg"
        path.write_bytes(jpeg_bytes(tiff))
        metadata = read_file_metadata(path)
        expected_text = rust_coords(metadata.latitude, metadata.longitude)
        print(
            "    ExifCase { name: "
            f"{rust_string(name)}, jpeg_hex: {rust_string(path.read_bytes().hex())}, "
            f"expected: {expected_text} }},"
        )
    print("];\n")


def emit_geotag_cases() -> None:
    parse_samples = [
        (None, None),
        ("", None),
        ("37.123456,-122.654321", None),
        ("37.123456", None),
        ("north,west", None),
        ("37.123456,-122.654321,extra", None),
        ("  -33.5 , 151.25  ", None),
        ("90,180", None),
        ("90.000001,0", None),
        ("0,-180.000001", None),
    ]
    print("pub(crate) struct ParseCase {")
    print("    pub(crate) text: Option<&'static str>,")
    print("    pub(crate) expected: Option<(f64, f64)>,")
    print("}\npub(crate) const PARSE_CASES: &[ParseCase] = &[")
    for text, _ in parse_samples:
        point = parse_geotag(text)
        rendered_text = "None" if text is None else f"Some({rust_string(text)})"
        print(f"    ParseCase {{ text: {rendered_text}, expected: {rust_pair(point)} }},")
    print("];\n")

    format_samples = [
        (0.0, 0.0),
        (37.1234567, -122.6543218),
        (-33.5, 151.25),
        (90.0, 180.0),
        (-90.0, -180.0),
        (90.000001, 0.0),
        (0.0, -180.000001),
    ]
    print("pub(crate) struct FormatCase {")
    print("    pub(crate) latitude: f64,")
    print("    pub(crate) longitude: f64,")
    print("    pub(crate) expected: Option<&'static str>,")
    print("}\npub(crate) const FORMAT_CASES: &[FormatCase] = &[")
    for latitude, longitude in format_samples:
        try:
            output = format_geotag(latitude, longitude)
        except ValueError:
            rendered = "None"
        else:
            rendered = f"Some({rust_string(output)})"
        print(
            f"    FormatCase {{ latitude: {rust_float(latitude)}, longitude: "
            f"{rust_float(longitude)}, expected: {rendered} }},"
        )
    print("];\n")

    round_trip_samples = [
        "37.123456,-122.654321",
        "-33.123456,151.654321",
        "1.2345678,-2.8765432",
        "90,180",
        "empty",
    ]
    print("pub(crate) struct RoundTripCase {")
    print("    pub(crate) text: &'static str,")
    print("    pub(crate) expected: Option<&'static str>,")
    print("}\npub(crate) const ROUND_TRIP_CASES: &[RoundTripCase] = &[")
    for text in round_trip_samples:
        point = parse_geotag(text)
        if point is None:
            rendered = "None"
        else:
            try:
                rendered = f"Some({rust_string(format_geotag(point.latitude, point.longitude))})"
            except ValueError:
                rendered = "None"
        print(f"    RoundTripCase {{ text: {rust_string(text)}, expected: {rendered} }},")
    print("];")


def main() -> None:
    workspace = Path(__file__).resolve().parents[3]
    temporary_root = workspace / ".tmp"
    temporary_root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=temporary_root) as directory:
        print("// A generate_gps_fixtures.py mért PicasaPy-kimenete.")
        print("// Újramérés: PICASAPY_SRC=<forrás>/src python3 generate_gps_fixtures.py")
        emit_exif_cases(Path(directory))
        emit_geotag_cases()


if __name__ == "__main__":
    main()
