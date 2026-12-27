"""A #935 mappa-rendezési menüpontok mért PicasaPy-kimenete.

Futtatás a PicaRust repó gyökeréből a PicasaPy virtuális környezetével:
`QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software <PicasaPy>/.venv/bin/python
crates/pr-app/tests/mappa_rendezes_picasapy_935.py --picasapy <PicasaPy>
--munka .tmp/935-picasapy`.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
import time
from pathlib import Path


_MENU_PONTOK = (
    ("menuFolderSortByDate", "date"),
    ("menuFolderSortByName", "name"),
    ("menuFolderSortBySize", "size"),
    ("menuFolderSortReverse", "reverse"),
    ("folderMenuSortByName", "name"),
    ("folderMenuSortByDate", "date"),
    ("folderMenuSortBySize", "size"),
    ("folderMenuSortByColor", "color"),
    ("folderMenuSortByPriority", "priority"),
    ("folderMenuSortReverse", "reverse"),
)

_KEPEK = (
    ("á2.jpg", "2024:01:01 10:00:00", 8192),
    ("a10.jpg", "2024:01:01 10:00:00", 8192),
    ("A2.jpg", "2024:01:01 10:00:00", 8192),
    ("ő1.jpg", "2023:01:01 10:00:00", 4096),
    ("b.jpg", "2023:01:01 10:00:00", 4096),
)

_PRIORITAS = {
    "a10.jpg": 1.0,
    "á2.jpg": 2.0,
    "A2.jpg": 3.0,
    "b.jpg": 4.0,
    "ő1.jpg": 5.0,
}
_SZINEK = {
    "a10.jpg": 20,
    "á2.jpg": 70,
    "A2.jpg": 120,
    "b.jpg": 170,
    "ő1.jpg": 220,
}


def _prioritas_kiirasa(ut: Path, prioritasok: dict[str, float]) -> None:
    ut.write_text(
        "".join(f"[{nev}]\npriority={hely:.1f}\n" for nev, hely in prioritasok.items()),
        encoding="utf-8",
    )


def _ini_sorrend(ut: Path) -> list[str]:
    helyek = []
    szakasz = None
    for sor in ut.read_text(encoding="utf-8").splitlines():
        if sor.startswith("[") and sor.endswith("]"):
            szakasz = sor[1:-1]
        elif szakasz is not None and sor.startswith("priority="):
            helyek.append((float(sor.split("=", 1)[1]), szakasz))
    return [nev for _, nev in sorted(helyek)]


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    shutil.rmtree(munka, ignore_errors=True)
    munka.mkdir(parents=True)
    sys.path.insert(0, str(picasapy / "tests"))
    sys.path.insert(0, str(picasapy / "src"))

    from PySide6.QtCore import QSettings
    from PySide6.QtWidgets import QApplication
    from picasapy.app.controller import AppController
    from picasapy.app.thumbnail_provider import ThumbnailProvider
    from picasapy.index import open_index, photos_in_folder, sync_tree
    from picasapy.thumbs import ThumbnailCache
    from support.jpeg_factory import make_jpeg

    app = QApplication.instance() or QApplication(["picarust-935-meres"])
    gyoker = munka / "kepek"
    cel = gyoker / "cel"
    szamok = gyoker / "szamok"
    cel.mkdir(parents=True)
    szamok.mkdir(parents=True, exist_ok=True)
    for index, (nev, datum, meret) in enumerate(_KEPEK):
        kep = make_jpeg(
            cel / nev,
            size=(320, 240),
            taken_at=datum,
        )
        bajtok = kep.read_bytes()
        if len(bajtok) > meret:
            raise RuntimeError(f"a próbakép nagyobb a célméretnél: {nev}")
        kep.write_bytes(bajtok + bytes(meret - len(bajtok)))
        ido = 1_700_000_000 + index
        import os

        os.utime(kep, ns=(ido * 1_000_000_000, ido * 1_000_000_000))
    for nev in ("a2.jpg", "a10.jpg"):
        kep = make_jpeg(
            szamok / nev,
            size=(8, 6),
            taken_at="2024:01:01 10:00:00",
        )
        os.utime(kep, ns=(1_700_000_000_000_000_000,) * 2)

    adatbazis = munka / "index.db"
    with open_index(adatbazis) as conn:
        sync_tree(conn, gyoker)
    controller = AppController(
        adatbazis,
        (str(gyoker),),
        ThumbnailProvider(ThumbnailCache(munka / "thumbs", size=32)),
        settings=QSettings(str(munka / "settings.ini"), QSettings.Format.IniFormat),
        watched_file=munka / "WatchedFolders.txt",
    )
    controller._reload()
    controller.selectFolder(str(cel))
    # A főablak a háttérben tölti be a kezdeti feedet; a mérő közvetlenül a
    # vezérlő meglévő feed-összeállító útján veszi át ugyanazt a rekordlistát.
    with open_index(adatbazis) as conn:
        feed = controller._feed_records(conn)
        controller._show(feed)
    hatarido = time.monotonic() + 5.0
    while time.monotonic() < hatarido:
        app.processEvents()
        if sum(
            photo.folder_path == str(cel) for photo in controller.photos.photos
        ) == len(_KEPEK):
            break
        time.sleep(0.01)
    if sum(
        photo.folder_path == str(cel) for photo in controller.photos.photos
    ) != len(_KEPEK):
        raise RuntimeError("a PicasaPy képrács-feedje nem töltődött be időben")

    with open_index(adatbazis) as conn:
        records = photos_in_folder(conn, str(cel))
    print(
        json.dumps(
            {
                "meres_bemenet": [
                    {
                        "nev": record.name,
                        "datum": record.taken_at,
                        "meret": record.size,
                    }
                    for record in records
                ],
                "azonos_meretek": sorted(
                    size for size in {record.size for record in records}
                ),
            },
            ensure_ascii=False,
        )
    )
    controller._folder_photo_hues = lambda kepek: {
        (str(Path(record.folder_path) / record.name), record.mtime_ns, record.size): _SZINEK[
            record.name
        ]
        for record in kepek
        if record.name in _SZINEK
    }

    ini = cel / ".picasa.ini"
    for menu_pont, mod in _MENU_PONTOK:
        ini.unlink(missing_ok=True)
        if mod in ("priority", "reverse"):
            _prioritas_kiirasa(ini, _PRIORITAS)
        result = controller.sortFolderBy(str(cel), mod)
        app.processEvents()
        sor = _ini_sorrend(ini) if ini.is_file() else []
        racs = [
            photo.name
            for photo in controller.photos.photos
            if photo.folder_path == str(cel)
        ]
        if racs != sor:
            raise RuntimeError(f"a PicasaPy rács és ini eltér: {racs!r} != {sor!r}")
        print(
            json.dumps(
                {
                    "menu": menu_pont,
                    "mode": mod,
                    "ok": result,
                    "ini": sor,
                    "racs": racs,
                    "raw_ini": ini.read_text(encoding="utf-8") if ini.is_file() else "",
                },
                ensure_ascii=False,
            )
        )

    szamok_ini = szamok / ".picasa.ini"
    controller.sortFolderBy(str(szamok), "date")
    print(
        json.dumps(
            {"meres": "azonos_datum_a2_a10", "ini": _ini_sorrend(szamok_ini)},
            ensure_ascii=False,
        )
    )


if __name__ == "__main__":
    main()
