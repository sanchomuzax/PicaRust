"""WEBP mérőminták a PicasaPy formátum-mérőszkriptjéhez."""

from __future__ import annotations

import struct

from formatumok_meres_kozos import (
    build_exif_tiff,
    pillow_bytes,
    riff_chunk,
    vp8x_chunk,
    webp_wrap,
)
from PIL import Image


def _anmf_chunk(x: int, y: int, w: int, h: int, sub: bytes) -> bytes:
    """ANMF animációs keretdarabot épít a megadott eltolással és mérettel."""
    hdr = (
        (x // 2).to_bytes(3, "little")
        + (y // 2).to_bytes(3, "little")
        + (w - 1).to_bytes(3, "little")
        + (h - 1).to_bytes(3, "little")
        + (0).to_bytes(3, "little")
        + b"\x02"
    )
    return riff_chunk(b"ANMF", hdr + sub)


def webp_cases() -> list[tuple[str, str, bytes]]:
    """WEBP mérőminták: VP8, VP8L, VP8X, animáció, EXIF/GPS és elutasított változatok."""
    im = Image.new("RGB", (5, 3), (10, 20, 30))
    im_3x3 = Image.new("RGB", (3, 3), (10, 20, 30))
    w_vp8 = pillow_bytes(im, "WEBP", lossless=False)
    w_vp8l = pillow_bytes(im, "WEBP", lossless=True)
    w_vp8l_3x3 = pillow_bytes(im_3x3, "WEBP", lossless=True)
    f1 = Image.new("RGB", (7, 4), (200, 0, 0))
    f2 = Image.new("RGB", (7, 4), (0, 200, 0))

    exif_plain = build_exif_tiff("<", orient=6, dt_orig=b"2024:05:06 07:08:09\0")
    exif_gps_ne = build_exif_tiff(
        "<",
        orient=3,
        dt_orig=b"2023:04:05 06:07:08\0",
        gps=("N", ((47, 1), (30, 1), (0, 1)), "E", ((19, 1), (3, 1), (0, 1))),
    )
    exif_gps_sw = build_exif_tiff(
        ">",
        orient=8,
        dt=b"2022:01:02 03:04:05\0",
        gps=("S", ((33, 1), (51, 1), (30, 1)), "W", ((122, 1), (25, 1), (9, 1))),
    )
    exif_gps_nw = build_exif_tiff(
        "<",
        orient=2,
        dt_orig=b"2024:02:03 04:05:06\0",
        gps=("N", ((51, 1), (30, 1), (0, 1)), "W", ((0, 1), (7, 1), (30, 1))),
    )
    exif_gps_se = build_exif_tiff(
        ">",
        orient=4,
        dt_orig=b"2024:03:04 05:06:07\0",
        gps=("S", ((33, 1), (52, 1), (0, 1)), "E", ((151, 1), (12, 1), (36, 1))),
    )

    vp8_chunk = w_vp8[12:]
    vp8_data = w_vp8[20:]
    vp8l_data = w_vp8l[20:]
    vp8l_3x3_chunk = w_vp8l_3x3[12:]
    vp8x_exif = vp8x_chunk(0x08, 5, 3)
    vp8x_none = vp8x_chunk(0x00, 5, 3)
    vp8_fps20_eq = struct.pack("<I", (20 << 5) | 0x10)[:3] + b"\x9d\x01\x2a" + struct.pack("<HH", 5, 3) + b"\0" * 10
    vp8_fps20_gt = vp8_fps20_eq + b"\0"
    vp8l_min = b"\x2f\x04\x80\x00\x00"
    odd_exif_body = (
        b"WEBP" + vp8x_exif + vp8_chunk + b"EXIF" + struct.pack("<I", len(exif_plain) + 1) + exif_plain + b"\0"
    )
    odd_exif_webp = b"RIFF" + struct.pack("<I", len(odd_exif_body)) + odd_exif_body

    cases: list[tuple[str, str, bytes]] = [
        ("webp_vp8_plain", ".webp", w_vp8),
        ("webp_vp8l_plain", ".webp", w_vp8l),
        ("webp_vp8l_exif", ".webp", pillow_bytes(im, "WEBP", lossless=True, exif=exif_plain)),
        ("webp_vp8x_exif_raw_tiff", ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", exif_plain)])),
        ("webp_vp8x_exif_prefixed", ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", b"Exif\0\0" + exif_plain)])),
        ("webp_animated_plain", ".webp", pillow_bytes(f1, "WEBP", save_all=True, append_images=[f2])),
        ("webp_animated_exif", ".webp", pillow_bytes(f1, "WEBP", save_all=True, append_images=[f2], exif=exif_plain)),
        ("webp_gps_ne", ".webp", pillow_bytes(im, "WEBP", exif=exif_gps_ne)),
        ("webp_gps_sw", ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", b"Exif\0\0" + exif_gps_sw)])),
        ("webp_gps_nw", ".webp", pillow_bytes(im, "WEBP", exif=exif_gps_nw)),
        ("webp_gps_se", ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", b"Exif\0\0" + exif_gps_se)])),
        ("webp_vp8x_no_exif_flag", ".webp", webp_wrap([vp8x_none, vp8_chunk, riff_chunk(b"EXIF", exif_plain)])),
        ("webp_no_vp8x_with_exif", ".webp", webp_wrap([vp8_chunk, riff_chunk(b"EXIF", exif_plain)])),
        (
            "webp_two_exif_chunks",
            ".webp",
            webp_wrap([
                vp8x_exif,
                vp8_chunk,
                riff_chunk(b"EXIF", exif_plain),
                riff_chunk(b"EXIF", build_exif_tiff("<", orient=2, dt_orig=b"2020:01:01 00:00:00\0")),
            ]),
        ),
        ("webp_truncated_riff", ".webp", w_vp8[:-2]),
        ("webp_riff_size_lt_4", ".webp", b"RIFF\x03\x00\x00\x00WEBP" + vp8_chunk),
        ("webp_bad_riff_size", ".webp", b"RIFF" + struct.pack("<I", 999999) + w_vp8[8:]),
        ("webp_vp8x_no_frames", ".webp", webp_wrap([vp8x_none])),
        ("webp_vp8x_duplicate_header", ".webp", webp_wrap([vp8x_none, vp8x_none, vp8_chunk])),
        ("webp_vp8x_two_images", ".webp", webp_wrap([vp8x_none, vp8_chunk, vp8_chunk])),
        ("webp_without_vp8x_two_images", ".webp", webp_wrap([vp8_chunk, vp8_chunk])),
        ("webp_vp8x_size_mismatch", ".webp", webp_wrap([vp8x_chunk(0x00, 9, 7), vp8_chunk])),
        ("webp_corrupt_exif", ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", b"junk")])),
        (
            "webp_vp8_bad_sync",
            ".webp",
            webp_wrap([riff_chunk(b"VP8 ", bytes([0x10, 0x00, 0x00, 0x9D, 0x01, 0x2B]) + struct.pack("<HH", 5, 3))]),
        ),
        ("webp_vp8_truncated_first_part_eq", ".webp", webp_wrap([riff_chunk(b"VP8 ", vp8_fps20_eq)])),
        ("webp_vp8_truncated_first_part_gt", ".webp", webp_wrap([riff_chunk(b"VP8 ", vp8_fps20_gt)])),
        ("webp_vp8x_truncated_vp8_first_part", ".webp", webp_wrap([vp8x_none, riff_chunk(b"VP8 ", vp8_fps20_eq)])),
        (
            "webp_anim_truncated_vp8_first_part",
            ".webp",
            webp_wrap([
                vp8x_chunk(0x02, 5, 3),
                riff_chunk(b"ANIM", b"\0" * 6),
                riff_chunk(b"ANMF", b"\0" * 16 + riff_chunk(b"VP8 ", vp8_fps20_eq)),
            ]),
        ),
        ("webp_vp8l_bad_sig", ".webp", webp_wrap([riff_chunk(b"VP8L", b"\x2e\x00\x00\x00\x00")])),
        ("webp_odd_exif_no_pad", ".webp", odd_exif_webp),
        ("webp_vp8x_flag_no_exif_chunk", ".webp", webp_wrap([vp8x_exif, vp8_chunk])),
        (
            "webp_anim_empty_anmf",
            ".webp",
            webp_wrap([vp8x_chunk(0x02, 7, 4), riff_chunk(b"ANIM", b"\0" * 6), riff_chunk(b"ANMF", b"\0" * 16)]),
        ),
        (
            "webp_anmf_two_images",
            ".webp",
            webp_wrap([
                vp8x_chunk(0x02, 5, 3),
                riff_chunk(b"ANIM", b"\0" * 6),
                _anmf_chunk(0, 0, 5, 3, vp8l_3x3_chunk + vp8l_3x3_chunk),
            ]),
        ),
        (
            "webp_anim_odd_5_data",
            ".webp",
            webp_wrap([
                vp8x_chunk(0x02, 5, 3),
                riff_chunk(b"ANIM", b"\0" * 5),
                _anmf_chunk(0, 0, 5, 3, w_vp8l[12:]),
            ]),
        ),
        (
            "webp_anim_missing_anim_chunk",
            ".webp",
            webp_wrap([vp8x_chunk(0x02, 5, 3), riff_chunk(b"ANMF", b"\0" * 16 + riff_chunk(b"VP8L", vp8l_min))]),
        ),
        (
            "webp_anim_missing_anmf_chunk",
            ".webp",
            webp_wrap([vp8x_chunk(0x02, 5, 3), riff_chunk(b"ANIM", b"\0" * 6)]),
        ),
        (
            "webp_bomb_pass",
            ".webp",
            webp_wrap([riff_chunk(b"VP8 ", bytes([0x10, 0x00, 0x00, 0x9D, 0x01, 0x2A]) + struct.pack("<HH", 9000, 9942))]),
        ),
        (
            "webp_bomb_over",
            ".webp",
            webp_wrap([riff_chunk(b"VP8 ", bytes([0x10, 0x00, 0x00, 0x9D, 0x01, 0x2A]) + struct.pack("<HH", 9000, 9943))]),
        ),
        (
            "webp_anim_bomb_exact_89478485",
            ".webp",
            webp_wrap([
                vp8x_chunk(0x02, 3277, 27305),
                riff_chunk(b"ANIM", b"\0" * 6),
                riff_chunk(b"ANMF", b"\0" * 16 + riff_chunk(b"VP8L", vp8l_min)),
            ]),
        ),
        (
            "webp_anim_bomb_exact_89478486",
            ".webp",
            webp_wrap([
                vp8x_chunk(0x02, 6, 14913081),
                riff_chunk(b"ANIM", b"\0" * 6),
                riff_chunk(b"ANMF", b"\0" * 16 + riff_chunk(b"VP8L", vp8l_min)),
            ]),
        ),
        ("webp_junk_first", ".webp", webp_wrap([riff_chunk(b"JUNK", b"abcd"), vp8_chunk])),
        (
            "webp_vp8_profile_3",
            ".webp",
            webp_wrap([riff_chunk(b"VP8 ", bytes([(vp8_data[0] & ~0x0E) | (3 << 1)]) + vp8_data[1:])]),
        ),
        (
            "webp_vp8_profile_4",
            ".webp",
            webp_wrap([riff_chunk(b"VP8 ", bytes([(vp8_data[0] & ~0x0E) | (4 << 1)]) + vp8_data[1:])]),
        ),
        (
            "webp_vp8_show_frame_0",
            ".webp",
            webp_wrap([riff_chunk(b"VP8 ", bytes([vp8_data[0] & ~0x10]) + vp8_data[1:])]),
        ),
        (
            "webp_vp8l_version_1",
            ".webp",
            webp_wrap([riff_chunk(b"VP8L", vp8l_data[:4] + bytes([vp8l_data[4] | 0x20]) + vp8l_data[5:])]),
        ),
        ("webp_vp8x_bad_flag_01", ".webp", webp_wrap([vp8x_chunk(0x01, 5, 3), vp8_chunk])),
        ("webp_vp8x_bad_flag_40", ".webp", webp_wrap([vp8x_chunk(0x40, 5, 3), vp8_chunk])),
        ("webp_vp8x_bad_flag_80", ".webp", webp_wrap([vp8x_chunk(0x80, 5, 3), vp8_chunk])),
        (
            "webp_anim_anmf_oob_x",
            ".webp",
            webp_wrap([vp8x_chunk(0x02, 5, 3), riff_chunk(b"ANIM", b"\0" * 6), _anmf_chunk(4, 0, 3, 3, vp8l_3x3_chunk)]),
        ),
        (
            "webp_anim_anmf_oob_y",
            ".webp",
            webp_wrap([vp8x_chunk(0x02, 5, 3), riff_chunk(b"ANIM", b"\0" * 6), _anmf_chunk(0, 2, 3, 3, vp8l_3x3_chunk)]),
        ),
        (
            "webp_anim_anmf_in_bounds_offset",
            ".webp",
            webp_wrap([vp8x_chunk(0x02, 5, 3), riff_chunk(b"ANIM", b"\0" * 6), _anmf_chunk(2, 0, 3, 3, vp8l_3x3_chunk)]),
        ),
        (
            "webp_anim_chunk_after_anmf",
            ".webp",
            webp_wrap([vp8x_chunk(0x02, 5, 3), _anmf_chunk(0, 0, 5, 3, w_vp8l[12:]), riff_chunk(b"ANIM", b"\0" * 6)]),
        ),
        ("webp_anim_chunk_without_flag", ".webp", webp_wrap([vp8x_none, riff_chunk(b"ANIM", b"\0" * 6), vp8_chunk])),
        ("webp_vp8x_empty_exif", ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", b"")])),
        ("webp_vp8x_prefix_only_exif", ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", b"Exif\0\0")])),
        ("webp_vp8x_exif_ifd0_zero", ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", b"II*\0\0\0\0\0")])),
    ]

    for orient in range(1, 9):
        ex = build_exif_tiff("<", orient=orient, dt_orig=b"2024:05:06 07:08:09\0")
        cases.append((f"webp_vp8x_orient_{orient}", ".webp", pillow_bytes(im, "WEBP", exif=ex)))

    for name, orient_entry in [
        ("webp_orient_float_6", (11, 1, struct.pack("<f", 6.0))),
        ("webp_orient_rational_6_1", (5, 1, struct.pack("<II", 6, 1))),
    ]:
        ex = build_exif_tiff("<", orient_entry=orient_entry)
        cases.append((name, ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", ex)])))

    dt_fallback = b"2023:04:05 06:07:08\0"
    for name, dt_orig_entry in [
        ("webp_date_0x9003_int_nonzero_blocks", (4, 1, struct.pack("<I", 2023))),
        ("webp_date_0x9003_int_zero_falls_back", (4, 1, struct.pack("<I", 0))),
        ("webp_date_0x9003_float_nonzero_blocks", (11, 1, struct.pack("<f", 1.5))),
        ("webp_date_0x9003_float_neg_zero_falls_back", (11, 1, struct.pack("<f", -0.0))),
        ("webp_date_0x9003_rational_zero_den_blocks", (5, 1, struct.pack("<II", 0, 0))),
        ("webp_date_0x9003_rational_zero_num_falls_back", (5, 1, struct.pack("<II", 0, 5))),
        ("webp_date_0x9003_byte_nul_blocks", (1, 1, b"\x00")),
        ("webp_date_0x9003_undef_nonempty_blocks", (7, 4, b"abcd")),
    ]:
        ex = build_exif_tiff("<", dt=dt_fallback, dt_orig_entry=dt_orig_entry)
        cases.append((name, ".webp", webp_wrap([vp8x_exif, vp8_chunk, riff_chunk(b"EXIF", ex)])))
    return cases
