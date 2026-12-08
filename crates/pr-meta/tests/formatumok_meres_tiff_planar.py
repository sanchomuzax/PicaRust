"""TIFF planar határesetek a PicasaPy mérőtáblájához."""

from __future__ import annotations

import struct
import zlib

from PIL import Image

from formatumok_meres_kozos import build_exif_tiff, pack_u16, pillow_bytes


def planar2_case(
    name: str,
    *,
    endian: str = "<",
    photo: int = 2,
    bps: tuple[int, ...] = (8, 8, 8, 8),
    spp: int = 4,
    extra: tuple[int, ...] = (0,),
    offsets: int = 4,
    compression: int = 1,
    planar_type: int = 3,
    rows: int | None = None,
    tile: tuple[int, int] | None = None,
    colormap: bool = False,
) -> tuple[str, str, bytes]:
    """Planar TIFF-mintát épít megadott eltolásszámmal."""
    if planar_type == 3:
        planar_value = pack_u16(2, endian) + b"\0\0"
    elif planar_type == 11:
        planar_value = struct.pack(endian + "f", 2.0)
    elif planar_type == 5:
        planar_value = struct.pack(endian + "II", 2, 1)
    else:
        raise ValueError(f"Nem támogatott PlanarConfiguration típus: {planar_type}")

    tags = [
        (0x0100, 4, 1, 5),
        (0x0101, 4, 1, 3),
        (0x0102, 3, len(bps), struct.pack(endian + "H" * len(bps), *bps)),
        (0x0103, 3, 1, pack_u16(compression, endian) + b"\0\0"),
        (0x0106, 3, 1, pack_u16(photo, endian) + b"\0\0"),
        (0x0115, 3, 1, pack_u16(spp, endian) + b"\0\0"),
        (0x011C, planar_type, 1, planar_value),
    ]
    if extra:
        tags.append((0x0152, 3, len(extra), struct.pack(endian + "H" * len(extra), *extra)))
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
        tags.append((0x0140, 3, 768, b"\0" * 1536))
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
    return cases
