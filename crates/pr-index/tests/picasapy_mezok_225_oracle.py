"""A 225-ös indexmezők PicasaPy-mérése.

Futtatás a PicasaPy saját Python-környezetéből:
PICASAPY_SRC=/eleresi/ut/PicasaPy/src python3 \
  crates/pr-index/tests/picasapy_mezok_225_oracle.py

A stdout egy beágyazható Rust konstans. A minta és az SQLite-adatbázis a
munkafa .tmp könyvtárába kerül, majd automatikusan törlődik.
"""

from __future__ import annotations

import os
import sys
import tempfile
from pathlib import Path
from shutil import copyfile

sys.dont_write_bytecode = True

from generate_metadata_225 import generate as generate_samples

PICASAPY_SRC = os.environ.get("PICASAPY_SRC")
if not PICASAPY_SRC:
    raise SystemExit("A PICASAPY_SRC a PicasaPy src könyvtárára mutasson.")
sys.path.insert(0, PICASAPY_SRC)

from picasapy.index import open_index, sync_tree  # noqa: E402

GYOKER = Path(__file__).resolve().parents[3]
INI = (
    "[dated.jpg]\n"
    "star=yes\n"
    "hidden=yes\n"
    "caption=Oracle caption\n"
    "keywords=alpha, beta\n"
    "rotate=rotate(5)\n"
    "flipped=flipped(3)\n"
    "filters=sepia/soften\n"
    "geotag=43.25,-79.50\n"
)
SERULT_INI = b"\xff\xfe\n[broken.jpg\nstar=yes\n"
IDOBELYEG = {
    "album-a/dated.jpg": 1_700_000_000_000_000_000,
    "album-a/dated.png": 1_700_000_001_000_000_000,
    "album-a/plain.png": 1_700_000_002_000_000_000,
    "album-b/dated.jpg": 1_700_000_003_000_000_000,
    "album-broken/broken.jpg": 1_700_000_004_000_000_000,
}
KIEGESZITO_IDOBELYEG = {
    "album-extra/north-east.jpg": 1_700_000_010_000_000_000,
    "album-extra/two-dates.jpg": 1_700_000_011_000_000_000,
    "album-extra/after-idat.png": 1_700_000_012_000_000_000,
    "album-extra/sof-less-gps.jpg": 1_700_000_013_000_000_000,
    "album-extra/photo.nef": 1_700_000_014_000_000_000,
    "album-extra/clip.mp4": 1_700_000_015_000_000_000,
    "album-extra/changed.jpg": 1_700_000_016_000_000_000,
    "album-legacy/legacy.jpg": 1_700_000_017_000_000_000,
    "album-extra/large-single-before-idat.png": 1_700_000_019_000_000_000,
    "album-extra/large-many-after-idat.png": 1_700_000_020_000_000_000,
    "album-extra/jpeg-garbage.jpg": 1_700_000_021_000_000_000,
    "album-both/both.jpg": 1_700_000_022_000_000_000,
    "album-dot-directory/fallback.jpg": 1_700_000_023_000_000_000,
}
OSZLOPOK = (
    "kind",
    "size",
    "mtime_ns",
    "star",
    "hidden",
    "caption_ini",
    "keywords_ini",
    "rotate_steps",
    "flip_flags",
    "filters",
    "taken_at",
    "orientation",
    "width",
    "height",
    "geotag_ini",
    "exif_lat",
    "exif_lon",
)


def _minta_epitese(root: Path, mintak: Path) -> None:
    mappak = (root / "album-a", root / "album-b", root / "album-broken")
    for mappa in mappak:
        mappa.mkdir(parents=True)

    for nev in ("dated.jpg", "dated.png", "plain.png"):
        copyfile(mintak / nev, root / "album-a" / nev)
    copyfile(mintak / "dated.jpg", root / "album-b" / "dated.jpg")
    copyfile(mintak / "plain.jpg", root / "album-broken" / "broken.jpg")
    (root / "album-a" / ".picasa.ini").write_text(INI, encoding="utf-8")
    (root / "album-broken" / ".picasa.ini").write_bytes(SERULT_INI)

    for rel, ido in IDOBELYEG.items():
        os.utime(root / rel, ns=(ido, ido))


def _kiegeszito_minta_epitese(root: Path, mintak: Path) -> None:
    extra = root / "album-extra"
    legacy = root / "album-legacy"
    both = root / "album-both"
    dot_directory = root / "album-dot-directory"
    extra.mkdir()
    legacy.mkdir()
    both.mkdir()
    dot_directory.mkdir()
    for nev in (
        "north-east.jpg",
        "two-dates.jpg",
        "after-idat.png",
        "sof-less-gps.jpg",
        "large-single-before-idat.png",
        "large-many-after-idat.png",
        "jpeg-garbage.jpg",
    ):
        copyfile(mintak / nev, extra / nev)
    copyfile(mintak / "dated.jpg", extra / "photo.nef")
    copyfile(mintak / "dated.jpg", extra / "clip.mp4")
    copyfile(mintak / "dated.jpg", extra / "changed.jpg")
    copyfile(mintak / "plain.jpg", legacy / "legacy.jpg")
    (extra / ".picasa.ini").write_text(
        "[NORTH-EAST.JPG]\nstar=yes\ncaption=Mixed case section\n",
        encoding="utf-8",
    )
    (legacy / "Picasa.ini").write_text(
        "[LEGACY.JPG]\nstar=yes\ncaption=Legacy file\n",
        encoding="utf-8",
    )
    copyfile(mintak / "plain.jpg", both / "both.jpg")
    (both / ".picasa.ini").write_text(
        "[both.jpg]\nstar=yes\ncaption=Dot file\n",
        encoding="utf-8",
    )
    (both / "Picasa.ini").write_text(
        "[both.jpg]\nstar=no\ncaption=Legacy file\n",
        encoding="utf-8",
    )
    copyfile(mintak / "plain.jpg", dot_directory / "fallback.jpg")
    (dot_directory / ".picasa.ini").mkdir()
    (dot_directory / "Picasa.ini").write_text(
        "[fallback.jpg]\nstar=yes\ncaption=Directory fallback\n",
        encoding="utf-8",
    )
    for rel, ido in KIEGESZITO_IDOBELYEG.items():
        os.utime(root / rel, ns=(ido, ido))


def _megjelenit(ertek: object) -> str:
    return "NULL" if ertek is None else str(ertek)


def _sor(mezok: dict[str, object], relative: Path) -> str:
    ertekek = [relative.as_posix()]
    ertekek.extend(_megjelenit(mezok[oszlop]) for oszlop in OSZLOPOK)
    return "|".join(ertekek)


def _meres(root: Path, adatbazis: Path) -> str:
    sorok = ["relative_path|" + "|".join(OSZLOPOK)]
    with open_index(adatbazis) as kapcsolat:
        sync_tree(kapcsolat, root, incremental=False)
        eredmenyek = kapcsolat.execute(
            "SELECT f.path, p.name, "
            + ", ".join(f"p.{oszlop}" for oszlop in OSZLOPOK)
            + " FROM photos AS p JOIN folders AS f ON f.id = p.folder_id"
            + " ORDER BY f.path, p.name"
        )
        for eredmeny in eredmenyek:
            ertekek = dict(eredmeny)
            relative = (Path(ertekek["path"]) / ertekek["name"]).relative_to(root)
            sorok.append(_sor(ertekek, relative))
    return "\n".join(sorok) + "\n"


def _meres_valtozas_utan(root: Path, adatbazis: Path) -> str:
    foto = root / "album-extra" / "changed.jpg"
    with open_index(adatbazis) as kapcsolat:
        sync_tree(kapcsolat, root, incremental=False)
        bajtok = foto.read_bytes()
        regi = b"2024:05:06 07:08:09"
        if regi not in bajtok:
            raise RuntimeError("a generált JPEG nem tartalmazza a várt EXIF-dátumot")
        foto.write_bytes(bajtok.replace(regi, b"2025:05:06 07:08:09"))
        os.utime(foto, ns=(1_700_000_018_000_000_000, 1_700_000_018_000_000_000))
        sync_tree(kapcsolat, root, incremental=True)
        eredmeny = kapcsolat.execute(
            "SELECT f.path, p.name, "
            + ", ".join(f"p.{oszlop}" for oszlop in OSZLOPOK)
            + " FROM photos AS p JOIN folders AS f ON f.id = p.folder_id"
            + " WHERE p.name = 'changed.jpg'"
        ).fetchone()
        if eredmeny is None:
            raise RuntimeError("az inkrementális mérés után hiányzik a changed.jpg")
        ertekek = dict(eredmeny)
        relative = (Path(ertekek["path"]) / ertekek["name"]).relative_to(root)
        return _sor(ertekek, relative) + "\n"


def _kiegeszito_meres(root: Path, adatbazis: Path, mintak: Path) -> tuple[str, str]:
    _kiegeszito_minta_epitese(root, mintak)
    teljes = _meres(root, adatbazis)
    valtozas = _meres_valtozas_utan(root, adatbazis.with_name("incremental.sqlite"))
    return teljes, valtozas


def main() -> None:
    kiegeszito = "--kiegeszito" in sys.argv[1:]
    ideiglenes_gyoker = GYOKER / ".tmp"
    ideiglenes_gyoker.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="pr-index-225-", dir=ideiglenes_gyoker) as ideiglenes:
        ideiglenes_ut = Path(ideiglenes)
        root = ideiglenes_ut / "library"
        root.mkdir()
        mintak = ideiglenes_ut / "mintak"
        generate_samples(mintak)
        if kiegeszito:
            teljes, valtozas = _kiegeszito_meres(
                root, ideiglenes_ut / "picasapy.sqlite", mintak
            )
        else:
            _minta_epitese(root, mintak)
            meres = _meres(root, ideiglenes_ut / "picasapy.sqlite")
    if kiegeszito:
        print('const PICASAPY_225_KIEGESZITO_ORACLE: &str = r###"' + teljes + '"###;')
        print('const PICASAPY_225_INCREMENTAL_ORACLE: &str = r###"' + valtozas + '"###;')
    else:
        print('const PICASAPY_225_ORACLE: &str = r###"' + meres + '"###;')


if __name__ == "__main__":
    main()
