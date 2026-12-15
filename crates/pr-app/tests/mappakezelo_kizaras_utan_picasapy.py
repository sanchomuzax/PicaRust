"""A #488 oldalsáv PicasaPy-referenciaképének készítője.

A képtár felépítése a PicaRust regressziós próbáját követi: egy kizárt mappa
egy gyermekkel, valamint egy kizáratlan testvérmappa. A kizárás egy szimbolikus
link alakjában áll a scanlist.txt-ben. A főablak a PicasaPy saját offscreen
indításával készül, a beállításokat külön XDG-könyvtárba írja.

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python \
        crates/pr-app/tests/mappakezelo_kizaras_utan_picasapy.py \
        --picasapy ~/Documents/PicasaPy --munka .tmp/488-picasapy-munka \
        --kimenet crates/pr-app/referencia/mappakezelo-kizaras-utan-picasapy.png
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

SZELESSEG, MAGASSAG = 1000, 680


def _picasapy_src(picasapy: Path) -> Path:
    src = picasapy / "src"
    if (src / "picasapy").is_dir():
        return src
    if (picasapy / "picasapy").is_dir():
        return picasapy
    raise FileNotFoundError(f"Nem található a PicasaPy csomag itt: {picasapy}")


def _var_allando_kepre(alkalmazas, ablak):
    hatarido = time.monotonic() + 30.0
    elozo, egyezes = None, 0
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        time.sleep(0.05)
        kep = ablak.grabWindow()
        egyezes = egyezes + 1 if elozo is not None and kep == elozo else 0
        elozo = kep
        if egyezes >= 6:
            return kep
    raise TimeoutError("a PicasaPy főablak képe nem állt be")


def _keptar_keszit(keptar: Path, picasapy: Path) -> tuple[Path, Path]:
    from PIL import Image

    keptar.mkdir(parents=True, exist_ok=True)
    kizart = keptar / "kizarando"
    alfa = kizart / "alfa"
    marado = keptar / "megse-mappa"
    for mappa in (alfa, marado):
        mappa.mkdir(parents=True, exist_ok=True)
    kizart.mkdir(parents=True, exist_ok=True)
    for ut, szin in (
        (keptar / "pelda.jpg", (120, 90, 150)),
        (kizart / "kizarando.jpg", (40, 100, 160)),
        (alfa / "alfa.jpg", (170, 80, 60)),
        (marado / "marado.jpg", (60, 140, 90)),
    ):
        Image.new("RGB", (320, 240), szin).save(ut, "JPEG", quality=85)
        os.utime(ut, (1_700_000_000, 1_700_000_000))

    link = keptar.parent / "regi-kizaras-link"
    link.symlink_to(kizart, target_is_directory=True)
    return kizart, link


def kepet_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    src = _picasapy_src(picasapy)
    sys.path.insert(0, str(src))
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    os.environ["HOME"] = str(munka / "home")
    os.environ["XDG_DATA_HOME"] = str(munka / "xdg_data")
    os.environ["XDG_CACHE_HOME"] = str(munka / "xdg_cache")
    os.environ["XDG_CONFIG_HOME"] = str(munka / "xdg_config")
    for kulcs in ("HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME"):
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)

    keptar = munka / "keptar"
    _, link = _keptar_keszit(keptar, picasapy)
    config_dir = Path(os.environ["XDG_CONFIG_HOME"]) / "picasapy"
    config_dir.mkdir(parents=True, exist_ok=True)
    (config_dir / "WatchedFolders.txt").write_text(f"{keptar}\n", encoding="utf-8")

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.scanner.scanlist import write_scan_list
    from PySide6.QtCore import QSettings, Qt
    from PySide6.QtGui import QGuiApplication

    write_scan_list(config_dir / "scanlist.txt", (), (str(link),), ())
    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")

    settings = QSettings("PicasaPy", "PicasaPy")
    settings.setValue("general/language", "hu")
    settings.setValue("general/language_asked", True)
    settings.setValue("view/folderSort", "date")
    settings.setValue("view/folderSortReverse", "false")
    settings.setValue("view/folderTreeView", False)
    settings.setValue("view/thumbCaption", "none")
    settings.sync()

    argv = ["picasapy", str(keptar)]
    elso = _startup_step_read_arguments(argv, None)
    timeline, argv = _indulasi_idovonal(elso.argv)
    launch_arguments = parse_launch_arguments(argv)
    state = app_mod._startup_step_prepare_state(elso, argv, timeline, launch_arguments, argv)
    state.app = qt_app
    state.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(state, bootstrap_storage=lambda: app_mod._bootstrap_storage())
    state.startup_status.finish()
    state.roots = (str(keptar),)
    app_mod._startup_step_prepare_index_and_main_controller(state)
    app_mod._startup_step_create_edit_and_file_controllers(state)
    app_mod._startup_step_create_library_controllers(state)
    app_mod._startup_step_create_qml_engine(state)
    app_mod._startup_step_register_qml_context(state)
    if app_mod._startup_step_load_qml(state) is not None:
        raise RuntimeError("a Main.qml betöltése sikertelen")

    ablak = state.engine.rootObjects()[0]
    ablak.resize(SZELESSEG, MAGASSAG)
    ablak.show()
    kesz = [False]
    state.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    state.controller.start()
    hatarido = time.monotonic() + 30.0
    while not kesz[0] and time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.02)
    if not kesz[0]:
        raise TimeoutError("a PicasaPy képtár beolvasása nem fejeződött be")
    state.controller._reload()
    with open_index(state.data_dir / "index.db") as conn:
        utvonalak = {str(row[0]) for row in conn.execute("SELECT path FROM folders")}
    marado_ut = (keptar / "megse-mappa").as_posix()
    kizart_ut = (keptar / "kizarando").as_posix()
    gyoker_ut = keptar.as_posix()
    if gyoker_ut not in utvonalak:
        raise RuntimeError("a PicasaPy indexéből hiányzik a képtár gyökérmappája")
    if marado_ut not in utvonalak:
        raise RuntimeError("a PicasaPy indexéből hiányzik a kizáratlan testvérmappa")
    if kizart_ut in utvonalak:
        raise RuntimeError("a szimbolikus link kizárását a PicasaPy nem alkalmazta")
    if state.controller.folders.folderCount != 2:
        raise RuntimeError("a PicasaPy oldalsávja nem tartalmazza a két várt mappasort")
    state.controller._current_folder = ""
    state.controller.statusChanged.emit()

    try:
        kep = _var_allando_kepre(qt_app, ablak)
        if (kep.width(), kep.height()) != (SZELESSEG, MAGASSAG):
            raise RuntimeError(f"váratlan képmeret: {kep.width()}x{kep.height()}")
        kimenet.parent.mkdir(parents=True, exist_ok=True)
        if not kep.save(str(kimenet)):
            raise RuntimeError(f"a kép nem menthető: {kimenet}")
        print(f"PicasaPy kép: {kimenet} {kep.width()}x{kep.height()}")
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    gyoker = Path(__file__).resolve().parents[3]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    munka = args.munka.expanduser().resolve()
    kimenet = args.kimenet.expanduser().resolve()
    if not munka.is_relative_to((gyoker / ".tmp").resolve()):
        parser.error("a --munka útvonala a munkafa .tmp mappáján belül legyen")
    shutil.rmtree(munka, ignore_errors=True)
    munka.mkdir(parents=True, exist_ok=True)
    kepet_keszit(args.picasapy.expanduser().resolve(), munka, kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
