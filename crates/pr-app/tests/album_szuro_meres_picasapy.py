#!/usr/bin/env python3
"""Album sorára kattintás hatása a szűrő gombokra a PicasaPy-ban (#687).

A mérés parancsa a PicasaPy saját `.venv`-jével:

    PICASAPY_ROOT=/ut/a/PicasaPy QT_QPA_PLATFORM=offscreen \\
        /ut/a/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/album_szuro_meres_picasapy.py

Az albumsor kattintása a QML-ben az `openAlbum` útja: a `clearSearch` csak a
keresőmezőt üríti (a mező `onTextEdited` jelzése programozott ürítés esetén nem
sül el), a kijelölés törlődik, majd a vezérlő `showAlbum` hívása nyitja az
albumot. A szkript ezt a QML-szöveget ellenőrzi, a vezérlő oldalát pedig a
valódi `AppController`-en méri: minden gomb önállóan és keresés mellé kötve
is bekapcsol, utána album nyílik, és a gomb állapota a `buttonFilterName`
értékéből olvasható, ahogy a `ToolbarFilterControls.qml` is olvassa.
A PicasaPy munkafájába nem ír, a mintaképtár ideiglenes mappába kerül.
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

GOMBOK = (
    ("starred", "showStarred"),
    ("faces", "showFacesOnly"),
    ("videos", "showVideosOnly"),
)
ARC = "faces=rect64(3f845bcb59418507),1111111111111111"


def _ellenoriz_qml(gyoker: Path) -> None:
    qml = gyoker / "src/picasapy/app/qml"
    main = (qml / "Main.qml").read_text(encoding="utf-8")
    sav = (qml / "PicasaPy/MainToolbar.qml").read_text(encoding="utf-8")
    for reszlet in (
        "toolbar.clearSearch()",
        "clearSelection()",
        "controller.showAlbum(token)",
    ):
        if reszlet not in main:
            raise RuntimeError(f"Az openAlbum útja megváltozott: {reszlet}")
    if "function clearSearch() {\n        searchField.clear()\n    }" not in sav:
        raise RuntimeError("A keresés törlése már nem csak a mezőt üríti")
    if "onTextEdited: toolbar.searchEdited(text)" not in sav:
        raise RuntimeError("A keresőmező jelzése megváltozott")


def _keptarat_ir(keptar: Path) -> None:
    from PIL import Image

    mappa = keptar / "alma"
    mappa.mkdir(parents=True)
    for nev in ("a.jpg", "b.jpg"):
        Image.new("RGB", (320, 240), (90, 120, 150)).save(mappa / nev, "JPEG")
    (mappa / "c.mp4").write_bytes(b"video")
    (mappa / ".picasa.ini").write_text(
        "[.album:nyar]\nname=Nyár\ntoken=nyar\n"
        "[a.jpg]\nstar=yes\ncaption=zqkeres\nalbums=nyar\n"
        f"[b.jpg]\ncaption=zqkeres\n{ARC}\n",
        encoding="utf-8",
    )


def _mer(gyoker: Path, ideiglenes: Path) -> list[str]:
    sys.path.insert(0, str(gyoker / "src"))
    from PySide6.QtCore import QCoreApplication, QSettings, QThreadPool
    from PySide6.QtGui import QGuiApplication

    from picasapy.app.controller import AppController
    from picasapy.app.thumbnail_provider import ThumbnailProvider
    from picasapy.app.worker_thread import wait_for_all_background_workers
    from picasapy.index import open_index, sync_tree
    from picasapy.thumbs import ThumbnailCache

    alkalmazas = QGuiApplication.instance() or QGuiApplication([])
    keptar = ideiglenes / "keptar"
    _keptarat_ir(keptar)
    adatbazis = ideiglenes / "index.db"
    with open_index(adatbazis) as kapcsolat:
        sync_tree(kapcsolat, keptar)

    sorok = []
    elok = []
    for gomb, hivas in GOMBOK:
        for keresessel in (False, True):
            nev = f"{gomb}-{'keresessel' if keresessel else 'onallo'}"
            szolgaltato = ThumbnailProvider(
                ThumbnailCache(ideiglenes / "belyeg", size=32)
            )
            beallitas = QSettings(
                str(ideiglenes / f"{nev}.ini"), QSettings.Format.IniFormat
            )
            vezerlo = AppController(
                adatbazis, (str(keptar),), szolgaltato, settings=beallitas
            )
            vezerlo.selectFolder(str(keptar / "alma"))
            if keresessel:
                vezerlo.search("zqkeres")
            getattr(vezerlo, hivas)()
            QCoreApplication.processEvents()
            elotte = vezerlo.buttonFilterName
            # az openAlbum vezérlői lépése; a mező ürítése nem hív keresést
            vezerlo.showAlbum("nyar")
            QCoreApplication.processEvents()
            sorok.append(
                f"{nev}: gomb elotte={elotte} utana={vezerlo.buttonFilterName!r} "
                f"nezet={vezerlo.viewModeName} kereso={vezerlo.searchQuery!r}"
            )
            if elotte != gomb or vezerlo.buttonFilterName != "":
                raise RuntimeError(f"A mérés eltér a várttól: {sorok[-1]}")
            elok.append((vezerlo, szolgaltato))
    wait_for_all_background_workers()
    QThreadPool.globalInstance().waitForDone()
    QCoreApplication.processEvents()
    del alkalmazas
    return sorok


def main() -> int:
    gyoker_ertek = os.environ.get("PICASAPY_ROOT")
    if not gyoker_ertek:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    gyoker = Path(gyoker_ertek).resolve()
    _ellenoriz_qml(gyoker)
    commit = subprocess.run(
        ["git", "--no-optional-locks", "-C", str(gyoker), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    with tempfile.TemporaryDirectory(prefix="picarust-album-szuro-") as mappa:
        ideiglenes = Path(mappa)
        for valtozo in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
            os.environ[valtozo] = str(ideiglenes / valtozo.lower())
        os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
        sorok = _mer(gyoker, ideiglenes)
    print(f"PicasaPy commit: {commit}")
    print("\n".join(sorok))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
