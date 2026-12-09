"""TIFF planar határesetek a PicasaPy mérőtáblájához."""

from __future__ import annotations

import struct
import zlib

from PIL import Image, TiffImagePlugin

from formatumok_meres_kozos import build_exif_tiff, pack_u16, pillow_bytes


def planar2_case(
    name: str,
    *,
    endian: str = "<",
    photo: int = 2,
    bps: tuple[int, ...] | None = (8, 8, 8, 8),
    spp: int = 4,
    extra: tuple[int, ...] = (0,),
    extra_type: int = 3,
    offsets: int = 4,
    compression: int = 1,
    planar_type: int = 3,
    planar_values: tuple[int, ...] = (2,),
    fillorder: int = 1,
    sample_format: int = 1,
    rows: int | None = None,
    tile: tuple[int, int] | None = None,
    colormap: bool = False,
) -> tuple[str, str, bytes]:
    """Planar TIFF-mintát épít megadott eltolásszámmal."""
    if planar_type == 3:
        planar_value = struct.pack(endian + "H" * len(planar_values), *planar_values)
    elif planar_type == 11:
        planar_value = struct.pack(endian + "f", 2.0)
    elif planar_type == 5:
        planar_value = struct.pack(endian + "II", 2, 1)
    else:
        raise ValueError(f"Nem támogatott PlanarConfiguration típus: {planar_type}")

    tags = [
        (0x0100, 4, 1, 5),
        (0x0101, 4, 1, 3),
        (0x0103, 3, 1, pack_u16(compression, endian) + b"\0\0"),
        (0x0106, 3, 1, pack_u16(photo, endian) + b"\0\0"),
        (0x0115, 3, 1, pack_u16(spp, endian) + b"\0\0"),
        (0x011C, planar_type, len(planar_values) if planar_type == 3 else 1, planar_value),
    ]
    if bps is not None:
        tags.append((0x0102, 3, len(bps), struct.pack(endian + "H" * len(bps), *bps)))
    if fillorder != 1:
        tags.append((0x010A, 3, 1, pack_u16(fillorder, endian) + b"\0\0"))
    if sample_format != 1:
        tags.append((0x0153, 3, 1, pack_u16(sample_format, endian) + b"\0\0"))
    if extra:
        extra_pack = "h" if extra_type == 8 else "H"
        tags.append(
            (0x0152, extra_type, len(extra), struct.pack(endian + extra_pack * len(extra), *extra))
        )
    if tile is None:
        tags.append((0x0111, 4, offsets, struct.pack(endian + "I" * offsets, *([8] * offsets))))
        if rows is not None:
            tags.append((0x0116, 4, 1, rows))
    else:
        tags.extend(
            [
                (0x0142, 4, 1, tile[0]),
                (0x0143, 4, 1, tile[1]),
                (0x0144, 4, offsets, struct.pack(endian + "I" * offsets, *([8] * offsets))),
            ]
        )
    if colormap:
        bit_depth = bps[0] if bps else 1
        colormap_count = 3 * (1 << bit_depth)
        tags.append((0x0140, 3, colormap_count, b"\0" * (2 * colormap_count)))
    return name, ".tif", build_exif_tiff(endian, extra_ifd0=tuple(tags))


def _jpeg_exif_long8(image: bytes, tiff: bytes) -> bytes:
    """LONG8 Orientation EXIF-taggel bővít egy JPEG-et."""
    exif = b"Exif\0\0" + tiff
    szegmens = b"\xff\xe1" + struct.pack(">H", len(exif) + 2) + exif
    return image[:2] + szegmens + image[2:]


def _png_chunk(tag: bytes, adat: bytes) -> bytes:
    """PNG-adatdarabot épít ellenőrző összeggel."""
    payload = tag + adat
    return struct.pack(">I", len(adat)) + payload + struct.pack(">I", zlib.crc32(payload) & 0xFFFFFFFF)


def _png_exif_long8(image: bytes, tiff: bytes) -> bytes:
    """LONG8 Orientation EXIF-taggel bővít egy PNG-t."""
    ihdr_vege = 8 + 12 + struct.unpack(">I", image[8:12])[0]
    return image[:ihdr_vege] + _png_chunk(b"eXIf", tiff) + image[ihdr_vege:]


def tiff_hatar_esetek() -> list[tuple[str, str, bytes]]:
    """Planar TIFF, LONG8 és JPEG/PNG EXIF-határmintákat ad."""
    cases = [
        planar2_case("tiff_planar2_rgba_extra_2", photo=2, spp=4, bps=(8, 8, 8, 8), extra=(2,)),
        planar2_case("tiff_planar2_rgb_extra_0", photo=2, spp=4, bps=(8, 8, 8, 8), extra=(0,)),
        planar2_case("tiff_planar2_rgb_extra_0_0", photo=2, spp=5, bps=(8, 8, 8, 8, 8), extra=(0, 0)),
        planar2_case("tiff_planar2_rgb16_extra_0", photo=2, spp=4, bps=(16, 16, 16, 16), extra=(0,)),
        planar2_case("tiff_planar2_rgba_extra_1", photo=2, spp=4, bps=(8, 8, 8, 8), extra=(1,)),
        planar2_case("tiff_planar2_rgb_extra_2_0", photo=2, spp=5, bps=(8, 8, 8, 8, 8), extra=(2, 0)),
        planar2_case("tiff_planar2_gray_extra_0_rejected", photo=1, spp=2, bps=(8, 8), extra=(0,)),
        (
            "tiff_classic_long8_dims",
            ".tif",
            build_exif_tiff(
                "<",
                extra_ifd0=(
                    (0x0100, 16, 1, struct.pack("<Q", 5)),
                    (0x0101, 16, 1, struct.pack("<Q", 3)),
                    (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
                    (0x0111, 4, 1, 8),
                ),
            ),
        ),
        planar2_case("tiff_planar2_rgb_extra_0_float_config", planar_type=11),
        planar2_case("tiff_planar2_rgb_extra_0_rational_config", planar_type=5),
        planar2_case("tiff_planar2_rgb_extra_0_float_config_at_limit", planar_type=11, offsets=3),
        planar2_case("tiff_planar2_rgb_extra_0_rational_config_at_limit", planar_type=5, offsets=3),
        planar2_case("tiff_planar2_gray_extra_0_lzw", photo=1, bps=(8, 8), spp=2, compression=5, offsets=1),
        planar2_case("tiff_planar2_gray_extra_0_one_offset", photo=1, bps=(8, 8), spp=2, offsets=1),
        planar2_case("tiff_planar2_rgb_extra_0_single_bps", bps=(8,), offsets=3),
        planar2_case("tiff_planar2_rgb_extra_0_offsets_at_limit", offsets=3),
        planar2_case("tiff_planar2_rgb_extra_0_offsets_over_limit", offsets=4),
        planar2_case("tiff_planar2_rgb_extra_0_rows2_at_limit", offsets=6, rows=2),
        planar2_case("tiff_planar2_rgb_extra_0_rows2_over_limit", offsets=7, rows=2),
        planar2_case("tiff_planar2_rgb_extra_0_rows4_at_limit", offsets=3, rows=4),
        planar2_case("tiff_planar2_rgb_extra_0_rows4_over_limit", offsets=4, rows=4),
        planar2_case("tiff_planar2_rgb_extra_0_tiles_at_limit", offsets=3, tile=(16, 16)),
        planar2_case("tiff_planar2_rgb_extra_0_tiles_over_limit", offsets=4, tile=(16, 16)),
        planar2_case("tiff_planar2_rgb_extra_0_multi_tiles_at_limit", offsets=12, tile=(3, 2)),
        planar2_case("tiff_planar2_rgb_extra_0_multi_tiles_over_limit", offsets=13, tile=(3, 2)),
        planar2_case("tiff_planar2_palette_extra_0", photo=3, bps=(8, 8), spp=2, offsets=1, colormap=True),
        planar2_case("tiff_planar2_palette_extra_0_over_limit", photo=3, bps=(8, 8), spp=2, offsets=2, colormap=True),
        planar2_case("tiff_planar2_cmyk_extra_0", photo=5, bps=(8, 8, 8, 8, 8), spp=5, offsets=4),
        planar2_case("tiff_planar2_cmyk_extra_0_over_limit", photo=5, bps=(8, 8, 8, 8, 8), spp=5, offsets=5),
        planar2_case("tiff_planar2_rgb_extra_0_be_at_limit", endian=">", offsets=3),
        planar2_case("tiff_planar2_rgb_extra_0_be_over_limit", endian=">", offsets=4),
        planar2_case("tiff_planar2_rgb16_extra_0_at_limit", bps=(16, 16, 16, 16), offsets=7),
        planar2_case("tiff_planar2_rgb16_extra_0_over_limit", bps=(16, 16, 16, 16), offsets=8),
        planar2_case("tiff_planar2_gray_photo1_bps4_offsets2", photo=1, bps=(4, 4), spp=2, offsets=2),
        planar2_case("tiff_planar2_gray_photo1_bps4_offsets3", photo=1, bps=(4, 4), spp=2, offsets=3),
        planar2_case("tiff_planar2_gray_photo1_bps4_offsets4", photo=1, bps=(4, 4), spp=2, offsets=4),
        planar2_case("tiff_planar2_gray_photo1_bps8_offsets1", photo=1, bps=(8, 8), spp=2, offsets=1),
        planar2_case("tiff_planar2_gray_photo1_bps8_offsets2", photo=1, bps=(8, 8), spp=2, offsets=2),
        planar2_case("tiff_planar2_gray_photo0_bps8_offsets2", photo=0, bps=(8, 8), spp=2, offsets=2),
        planar2_case("tiff_planar2_gray_photo0_bps1_offsets2", photo=0, bps=(1, 1), spp=2, offsets=2),
        planar2_case("tiff_planar2_gray_photo1_bps1_offsets2", photo=1, bps=(1, 1), spp=2, offsets=2),
    ]

    for photo in (0, 1, 3):
        for bit_depth in (1, 2, 4, 8):
            for fillorder in (1, 2):
                rawmode = TiffImagePlugin.OPEN_INFO[
                    (b"II", photo, (1,), fillorder, (bit_depth,), ())
                ][1]
                rawmode_length = len(rawmode)
                for offsets in (rawmode_length, rawmode_length + 1):
                    cases.append(
                        planar2_case(
                            f"tiff_planar2_photo{photo}_bps{bit_depth}_fill{fillorder}_offsets{offsets}",
                            photo=photo,
                            bps=(bit_depth, bit_depth),
                            spp=2,
                            offsets=offsets,
                            fillorder=fillorder,
                            colormap=photo == 3,
                        )
                    )

    for offsets in (5, 6):
        cases.append(
            planar2_case(
                f"tiff_planar2_rgb_bps8_fill2_offsets{offsets}",
                bps=(8, 8, 8, 8),
                offsets=offsets,
                fillorder=2,
            )
        )
    cases.append(
        planar2_case(
            "tiff_planar2_photo1_bps8_fill2_offsets2",
            photo=1,
            bps=(8, 8),
            spp=2,
            offsets=2,
            fillorder=2,
        )
    )

    for name, endian, bit_depth, fillorder, offsets in [
        ("photo1_bps12_fill1_ii", "<", 12, 1, 4),
        ("photo1_bps12_fill1_ii", "<", 12, 1, 5),
        ("photo1_bps12_fill1_mm", ">", 12, 1, 1),
        ("photo1_bps12_fill1_mm", ">", 12, 1, 4),
        ("photo1_bps16_fill1_ii", "<", 16, 1, 4),
        ("photo1_bps16_fill1_ii", "<", 16, 1, 5),
        ("photo1_bps16_fill1_mm", ">", 16, 1, 5),
        ("photo1_bps16_fill1_mm", ">", 16, 1, 6),
        ("photo1_bps16_fill2_ii", "<", 16, 2, 4),
        ("photo1_bps16_fill2_ii", "<", 16, 2, 5),
        ("photo1_bps16_fill2_ii", "<", 16, 2, 6),
        ("photo1_bps16_fill2_mm", ">", 16, 2, 1),
        ("photo1_bps16_fill2_mm", ">", 16, 2, 5),
        ("photo1_bps32_fill1_ii", "<", 32, 1, 5),
        ("photo1_bps32_fill1_ii", "<", 32, 1, 6),
        ("photo1_bps32_fill1_mm", ">", 32, 1, 5),
        ("photo1_bps32_fill1_mm", ">", 32, 1, 6),
        ("photo1_bps32_fill2_ii", "<", 32, 2, 5),
        ("photo1_bps32_fill2_ii", "<", 32, 2, 6),
    ]:
        cases.append(
            planar2_case(
                f"tiff_planar2_{name}_offsets{offsets}",
                endian=endian,
                photo=1,
                bps=(bit_depth, bit_depth),
                spp=2,
                offsets=offsets,
                fillorder=fillorder,
            )
        )

    for endian, suffix in (("<", "ii"), (">", "mm")):
        for offsets in (7, 8):
            cases.append(
                planar2_case(
                    f"tiff_planar2_rgb16_{suffix}_offsets{offsets}",
                    endian=endian,
                    bps=(16, 16, 16, 16),
                    offsets=offsets,
                )
            )
        for offsets in (8, 9):
            cases.append(
                planar2_case(
                    f"tiff_planar2_cmyk16_{suffix}_fill1_offsets{offsets}",
                    endian=endian,
                    photo=5,
                    bps=(16, 16, 16, 16, 16),
                    spp=5,
                    offsets=offsets,
                )
            )
        for offsets in (1, 4, 7, 8, 9):
            cases.append(
                planar2_case(
                    f"tiff_planar2_cmyk16_{suffix}_fill2_offsets{offsets}",
                    endian=endian,
                    photo=5,
                    bps=(16, 16, 16, 16, 16),
                    spp=5,
                    offsets=offsets,
                    fillorder=2,
                )
            )

    for sample_format, photo, bit_depth, endian, rawmode_length in [
        (2, 1, 8, "<", 1),
        (2, 1, 8, ">", 1),
        (2, 1, 16, "<", 5),
        (2, 1, 16, ">", 6),
        (2, 1, 32, "<", 5),
        (2, 1, 32, ">", 6),
        (3, 0, 32, "<", 5),
        (3, 0, 32, ">", 6),
        (3, 1, 32, "<", 5),
        (3, 1, 32, ">", 6),
    ]:
        for offsets in (rawmode_length, rawmode_length + 1):
            cases.append(
                planar2_case(
                    f"tiff_planar2_photo{photo}_sf{sample_format}_bps{bit_depth}_{'ii' if endian == '<' else 'mm'}_offsets{offsets}",
                    endian=endian,
                    photo=photo,
                    bps=(bit_depth, bit_depth),
                    spp=2,
                    offsets=offsets,
                    sample_format=sample_format,
                )
            )

    for name, photo, bit_depth, sample_format, fillorder, offsets in [
        ("photo0_sf2_bps8_fill1", 0, 8, 2, 1, 1),
        ("photo0_sf2_bps8_fill1", 0, 8, 2, 1, 2),
        ("photo1_sf2_bps16_fill2", 1, 16, 2, 2, 1),
        ("photo1_sf3_bps32_fill2", 1, 32, 3, 2, 1),
    ]:
        cases.append(
            planar2_case(
                f"tiff_planar2_{name}_offsets{offsets}",
                photo=photo,
                bps=(bit_depth, bit_depth),
                spp=2,
                offsets=offsets,
                sample_format=sample_format,
                fillorder=fillorder,
            )
        )

    cases.extend(
        [
            planar2_case(
                "tiff_planar2_photo1_bps8_single_bps_extra0_offsets1",
                photo=1,
                bps=(8,),
                spp=2,
                offsets=1,
            ),
            planar2_case(
                "tiff_planar2_photo1_bps8_single_bps_extra0_offsets2",
                photo=1,
                bps=(8,),
                spp=2,
                offsets=2,
            ),
            planar2_case(
                "tiff_planar2_photo1_bps8_single_bps_fill2_offsets1",
                photo=1,
                bps=(8,),
                spp=2,
                offsets=1,
                fillorder=2,
            ),
            planar2_case(
                "tiff_planar2_photo1_bps8_single_bps_fill2_offsets2",
                photo=1,
                bps=(8,),
                spp=2,
                offsets=2,
                fillorder=2,
            ),
            planar2_case(
                "tiff_planar2_photo1_missing_bps_fill1_offsets1",
                photo=1,
                bps=None,
                spp=2,
                offsets=1,
            ),
            planar2_case(
                "tiff_planar2_missing_bps_photo1_fill2_offsets1",
                photo=1,
                bps=None,
                spp=2,
                offsets=1,
                fillorder=2,
            ),
            planar2_case(
                "tiff_planar2_photo1_bps8_zero_remaining_samples",
                photo=1,
                bps=(8,),
                spp=1,
                offsets=1,
            ),
            planar2_case(
                "tiff_planar2_rgb_extra4_zeros_clipped",
                photo=2,
                bps=(8, 8, 8, 8, 8, 8, 8),
                spp=7,
                extra=(0, 0, 0, 0),
                offsets=1,
            ),
            planar2_case(
                "tiff_planar2_signed_extra_fill1_offsets1",
                photo=1,
                bps=(8, 8, 8),
                spp=3,
                extra=(0, -1),
                extra_type=8,
                offsets=1,
            ),
            planar2_case(
                "tiff_planar2_signed_extra_fill1_offsets2",
                photo=1,
                bps=(8, 8, 8),
                spp=3,
                extra=(0, -1),
                extra_type=8,
                offsets=2,
            ),
            planar2_case(
                "tiff_planar2_planar_config_1_2_offsets5",
                planar_values=(1, 2),
                offsets=5,
            ),
            planar2_case(
                "tiff_planar2_planar_config_2_1_offsets4",
                planar_values=(2, 1),
                offsets=4,
            ),
        ]
    )

    cases.extend(
        [
            planar2_case(
                f"tiff_planar2_rgba_spp5_extra0_offsets{offsets}",
                photo=2,
                bps=(8, 8, 8, 8, 8),
                spp=5,
                offsets=offsets,
            )
            for offsets in (4, 5)
        ]
    )
    cases.extend(
        [
            planar2_case(
                f"tiff_planar2_rgba16_spp5_extra0_offsets{offsets}",
                photo=2,
                bps=(16, 16, 16, 16, 16),
                spp=5,
                offsets=offsets,
            )
            for offsets in (8, 9)
        ]
    )
    cases.extend(
        [
            planar2_case(
                f"tiff_planar2_photo6_rgbx_extra0_offsets{offsets}",
                photo=6,
                bps=(8, 8, 8, 8),
                spp=4,
                offsets=offsets,
            )
            for offsets in (4, 5)
        ]
    )
    cases.extend(
        [
            planar2_case(
                f"tiff_planar2_photo6_l_extra0_offsets{offsets}",
                photo=6,
                bps=(8, 8),
                spp=2,
                offsets=offsets,
            )
            for offsets in (1, 2)
        ]
    )
    cases.extend(
        [
            planar2_case(
                f"tiff_planar2_photo8_lab_extra0_offsets{offsets}",
                photo=8,
                bps=(8, 8, 8, 8),
                spp=4,
                offsets=offsets,
            )
            for offsets in (3, 4)
        ]
    )
    cases.extend(
        [
            planar2_case(
                f"tiff_planar2_photo0_bps16_fill1_{suffix}_offsets{offsets}",
                endian=endian,
                photo=0,
                bps=(16, 16),
                spp=2,
                offsets=offsets,
            )
            for endian, suffix in (("<", "ii"), (">", "mm"))
            for offsets in (4, 5)
        ]
    )
    cases.extend(
        [
            planar2_case(
                f"tiff_planar2_rgb_extra5_zeros_offsets{offsets}",
                photo=2,
                bps=(8,) * 8,
                spp=8,
                extra=(0,) * 5,
                offsets=offsets,
            )
            for offsets in (3, 4)
        ]
    )
    cases.extend(
        [
            planar2_case(
                f"tiff_planar2_rgb_extra4_nonzero_offsets{offsets}",
                photo=2,
                bps=(8,) * 7,
                spp=7,
                extra=(0, 0, 0, 1),
                offsets=offsets,
            )
            for offsets in (3, 4)
        ]
    )
    cases.append(
        planar2_case(
            "tiff_planar2_rgb_extra4_zeros_clipped_over6",
            photo=2,
            bps=(8,) * 11,
            spp=11,
            extra=(0, 0, 0, 0),
            offsets=1,
        )
    )

    rgb = Image.new("RGB", (5, 3), (10, 20, 30))
    long8_orientation = build_exif_tiff(
        "<", orient_entry=(16, 1, struct.pack("<Q", 6))
    )
    cases.extend(
        [
            (
                "jpeg_exif_long8_orientation",
                ".jpg",
                _jpeg_exif_long8(pillow_bytes(rgb, "JPEG"), long8_orientation),
            ),
            (
                "png_exif_long8_orientation",
                ".png",
                _png_exif_long8(pillow_bytes(rgb, "PNG"), long8_orientation),
            ),
        ]
    )

    long8_pointers = build_exif_tiff(
        "<",
        orient=1,
        dt_orig=b"2024:05:06 07:08:09\0",
        gps=("N", ((47, 1), (30, 1), (0, 1)), "E", ((19, 1), (3, 1), (0, 1))),
        exif_pointer_type=16,
        gps_pointer_type=16,
        extra_ifd0=(
            (0x0100, 4, 1, 5),
            (0x0101, 4, 1, 3),
            (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
            (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
            (0x0111, 4, 1, 8),
        ),
    )
    big_endian_long8_orientation = build_exif_tiff(
        ">",
        orient_entry=(16, 1, struct.pack(">Q", 6)),
        extra_ifd0=(
            (0x0100, 4, 1, 5),
            (0x0101, 4, 1, 3),
            (0x0103, 3, 1, pack_u16(1, ">") + b"\0\0"),
            (0x0106, 3, 1, pack_u16(1, ">") + b"\0\0"),
            (0x0111, 4, 1, 8),
        ),
    )
    truncated_long8_orientation = build_exif_tiff(
        "<",
        orient_entry=(16, 2, struct.pack("<Q", 6)),
        extra_ifd0=(
            (0x0100, 4, 1, 5),
            (0x0101, 4, 1, 3),
            (0x0103, 3, 1, pack_u16(1, "<") + b"\0\0"),
            (0x0106, 3, 1, pack_u16(1, "<") + b"\0\0"),
            (0x0111, 4, 1, 8),
        ),
    )
    cases.extend(
        [
            ("tiff_long8_exif_gps_pointers", ".tif", long8_pointers),
            ("jpeg_exif_long8_ifd_pointers", ".jpg", _jpeg_exif_long8(pillow_bytes(rgb, "JPEG"), long8_pointers)),
            ("png_exif_long8_ifd_pointers", ".png", _png_exif_long8(pillow_bytes(rgb, "PNG"), long8_pointers)),
            ("tiff_be_long8_orientation", ".tif", big_endian_long8_orientation),
            ("jpeg_exif_be_long8_orientation", ".jpg", _jpeg_exif_long8(pillow_bytes(rgb, "JPEG"), big_endian_long8_orientation)),
            ("jpeg_exif_long8_orientation_count2_truncated", ".jpg", _jpeg_exif_long8(pillow_bytes(rgb, "JPEG"), truncated_long8_orientation)),
        ]
    )
    return cases
