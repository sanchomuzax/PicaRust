"""A #735 oldalsáv PicasaPy-referenciaképe figyelt gyökér eltávolítása után.

A #389 mintaképtára egy harmadik mappával (2023-osz), mindhárom figyelt
gyökér. A 2025-tel a megnyitott (mentett) mappa, a fókusz a 2024-nyar
mappán áll, majd a 2024-nyar gyökér kikerül. A PicasaPy ekkor a mentett
mappát állítja vissza, nem a névsor elsőjét.

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python -B \
        crates/pr-app/tests/gyoker_eltavolitas_kep_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/735-gyoker \
        --kimenet crates/pr-app/referencia/oldalsav-gyoker-eltavolitas-picasapy.png
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

from racs_kep_picasapy import (
    MAGAS,
    SZELES,
    _picasapy_src,
    _var_allando_kepre,
    keptar_keszit,
)

OLDALSAV_SZEL = 230
MAPPAK = ("2023-osz", "2024-nyar", "2025-tel")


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
    (keptar / "2023-osz").mkdir()
    shutil.copy2(keptar / "2025-tel" / "tel-1.jpg", keptar / "2023-osz" / "osz.jpg")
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

    settings = QSettings("PicasaPy", "PicasaPy")
    settings.setValue("general/language", "hu")
    settings.setValue("general/language_asked", True)
    settings.setValue("view/paneSort", "name")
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
    _pihen(qt_app)

    vezerlo.selectFolder(str(keptar / "2025-tel"))
    _pihen(qt_app)
    vezerlo.focusFolder(str(keptar / "2024-nyar"))
    _pihen(qt_app)
    vezerlo.removeFolder(str(keptar / "2024-nyar"))
    _pihen(qt_app, 1.5)
    aktiv = Path(vezerlo.currentFolder).name
    if aktiv != "2025-tel":
        raise RuntimeError(f"a PicasaPy aktív mappája nem 2025-tel: {aktiv!r}")
    print(f"picasapy aktiv mappa az eltávolítás után: {aktiv}")
    kep = _var_allando_kepre(qt_app, ablak)
    kimenet.parent.mkdir(parents=True, exist_ok=True)
    if not kep.copy(0, 0, OLDALSAV_SZEL, MAGAS).save(str(kimenet)):
        raise RuntimeError(f"a kép nem menthető: {kimenet}")
    sys.stdout.flush()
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
