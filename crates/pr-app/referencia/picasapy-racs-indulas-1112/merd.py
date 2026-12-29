"""A #1112 PicasaPy-képe: a rács és a mappalista induláskor, alapértelmezett (dátum) rendezéssel.

A #389 mintaképtára két figyelt mappával (2024-nyar régebbi, 2025-tel újabb), tárolt
rendezés nélkül, a mappalista első mappája (2025-tel) megnyitva. A kép a teljes
1000x680-as magyar ablak; a kimenet kiírja a PicasaPy rácsának mappasorrendjét is.

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-racs-indulas-1112/merd.py \
        --picasapy <PicasaPy> --munka .tmp/1112-indulas \
        --kimenet crates/pr-app/referencia/picasapy-racs-indulas-1112/indulas.png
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

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))

from racs_kep_picasapy import (  # noqa: E402
    MAGAS,
    SZELES,
    _picasapy_src,
    _var_allando_kepre,
    keptar_keszit,
)

MAPPAK = ("2024-nyar", "2025-tel")


def _pihen(alkalmazas, mp: float = 0.6) -> None:
    hatarido = time.monotonic() + mp
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        time.sleep(0.02)


def kepet_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    sys.path.insert(0, str(_picasapy_src(picasapy)))
    shutil.rmtree(munka, ignore_errors=True)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    for kulcs, nev in (
        ("HOME", "home"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
        ("XDG_CONFIG_HOME", "xdg_config"),
    ):
        os.environ[kulcs] = str(munka / nev)
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)

    keptar = munka / "keptar"
    keptar_keszit(keptar, picasapy)
    gyokerek = [keptar / nev for nev in MAPPAK]
    config_dir = munka / "xdg_config" / "picasapy"
    config_dir.mkdir(parents=True, exist_ok=True)
    (config_dir / "WatchedFolders.txt").write_text(
        "".join(f"{mappa}\n" for mappa in gyokerek), encoding="utf-8"
    )

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from PySide6.QtCore import QSettings, Qt
    from PySide6.QtGui import QGuiApplication

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")

    # a view/paneSort szándékosan hiányzik: az alapértelmezett rendezés a mért állapot
    settings = QSettings("PicasaPy", "PicasaPy")
    settings.setValue("general/language", "hu")
    settings.setValue("general/language_asked", True)
    settings.setValue("view/folderTreeView", False)
    settings.setValue("view/thumbCaption", "none")
    settings.sync()

    argv = ["picasapy", str(keptar)]
    elso = _startup_step_read_arguments(argv, None)
    timeline, argv = _indulasi_idovonal(elso.argv)
    launch_arguments = parse_launch_arguments(argv)
    state = app_mod._startup_step_prepare_state(
        elso, argv, timeline, launch_arguments, argv
    )
    state.app = qt_app
    state.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(
        state, bootstrap_storage=lambda: app_mod._bootstrap_storage()
    )
    state.startup_status.finish()
    state.roots = tuple(str(mappa) for mappa in gyokerek)
    app_mod._startup_step_prepare_index_and_main_controller(state)
    app_mod._startup_step_create_edit_and_file_controllers(state)
    app_mod._startup_step_create_library_controllers(state)
    app_mod._startup_step_create_qml_engine(state)
    app_mod._startup_step_register_qml_context(state)
    if app_mod._startup_step_load_qml(state) is not None:
        raise RuntimeError("a Main.qml betöltése sikertelen")

    ablak = state.engine.rootObjects()[0]
    ablak.resize(SZELES, MAGAS)
    ablak.show()
    vezerlo = state.controller
    kesz = [False]
    vezerlo.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    vezerlo.start()
    hatarido = time.monotonic() + 30.0
    while not kesz[0] and time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.02)
    _pihen(qt_app, 1.5)
    # a mérőben a szinkron nem talál változást, ezért a rácsot a `racs_kep_picasapy.py`
    # mintájára kell betölteni
    if vezerlo.photos.rowCount() == 0:
        vezerlo._reload()
        _pihen(qt_app, 1.5)

    racs: list[str] = []
    for kep_adat in vezerlo._photos.photos:
        nev = Path(kep_adat.folder_path).name
        if not racs or racs[-1] != nev:
            racs.append(nev)
    # a mappalista első sorának megnyitása: a rács tetején a sorrend első két blokkja látszik
    vezerlo.selectFolder(str(keptar / "2025-tel"))
    _pihen(qt_app, 1.5)
    print(f"PANESORT {vezerlo.property('paneSort')}", flush=True)
    print(f"RACS {racs}", flush=True)
    print(f"AKTIV {Path(vezerlo.currentFolder).name}", flush=True)
    kep = _var_allando_kepre(qt_app, ablak)
    kimenet.parent.mkdir(parents=True, exist_ok=True)
    if not kep.copy(0, 0, SZELES, MAGAS).save(str(kimenet)):
        raise RuntimeError(f"a kép nem menthető: {kimenet}")
    print(f"KEP {kimenet.name} {kep.width()}x{kep.height()}", flush=True)
    os._exit(0)


def main() -> None:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--picasapy", required=True, type=Path)
    ertelmezo.add_argument("--munka", required=True, type=Path)
    ertelmezo.add_argument("--kimenet", required=True, type=Path)
    kapcsolok = ertelmezo.parse_args()
    kepet_keszit(
        kapcsolok.picasapy.expanduser().resolve(),
        kapcsolok.munka.resolve(),
        kapcsolok.kimenet.resolve(),
    )


if __name__ == "__main__":
    main()
