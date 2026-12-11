"""A #442 regressziós mintáinak mérése a futtatott PicasaPy-val.

Futtatás (a mérce a PicasaPy pillanatképe):

    PYTHONPATH=<merce>/picasapy/src QT_QPA_PLATFORM=offscreen \
        <venv>/bin/python crates/pr-index/tests/pmp_442_picasapy_meres.py \
        > crates/pr-index/tests/data/pmp_442_picasapy_meres.rs

A minta ugyanaz, mint a Rust próbáé (`src/arc_tesztek.rs`): a képek mérete, a db3 régiói és a
detektáló kézzel beírt sorai.
"""

from __future__ import annotations

import os
import sqlite3
import sys
import tempfile
from pathlib import Path

from PIL import Image

from picasapy.index.database import open_index
from picasapy.index.sync import sync_tree
from picasapy.pmpimport.db3_atvetel import nevtelen_db3_arcokat_indexbe_atvesz
from picasapy.pmpimport.deferredregion import DeferredFace
from picasapy.pmpimport.importer import PhotoRecord
from picasapy.ini.rect64 import decode_rect64

UNNAMED = "ffffffffffffffff"
NAMED = "0000000000000abc"

# (fájlnév, szélesség, magasság, EXIF-tájolás)
KEPEK = (
    ("a.jpg", 400, 300, 1),
    ("b.jpg", 300, 200, 6),
    ("c.jpg", 200, 100, 1),
    ("d.jpg", 64, 64, 1),
)

# A régiók: (rect64 hex, azonosító; None = csak pillanatkép)
A_ARCOK = (
    ("1000200040008000", UNNAMED),
    ("8000800090009000", UNNAMED),
    ("0001333355559999", UNNAMED),
    ("2000200030003000", NAMED),
    ("4000400050005000", None),
)
B_ARCOK = (("4000200080006000", UNNAMED),)
C_ARCOK = (
    ("8000100040002000", UNNAMED),  # fordított szélesség: kimarad
    ("1000800020008000", UNNAMED),  # nulla magasság: kimarad
    ("1111222233334444", UNNAMED),
    ("1111222233334444", UNNAMED),  # a db3 ismétlése megmarad
)
V_ARCOK = (("1000100020002000", UNNAMED),)  # videó: nincs mérete
HIANYZO_ARCOK = (("1000100020002000", UNNAMED),)  # nincs az indexben
A_NEVESITETT = (("1000200040008000", NAMED),)


def _kep(mappa: Path, nev: str, szel: int, mag: int, tajolas: int) -> None:
    kep = Image.new("RGB", (szel, mag), (100, 100, 100))
    exif = Image.Exif()
    exif[0x0112] = tajolas
    kep.save(mappa / nev, exif=exif.tobytes())


def _rekord(mappa: Path, nev: str, arcok) -> PhotoRecord:
    return PhotoRecord(
        str(mappa / nev),
        "C:\\kepek\\" + nev,
        0,
        None,
        None,
        False,
        None,
        None,
        (),
        None,
        None,
        tuple(
            DeferredFace(rect=decode_rect64(hex_), name="", contact_id=azonosito)
            for hex_, azonosito in arcok
        ),
        2,
        0,
        0,
    )


def _detektalt_sor(conn: sqlite3.Connection, nev: str, rect: tuple[float, ...]) -> None:
    photo_id = conn.execute("SELECT id FROM photos WHERE name = ?", (nev,)).fetchone()[0]
    conn.execute(
        "INSERT INTO face (photo_id, rect_left, rect_top, rect_right, rect_bottom, det_conf,"
        " right_eye_x, right_eye_y, left_eye_x, left_eye_y, nose_x, nose_y,"
        " mouth_right_x, mouth_right_y, mouth_left_x, mouth_left_y)"
        " VALUES (?,?,?,?,?,0.9,1,2,3,4,5,6,7,8,9,10)",
        (photo_id, *rect),
    )


def _sorok(index: Path) -> list[str]:
    with open_index(index) as conn:
        sorok = conn.execute(
            "SELECT p.name, f.rect_left, f.rect_top, f.rect_right, f.rect_bottom, f.det_conf,"
            " f.right_eye_x + f.right_eye_y + f.left_eye_x + f.left_eye_y + f.nose_x + f.nose_y"
            " + f.mouth_right_x + f.mouth_right_y + f.mouth_left_x + f.mouth_left_y,"
            " f.state, f.source, f.person_name, f.suggested_name, f.group_id, f.embedding"
            " FROM face f JOIN photos p ON p.id = f.photo_id"
            " ORDER BY p.name, f.source, f.rect_left, f.rect_top, f.id"
        ).fetchall()
    return [
        "|".join(
            "-" if ertek is None else (repr(float(ertek)) if i in (1, 2, 3, 4, 5, 6) else str(ertek))
            for i, ertek in enumerate(sor)
        )
        for sor in sorok
    ]


def _rust_szoveg(szoveg: str) -> str:
    return '"' + szoveg.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _kiir_lista(nev: str, sorok: list[str]) -> None:
    print(f"pub const {nev}: &[&str] = &[")
    for sor in sorok:
        print(f"    {_rust_szoveg(sor)},")
    print("];")


def _sema(index: Path) -> list[str]:
    with open_index(index) as conn:
        eredmeny = []
        for tabla in ("face", "face_group"):
            for cid, nev, tipus, notnull, alap, pk in conn.execute(
                f"PRAGMA table_info({tabla})"
            ).fetchall():
                eredmeny.append(f"{tabla}|{nev}|{tipus}|{notnull}|{alap or '-'}|{pk}")
            for row in conn.execute(f"PRAGMA foreign_key_list({tabla})").fetchall():
                szulo = "kepek" if row[2] == "photos" else row[2]
                eredmeny.append(f"{tabla}|fk|{row[3]}|{szulo}|{row[4]}|{row[6]}")
            indexek = sorted(
                row[1]
                for row in conn.execute(f"PRAGMA index_list({tabla})").fetchall()
                if row[3] == "c"
            )
            for index_nev in indexek:
                oszlopok = ",".join(
                    row[2] for row in conn.execute(f"PRAGMA index_info({index_nev})").fetchall()
                )
                eredmeny.append(f"{tabla}|index|{index_nev}|{oszlopok}")
    return eredmeny


def main() -> None:
    ideiglenes = Path(__file__).resolve().parents[3] / ".tmp"
    ideiglenes.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="pmp-442-", dir=ideiglenes) as gyoker:
        gyoker = Path(gyoker).resolve()
        mappa = gyoker / "kepek"
        mappa.mkdir()
        for nev, szel, mag, tajolas in KEPEK:
            _kep(mappa, nev, szel, mag, tajolas)
        (mappa / "v.mp4").write_bytes(b"nem igazi video")
        index = gyoker / "index.sqlite"
        with open_index(index) as conn:
            sync_tree(conn, mappa, incremental=False)
            # az a.jpg 1. régiójától 0,9 pontra (azonos arc), a 2.-tól 1,5 pontra (külön arc)
            _detektalt_sor(conn, "a.jpg", (25.9, 37.5, 100.0, 150.0))
            _detektalt_sor(conn, "a.jpg", (201.5, 150.0, 225.0, 168.75))
            conn.commit()

        rekordok = (
            _rekord(mappa, "a.jpg", A_ARCOK),
            _rekord(mappa, "b.jpg", B_ARCOK),
            _rekord(mappa, "c.jpg", C_ARCOK),
            _rekord(mappa, "d.jpg", ()),
            _rekord(mappa, "v.mp4", V_ARCOK),
            _rekord(mappa, "hianyzik.jpg", HIANYZO_ARCOK),
        )

        print("// Generált fájl: a PicasaPy futtatott kimenete a #442 regressziós mintáiról.")
        _kiir_lista("PICASAPY_ARC_SEMA", _sema(index))
        db = nevtelen_db3_arcokat_indexbe_atvesz(rekordok, index)
        print(f"pub const PICASAPY_ELSO_DB: usize = {db};")
        _kiir_lista("PICASAPY_ELSO_SOROK", _sorok(index))

        db = nevtelen_db3_arcokat_indexbe_atvesz(rekordok, index)
        print(f"pub const PICASAPY_ISMETELT_DB: usize = {db};")
        _kiir_lista("PICASAPY_ISMETELT_SOROK", _sorok(index))

        # ismeretlen arc nélküli futás: az indexhez sem nyúl
        db = nevtelen_db3_arcokat_indexbe_atvesz((_rekord(mappa, "a.jpg", A_NEVESITETT),), index)
        print(f"pub const PICASAPY_NEVESITETT_DB: usize = {db};")
        _kiir_lista("PICASAPY_NEVESITETT_SOROK", _sorok(index))

        # az a.jpg arcát közben elnevezték, a b.jpg-n maradt ismeretlen
        db = nevtelen_db3_arcokat_indexbe_atvesz(
            (_rekord(mappa, "a.jpg", A_NEVESITETT), _rekord(mappa, "b.jpg", B_ARCOK)), index
        )
        print(f"pub const PICASAPY_ATNEVEZETT_DB: usize = {db};")
        _kiir_lista("PICASAPY_ATNEVEZETT_SOROK", _sorok(index))

        # ugyanaz a kép két rekordban (két db3-mappa): az utolsó nyer
        db = nevtelen_db3_arcokat_indexbe_atvesz(
            (_rekord(mappa, "b.jpg", B_ARCOK), _rekord(mappa, "b.jpg", A_ARCOK)), index
        )
        print(f"pub const PICASAPY_KETSZER_DB: usize = {db};")
        _kiir_lista("PICASAPY_KETSZER_SOROK", _sorok(index))

        # újraolvasás: a változatlan és a módosult kép sorai megmaradnak, a törölté eltűnik
        nevtelen_db3_arcokat_indexbe_atvesz(rekordok, index)
        with open_index(index) as conn:
            sync_tree(conn, mappa, incremental=False)
        _kiir_lista("PICASAPY_UJRAOLVASAS_SOROK", _sorok(index))
        _kep(mappa, "a.jpg", 500, 100, 1)
        os.utime(mappa / "a.jpg", ns=(1_000_000_000, 1_000_000_000))
        (mappa / "c.jpg").unlink()
        with open_index(index) as conn:
            sync_tree(conn, mappa, incremental=False)
        _kiir_lista("PICASAPY_MODOSULT_SOROK", _sorok(index))

    print(f"// picasapy: {Path(sys.modules['picasapy'].__file__).parts[-3]}", file=sys.stderr)


if __name__ == "__main__":
    main()
