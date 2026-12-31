"""A #1115 Albumok szakaszának PicasaPy-mérése keresés közben.

Magyar főablak 1000x680-ban (`Open Sans`), a `kereses_felulet_tesztek.rs` mintaképtárával
és két saját albummal (`Tenger képek` és `Másik`), valamint friss csillagos képpel.
Kimenet: `crates/pr-app/referencia/picasapy-keresesi-opciok/1000/picasapy-albumok-kereses-1115.png`
és `meres-albumok-1115.txt`.
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse
import shutil
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402


def _keptar_albumokkal(keptar: Path, _picasapy: Path) -> None:
    from PIL import Image

    csalad = keptar / "csalad"
    nyaralas = keptar / "nyaralas"
    csalad.mkdir(parents=True, exist_ok=True)
    nyaralas.mkdir(parents=True, exist_ok=True)
    for rel in (
        "csalad/kutya.png",
        "csalad/tenger-este.png",
        "csalad/Árvíz.png",
        "nyaralas/Tenger-reggel.png",
        "nyaralas/hegy.png",
    ):
        Image.new("RGB", (320, 240), (40, 90, 160)).save(keptar / rel, "PNG")
    (nyaralas / ".picasa.ini").write_text(
        "[.album:alb-tenger]\r\n"
        "name=Tenger album\r\n"
        "token=alb-tenger\r\n"
        "[.album:alb-masik]\r\n"
        "name=Másik album\r\n"
        "token=alb-masik\r\n"
        "[Tenger-reggel.png]\r\n"
        "star=yes\r\n"
        "albums=alb-tenger\r\n"
        "[hegy.png]\r\n"
        "star=yes\r\n"
        "albums=alb-masik\r\n",
        encoding="utf-8",
    )


def _var(qt_app, db: int = 20) -> None:
    for _ in range(db):
        qt_app.processEvents()
        time.sleep(0.02)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True, exist_ok=True)
    racs.keptar_keszit = _keptar_albumokkal

    import athelyezes_kep_picasapy as ath
    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    qt_app, state, ablak, _keptar = ath._indit(picasapy, munka)
    controller = state.controller
    sorok: list[str] = []

    def allapot(cimke: str) -> None:
        header = ablak.findChild(QObject, "albumsHeader")
        search_row = ablak.findChild(QObject, "searchResultsAlbumRow")
        recent_row = ablak.findChild(QObject, "recentlyUpdatedItem")
        starred_row = ablak.findChild(QObject, "starredItem")
        tenger_row = ablak.findChild(QObject, "albumItem_alb-tenger")
        masik_row = ablak.findChild(QObject, "albumItem_alb-masik")
        sorok.append(
            f"{cimke}: searchActive={controller.searchActive} resultCount={controller.searchResultCount} "
            f"header={header.property('text') if header else None!r} "
            f"searchRowVis={search_row.isVisible() if search_row else None} "
            f"recentVis={recent_row.isVisible() if recent_row else None} "
            f"starredVis={starred_row.isVisible() if starred_row else None} "
            f"tengerVis={tenger_row.isVisible() if tenger_row else None} "
            f"masikVis={masik_row.isVisible() if masik_row else None}"
        )

    allapot("indulas")

    controller.search("tenger")
    _var(qt_app, 30)
    allapot("kereses_tenger")

    search_row = ablak.findChild(QObject, "searchResultsAlbumRow")
    tenger_row = ablak.findChild(QObject, "albumItem_alb-tenger")
    if search_row:
        p = search_row.mapToScene(QPointF(0, 0))
        sorok.append(f"searchRowGeo x={p.x():.0f} y={p.y():.0f} w={search_row.width():.0f} h={search_row.height():.0f}")
    if tenger_row:
        p = tenger_row.mapToScene(QPointF(0, 0))
        sorok.append(f"tengerRowGeo x={p.x():.0f} y={p.y():.0f} w={tenger_row.width():.0f} h={tenger_row.height():.0f}")

    # Hover a talalati soron es kepmentes
    if search_row:
        pt = search_row.mapToScene(QPointF(80, 11)).toPoint()
        QTest.mouseMove(ablak, pt)
        _var(qt_app, 10)
        kep = ablak.grabWindow()
        kp = kep.pixelColor(200, int(pt.y()))
        sorok.append(f"searchRowHoverRGB={(kp.red(), kp.green(), kp.blue())}")
        QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pt)
        _var(qt_app, 10)
        sorok.append(f"searchRowClick_searchActive={controller.searchActive}_album={controller.currentAlbumToken!r}")

    QTest.mouseMove(ablak, QPoint(5, 400))
    _var(qt_app, 20)
    out_1000 = kimenet / "1000"
    out_1000.mkdir(parents=True, exist_ok=True)
    ablak.grabWindow().save(str(out_1000 / "picasapy-albumok-kereses-1115.png"))

    # Ugyanez nulla foto-talalattal, de egyezo sajat albummal ("másik")
    controller.search("másik")
    _var(qt_app, 25)
    allapot("kereses_masik_0_foto")

    # Kattintas a sajat albumra keresés közben
    masik_row = ablak.findChild(QObject, "albumItem_alb-masik")
    if masik_row and masik_row.isVisible():
        pt = masik_row.mapToScene(QPointF(80, 11)).toPoint()
        QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pt)
        _var(qt_app, 20)
        sorok.append(
            f"masikClick: searchActive={controller.searchActive} album={controller.currentAlbumToken!r} "
            f"photos={controller.photos.rowCount()}"
        )

    szoveg = "\n".join(sorok) + "\n"
    (kimenet / "meres-albumok-1115.txt").write_text(szoveg, encoding="utf-8")
    print(szoveg, flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", "~/.local/share/picarust-merce/picasapy")),
    )
    parser.add_argument("--munka", type=Path, default=Path(".tmp/picasapy-keres-album-1115"))
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path("crates/pr-app/referencia/picasapy-keresesi-opciok"),
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    os._exit(0)


if __name__ == "__main__":
    raise SystemExit(main())
