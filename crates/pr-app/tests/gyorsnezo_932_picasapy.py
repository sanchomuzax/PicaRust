"""A PicasaPy #932 gyorsnézőjének offscreen, magyar felületű referenciaképe.

A PicasaPy saját indulási lépéseit futtatja a megadott képekkel (a fájlból
indított gyorsnéző útja), majd 800x800-as ablakból menti a képet, és kiírja a
gyorsnéző gombjainak helyét (`GOMB <név> <x> <y> <szélesség> <magasság>`).

Használat:
    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/gyorsnezo_932_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/932-picasapy \
        --kimenet crates/pr-app/referencia/picasapy-gyorsnezo-932
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True

GOMBOK = (
    "viewerQuickZoomInButton",
    "viewerQuickZoomOutButton",
    "viewerQuickZoomActualButton",
    "viewerQuickLaunchPicasaButton",
    "viewerQuickPrevButton",
    "viewerQuickPlayButton",
    "viewerQuickNextButton",
    "viewerQuickUploadButton",
    "viewerQuickRotateLeftButton",
    "viewerQuickRotateRightButton",
    "viewerQuickStarButton",
    "viewerQuickMoreOptionsButton",
)
MERET = (800, 800)


def _varj(app, leiras: str, feltetel, ido: float = 12.0) -> None:
    hatarido = time.monotonic() + ido
    while time.monotonic() < hatarido:
        app.processEvents()
        if feltetel():
            return
        time.sleep(0.01)
    raise RuntimeError(f"ido alatt nem allt elo: {leiras}")


def _pumpal(app, masodperc: float) -> None:
    hatarido = time.monotonic() + masodperc
    while time.monotonic() < hatarido:
        app.processEvents()
        time.sleep(0.01)


def _indit(munka: Path, minta: Path):
    for kulcs, konyvtar in (
        ("HOME", "home"),
        ("XDG_CONFIG_HOME", "xdg_config"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
    ):
        os.environ[kulcs] = str(munka / konyvtar)
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    keptar = munka / "keptar"
    keptar.mkdir(parents=True, exist_ok=True)
    kepek = []
    for sorszam in range(3):
        kep = keptar / f"minta_{sorszam}.jpg"
        shutil.copyfile(minta, kep)
        kepek.append(kep)
    (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
    (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
        f"{keptar}\n", encoding="utf-8"
    )

    from PySide6.QtCore import QSettings, Qt
    from PySide6.QtGui import QGuiApplication
    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy"])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar forditas nem toltheto be")
    beallitas = QSettings("PicasaPy", "PicasaPy")
    for kulcs, ertek in (("general/language", "hu"), ("general/language_asked", True)):
        beallitas.setValue(kulcs, ertek)
    beallitas.sync()

    argv = ["picasapy", *map(str, kepek)]
    elso = _startup_step_read_arguments(argv, None)
    timeline, argv = _indulasi_idovonal(elso.argv)
    inditas = parse_launch_arguments(argv)
    state = app_mod._startup_step_prepare_state(
        elso, argv, timeline, inditas, ["picasapy"]
    )
    state.app = qt_app
    state.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(
        state, bootstrap_storage=lambda: app_mod._bootstrap_storage()
    )
    state.startup_status.finish()
    state.roots = (str(keptar),)
    app_mod._startup_step_prepare_index_and_main_controller(state)
    if not state.quick_view_started:
        raise RuntimeError("a gyorsnezo nem indult el")
    app_mod._startup_step_create_edit_and_file_controllers(state)
    app_mod._startup_step_create_library_controllers(state)
    app_mod._startup_step_create_qml_engine(state)
    app_mod._startup_step_register_qml_context(state)
    if app_mod._startup_step_load_qml(state) is not None:
        raise RuntimeError("a Main.qml betoltese sikertelen")
    return qt_app, state, state.engine.rootObjects()[0]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-gyorsnezo-932",
    )
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    kimenet = args.kimenet.resolve()
    minta = (
        Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-nezo-627"
        / "minta.jpg"
    )
    munka.mkdir(parents=True, exist_ok=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    os.environ["PICASAPY_ROOT"] = str(picasapy)
    sys.path.insert(0, str(picasapy / "src"))

    qt_app, _state, ablak = _indit(munka, minta)

    from PySide6.QtCore import QObject, QPointF

    ablak.resize(*MERET)
    ablak.show()
    ablak.startQuickViewer()
    nezo = ablak.findChild(QObject, "photoViewer")
    nezo.setProperty("currentIndex", 0)
    kep = ablak.findChild(QObject, "viewerImage")
    _varj(
        qt_app,
        "a kep betoltodik",
        lambda: nezo.property("visible") is True and kep.property("implicitWidth") > 0,
    )
    # a gyorsnéző teljes képernyőre kapcsol; a mérés ablakmérete rögzített
    ablak.showNormal()
    ablak.resize(*MERET)
    _pumpal(qt_app, 1.0)

    eszkoztar = ablak.findChild(QObject, "viewerQuickToolbar")
    for nev in GOMBOK:
        gomb = ablak.findChild(QObject, nev)
        if gomb is None:
            raise RuntimeError(f"hianyzik a QML elem: {nev}")
        sarok = gomb.mapToItem(eszkoztar, QPointF(0, 0))
        print(
            "GOMB",
            nev,
            round(sarok.x()),
            round(sarok.y()),
            round(float(gomb.property("width"))),
            round(float(gomb.property("height"))),
        )
    cel = kimenet / "gyorsnezo.png"
    if not ablak.grabWindow().save(str(cel), "PNG"):
        raise RuntimeError("a kep nem mentheto")
    print(f"KEP {cel.name} {ablak.width()}x{ablak.height()}")
    sys.stdout.flush()
    # a háttérszálak leállítása nélkül a processz nem lép ki
    os._exit(0)


if __name__ == "__main__":
    raise SystemExit(main())
