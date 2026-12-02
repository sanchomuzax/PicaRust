"""A PicasaPy MP4/MOV atomolvasójának futtatott mérőtáblája."""

from __future__ import annotations

import os
import struct
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

sys.dont_write_bytecode = True


def _atom(tipus: bytes, adat: bytes, meretmod: str = "32") -> bytes:
    if meretmod == "64":
        return struct.pack(">I4sQ", 1, tipus, len(adat) + 16) + adat
    if meretmod == "0":
        return struct.pack(">I4s", 0, tipus) + adat
    return struct.pack(">I4s", len(adat) + 8, tipus) + adat


def _fejlec_valtozas(valtozat: int, idoskala: int, hossz: int) -> bytes:
    if valtozat == 1:
        return b"\x01\0\0\0" + struct.pack(">QQIQ", 0, 0, idoskala, hossz)
    return b"\0\0\0\0" + struct.pack(">IIII", 0, 0, idoskala, hossz)


def _mvhd(idoskala: int, hossz: int, valtozat: int = 0, meretmod: str = "32") -> bytes:
    return _atom(b"mvhd", _fejlec_valtozas(valtozat, idoskala, hossz), meretmod)


def _track(
    handler: bytes,
    idoskala: int,
    hossz: int,
    futasok: tuple[tuple[int, int], ...] = (),
    valtozat: int = 0,
    meretmod: str = "32",
    trak_meretmod: str = "32",
    onhivatkozo_offset: int | None = None,
) -> bytes:
    hdlr = _atom(b"hdlr", b"\0" * 8 + handler)
    mdhd = _atom(b"mdhd", _fejlec_valtozas(valtozat, idoskala, hossz), meretmod)
    bejegyzesek = b"".join(struct.pack(">II", *futas) for futas in futasok)
    stts = _atom(b"stts", b"\0" * 4 + struct.pack(">I", len(futasok)) + bejegyzesek)
    stbl_adat = b""
    if onhivatkozo_offset is not None:
        onhivatkozo = b"\0" * 4 + struct.pack(">II", 1, onhivatkozo_offset)
        stbl_adat += _atom(b"stco", onhivatkozo)
    stbl = _atom(b"stbl", stbl_adat + stts)
    minf = _atom(b"minf", stbl)
    mdia = _atom(b"mdia", hdlr + mdhd + minf)
    return _atom(b"trak", mdia, trak_meretmod)


def _file(
    *,
    marka: bytes = b"isom",
    moov_adatok: bytes | None = None,
    moov_meretmod: str = "32",
) -> bytes:
    ftyp = _atom(b"ftyp", marka + struct.pack(">I", 0) + marka)
    if moov_adatok is None:
        return ftyp
    return ftyp + _atom(b"moov", moov_adatok, moov_meretmod)


@dataclass(frozen=True)
class Minta:
    nev: str
    kiterjesztes: str | None
    bajtok: bytes


def _mintak() -> tuple[Minta, ...]:
    video30 = _track(b"vide", 90_000, 540_000, ((180, 3_000),))
    video24 = _track(b"vide", 30_000, 180_000, ((24, 1_250),))
    video24_v1 = _track(b"vide", 30_000, 180_000, ((24, 1_250),), valtozat=1)
    video60 = _track(b"vide", 60_000, 540_000, ((540, 1_000),))
    audio = _track(b"soun", 48_000, 192_000, ((192, 1_000),))

    return (
        Minta("mp4_single_video", ".mp4", _file(moov_adatok=_mvhd(1_000, 7_000) + video30)),
        Minta("mov_isom_brand", ".mov", _file(marka=b"isom", moov_adatok=_mvhd(1_000, 7_000) + video30)),
        Minta("mp4_qt_brand", ".mp4", _file(marka=b"qt  ", moov_adatok=_mvhd(1_000, 7_000) + video30)),
        Minta("mp4_uppercase_suffix", ".MP4", _file(marka=b"qt  ", moov_adatok=_mvhd(1_000, 7_000) + video30)),
        Minta("unknown_suffix", ".xyz", _file(moov_adatok=_mvhd(1_000, 7_000) + video30)),
        Minta("no_suffix", None, _file(moov_adatok=_mvhd(1_000, 7_000) + video30)),
        Minta(
            "multiple_tracks_first_video",
            ".mp4",
            _file(moov_adatok=_mvhd(1_000, 10_000) + audio + video24 + video60),
        ),
        Minta("audio_only", ".mp4", _file(moov_adatok=_mvhd(1_000, 7_000) + audio)),
        Minta(
            "mvhd_mdhd_version_one",
            ".mov",
            _file(moov_adatok=_mvhd(1_000, 1_234, 1) + video24_v1),
        ),
        Minta(
            "mvhd_version_one_fallback",
            ".mov",
            _file(moov_adatok=_mvhd(1_000, 1_234, 1) + audio),
        ),
        Minta(
            "track_duration_without_mvhd",
            ".mp4",
            _file(moov_adatok=video30),
        ),
        Minta(
            "extended_moov_and_mdhd",
            ".mp4",
            _file(moov_adatok=_mvhd(1_000, 7_000) + _track(
                b"vide", 90_000, 540_000, ((180, 3_000),), meretmod="64"
            ), moov_meretmod="64"),
        ),
        Minta(
            "moov_size_zero_to_eof",
            ".mov",
            _file(moov_adatok=_mvhd(1_000, 7_000) + video30, moov_meretmod="0"),
        ),
        Minta("missing_moov", ".mp4", _atom(b"ftyp", b"isom\0\0\0\0isom") + _atom(b"free", b"x")),
        Minta(
            "zero_media_timescale",
            ".mp4",
            _file(moov_adatok=_mvhd(1_000, 7_000) + _track(
                b"vide", 0, 540_000, ((180, 3_000),)
            )),
        ),
        Minta(
            "trak_size_zero_to_parent_end",
            ".mp4",
            _file(moov_adatok=_mvhd(1_000, 7_000) + _track(
                b"vide", 90_000, 540_000, ((180, 3_000),), trak_meretmod="0"
            )),
        ),
        Minta("truncated_top_atom", ".mp4", _atom(b"ftyp", b"isom\0\0\0\0isom") + struct.pack(">I4s", 99, b"moov") + b"\0"),
        Minta(
            "truncated_mvhd",
            ".mp4",
            _file(moov_adatok=_atom(b"mvhd", b"\0" * 6) + video30),
        ),
        Minta(
            "oversized_child_after_mvhd",
            ".mp4",
            _file(moov_adatok=_mvhd(1_000, 7_000) + struct.pack(">I4s", 10_000, b"trak")),
        ),
        Minta(
            "truncated_extended_header",
            ".mp4",
            _atom(b"ftyp", b"isom\0\0\0\0isom") + struct.pack(">I4s", 1, b"moov"),
        ),
        Minta(
            "oversized_extended_atom",
            ".mp4",
            _atom(b"ftyp", b"isom\0\0\0\0isom") + struct.pack(">I4sQ", 1, b"moov", 1 << 60),
        ),
        Minta(
            "self_referential_chunk_offset",
            ".mp4",
            _file(moov_adatok=_mvhd(1_000, 7_000) + _track(
                b"vide", 90_000, 540_000, ((180, 3_000),), onhivatkozo_offset=136
            )),
        ),
    )


def _rust_option(value: object, format_value: bool = False) -> str:
    if value is None:
        return "None"
    if format_value:
        return f'Some("{value}")'
    return f"Some({value!r})"


def _run(picasapy_src: Path) -> str:
    sys.path.insert(0, str(picasapy_src))
    from picasapy.metadata import video

    # A mérés a PicasaPy valós útvonalát futtatja, a nem támogatott kiterjesztés
    # esetén is a jegyben vizsgált atomolvasóra terelve a CV2 ágat.
    video._read_with_cv2 = video._read_mp4_mov
    root = Path(__file__).resolve().parents[3]
    sorok = ["// A video_meres.py futtatott PicasaPy-kimenete.", "const MERES: &[Meres] = &["]
    with tempfile.TemporaryDirectory(prefix="video-meres-", dir=root / ".tmp") as ideiglenes:
        konyvtar = Path(ideiglenes)
        for minta in _mintak():
            nev = "video" + (minta.kiterjesztes or "")
            ut = konyvtar / nev
            ut.write_bytes(minta.bajtok)
            eredmeny = video.read_video_metadata(ut)
            kiterjesztes = (
                f'Some("{minta.kiterjesztes}")' if minta.kiterjesztes is not None else "None"
            )
            sorok.append(
                "    Meres { "
                f'nev: "{minta.nev}", '
                f"kiterjesztes: {kiterjesztes}, "
                f'movie_format: {_rust_option(eredmeny.movie_format, True)}, '
                f"frame_rate: {_rust_option(eredmeny.frame_rate)}, "
                f"duration_seconds: {_rust_option(eredmeny.duration_seconds)}"
                " },"
            )
    sorok.append("];")
    return "\n".join(sorok) + "\n"


def main() -> int:
    src = os.environ.get("PICASAPY_SRC")
    if not src:
        print("A PICASAPY_SRC környezeti változó a PicasaPy src mappájára mutasson.", file=sys.stderr)
        return 2
    sys.stdout.write(_run(Path(src)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
