"""A #1086 mappasoron kívüli helyi menük PicasaPy-képei (kép a rácsban, kép a nézőben, tálca).

Két almenüt (`contextMenuAddToAlbum`, `viewerMenuAddToAlbum`) és három gyökérmenüt
(`photoContextMenu`, `viewerContextMenu`, `trayContextMenu`) ment az 1000x680-as magyar
PicasaPy offscreen futtatásból (`Open Sans` betűvel).

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software python3 -B \\
        crates/pr-app/tests/helyimenu_szoveg_kep_picasapy_1086.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-helyimenuk-1086 \\
        --kimenet crates/pr-app/referencia/picasapy-helyimenuk-1086
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

_ELTARTOTT: list = []


def _varj(qt_app, feltetel, nev: str, timeout: float = 15.0):
    hatarido = time.monotonic() + timeout
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        ertek = feltetel()
        if ertek:
            return ertek
        time.sleep(0.02)
    raise RuntimeError(f"időtúllépés: {nev}")


def _submenu_sor(menu, submenu):
    cim = submenu.property("title")
    pending = [menu.property("contentItem")]
    while pending:
        elem = pending.pop()
        if elem is None:
            continue
        if (
            "MenuItem" in elem.metaObject().className()
            and elem.property("text") == cim
            and not elem.objectName()
        ):
            return elem
        pending.extend(elem.childItems())
    raise RuntimeError(f"hiányzó almenüsor: {cim!r}")


def _ment_panelt(qt_app, ablak, panel_obj, kimenet: Path, nev: str, kulon_ablak: bool) -> None:
    from PySide6.QtCore import QPointF

    bg = panel_obj.property("background")
    win = bg.window() if kulon_ablak else ablak
    _ELTARTOTT.append(win)
    sarok = bg.mapToScene(QPointF(0, 0))
    x, y = round(sarok.x()), round(sarok.y())
    w, h = round(bg.width()), round(bg.height())
    kep = racs._var_allando_kepre(qt_app, win)
    ut = kimenet / nev
    kep.copy(x, y, w, h).save(str(ut))
    print(f"MENU_IMAGE {nev} {w}x{h} at ({x},{y})")


def _elokeszit(picasapy: Path, munka: Path):
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    _ELTARTOTT.append(ablak)
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
        for _ in range(20):
            qt_app.processEvents()
            time.sleep(0.02)
    return app_mod, state, qt_app, ablak


def _leallit(app_mod, state) -> None:
    state.controller.shutdown()
    state.screen_capture_controller.shutdown()
    state.edit_controller.cancelPendingPreview()
    state.edit_controller.waitForBackgroundWorkers(2.0)
    app_mod._shutdown_application_qml(state, 0)


def _kepek_talca(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import QObject, QPointF, Qt
    from PySide6.QtTest import QTest

    app_mod, state, qt_app, ablak = _elokeszit(picasapy, munka)
    try:
        ablak.setProperty("selectedIndexes", [0])
        for _ in range(10):
            qt_app.processEvents()
            time.sleep(0.02)
        tbar = ablak.findChild(QObject, "trayMainBar")
        if tbar is None:
            raise RuntimeError("hiányzik a trayMainBar")
        pont = tbar.mapToScene(QPointF(200, 40)).toPoint()
        QTest.mouseClick(ablak, Qt.MouseButton.RightButton, Qt.KeyboardModifier.NoModifier, pont)
        tmenu = _varj(qt_app, lambda: ablak.findChild(QObject, "trayContextMenu"), "trayContextMenu")
        _varj(qt_app, lambda: tmenu.property("opened"), "trayContextMenu nyitva")
        _ment_panelt(qt_app, ablak, tmenu, kimenet, "tray-root.png", False)
    finally:
        _leallit(app_mod, state)


def _kepek_racs(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import Q_ARG, QMetaObject, QObject, QPointF, Qt
    from PySide6.QtTest import QTest

    app_mod, state, qt_app, ablak = _elokeszit(picasapy, munka)
    try:
        if not QMetaObject.invokeMethod(
            ablak,
            "openPhotoContextMenu",
            Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", 0),
            Q_ARG("QVariant", ablak.contentItem()),
            Q_ARG("QVariant", 310),
            Q_ARG("QVariant", 100),
        ):
            raise RuntimeError("a photoContextMenu nem nyitható meg")
        pmenu = _varj(qt_app, lambda: ablak.findChild(QObject, "photoContextMenu"), "photoContextMenu")
        _varj(qt_app, lambda: pmenu.property("opened"), "photoContextMenu nyitva")
        _ment_panelt(qt_app, ablak, pmenu, kimenet, "photo-root.png", True)

        add_sub = ablak.findChild(QObject, "contextMenuAddToAlbum")
        if add_sub is None:
            raise RuntimeError("hiányzik a contextMenuAddToAlbum")
        sor = _submenu_sor(pmenu, add_sub)
        pt = sor.mapToScene(QPointF(sor.width() / 2, sor.height() / 2)).toPoint()
        win = sor.window()
        _ELTARTOTT.append(win)
        QTest.mouseClick(win, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pt)
        _varj(qt_app, lambda: add_sub.property("opened"), "contextMenuAddToAlbum nyitva")
        _ment_panelt(qt_app, ablak, add_sub, kimenet, "photo-add-to-album.png", True)
        pmenu.close()
    finally:
        _leallit(app_mod, state)


def _kepek_nezo(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import Q_ARG, QMetaObject, QObject, QPointF, Qt
    from PySide6.QtTest import QTest

    app_mod, state, qt_app, ablak = _elokeszit(picasapy, munka)
    try:
        if not QMetaObject.invokeMethod(
            ablak,
            "openPhotoViewer",
            Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", 0),
        ):
            raise RuntimeError("a néző nem nyitható meg")
        _varj(qt_app, lambda: ablak.property("viewerOpen") is True, "néző nyitva")
        viewer = ablak.findChild(QObject, "photoViewer")
        for _ in range(30):
            qt_app.processEvents()
            time.sleep(0.02)
        if not QMetaObject.invokeMethod(
            viewer,
            "openContextMenu",
            Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", 400),
            Q_ARG("QVariant", 50),
        ):
            raise RuntimeError("a viewerContextMenu nem nyitható meg")
        vmenu = _varj(qt_app, lambda: ablak.findChild(QObject, "viewerContextMenu"), "viewerContextMenu")
        _varj(qt_app, lambda: vmenu.property("opened"), "viewerContextMenu nyitva")
        _ment_panelt(qt_app, ablak, vmenu, kimenet, "viewer-root.png", False)

        vadd_sub = ablak.findChild(QObject, "viewerMenuAddToAlbum")
        if vadd_sub is None:
            raise RuntimeError("hiányzik a viewerMenuAddToAlbum")
        sor = _submenu_sor(vmenu, vadd_sub)
        pt = sor.mapToScene(QPointF(sor.width() / 2, sor.height() / 2)).toPoint()
        QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pt)
        _varj(qt_app, lambda: vadd_sub.property("opened"), "viewerMenuAddToAlbum nyitva")
        _ment_panelt(qt_app, ablak, vadd_sub, kimenet, "viewer-add-to-album.png", False)
        vmenu.close()
    finally:
        _leallit(app_mod, state)


def main() -> None:
    alap_ut = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT") or Path.home() / ".local/share/picarust-merce/picasapy"),
    )
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=alap_ut / "referencia" / "picasapy-helyimenuk-1086",
    )
    parser.add_argument("--resz", choices=("talca", "racs", "nezo"), default=None)
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    kimenet = args.kimenet.resolve()
    kimenet.mkdir(parents=True, exist_ok=True)
    if args.resz == "talca":
        _kepek_talca(picasapy, munka, kimenet)
    elif args.resz == "racs":
        _kepek_racs(picasapy, munka, kimenet)
    elif args.resz == "nezo":
        _kepek_nezo(picasapy, munka, kimenet)
    else:
        for resz in ("talca", "racs", "nezo"):
            subprocess.run(
                [
                    sys.executable,
                    "-B",
                    __file__,
                    "--picasapy",
                    str(picasapy),
                    "--munka",
                    str(munka / resz),
                    "--kimenet",
                    str(kimenet),
                    "--resz",
                    resz,
                ],
                check=True,
            )


if __name__ == "__main__":
    main()
