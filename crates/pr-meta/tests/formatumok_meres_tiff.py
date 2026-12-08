"""TIFF mérőminták a PicasaPy formátum-mérőszkriptjéhez."""

from __future__ import annotations

import struct

from formatumok_meres_kozos import build_exif_tiff, pack_u16, pillow_bytes
from PIL import Image


def tiff_base_tags(w: int, h: int, endian: str, w_typ: int = 4) -> tuple[tuple[int, int, int, bytes | int], ...]:
    """Minimális érvényes tömörítetlen TIFF IFD0 címkék."""
    w_val: bytes | int = (pack_u16(w, endian) + b"\0\0") if w_typ == 3 else w
    h_val: bytes | int = (pack_u16(h, endian) + b"\0\0") if w_typ == 3 else h
    return (
        (0x0100, w_typ, 1, w_val),
        (0x0101, w_typ, 1, h_val),
        (0x0103, 3, 1, pack_u16(1, endian) + b"\0\0"),
        (0x0106, 3, 1, pack_u16(1, endian) + b"\0\0"),
        (0x0111, 4, 1, 8),
    )


def _build_bigtiff_le(
    *,
    orient: int | None = None,
    orient_entry: tuple[int, int, bytes] | None = None,
    dt_orig: bytes | None = None,
    dt_orig_entry: tuple[int, int, bytes] | None = None,
    dt: bytes | None = None,
    gps: tuple[str, tuple[tuple[int, int], ...], str, tuple[tuple[int, int], ...]] | None = None,
) -> bytes:
    """Kis-endián BigTIFF (verzió 43) mintafájlt épít választható EXIF és GPS adatokkal."""
    orig_entry = (2, len(dt_orig), dt_orig) if dt_orig is not None else dt_orig_entry
    entries: list[tuple[int, int, int, bytes | str]] = [
        (0x0100, 4, 1, struct.pack("<I", 5)),
        (0x0101, 4, 1, struct.pack("<I", 3)),
        (0x0103, 3, 1, struct.pack("<H", 1)),
        (0x0106, 3, 1, struct.pack("<H", 1)),
        (0x0111, 4, 1, struct.pack("<I", 16)),
    ]
    if orient is not None:
        entries.append((0x0112, 3, 1, struct.pack("<H", orient)))
    elif orient_entry is not None:
        entries.append((0x0112, orient_entry[0], orient_entry[1], orient_entry[2]))
    if dt is not None:
        entries.append((0x0132, 2, len(dt), dt))
    if orig_entry is not None:
        entries.append((0x8769, 4, 1, "EXIF_IFD"))
    if gps is not None:
        entries.append((0x8825, 4, 1, "GPS_IFD"))
    entries.sort(key=lambda item: item[0])

    off = 16 + 8 + 20 * len(entries) + 8
    pay0_offsets: dict[int, int] = {}
    for idx, (_tag, _typ, _cnt, val) in enumerate(entries):
        if isinstance(val, bytes) and len(val) > 8:
            pay0_offsets[idx] = off
            off += len(val)

    exif_off = 0
    exif_bytes = b""
    if orig_entry is not None:
        exif_off = off
        e_typ, e_cnt, e_raw = orig_entry
        if len(e_raw) <= 8:
            exif_bytes = (
                struct.pack("<Q", 1)
                + struct.pack("<HHQ", 0x9003, e_typ, e_cnt)
                + e_raw.ljust(8, b"\0")
                + struct.pack("<Q", 0)
            )
        else:
            dt_off = off + 8 + 20 + 8
            exif_bytes = (
                struct.pack("<Q", 1)
                + struct.pack("<HHQQ", 0x9003, e_typ, e_cnt, dt_off)
                + struct.pack("<Q", 0)
                + e_raw
            )
        off += len(exif_bytes)

    gps_off = 0
    gps_bytes = b""
    if gps is not None:
        lat_ref, lat, lon_ref, lon = gps
        gps_off = off
        g_entries: list[tuple[int, int, int, bytes | tuple[tuple[int, int], ...]]] = [
            (1, 2, 2, lat_ref.encode("ascii") + b"\0"),
            (2, 5, len(lat), lat),
            (3, 2, 2, lon_ref.encode("ascii") + b"\0"),
            (4, 5, len(lon), lon),
        ]
        g_pay_off = off + 8 + 20 * len(g_entries) + 8
        g_tbl = bytearray()
        g_pay = bytearray()
        for tag, typ, cnt, val in g_entries:
            g_tbl.extend(struct.pack("<HHQ", tag, typ, cnt))
            if isinstance(val, bytes):
                g_tbl.extend(val[:8].ljust(8, b"\0"))
            else:
                g_tbl.extend(struct.pack("<Q", g_pay_off + len(g_pay)))
                for num, den in val:
                    g_pay.extend(struct.pack("<II", num, den))
        gps_bytes = struct.pack("<Q", len(g_entries)) + bytes(g_tbl) + struct.pack("<Q", 0) + bytes(g_pay)

    tbl = bytearray()
    pay0 = bytearray()
    for idx, (tag, typ, cnt, val) in enumerate(entries):
        tbl.extend(struct.pack("<HHQ", tag, typ, cnt))
        if val == "EXIF_IFD":
            tbl.extend(struct.pack("<Q", exif_off))
        elif val == "GPS_IFD":
            tbl.extend(struct.pack("<Q", gps_off))
        else:
            assert isinstance(val, bytes)
            if len(val) <= 8:
                tbl.extend(val.ljust(8, b"\0"))
            else:
                tbl.extend(struct.pack("<Q", pay0_offsets[idx]))
                pay0.extend(val)

    return (
        b"II\x2b\x00\x08\x00\x00\x00"
        + struct.pack("<Q", 16)
        + struct.pack("<Q", len(entries))
        + bytes(tbl)
        + struct.pack("<Q", 0)
        + bytes(pay0)
        + exif_bytes
        + gps_bytes
    )


def _build_bigtiff_be() -> bytes:
    """Big-endian BigTIFF-et épít első IFD-ben mérettel és dátummal."""
    datum = b"2024:05:06 07:08:09\0"
    entries = [
        (0x0100, 4, 1, struct.pack(">I", 5)),
        (0x0101, 4, 1, struct.pack(">I", 3)),
        (0x0102, 3, 1, struct.pack(">H", 8)),
        (0x0103, 3, 1, struct.pack(">H", 1)),
        (0x0106, 3, 1, struct.pack(">H", 1)),
        (0x0111, 4, 1, b"STRIP"),
        (0x0112, 3, 1, struct.pack(">H", 6)),
        (0x0115, 3, 1, struct.pack(">H", 1)),
        (0x0116, 4, 1, struct.pack(">I", 3)),
        (0x0117, 4, 1, struct.pack(">I", 15)),
        (0x0132, 2, len(datum), b"DATETIME"),
    ]
    entries.sort(key=lambda item: item[0])
    pixel_offset = 16 + 8 + 20 * len(entries) + 8
    datum_offset = pixel_offset + 15
    tabla = bytearray()
    for tag, kind, count, value in entries:
        tabla.extend(struct.pack(">HHQ", tag, kind, count))
        if value == b"STRIP":
            tabla.extend(struct.pack(">Q", pixel_offset))
        elif value == b"DATETIME":
            tabla.extend(struct.pack(">Q", datum_offset))
        else:
            tabla.extend(value.ljust(8, b"\0"))
    return (
        b"MM\0+\0\x08\0\0"
        + struct.pack(">Q", 16)
        + struct.pack(">Q", len(entries))
        + bytes(tabla)
        + struct.pack(">Q", 0)
        + b"\0" * 15
        + datum
    )


def tiff_cases() -> list[tuple[str, str, bytes]]:
    """TIFF és BigTIFF mérőminták."""
    im = Image.new("RGB", (5, 3), (10, 20, 30))
    t1 = Image.new("RGB", (5, 3), (200, 0, 0))
    t2 = Image.new("RGB", (9, 7), (0, 200, 0))
    exif_multi = build_exif_tiff("<", orient=6, dt_orig=b"2024:05:06 07:08:09\0")

    cases: list[tuple[str, str, bytes]] = [
        ("tiff_le_plain", ".tif", pillow_bytes(im, "TIFF")),
        ("tiff_be_plain", ".tif", build_exif_tiff(">", extra_ifd0=tiff_base_tags(5, 3, ">"))),
        ("tiff_multipage_pillow", ".tif", pillow_bytes(t1, "TIFF", save_all=True, append_images=[t2], exif=exif_multi)),
        (
            "tiff_multipage_ifd0_wins",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=tiff_base_tags(5, 3, "<"),
                next_ifd0=tiff_base_tags(9, 7, "<")
                + ((0x0112, 3, 1, pack_u16(6, "<") + b"\0\0"), (0x0132, 2, 20, b"2024:05:06 07:08:09\0")),
            ),
        ),
        (
            "tiff_be_exif_orient_6",
            ".tif",
            build_exif_tiff(">", orient=6, dt_orig=b"2024:05:06 07:08:09\0", extra_ifd0=tiff_base_tags(5, 3, ">")),
        ),
        (
            "tiff_datetime_fallback",
            ".tif",
            build_exif_tiff("<", dt=b"2022:01:02 03:04:05\0", extra_ifd0=tiff_base_tags(5, 3, "<")),
        ),
        (
            "tiff_gps_ne_le",
            ".tif",
            build_exif_tiff(
                "<",
                orient=1,
                dt_orig=b"2024:05:06 07:08:09\0",
                gps=("N", ((47, 1), (30, 1), (0, 1)), "E", ((19, 1), (3, 1), (0, 1))),
                extra_ifd0=tiff_base_tags(5, 3, "<"),
            ),
        ),
        (
            "tiff_gps_sw_be",
            ".tif",
            build_exif_tiff(
                ">",
                orient=6,
                dt_orig=b"2024:05:06 07:08:09\0",
                gps=("S", ((33, 1), (51, 1), (30, 1)), "W", ((122, 1), (25, 1), (9, 1))),
                extra_ifd0=tiff_base_tags(5, 3, ">"),
            ),
        ),
        (
            "tiff_gps_nw_le",
            ".tif",
            build_exif_tiff(
                "<",
                orient=1,
                dt_orig=b"2024:05:06 07:08:09\0",
                gps=("N", ((51, 1), (30, 1), (0, 1)), "W", ((0, 1), (7, 1), (30, 1))),
                extra_ifd0=tiff_base_tags(5, 3, "<"),
            ),
        ),
        (
            "tiff_gps_se_be",
            ".tif",
            build_exif_tiff(
                ">",
                orient=3,
                dt_orig=b"2024:05:06 07:08:09\0",
                gps=("S", ((33, 1), (52, 1), (0, 1)), "E", ((151, 1), (12, 1), (36, 1))),
                extra_ifd0=tiff_base_tags(5, 3, ">"),
            ),
        ),
        ("tiff_short_dims", ".tif", build_exif_tiff("<", extra_ifd0=tiff_base_tags(5, 3, "<", w_typ=3))),
        (
            "tiff_tile_dims",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0142, 4, 1, 16),
                    (0x0143, 4, 1, 16),
                    (0x0144, 4, 1, 8),
                ),
            ),
        ),
        (
            "tiff_tile_missing_length",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0142, 4, 1, 16),
                    (0x0144, 4, 1, 8),
                ),
            ),
        ),
        (
            "tiff_tile_missing_offsets",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0142, 4, 1, 16),
                    (0x0143, 4, 1, 16),
                ),
            ),
        ),
        (
            "tiff_tile_missing_width",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0143, 4, 1, 16),
                    (0x0144, 4, 1, 8),
                ),
            ),
        ),
        (
            "tiff_unsupported_compression_34712",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0103, 3, 1, pack_u16(34712, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                ),
            ),
        ),
        (
            "tiff_unsupported_gray8_sf3",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 1, pack_u16(8, "<") + b"\0\0"),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                    (0x0153, 3, 1, pack_u16(3, "<") + b"\0\0"),
                ),
            ),
        ),
        (
            "tiff_supported_gray32_sf3",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 1, pack_u16(32, "<") + b"\0\0"),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                    (0x0153, 3, 1, pack_u16(3, "<") + b"\0\0"),
                ),
            ),
        ),
        (
            "tiff_unsupported_rgb_no_spp",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 3, struct.pack("<HHH", 8, 8, 8)),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(2, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                ),
            ),
        ),
        (
            "tiff_supported_rgb_spp3_single_bps",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 1, pack_u16(8, "<") + b"\0\0"),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(2, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                    (0x0115, 3, 1, pack_u16(3, "<") + b"\0\0"),
                ),
            ),
        ),
        (
            "tiff_unsupported_palette_no_cmap",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 1, pack_u16(8, "<") + b"\0\0"),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(3, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                ),
            ),
        ),
        (
            "tiff_supported_palette_with_cmap",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 1, pack_u16(8, "<") + b"\0\0"),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(3, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                    (0x0140, 3, 6, b"\0" * 12),
                ),
            ),
        ),
        (
            "tiff_be_palette_extra_sample",
            ".tif",
            build_exif_tiff(
                ">",
                orient=6,
                dt_orig=b"2024:05:06 07:08:09\0",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 2, struct.pack(">HH", 8, 8)),
                    (0x0103, 3, 1, pack_u16(1, ">") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(3, ">") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                    (0x0115, 3, 1, pack_u16(2, ">") + b"\0\0"),
                    (0x0140, 3, 6, b"\0" * 12),
                    (0x0152, 3, 1, pack_u16(0, ">") + b"\0\0"),
                ),
            ),
        ),
        (
            "tiff_unsupported_be_12bit",
            ".tif",
            build_exif_tiff(
                ">",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 1, pack_u16(12, ">") + b"\0\0"),
                    (0x0103, 3, 1, pack_u16(1, ">") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(1, ">") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                ),
            ),
        ),
        (
            "tiff_supported_lzw_no_strip",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 1, 5),
                    (0x0101, 4, 1, 3),
                    (0x0102, 3, 1, pack_u16(8, "<") + b"\0\0"),
                    (0x0103, 3, 1, pack_u16(5, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
                ),
            ),
        ),
        (
            "tiff_unsupported_wmphoto_bc01",
            ".tif",
            build_exif_tiff("<", extra_ifd0=tiff_base_tags(5, 3, "<") + ((0xBC01, 4, 1, 1),)),
        ),
        (
            "tiff_oob_entry_stops_before_orient",
            ".tif",
            b"II*\0"
            + struct.pack("<IH", 8, 7)
            + struct.pack("<HHII", 0x0100, 4, 1, 5)
            + struct.pack("<HHII", 0x0101, 4, 1, 3)
            + struct.pack("<HHII", 0x0103, 3, 1, 1)
            + struct.pack("<HHII", 0x0106, 3, 1, 1)
            + struct.pack("<HHII", 0x0111, 4, 1, 8)
            + struct.pack("<HHII", 0x9999, 2, 100, 0xFFFF0000)
            + struct.pack("<HHII", 0x0112, 3, 1, 6)
            + struct.pack("<I", 0),
        ),
        (
            "tiff_oob_entry_stops_before_strip",
            ".tif",
            b"II*\0"
            + struct.pack("<IH", 8, 6)
            + struct.pack("<HHII", 0x0100, 4, 1, 5)
            + struct.pack("<HHII", 0x0101, 4, 1, 3)
            + struct.pack("<HHII", 0x0103, 3, 1, 1)
            + struct.pack("<HHII", 0x0106, 3, 1, 1)
            + struct.pack("<HHII", 0x010E, 2, 100, 0xFFFF0000)
            + struct.pack("<HHII", 0x0111, 4, 1, 8)
            + struct.pack("<I", 0),
        ),
        (
            "tiff_unknown_type_before_orient",
            ".tif",
            build_exif_tiff("<", orient=6, extra_ifd0=tiff_base_tags(5, 3, "<") + ((0x0110, 99, 1, 0),)),
        ),
        (
            "tiff_width_count2_measured",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 4, 2, struct.pack("<II", 5, 6)),
                    (0x0101, 4, 1, 3),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                ),
            ),
        ),
        (
            "tiff_width_byte_type",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 1, 1, b"\x05\0\0\0"),
                    (0x0101, 4, 1, 3),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                ),
            ),
        ),
        ("tiff_truncated_header", ".tif", b"II*\0\x08\0\0"),
        ("tiff_truncated_ifd", ".tif", b"II*\0\x08\0\0\0\x02\0"),
        ("tiff_no_strip_or_tile", ".tif", build_exif_tiff("<", extra_ifd0=((0x0100, 4, 1, 5), (0x0101, 4, 1, 3)))),
        ("tiff_zero_width", ".tif", build_exif_tiff("<", extra_ifd0=tiff_base_tags(0, 3, "<"))),
        ("tiff_bad_magic", ".tif", b"II+\0\x08\0\0\0\x00\x00"),
        ("tiff_bomb_pass", ".tif", build_exif_tiff("<", extra_ifd0=tiff_base_tags(9000, 9942, "<"))),
        ("tiff_bomb_over", ".tif", build_exif_tiff("<", extra_ifd0=tiff_base_tags(9000, 9943, "<"))),
        ("tiff_bomb_exact_89478485", ".tif", build_exif_tiff("<", extra_ifd0=tiff_base_tags(3277, 27305, "<"))),
        ("tiff_bomb_exact_89478486", ".tif", build_exif_tiff("<", extra_ifd0=tiff_base_tags(2, 44739243, "<"))),
        ("tiff_bigtiff_le_plain", ".tif", _build_bigtiff_le()),
        (
            "tiff_bigtiff_le_exif_orient_6",
            ".tif",
            _build_bigtiff_le(orient=6, dt_orig=b"2024:05:06 07:08:09\0"),
        ),
        (
            "tiff_bigtiff_le_gps_ne",
            ".tif",
            _build_bigtiff_le(gps=("N", ((47, 1), (30, 1), (0, 1)), "E", ((19, 1), (3, 1), (0, 1)))),
        ),
        (
            "tiff_ii_002a_header",
            ".tif",
            build_exif_tiff(
                "<",
                orient=6,
                gps=("N", ((47, 1), (30, 1), (0, 1)), "E", ((19, 1), (3, 1), (0, 1))),
                extra_ifd0=tiff_base_tags(5, 3, "<"),
                magic=b"II\x00\x2a",
            ),
        ),
        (
            "tiff_mm_2a00_header",
            ".tif",
            build_exif_tiff(
                ">",
                orient=6,
                gps=("N", ((47, 1), (30, 1), (0, 1)), "E", ((19, 1), (3, 1), (0, 1))),
                extra_ifd0=tiff_base_tags(5, 3, ">"),
                magic=b"MM\x2a\x00",
            ),
        ),
        (
            "tiff_mm_plus_classic_body",
            ".tif",
            build_exif_tiff(
                ">",
                orient=6,
                dt_orig=b"2024:05:06 07:08:09\0",
                gps=("N", ((47, 1), (30, 1), (0, 1)), "E", ((19, 1), (3, 1), (0, 1))),
                extra_ifd0=tiff_base_tags(5, 3, ">"),
                magic=b"MM\0+",
            ),
        ),
        ("tiff_bigtiff_be_real", ".tif", _build_bigtiff_be()),
        ("tiff_ifd0_offset_zero", ".tif", b"II*\0\0\0\0\0" + b"\0" * 16),
        ("tiff_bigtiff_ifd0_offset_zero", ".tif", b"II+\0\x08\0\0\0" + struct.pack("<Q", 0) + b"\0" * 16),
    ]

    for orient in range(1, 9):
        cases.append(
            (
                f"tiff_le_orient_{orient}",
                ".tif",
                build_exif_tiff("<", orient=orient, dt_orig=b"2024:05:06 07:08:09\0", extra_ifd0=tiff_base_tags(5, 3, "<")),
            )
        )
        cases.append(
            (
                f"tiff_be_orient_{orient}",
                ".tif",
                build_exif_tiff(">", orient=orient, dt_orig=b"2024:05:06 07:08:09\0", extra_ifd0=tiff_base_tags(5, 3, ">")),
            )
        )

    dt_fallback = b"2023:04:05 06:07:08\0"
    for name, endian, orient_entry in [
        ("tiff_orient_float_6", "<", (11, 1, struct.pack("<f", 6.0))),
        ("tiff_orient_float_5_be", ">", (11, 1, struct.pack(">f", 5.0))),
        ("tiff_orient_float_7", "<", (11, 1, struct.pack("<f", 7.0))),
        ("tiff_orient_float_8", "<", (11, 1, struct.pack("<f", 8.0))),
        ("tiff_orient_float_6_5", "<", (11, 1, struct.pack("<f", 6.5))),
        ("tiff_orient_double_6", "<", (12, 1, struct.pack("<d", 6.0))),
        ("tiff_orient_rational_6_1", "<", (5, 1, struct.pack("<II", 6, 1))),
        ("tiff_orient_rational_12_2", "<", (5, 1, struct.pack("<II", 12, 2))),
        ("tiff_orient_rational_13_2", "<", (5, 1, struct.pack("<II", 13, 2))),
        ("tiff_orient_rational_6_0", "<", (5, 1, struct.pack("<II", 6, 0))),
        ("tiff_orient_srational_neg12_neg2", "<", (10, 1, struct.pack("<ii", -12, -2))),
    ]:
        cases.append(
            (
                name,
                ".tif",
                build_exif_tiff(endian, orient_entry=orient_entry, extra_ifd0=tiff_base_tags(5, 3, endian)),
            )
        )
    cases.append(
        (
            "tiff_bigtiff_orient_float_6",
            ".tif",
            _build_bigtiff_le(orient_entry=(11, 1, struct.pack("<f", 6.0))),
        )
    )

    for name, typ, cnt, raw in [
        ("tiff_comp_float_1", 11, 1, struct.pack("<f", 1.0)),
        ("tiff_comp_float_5_lzw", 11, 1, struct.pack("<f", 5.0)),
        ("tiff_comp_float_1_5", 11, 1, struct.pack("<f", 1.5)),
        ("tiff_comp_float_nan", 11, 1, struct.pack("<f", float("nan"))),
        ("tiff_comp_double_1", 12, 1, struct.pack("<d", 1.0)),
        ("tiff_comp_rational_1_1", 5, 1, struct.pack("<II", 1, 1)),
        ("tiff_comp_rational_zero_den", 5, 1, struct.pack("<II", 1, 0)),
        ("tiff_comp_srational_1_1", 10, 1, struct.pack("<ii", 1, 1)),
    ]:
        cases.append(
            (
                name,
                ".tif",
                build_exif_tiff(
                    "<",
                    extra_ifd0=(
                        (0x0100, 4, 1, 5),
                        (0x0101, 4, 1, 3),
                        (0x0103, typ, cnt, raw),
                        (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
                        (0x0111, 4, 1, 8),
                    ),
                ),
            )
        )

    for name, endian, dt_orig_entry in [
        ("tiff_date_0x9003_int_nonzero_blocks", "<", (4, 1, struct.pack("<I", 2023))),
        ("tiff_date_0x9003_int_zero_falls_back", "<", (4, 1, struct.pack("<I", 0))),
        ("tiff_date_0x9003_float_nonzero_blocks", "<", (11, 1, struct.pack("<f", 1.5))),
        ("tiff_date_0x9003_float_neg_zero_falls_back", "<", (11, 1, struct.pack("<f", -0.0))),
        ("tiff_date_0x9003_rational_nonzero_blocks", "<", (5, 1, struct.pack("<II", 1, 2))),
        ("tiff_date_0x9003_rational_zero_num_falls_back", "<", (5, 1, struct.pack("<II", 0, 5))),
        ("tiff_date_0x9003_rational_zero_den_blocks", "<", (5, 1, struct.pack("<II", 0, 0))),
        ("tiff_date_0x9003_double_nonzero_blocks", "<", (12, 1, struct.pack("<d", 1.5))),
        ("tiff_date_0x9003_double_zero_falls_back", "<", (12, 1, struct.pack("<d", 0.0))),
        ("tiff_date_0x9003_byte_nul_blocks", "<", (1, 1, b"\x00")),
        ("tiff_date_0x9003_undef_nonempty_blocks", "<", (7, 4, b"abcd")),
        ("tiff_date_0x9003_mm_int_nonzero_blocks", ">", (4, 1, struct.pack(">I", 2023))),
    ]:
        cases.append(
            (
                name,
                ".tif",
                build_exif_tiff(
                    endian,
                    dt=dt_fallback,
                    dt_orig_entry=dt_orig_entry,
                    extra_ifd0=tiff_base_tags(5, 3, endian),
                ),
            )
        )
    cases.extend([
        (
            "tiff_bigtiff_date_0x9003_long8_nonzero_blocks",
            ".tif",
            _build_bigtiff_le(dt=dt_fallback, dt_orig_entry=(16, 1, struct.pack("<Q", 1))),
        ),
        (
            "tiff_bigtiff_date_0x9003_long8_zero_falls_back",
            ".tif",
            _build_bigtiff_le(dt=dt_fallback, dt_orig_entry=(16, 1, struct.pack("<Q", 0))),
        ),
    ])

    for name, photo, spp, bps, extra in [
        ("tiff_planar2_rgba_extra_2", 2, 4, (8, 8, 8, 8), (2,)),
        ("tiff_planar2_rgb_extra_0", 2, 4, (8, 8, 8, 8), (0,)),
        ("tiff_planar2_rgb_extra_0_0", 2, 5, (8, 8, 8, 8, 8), (0, 0)),
        ("tiff_planar2_rgb16_extra_0", 2, 4, (16, 16, 16, 16), (0,)),
        ("tiff_planar2_rgba_extra_1", 2, 4, (8, 8, 8, 8), (1,)),
        ("tiff_planar2_rgb_extra_2_0", 2, 5, (8, 8, 8, 8, 8), (2, 0)),
        ("tiff_planar2_gray_extra_0_rejected", 1, 2, (8, 8), (0,)),
    ]:
        cases.append(
            (
                name,
                ".tif",
                build_exif_tiff(
                    "<",
                    extra_ifd0=(
                        (0x0100, 4, 1, 5),
                        (0x0101, 4, 1, 3),
                        (0x0102, 3, len(bps), struct.pack("<" + "H" * len(bps), *bps)),
                        (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                        (0x0106, 3, 1, pack_u16(photo, "<") + b"\0\0"),
                        (0x0111, 4, spp, struct.pack("<" + "I" * spp, *([8] * spp))),
                        (0x0115, 3, 1, pack_u16(spp, "<") + b"\0\0"),
                        (0x0117, 4, spp, struct.pack("<" + "I" * spp, *([15] * spp))),
                        (0x011C, 3, 1, pack_u16(2, "<") + b"\0\0"),
                        (0x0152, 3, len(extra), struct.pack("<" + "H" * len(extra), *extra)),
                    ),
                ),
            )
        )
    return cases
