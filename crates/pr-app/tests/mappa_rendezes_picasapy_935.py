"""A #935 mappa-rendezési menüpontok mért PicasaPy-kimenete.

Futtatás a PicaRust repó gyökeréből a PicasaPy virtuális környezetével:
`QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software <PicasaPy>/.venv/bin/python
crates/pr-app/tests/mappa_rendezes_picasapy_935.py --picasapy <PicasaPy>
--munka .tmp/935-picasapy`. Ha a mért PicasaPy-példányban nincs `tests/`
könyvtár, a `--tesztek` adja a `support/jpeg_factory.py` helyét.

A menüpontok sorrendje mellett méri az EXIF-dátum nélküli kép helyét, a
keresési és az albumnézetből indított rendezést, valamint a rendezéskor nem
olvasható, az eltűnt és a linkelt képet.
"""

from __future__ import annotations

import argparse
import json
import os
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

# (név, EXIF-dátum, fájlidő Unix-másodpercben): a dátum nélküli kép fájlideje a két
# EXIF-dátum közé esik bármely időzónában, a többié szándékosan fordított.
_DATUM_MINTA = (
    ("a.jpg", "2024:01:01 10:00:00", 1_577_880_000),
    ("b.jpg", "2023:01:01 10:00:00", 1_735_732_800),
    ("c.jpg", None, 1_686_830_400),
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


def _kiir(meres: str, **adat) -> None:
    print(json.dumps({"meres": meres, **adat}, ensure_ascii=False))


def _nevek(controller, mappa: Path | None = None) -> list[str]:
    return [
        photo.name
        for photo in controller.photos.photos
        if mappa is None or photo.folder_path == str(mappa)
    ]


def _nezet_mintak(gyoker: Path, make_jpeg) -> None:
    for mappa, nevek in (
        ("keres", ("kep1.jpg", "kep2.jpg", "masik.jpg", "kep3.jpg")),
        ("album", ("p1.jpg", "p2.jpg", "p3.jpg", "p4.jpg")),
        ("hibas", ("o1.jpg", "o2.jpg", "o3.jpg")),
    ):
        (gyoker / mappa).mkdir(parents=True)
        for sorszam, nev in enumerate(nevek):
            kep = make_jpeg(
                gyoker / mappa / nev,
                size=(320, 240),
                taken_at=f"2024:01:0{sorszam + 1} 10:00:00",
            )
            os.utime(kep, ns=(1_700_000_000_000_000_000,) * 2)
    cel = make_jpeg(gyoker.parent / "link-celja.jpg", size=(320, 240))
    (gyoker / "hibas" / "o4.jpg").symlink_to(cel)


def _datum_meres(controller, gyoker: Path) -> None:
    mappa = gyoker / "datum"
    controller.selectFolder(str(mappa))
    controller.sortFolderBy(str(mappa), "date")
    _kiir("exif_nelkuli_datum", ini=_ini_sorrend(mappa / ".picasa.ini"))


def _kereses_meres(controller, gyoker: Path) -> None:
    mappa = gyoker / "keres"
    controller.selectFolder(str(mappa))
    controller.search("kep")
    elotte = _nevek(controller)
    aktiv = Path(controller.currentFolder).name
    eredmeny = controller.sortFolderBy(str(mappa), "reverse")
    _kiir(
        "keresesbol",
        aktiv_mappa=aktiv,
        ok=eredmeny,
        racs_elotte=elotte,
        racs_utana=_nevek(controller),
        ini=_ini_sorrend(mappa / ".picasa.ini"),
    )
    controller.clearFilter()


def _nezet_sorrend_mintak(gyoker: Path, make_jpeg) -> None:
    """Kis- és nagybetűs, ékezetes és `priority=` helyes mappák a nézetsorrendhez."""
    for mappa, nevek, helyek in (
        ("betus", ("a_uj.jpg", "B_uj.jpg", "c_uj.jpg", "Z_uj.jpg", "á_uj.jpg"), {}),
        (
            "helyes",
            ("a_uj.jpg", "B_uj.jpg", "c_uj.jpg"),
            {"c_uj.jpg": 1.0, "a_uj.jpg": 2.0, "B_uj.jpg": 3.0},
        ),
        ("reszben", ("a_uj.jpg", "B_uj.jpg", "z_uj.jpg"), {"z_uj.jpg": 1.0}),
    ):
        (gyoker / mappa).mkdir(parents=True)
        for nev in nevek:
            make_jpeg(
                gyoker / mappa / nev,
                size=(320, 240),
                taken_at="2024:01:01 10:00:00",
            )
        if helyek:
            _prioritas_kiirasa(gyoker / mappa / ".picasa.ini", helyek)


def _mappankent(controller) -> list[list[str]]:
    """A rács képei mappafutamonként: [mappanév, képnevek...]."""
    futamok: list[list[str]] = []
    for photo in controller.photos.photos:
        mappa = Path(photo.folder_path).name
        if not futamok or futamok[-1][0] != mappa:
            futamok.append([mappa])
        futamok[-1].append(photo.name)
    return futamok


def _nezet_sorrend_meres(controller, gyoker: Path) -> None:
    mappak = ("betus", "helyes", "reszben")
    for mappa in mappak:
        controller.selectFolder(str(gyoker / mappa))
        _kiir("mappanezet", mappa=mappa, racs=_nevek(controller, gyoker / mappa))
    controller.search("_uj")
    _kiir("kereses_sorrend", racs=_mappankent(controller))
    for mappa in mappak:
        controller.sortFolderBy(str(gyoker / mappa), "reverse")
    _kiir("kereses_rendezes_utan", racs=_mappankent(controller))
    controller.clearFilter()
    for mappa in mappak:
        controller.selectFolder(str(gyoker / mappa))
        _kiir("mappanezet_utana", mappa=mappa, racs=_nevek(controller, gyoker / mappa))


def _album_meres(controller, gyoker: Path) -> None:
    mappa = gyoker / "album"
    controller.selectFolder(str(mappa))
    sorok = [
        sor
        for sor, photo in enumerate(controller.photos.photos)
        if photo.folder_path == str(mappa) and photo.name != "p2.jpg"
    ]
    token = controller.createAlbum("proba", sorok)
    controller.showAlbum(token)
    elotte = _nevek(controller)
    aktiv = Path(controller.currentFolder).name
    eredmeny = controller.sortFolderBy(str(mappa), "reverse")
    utana = _nevek(controller)
    controller.showAlbum(token)
    _kiir(
        "albumnezetbol",
        aktiv_mappa=aktiv,
        ok=eredmeny,
        racs_elotte=elotte,
        racs_utana=utana,
        ujranyitva=_nevek(controller),
        ini=_ini_sorrend(mappa / ".picasa.ini"),
    )
    controller.clearFilter()


def _hibas_kep_meres(controller, gyoker: Path) -> None:
    mappa = gyoker / "hibas"
    controller.selectFolder(str(mappa))
    elotte = _nevek(controller, mappa)
    zart, eltunt = mappa / "o2.jpg", mappa / "o3.jpg"
    felre = gyoker.parent / "o3-felre.jpg"
    zart.chmod(0o000)
    eltunt.rename(felre)
    try:
        eredmeny = controller.sortFolderBy(str(mappa), "reverse")
        _kiir(
            "nem_olvashato_eltunt_es_linkelt",
            ok=eredmeny,
            racs_elotte=elotte,
            racs_utana=_nevek(controller, mappa),
            ini=_ini_sorrend(mappa / ".picasa.ini"),
        )
    finally:
        zart.chmod(0o644)
        felre.rename(eltunt)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--tesztek", type=Path)
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    shutil.rmtree(munka, ignore_errors=True)
    munka.mkdir(parents=True)
    sys.path.insert(0, str(picasapy / "src"))
    sys.path.append(str((args.tesztek or picasapy / "tests").expanduser().resolve()))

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
        os.utime(kep, ns=(ido * 1_000_000_000, ido * 1_000_000_000))
    for nev in ("a2.jpg", "a10.jpg"):
        kep = make_jpeg(
            szamok / nev,
            size=(8, 6),
            taken_at="2024:01:01 10:00:00",
        )
        os.utime(kep, ns=(1_700_000_000_000_000_000,) * 2)
    (gyoker / "datum").mkdir()
    for nev, datum, ido in _DATUM_MINTA:
        kep = make_jpeg(gyoker / "datum" / nev, size=(320, 240), taken_at=datum)
        os.utime(kep, ns=(ido * 1_000_000_000,) * 2)
    _nezet_mintak(gyoker, make_jpeg)
    _nezet_sorrend_mintak(gyoker, make_jpeg)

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
    _datum_meres(controller, gyoker)
    _kereses_meres(controller, gyoker)
    _album_meres(controller, gyoker)
    _hibas_kep_meres(controller, gyoker)
    _nezet_sorrend_meres(controller, gyoker)


if __name__ == "__main__":
    main()
