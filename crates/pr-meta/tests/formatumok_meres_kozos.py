"""Közös segédfüggvények a PicasaPy formátum-mérőszkriptjéhez (GIF, BMP, TIFF, WEBP)."""

from __future__ import annotations

import io
import struct

from PIL import Image


def pack_u16(ertek: int, bajtsorrend: str) -> bytes:
    """16 bites előjel nélküli egészet csomagol a megadott bájtsorrenddel."""
    return struct.pack(bajtsorrend + "H", ertek)


def pack_u32(ertek: int, bajtsorrend: str) -> bytes:
    """32 bites előjel nélküli egészet csomagol a megadott bájtsorrenddel."""
    return struct.pack(bajtsorrend + "I", ertek)


def build_exif_tiff(
    endian: str = "<",
    *,
    orient: int | None = None,
    orient_entry: tuple[int, int, bytes] | None = None,
    dt_orig: bytes | None = None,
    dt_orig_entry: tuple[int, int, bytes] | None = None,
    dt: bytes | None = None,
    gps: tuple[str, tuple[tuple[int, int], ...], str, tuple[tuple[int, int], ...]] | None = None,
    exif_pointer_type: int = 4,
    gps_pointer_type: int = 4,
    extra_ifd0: tuple[tuple[int, int, int, bytes | int], ...] = (),
    next_ifd0: tuple[tuple[int, int, int, bytes | int], ...] | None = None,
    magic: bytes | None = None,
) -> bytes:
    """Klasszikus TIFF / EXIF bájtsorozatot épít a megadott mezőkből."""
    if magic is not None:
        fej_magic = magic
    else:
        order = b"II" if endian == "<" else b"MM"
        fej_magic = order + pack_u16(42, endian)

    orig_entry = (2, len(dt_orig), dt_orig) if dt_orig is not None else dt_orig_entry
    entries: list[tuple[int, int, int, bytes | str]] = []
    for tag, typ, cnt, val in extra_ifd0:
        raw = pack_u32(val, endian) if isinstance(val, int) else val
        entries.append((tag, typ, cnt, raw))
    if orient is not None:
        entries.append((0x0112, 3, 1, pack_u16(orient, endian) + b"\0\0"))
    elif orient_entry is not None:
        entries.append((0x0112, orient_entry[0], orient_entry[1], orient_entry[2]))
    if dt is not None:
        entries.append((0x0132, 2, len(dt), dt))
    if orig_entry is not None:
        entries.append((0x8769, exif_pointer_type, 1, "EXIF_IFD"))
    if gps is not None:
        entries.append((0x8825, gps_pointer_type, 1, "GPS_IFD"))
    entries.sort(key=lambda item: item[0])

    off = 8 + 2 + 12 * len(entries) + 4
    exif_ifd_off = 0
    exif_bytes = b""
    if orig_entry is not None:
        exif_ifd_off = off
        typ, cnt, raw = orig_entry
        if len(raw) <= 4:
            exif_bytes = (
                pack_u16(1, endian)
                + pack_u16(0x9003, endian)
                + pack_u16(typ, endian)
                + pack_u32(cnt, endian)
                + raw.ljust(4, b"\0")
                + pack_u32(0, endian)
            )
        else:
            dt_off = off + 2 + 12 + 4
            exif_bytes = (
                pack_u16(1, endian)
                + pack_u16(0x9003, endian)
                + pack_u16(typ, endian)
                + pack_u32(cnt, endian)
                + pack_u32(dt_off, endian)
                + pack_u32(0, endian)
                + raw
            )
        off += len(exif_bytes)

    gps_ifd_off = 0
    gps_bytes = b""
    if gps is not None:
        lat_ref, lat, lon_ref, lon = gps
        gps_ifd_off = off
        g_entries: list[tuple[int, int, int, bytes | tuple[tuple[int, int], ...]]] = [
            (1, 2, 2, lat_ref.encode("ascii") + b"\0"),
            (2, 5, len(lat), lat),
            (3, 2, 2, lon_ref.encode("ascii") + b"\0"),
            (4, 5, len(lon), lon),
        ]
        g_table_end = off + 2 + 12 * len(g_entries) + 4
        g_tbl = bytearray()
        g_pay = bytearray()
        for tag, typ, cnt, val in g_entries:
            g_tbl.extend(pack_u16(tag, endian) + pack_u16(typ, endian) + pack_u32(cnt, endian))
            if isinstance(val, bytes):
                g_tbl.extend(val[:4].ljust(4, b"\0"))
            else:
                g_tbl.extend(pack_u32(g_table_end + len(g_pay), endian))
                for num, den in val:
                    g_pay.extend(pack_u32(num, endian) + pack_u32(den, endian))
        gps_bytes = pack_u16(len(g_entries), endian) + bytes(g_tbl) + pack_u32(0, endian) + bytes(g_pay)
        off += len(gps_bytes)

    ifd0_tbl = bytearray()
    ifd0_pay = bytearray()
    for tag, typ, cnt, val in entries:
        ifd0_tbl.extend(pack_u16(tag, endian) + pack_u16(typ, endian) + pack_u32(cnt, endian))
        if val == "EXIF_IFD":
            if exif_pointer_type == 16:
                ifd0_tbl.extend(pack_u32(off + len(ifd0_pay), endian))
                ifd0_pay.extend(struct.pack(endian + "Q", exif_ifd_off))
            else:
                ifd0_tbl.extend(pack_u32(exif_ifd_off, endian))
        elif val == "GPS_IFD":
            if gps_pointer_type == 16:
                ifd0_tbl.extend(pack_u32(off + len(ifd0_pay), endian))
                ifd0_pay.extend(struct.pack(endian + "Q", gps_ifd_off))
            else:
                ifd0_tbl.extend(pack_u32(gps_ifd_off, endian))
        else:
            assert isinstance(val, bytes)
            if len(val) <= 4:
                ifd0_tbl.extend(val.ljust(4, b"\0"))
            else:
                ifd0_tbl.extend(pack_u32(off + len(ifd0_pay), endian))
                ifd0_pay.extend(val)
    off += len(ifd0_pay)

    next_off = 0
    next_bytes = b""
    if next_ifd0 is not None:
        next_off = off
        e2 = sorted(next_ifd0, key=lambda item: item[0])
        off2 = off + 2 + 12 * len(e2) + 4
        t2 = bytearray()
        p2 = bytearray()
        for tag, typ, cnt, val in e2:
            raw = pack_u32(val, endian) if isinstance(val, int) else val
            t2.extend(pack_u16(tag, endian) + pack_u16(typ, endian) + pack_u32(cnt, endian))
            if len(raw) <= 4:
                t2.extend(raw.ljust(4, b"\0"))
            else:
                t2.extend(pack_u32(off2 + len(p2), endian))
                p2.extend(raw)
        next_bytes = pack_u16(len(e2), endian) + bytes(t2) + pack_u32(0, endian) + bytes(p2)

    return (
        fej_magic
        + pack_u32(8, endian)
        + pack_u16(len(entries), endian)
        + bytes(ifd0_tbl)
        + pack_u32(next_off, endian)
        + exif_bytes
        + gps_bytes
        + bytes(ifd0_pay)
        + next_bytes
    )


def pillow_bytes(image: Image.Image, fmt: str, **kwargs: object) -> bytes:
    """Pillow segítségével képet ment memóriapufferbe."""
    buf = io.BytesIO()
    image.save(buf, format=fmt, **kwargs)
    return buf.getvalue()


def riff_chunk(fourcc: bytes, data: bytes) -> bytes:
    """RIFF darabot képez páros bájtra igazított kitöltéssel."""
    pad = b"\0" if len(data) % 2 == 1 else b""
    return fourcc + struct.pack("<I", len(data)) + data + pad


def webp_wrap(chunks: list[bytes]) -> bytes:
    """RIFF/WEBP burkolóba csomagolja a megadott darabokat."""
    body = b"WEBP" + b"".join(chunks)
    return b"RIFF" + struct.pack("<I", len(body)) + body


def vp8x_chunk(flags: int, width: int, height: int) -> bytes:
    """VP8X kiterjesztett fejlécdarabot készít."""
    payload = (
        struct.pack("<B3s", flags, b"\0\0\0")
        + struct.pack("<I", width - 1)[:3]
        + struct.pack("<I", height - 1)[:3]
    )
    return riff_chunk(b"VP8X", payload)
