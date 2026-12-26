"""A #904 saját gyűjtemények PicasaPy-oldali referenciaképei (offscreen, 1000x680).

Kétmappás próbaképtáron (a `2025-tel` mappa az `Utazás` gyűjteményben) menti a
saját gyűjtemény fejlécét a mappasorával, az „Új gyűjtemény” névkérőt üresen és
foglalt névvel, valamint a törlés és a bezárás kérdését.

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python \
        crates/pr-app/tests/gyujtemeny_kep_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/gyujtemeny_meres \
        --kimenet crates/pr-app/referencia/picasapy-gyujtemeny
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402

GYUJTEMENY = "Utazás"
ZARAS_KERDES = (
    "Az utolsó gyűjteményének bezárására készül. Az indexképek területén egyetlen "
    "kép sem lesz látható. Folytatja?\n\nEgy gyűjtemény megnyitásához kattintson "
    "duplán a nevére, vagy kattintson a mellette lévő ikonra."
)


def _var(qt_app, masodperc: float = 0.6) -> None:
    hatarido = time.monotonic() + masodperc
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.02)


def _keres(gyoker, nev: str):
    from PySide6.QtCore import QObject
    from PySide6.QtQuick import QQuickItem
    from shiboken6 import getCppPointer

    sor, lattak = [gyoker], set()
    if hasattr(gyoker, "contentItem") and gyoker.contentItem() is not None:
        sor.append(gyoker.contentItem())
    while sor:
        elem = sor.pop(0)
        if not isinstance(elem, QObject):
            continue
        kulcs = getCppPointer(elem)[0]
        if kulcs in lattak:
            continue
        lattak.add(kulcs)
        if elem.objectName() == nev:
            return elem
        sor.extend(elem.children())
        if isinstance(elem, QQuickItem):
            sor.extend(elem.childItems())
    return None


def _kivag(ablak, elem, cel: Path) -> None:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    x, y = round(sarok.x()), round(sarok.y())
    w, h = round(elem.property("width")), round(elem.property("height"))
    ablak.grabWindow().copy(x, y, w, h).save(str(cel))
    print(f"{cel.name}: hely=({x},{y}), meret={w}x{h}")


def _parbeszed_kivag(ablak, parbeszed, cel: Path) -> None:
    x = round(float(parbeszed.property("x")))
    y = round(float(parbeszed.property("y")))
    w = round(float(parbeszed.property("width")))
    h = round(float(parbeszed.property("height")))
    ablak.grabWindow().copy(x, y, w, h).save(str(cel))
    print(f"{cel.name}: hely=({x},{y}), meret={w}x{h}")


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    src = str(racs._picasapy_src(picasapy))
    if src not in sys.path:
        sys.path.insert(0, src)
    if munka.exists():
        shutil.rmtree(munka)
    kimenet.mkdir(parents=True, exist_ok=True)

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
    racs.keptar_keszit(keptar, picasapy)
    (keptar / "2025-tel" / ".picasa.ini").write_text(
        f"[Picasa]\nP2category={GYUJTEMENY}\n", encoding="utf-8"
    )
    (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
    (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
        f"{keptar}\n", encoding="utf-8"
    )

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree
    from PySide6.QtCore import Q_ARG, QMetaObject, QObject, QSettings, Qt
    from PySide6.QtGui import QGuiApplication

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar forditas nem toltheto be")

    settings = QSettings("PicasaPy", "PicasaPy")
    for kulcs, ertek in (
        ("general/language", "hu"),
        ("general/language_asked", True),
        ("view/paneSort", "name"),
        ("view/folderTreeView", False),
        ("view/thumbCaption", "none"),
    ):
        settings.setValue(kulcs, ertek)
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
    state.roots = (str(keptar),)
    app_mod._startup_step_prepare_index_and_main_controller(state)
    app_mod._startup_step_create_edit_and_file_controllers(state)
    app_mod._startup_step_create_library_controllers(state)
    app_mod._startup_step_create_qml_engine(state)
    app_mod._startup_step_register_qml_context(state)
    if app_mod._startup_step_load_qml(state) is not None:
        raise RuntimeError("a Main.qml betoltese sikertelen")

    ablak = state.engine.rootObjects()[0]
    ablak.resize(racs.SZELES, racs.MAGAS)
    ablak.show()
    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)
    sync_kesz = [False]
    state.controller.syncFinished.connect(lambda: sync_kesz.__setitem__(0, True))
    state.controller.start()
    hatarido = time.monotonic() + 20.0
    while not sync_kesz[0] and time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.02)
    _var(qt_app, 1.5)

    try:
        fejlec = _keres(ablak, f"customCollection_{GYUJTEMENY}Row")
        sor = _keres(ablak, f"customCollectionFolder_{keptar / '2025-tel'}")
        if fejlec is None or sor is None:
            raise RuntimeError("a sajat gyujtemeny fejlece vagy mappasora nincs meg")
        _kivag(ablak, fejlec, kimenet / "picasapy-gyujtemeny-fejlec.png")
        _kivag(ablak, sor, kimenet / "picasapy-gyujtemeny-mappasor.png")
        fejlec.setProperty("closed", True)
        _var(qt_app, 0.3)
        _kivag(ablak, fejlec, kimenet / "picasapy-gyujtemeny-fejlec-zart.png")
        fejlec.setProperty("closed", False)
        _var(qt_app, 0.3)

        parbeszed = _keres(ablak, "newCollectionDialog")
        if parbeszed is None:
            parbeszed = ablak.findChild(QObject, "newCollectionDialog")
        if parbeszed is None:
            raise RuntimeError("a newCollectionDialog nem talalhato")
        QMetaObject.invokeMethod(parbeszed, "open", Qt.ConnectionType.DirectConnection)
        _var(qt_app)
        _parbeszed_kivag(ablak, parbeszed, kimenet / "picasapy-uj-gyujtemeny.png")
        mezo = _keres(parbeszed, "newCollectionNameField") or ablak.findChild(
            QObject, "newCollectionNameField"
        )
        mezo.setProperty("text", GYUJTEMENY)
        _var(qt_app, 0.2)
        parbeszed.setProperty("errorText", f"Már van „{GYUJTEMENY}” nevű gyűjteményed.")
        _var(qt_app)
        _parbeszed_kivag(ablak, parbeszed, kimenet / "picasapy-foglalt-nev.png")
        QMetaObject.invokeMethod(parbeszed, "close", Qt.ConnectionType.DirectConnection)
        _var(qt_app)

        kerdes = ablak.findChild(QObject, "removeCollectionConfirmDialog")
        if kerdes is None:
            raise RuntimeError("a removeCollectionConfirmDialog nem talalhato")
        szoveg = (
            f"Biztosan eltávolítod a(z) „{GYUJTEMENY}” gyűjteményt? "
            "A benne lévő mappák a(z) „Mappák a lemezen” gyűjteménybe kerülnek."
        )
        QMetaObject.invokeMethod(
            kerdes,
            "ask",
            Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", "removeCollection"),
            Q_ARG("QVariant", szoveg),
        )
        _var(qt_app)
        _parbeszed_kivag(ablak, kerdes, kimenet / "picasapy-gyujtemeny-torles.png")
        QMetaObject.invokeMethod(kerdes, "close", Qt.ConnectionType.DirectConnection)
        _var(qt_app)

        zaras = ablak.findChild(QObject, "closeCollectionConfirmDialog")
        if zaras is None:
            raise RuntimeError("a closeCollectionConfirmDialog nem talalhato")
        QMetaObject.invokeMethod(
            zaras,
            "ask",
            Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", "view/dontAskOnLastCollectionClose"),
            Q_ARG("QVariant", ZARAS_KERDES),
        )
        _var(qt_app)
        _parbeszed_kivag(ablak, zaras, kimenet / "picasapy-gyujtemeny-bezaras.png")
    finally:
        state.controller.waitForBackgroundWorkers(5000)


def main() -> int:
    elemzo = argparse.ArgumentParser()
    elemzo.add_argument("--picasapy", type=Path, required=True)
    elemzo.add_argument("--munka", type=Path, required=True)
    elemzo.add_argument("--kimenet", type=Path, required=True)
    args = elemzo.parse_args()
    kepeket_keszit(args.picasapy, args.munka.resolve(), args.kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
