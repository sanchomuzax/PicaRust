"""A #408 regressziós mintáinak mérése a futtatott PicasaPy-val."""

from __future__ import annotations

import struct
import tempfile
from datetime import UTC, datetime
from pathlib import Path

from picasapy.pmpimport.importer import PhotoRecord, beolvas_db3
from picasapy.pmpimport.remap import PathRemapper
from picasapy.pmpimport.videodatum import atveendo_datum, filetime_helyi_iso
from picasapy.ini.contacts_xml import parse_contacts_xml


def _column(field_type: int, records: list[bytes]) -> bytes:
    header = struct.pack(
        "<IHHIHHI", 0x3FCCCCCD, field_type, 0x1332, 2, field_type, 0x1332, len(records)
    )
    return header + b"".join(record + (b"\0" if field_type in (0, 6) else b"") for record in records)


def _thumbindex() -> bytes:
    entries = [
        (r"C:\kepek", 0xFFFFFFFF, 1, 1),
        ("a.jpg", 0, 2, 1),
        ("b.jpg", 0, 2, 1),
    ]
    result = bytearray(struct.pack("<II", 0x40466666, len(entries)))
    for name, parent, kind, valid in entries:
        result.extend(name.encode() + b"\0")
        result.extend(struct.pack("<QQIIBBI", 0, 0, 1, kind, 0, valid, parent))
    return bytes(result)


def _wordhash() -> bytes:
    words = [b"\xff", b"]album:folder", b"]album:summer"]
    pool = bytearray()
    offsets = []
    for word in words:
        offsets.append(len(pool))
        pool.extend(word + b"\0")
    used = len(pool)
    pool.extend(b"\0" * (0x10000 - len(pool)))
    result = bytearray(struct.pack("<fIIII", 1.6, 0, 1, 0x10000, used))
    result.extend(pool)
    result.extend(struct.pack("<I", len(words)))
    for offset, rows in zip(offsets, ([1], [1, 2], [2, 1]), strict=True):
        result.extend(struct.pack("<II", offset, len(rows)))
        result.extend(struct.pack(f"<{len(rows)}I", *rows))
    return bytes(result)


def _fixture(db3: Path) -> None:
    (db3 / "thumbindex.db").write_bytes(_thumbindex())
    (db3 / "wordhash.dat").write_bytes(_wordhash())
    (db3 / "imagedata_caption.pmp").write_bytes(_column(0, [b"", b"", b""]))
    (db3 / "albumdata_category.pmp").write_bytes(
        _column(1, [struct.pack("<I", 2), struct.pack("<I", 0)])
    )
    (db3 / "albumdata_token.pmp").write_bytes(
        _column(0, [b"]album:folder", b"]album:summer"])
    )
    (db3 / "albumdata_filename.pmp").write_bytes(
        _column(0, [r"C:\kepek".encode(), b""])
    )


def _filetime(value: datetime) -> int:
    return int((value - datetime(1601, 1, 1, tzinfo=UTC)).total_seconds() * 10_000_000)


def _rust_string(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def main() -> None:
    temporary_root = Path(__file__).resolve().parents[3] / ".tmp"
    temporary_root.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="pmp-408-", dir=temporary_root) as temporary:
        db3 = Path(temporary)
        _fixture(db3)
        result = beolvas_db3(db3, PathRemapper.from_dict({r"C:\kepek": "/photos"}))
        records = result.rekordok
        wordhash = ";".join(
            f"{item.row}:{item.manual_priority}:{','.join(f'{token}={place:.1f}' for token, place in item.manual_album_places)}"
            for item in records
        )

    contacts = {
        "klasszikus": '<contacts><contact\nid=" 0000000000000abc "\nname=" Anna > Smith "/></contacts>',
        "atom": '<feed xmlns:gphoto="urn:gphoto"><entry><gphoto:personid2>\n0000000000000def\n</gphoto:personid2><gphoto:fullname> Kiss Anna </gphoto:fullname></entry></feed>',
    }
    parsed = {key: parse_contacts_xml(xml) for key, xml in contacts.items()}
    classic = f"{parsed['klasszikus'][0].person_id}|{parsed['klasszikus'][0].name}"
    atom = f"{parsed['atom'][0].person_id}|{parsed['atom'][0].name}"
    try:
        parse_contacts_xml('<contacts><contact id="a" name="Rossz"/></contacts><tail>')
    except ValueError:
        malformed = "ELVETVE"
    else:
        raise AssertionError("a PicasaPy parser nem vetette el a hibás XML-t")

    date_inputs = [
        132_537_600_000_000_000,
        116_444_736_000_000_000,
        127_000_000_000_000_000,
        133_000_000_000_000_123,
        _filetime(datetime(1969, 7, 1, 12, 34, 56, tzinfo=UTC)),
        _filetime(datetime(2040, 1, 15, 12, 34, 56, tzinfo=UTC)),
    ]
    date_values = [(value, filetime_helyi_iso(value)) for value in date_inputs]
    video_records = [
        PhotoRecord("/photos/v.mp4", "C:\\v.mp4", row, None, None, False, None, None, (), None, None, (), 1, value, value + 1)
        for row, (value, _) in enumerate(date_values)
    ]
    video_records.extend(
        [
            PhotoRecord("/photos/j.jpg", "C:\\j.jpg", 9, None, None, False, None, None, (), None, None, (), 2, date_inputs[0], date_inputs[0] + 1),
            PhotoRecord("/photos/u.mp4", "C:\\u.mp4", 10, None, None, False, None, None, (), None, None, (), 1, date_inputs[0], date_inputs[0]),
        ]
    )
    video_count = sum(atveendo_datum(record) is not None for record in video_records)

    print("// Generált fájl: a PicasaPy futtatott kimenete a #408 regressziós mintáiról.")
    unc = PathRemapper(mappings=(), azonos=True).remap(r"\\NAS\foto\a.jpg")
    print(f"pub const PICASAPY_UNC_UTVONAL: &str = {_rust_string(unc or '')};")
    print(f"pub const PICASAPY_WORDHASH_REKORDOK: &str = {_rust_string(wordhash)};")
    print(f"pub const PICASAPY_CONTACT_KLASSZIKUS: &str = {_rust_string(classic)};")
    print(f"pub const PICASAPY_CONTACT_ATOM: &str = {_rust_string(atom)};")
    print(f"pub const PICASAPY_CONTACT_HIBAS: &str = {_rust_string(malformed)};")
    print("pub const PICASAPY_DATUMOK: &[(u64, &str)] = &[")
    for value, date in date_values:
        print(f"    ({value}_u64, {_rust_string(date)}),")
    print("];")
    print(f"pub const PICASAPY_VIDEODATUM_DB: usize = {video_count};")


if __name__ == "__main__":
    main()
