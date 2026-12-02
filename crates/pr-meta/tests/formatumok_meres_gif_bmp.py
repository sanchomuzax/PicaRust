"""GIF és BMP mérőminták a PicasaPy formátum-mérőszkriptjéhez."""

from __future__ import annotations

import struct

from formatumok_meres_kozos import pillow_bytes
from PIL import Image


def gif_cases() -> list[tuple[str, str, bytes]]:
    """GIF mérőminták: érvényes, animált, bővítmény-hibás, csonka és bombahatár."""
    im_p = Image.new("P", (5, 3))
    gif_89a = pillow_bytes(im_p, "GIF")
    f1 = Image.new("RGB", (7, 4), (200, 10, 10))
    f2 = Image.new("RGB", (7, 4), (10, 200, 10))
    gif_anim = pillow_bytes(f1, "GIF", save_all=True, append_images=[f2], duration=100, loop=0)
    im_12x8 = Image.new("P", (12, 8))
    gif_12x8 = pillow_bytes(im_12x8, "GIF")
    gif_fej = b"GIF89a" + struct.pack("<HHBBB", 5, 3, 0, 0, 0)
    gif_kepkocka = b"\x2c" + struct.pack("<HHHHB", 0, 0, 5, 3, 0) + b"\x02\x02\x4c\x01\x00;"

    return [
        ("gif_89a_plain", ".gif", b"GIF89a" + gif_89a[6:]),
        ("gif_87a_plain", ".gif", b"GIF87a" + gif_89a[6:]),
        ("gif_animated", ".gif", gif_anim),
        (
            "gif_with_xmp_ext",
            ".gif",
            gif_fej + b"\x21\xff\x0bXMP DataXMP\x01<\x00" + gif_kepkocka,
        ),
        ("gif_lsd_zero_uses_frame", ".gif", gif_12x8[:6] + struct.pack("<HH", 0, 0) + gif_12x8[10:]),
        (
            "gif_lsd_frame_offset",
            ".gif",
            gif_fej + b"\x2c" + struct.pack("<HHHHB", 3, 2, 4, 3, 0) + b"\x02\x02\x4c\x01\x00;",
        ),
        (
            "gif_anim_frame1_larger",
            ".gif",
            gif_fej
            + b"\x2c"
            + struct.pack("<HHHHB", 0, 0, 5, 3, 0)
            + b"\x02\x02\x4c\x01\x00"
            + b"\x2c"
            + struct.pack("<HHHHB", 0, 0, 10, 8, 0)
            + b"\x02\x02\x4c\x01\x00;",
        ),
        ("gif_truncated_header", ".gif", gif_89a[:5]),
        ("gif_truncated_lsd", ".gif", gif_89a[:12]),
        ("gif_truncated_gct", ".gif", b"GIF89a" + struct.pack("<HHBBB", 5, 3, 0x80, 0, 0) + b"\x00\x00\x00"),
        ("gif_no_image_descriptor", ".gif", gif_fej + b";"),
        (
            "gif_truncated_lzw",
            ".gif",
            gif_fej + b"\x2c" + struct.pack("<HHHHB", 0, 0, 5, 3, 0),
        ),
        ("gif_bad_version", ".gif", b"GIF88a" + gif_89a[6:]),
        (
            "gif_bomb_pass",
            ".gif",
            b"GIF89a" + struct.pack("<HHBBB", 9000, 9942, 0, 0, 0) + gif_kepkocka,
        ),
        (
            "gif_bomb_over",
            ".gif",
            b"GIF89a" + struct.pack("<HHBBB", 9000, 9943, 0, 0, 0) + gif_kepkocka,
        ),
        (
            "gif_bomb_exact_89478485",
            ".gif",
            b"GIF89a" + struct.pack("<HHBBB", 3277, 27305, 0, 0, 0) + gif_kepkocka,
        ),
        (
            "gif_unknown_byte_87a",
            ".gif",
            b"GIF87a"
            + struct.pack("<HHBBB", 5, 25, 0x01, 0, 0)
            + b"\x00\x00\x00\xef\x00\x00"
            + b"\x2c"
            + struct.pack("<HHHHB", 0, 0, 5, 25, 0)
            + b"\x02\x02\x4c\x01\x00;",
        ),
        (
            "gif_unknown_byte_after_ext",
            ".gif",
            gif_fej + b"\x21\xf9\x04\x00\x0a\x00\x00\x00\xef" + gif_kepkocka,
        ),
        (
            "gif_frame0_lct",
            ".gif",
            gif_fej
            + b"\x2c"
            + struct.pack("<HHHHB", 0, 0, 5, 3, 0x80)
            + b"\xff\x00\x00\x00\xff\x00"
            + b"\x02\x02\x4c\x01\x00;",
        ),
        (
            "gif_frame0_lct_truncated",
            ".gif",
            gif_fej
            + b"\x2c"
            + struct.pack("<HHHHB", 0, 0, 5, 3, 0x80)
            + b"\xff\x00\x00\x00\xff\x00",
        ),
        ("gif_gce_1byte", ".gif", gif_fej + b"\x21\xf9\x01\x00\x00" + gif_kepkocka),
        ("gif_gce_2byte", ".gif", gif_fej + b"\x21\xf9\x02\x00\x00\x00" + gif_kepkocka),
        ("gif_gce_3byte_transp", ".gif", gif_fej + b"\x21\xf9\x03\x01\x00\x00\x00" + gif_kepkocka),
        ("gif_gce_3byte_no_transp", ".gif", gif_fej + b"\x21\xf9\x03\x00\x00\x00\x00" + gif_kepkocka),
        ("gif_ext_empty_fe_comment", ".gif", gif_fej + b"\x21\xfe\x00" + gif_kepkocka),
        ("gif_ext_empty_ff_app", ".gif", gif_fej + b"\x21\xff\x00" + gif_kepkocka),
        ("gif_ext_empty_01_plain", ".gif", gif_fej + b"\x21\x01\x00" + gif_kepkocka),
        ("gif_ext_empty_f9_gce", ".gif", gif_fej + b"\x21\xf9\x00" + gif_kepkocka),
        ("gif_ext_empty_ff_then_subblock", ".gif", gif_fej + b"\x21\xff\x00\x02aa\x00" + gif_kepkocka),
    ]


def bmp_cases() -> list[tuple[str, str, bytes]]:
    """BMP mérőminták: DIB-méretek, bitmaszkok, paletta, negatív magasság és bombahatár."""
    bmp_rgb = pillow_bytes(Image.new("RGB", (5, 3), (10, 20, 30)), "BMP")
    bmp_p = pillow_bytes(Image.new("P", (6, 4)), "BMP")
    bmp_rgba = pillow_bytes(Image.new("RGBA", (4, 7), (1, 2, 3, 4)), "BMP")

    def make_dib(
        dib_size: int,
        w: int,
        h: int,
        bpp: int = 24,
        comp: int = 0,
        colors: int = 0,
        masks: tuple[int, ...] | None = None,
    ) -> bytes:
        if dib_size == 12:
            dib = struct.pack("<IHHHH", 12, w, h, 1, bpp)
        else:
            buf = bytearray(dib_size)
            buf[:40] = struct.pack("<IiiHHIIiiII", dib_size, w, h, 1, bpp, comp, 0, 0, 0, colors, 0)
            if masks is not None:
                for idx, mask in enumerate(masks):
                    struct.pack_into("<I", buf, 40 + idx * 4, mask)
            dib = bytes(buf)
        return struct.pack("<2sIHHI", b"BM", 14 + dib_size, 0, 0, 14 + dib_size) + dib

    return [
        ("bmp_rgb_24", ".bmp", bmp_rgb),
        ("bmp_palette_8", ".bmp", bmp_p),
        ("bmp_rgba_32", ".bmp", bmp_rgba),
        ("bmp_top_down_neg_height", ".bmp", bmp_rgb[:22] + struct.pack("<i", -3) + bmp_rgb[26:]),
        ("bmp_os2_12_header", ".bmp", make_dib(12, 5, 3, 24)),
        ("bmp_os2_12_1bpp", ".bmp", make_dib(12, 5, 3, 1)),
        ("bmp_os2_12_4bpp", ".bmp", make_dib(12, 5, 3, 4)),
        ("bmp_os2_12_8bpp", ".bmp", make_dib(12, 5, 3, 8)),
        ("bmp_os2_12_16bpp", ".bmp", make_dib(12, 5, 3, 16)),
        ("bmp_os2_12_32bpp", ".bmp", make_dib(12, 5, 3, 32)),
        ("bmp_os2_12_bad_2bpp", ".bmp", make_dib(12, 5, 3, 2)),
        ("bmp_52_header_24bpp", ".bmp", make_dib(52, 5, 3, 24)),
        ("bmp_52_header_16bpp_bitfields_ok", ".bmp", make_dib(52, 5, 3, 16, 3, masks=(0xF800, 0x07E0, 0x001F))),
        ("bmp_52_header_16bpp_bitfields_bad", ".bmp", make_dib(52, 5, 3, 16, 3, masks=(0x00FF, 0x00FF, 0x00FF))),
        ("bmp_52_header_32bpp_bitfields_ok", ".bmp", make_dib(52, 5, 3, 32, 3, masks=(0xFF0000, 0xFF00, 0xFF))),
        ("bmp_56_header_24bpp", ".bmp", make_dib(56, 5, 3, 24)),
        (
            "bmp_56_header_32bpp_bitfields_rgba",
            ".bmp",
            make_dib(56, 5, 3, 32, 3, masks=(0xFF0000, 0xFF00, 0xFF, 0xFF000000)),
        ),
        ("bmp_56_header_32bpp_bitfields_bad", ".bmp", make_dib(56, 5, 3, 32, 3, masks=(1, 2, 3, 4))),
        ("bmp_64_header_8bpp", ".bmp", make_dib(64, 5, 3, 8)),
        ("bmp_64_header_24bpp", ".bmp", make_dib(64, 5, 3, 24)),
        (
            "bmp_64_header_16bpp_bitfields_555",
            ".bmp",
            make_dib(64, 5, 3, 16, 3, masks=(0x7C00, 0x03E0, 0x001F, 0)),
        ),
        ("bmp_64_header_8bpp_bitfields_bad", ".bmp", make_dib(64, 5, 3, 8, 3, masks=(0xFF0000, 0xFF00, 0xFF, 0))),
        ("bmp_v4_108_header", ".bmp", make_dib(108, 5, 3, 24)),
        ("bmp_v5_124_header", ".bmp", make_dib(124, 5, 3, 24)),
        (
            "bmp_16bpp_bitfields_masks",
            ".bmp",
            make_dib(40, 5, 3, 16, 3) + struct.pack("<III", 0xF800, 0x07E0, 0x001F),
        ),
        ("bmp_16bpp_bitfields_nomasks", ".bmp", make_dib(40, 5, 3, 16, 3) + b"\0" * 16),
        ("bmp_32bpp_bitfields_nomasks", ".bmp", make_dib(40, 5, 3, 32, 3) + b"\0" * 16),
        (
            "bmp_40_bitfields_24bpp_ok",
            ".bmp",
            make_dib(40, 5, 3, 24, 3) + struct.pack("<III", 0xFF0000, 0xFF00, 0xFF),
        ),
        (
            "bmp_40_bitfields_24bpp_bad",
            ".bmp",
            make_dib(40, 5, 3, 24, 3) + struct.pack("<III", 0xFF, 0xFF00, 0xFF0000),
        ),
        (
            "bmp_40_bitfields_32bpp_bad",
            ".bmp",
            make_dib(40, 5, 3, 32, 3) + struct.pack("<III", 1, 2, 3),
        ),
        ("bmp_40_bitfields_32bpp_trunc", ".bmp", make_dib(40, 5, 3, 32, 3)),
        ("bmp_palette_too_large_70000", ".bmp", make_dib(40, 5, 3, 8, 0, colors=70000)),
        ("bmp_palette_max_65536", ".bmp", make_dib(40, 5, 3, 8, 0, colors=65536)),
        ("bmp_24bpp_clr_used_70000", ".bmp", make_dib(40, 5, 3, 24, 0, colors=70000)),
        ("bmp_neg_height_ff000000_pass", ".bmp", make_dib(40, 1, -16777216, 24, 0)),
        ("bmp_neg_height_feffffff_fail", ".bmp", make_dib(40, 1, -16777217, 24, 0)),
        ("bmp_comp_4_jpeg_unsupported", ".bmp", make_dib(40, 5, 3, 24, 4)),
        ("bmp_comp_5_png_unsupported", ".bmp", make_dib(40, 5, 3, 24, 5)),
        ("bmp_truncated_header", ".bmp", bmp_rgb[:13]),
        ("bmp_truncated_dib", ".bmp", bmp_rgb[:53]),
        ("bmp_zero_width", ".bmp", bmp_rgb[:18] + struct.pack("<i", 0) + bmp_rgb[22:]),
        ("bmp_zero_height", ".bmp", bmp_rgb[:22] + struct.pack("<i", 0) + bmp_rgb[26:]),
        ("bmp_bad_bpp", ".bmp", bmp_rgb[:28] + struct.pack("<H", 2) + bmp_rgb[30:]),
        ("bmp_bad_compression", ".bmp", bmp_rgb[:30] + struct.pack("<I", 99) + bmp_rgb[34:]),
        ("bmp_bad_magic", ".bmp", b"BA" + bmp_rgb[2:]),
        ("bmp_neg_width_bomb", ".bmp", bmp_rgb[:18] + struct.pack("<i", -5) + bmp_rgb[22:]),
        ("bmp_bomb_pass", ".bmp", bmp_rgb[:18] + struct.pack("<ii", 9000, 9942) + bmp_rgb[26:]),
        ("bmp_bomb_over", ".bmp", bmp_rgb[:18] + struct.pack("<ii", 9000, 9943) + bmp_rgb[26:]),
        ("bmp_bomb_exact_89478485", ".bmp", make_dib(40, 3277, 27305)),
        ("bmp_bomb_exact_89478486", ".bmp", make_dib(40, 2, 44739243)),
    ]
