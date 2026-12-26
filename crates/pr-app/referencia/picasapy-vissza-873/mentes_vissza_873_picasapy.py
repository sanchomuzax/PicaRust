"""A Visszaállítás kérdései a futó PicasaPy alkalmazásból (#873)."""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path


def var(qt_app, feltetel, uzenet: str, masodperc: float = 20.0) -> None:
    hatarido = time.monotonic() + masodperc
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if feltetel():
            return
        time.sleep(0.02)
    raise RuntimeError(uzenet)


def geometria(sorok, nev, dialog, QPointF) -> None:
    lap = dialog.property("background")
    hely = lap.mapToScene(QPointF(0, 0))
    sorok.append(
        f"{nev}={hely.x():.0f},{hely.y():.0f},{lap.width():.0f}x{lap.height():.0f}"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    kimenet = args.kimenet.resolve()
    os.environ.update(
        QT_QPA_PLATFORM="offscreen",
        QT_QUICK_BACKEND="software",
        QML_DISABLE_DISK_CACHE="1",
        QT_QPA_PLATFORMTHEME="",
    )
    for kulcs in ("HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME"):
        os.environ[kulcs] = str(munka / kulcs.lower())
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(picasapy / "src"))
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
    shutil.rmtree(munka, ignore_errors=True)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)

    import racs_kep_picasapy as racs
    import cv2
    from picasapy.app.save_render import _render_for_save
    from picasapy.edit.save import save_edited
    from picasapy.edit.session import EditSession

    keptar = munka / "keptar"
    racs.keptar_keszit(keptar, picasapy)
    foto = keptar / "2024-nyar" / "kep-0.jpg"
    mappa = foto.parent
    bemenet = (
        Path(__file__).resolve().parents[2]
        / "referencia"
        / "picasapy-mentes-872"
        / "bemenet.jpg"
    )
    shutil.copy2(bemenet, foto)
    ini = mappa / ".picasa.ini"
    ini.write_bytes(b"[kep-0.jpg]\r\nfilters=sepia=1;\r\n")
    nyitott = cv2.imread(str(foto), cv2.IMREAD_COLOR)
    mentett = _render_for_save(foto, 0, "sepia=1;", 0)
    save_edited(foto, mentett, EditSession.from_value("sepia=1;"))
    shutil.copy2(foto, kimenet / "mentett.jpg")
    (munka / "xdg_config_home" / "picasapy").mkdir(parents=True, exist_ok=True)
    (munka / "xdg_config_home" / "picasapy" / "WatchedFolders.txt").write_text(
        f"{keptar}\n", encoding="utf-8"
    )

    from PySide6.QtCore import QMetaObject, QObject, QPointF, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtTest import QTest
    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")
    argv = ["picasapy", str(keptar)]
    elso = _startup_step_read_arguments(argv, None)
    timeline, argv = _indulasi_idovonal(elso.argv)
    inditas = parse_launch_arguments(argv)
    state = app_mod._startup_step_prepare_state(elso, argv, timeline, inditas, argv)
    state.app = qt_app
    state.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(
        state, bootstrap_storage=lambda: app_mod._bootstrap_storage()
    )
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
    ablak.resize(1000, 680)
    ablak.show()
    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)
    state.controller.start()
    var(qt_app, lambda: state.controller.photos.rowCount() > 0, "nem érkezett kép a rácsba")
    foto_sor = next(
        (
            i
            for i, rekord in enumerate(state.controller.photos.photos)
            if (Path(rekord.folder_path) / rekord.name).resolve() == foto.resolve()
        ),
        None,
    )
    if foto_sor is None:
        raise RuntimeError(f"a próbakép nincs az indexben: {foto}")
    ablak.setProperty("selectedIndexes", [foto_sor])
    ablak.setProperty("selectedIndex", foto_sor)

    loader = ablak.findChild(QObject, "saveDialogsLoader")
    if loader is None:
        raise RuntimeError("a SaveDialogs betöltő nem található")
    QMetaObject.invokeMethod(loader, "ensure", Qt.ConnectionType.DirectConnection)
    dialogs = ablak.findChild(QObject, "saveDialogs")
    if dialogs is None:
        raise RuntimeError("a SaveDialogs nem épült fel")
    dialogs.openRevert([foto_sor])
    confirm = ablak.findChild(QObject, "revertConfirmDialog")
    if confirm is None:
        raise RuntimeError("a Visszaállítás kérdése nem épült fel")
    undo = ablak.findChild(QObject, "revertUndoSaveButton")
    var(
        qt_app,
        lambda: bool(confirm.property("visible")) and undo is not None and bool(undo.property("visible")),
        "a Visszaállítás kérdése vagy a Mentés visszavonása gomb nem jelent meg",
    )
    ablak.grabWindow().save(str(kimenet / "kerdes.png"))
    sorok = []
    geometria(sorok, "kerdes", confirm, QPointF)
    sorok.append(f"forras={foto.name} eredeti={nyitott.shape[1]}x{nyitott.shape[0]}")

    state.controller._record_saved_fingerprints([foto])
    foto.write_bytes(b"egy masik program modositasat jelenti")
    if state.controller.externallyChangedCount([foto_sor]) != 1:
        raise RuntimeError("a PicasaPy nem jelölte külső változásnak az átírt képet")
    dialogs.confirmRevert()
    changed = ablak.findChild(QObject, "revertChangedDialog")
    if changed is None:
        raise RuntimeError("a külső változás kérdése nem épült fel")
    var(qt_app, lambda: bool(changed.property("visible")), "a külső változás kérdése nem nyílt meg")
    # A PicaRust minden feliratban a saját nevét írja (`programnev::felirat`): a referencia is.
    uzenet = changed.findChild(QObject, "revertChangedMessage")
    if uzenet is None:
        raise RuntimeError("a külső változás üzenete nem található")
    uzenet.setProperty("text", str(uzenet.property("text")).replace("PicasaPy", "PicaRust"))
    qt_app.processEvents()
    ablak.grabWindow().save(str(kimenet / "kulso-kerdes.png"))
    geometria(sorok, "kulso-kerdes", changed, QPointF)
    (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    # A főablak Qt-leállítása ezen az offscreen gépen double-free-val zárul;
    # a szinkron képírások után közvetlenül kilépünk.
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
