import os, signal

signal.alarm(300)

# #1021 mérője: a futó PicasaPy mappalistája, amikor egy külső figyelt gyökér levált.
#
# Három mappa, név szerint rendezve: alfa-mappa és gamma-mappa a fő gyökér alatt, közöttük a
# külső gyökér beta-mappa mappája. Az első szinkron mindhármat indexeli, utána a külső gyökér
# helyén üres könyvtár marad (üres csatolási pont), és a program úgy indul el. Kimenet:
# `oldalsav.png` (a 230 px széles bal hasáb) és `meres.txt` (a mappák a lemez és az index szerint).
#
# Használat (a repó gyökeréből):
#   QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
#       crates/pr-app/referencia/picasapy-lecsatolt-mappa/merd.py \
#       --munka .tmp/picasapy-lecsatolt \
#       --kimenet crates/pr-app/referencia/picasapy-lecsatolt-mappa

import argparse
import shutil
import sys
import time
from pathlib import Path

SZELES, MAGAS, OLDALSAV = 1000, 680, 230


def var(qt_app, masodperc: float) -> None:
    hatar = time.monotonic() + masodperc
    while time.monotonic() < hatar:
        qt_app.processEvents()
        time.sleep(0.02)


def main() -> None:
    elemzo = argparse.ArgumentParser()
    elemzo.add_argument("--munka", type=Path, required=True)
    elemzo.add_argument("--kimenet", type=Path, required=True)
    arg = elemzo.parse_args()
    picasapy = Path(os.environ["PICASAPY_ROOT"])
    sys.path.insert(0, str(picasapy / "src"))

    munka = arg.munka.resolve()
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    arg.kimenet.mkdir(parents=True, exist_ok=True)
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
        (munka / nev).mkdir()

    from PIL import Image

    keptar, kulso = munka / "keptar", munka / "kulso"
    for mappa, szin in (
        (keptar / "alfa-mappa", (70, 110, 160)),
        (kulso / "beta-mappa", (170, 60, 50)),
        (keptar / "gamma-mappa", (60, 140, 90)),
    ):
        mappa.mkdir(parents=True)
        Image.new("RGB", (320, 240), szin).save(mappa / "kep-0.jpg", "JPEG", quality=92)
    (munka / "xdg_config" / "picasapy").mkdir(parents=True)
    (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
        f"{keptar}\n{kulso}\n", encoding="utf-8"
    )

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree
    from PySide6.QtCore import QSettings, Qt
    from PySide6.QtGui import QGuiApplication

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")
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
    launch = parse_launch_arguments(argv)
    state = app_mod._startup_step_prepare_state(elso, argv, timeline, launch, argv)
    state.app = qt_app
    state.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(
        state, bootstrap_storage=lambda: app_mod._bootstrap_storage()
    )
    state.startup_status.finish()
    state.roots = (str(keptar), str(kulso))
    app_mod._startup_step_prepare_index_and_main_controller(state)
    app_mod._startup_step_create_edit_and_file_controllers(state)
    app_mod._startup_step_create_library_controllers(state)
    app_mod._startup_step_create_qml_engine(state)
    app_mod._startup_step_register_qml_context(state)
    if app_mod._startup_step_load_qml(state) is not None:
        raise RuntimeError("a Main.qml betöltése sikertelen")

    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)
        sync_tree(conn, kulso)
        conn.execute("UPDATE folders SET unread = 0")
        conn.commit()
    # a külső gyökér leválik: üres könyvtár marad a helyén
    kulso.rename(munka / "kulso-el")
    kulso.mkdir()

    ablak = state.engine.rootObjects()[0]
    ablak.resize(SZELES, MAGAS)
    ablak.show()
    kesz = []
    state.controller.syncFinished.connect(lambda: kesz.append(True))
    state.controller.start()
    hatar = time.monotonic() + 20.0
    while not kesz and time.monotonic() < hatar:
        var(qt_app, 0.05)
    # az induló szinkron az üres gyökeret átugorja, a lecsatolt jelölést a tíz másodperces
    # figyelő kör adja: azt várjuk meg
    def jelolt() -> bool:
        with open_index(state.data_dir / "index.db") as conn:
            sor = conn.execute(
                "SELECT offline FROM folders WHERE path = ?", (str(kulso / "beta-mappa"),)
            ).fetchone()
        return bool(sor and sor[0])

    hatar = time.monotonic() + 60.0
    while not jelolt() and time.monotonic() < hatar:
        var(qt_app, 0.5)
    if not jelolt():
        raise RuntimeError("a PicasaPy 60 s alatt nem jelölte lecsatoltnak a mappát")
    state.controller.setPaneSort("name")
    state.controller.selectFolder(str(keptar / "alfa-mappa"))
    var(qt_app, 1.5)

    kep = ablak.grabWindow()
    if not kep.copy(0, 0, OLDALSAV, MAGAS).save(str(arg.kimenet / "oldalsav.png")):
        raise RuntimeError("a kép nem menthető")
    with open_index(state.data_dir / "index.db") as conn:
        sorok = conn.execute("SELECT path, offline FROM folders ORDER BY path").fetchall()
    meres = "".join(
        f"index: {Path(s[0]).relative_to(munka)} lemezen={Path(s[0]).is_dir()} lecsatolt={s[1]}\n"
        for s in sorok
    )
    (arg.kimenet / "meres.txt").write_text(meres, encoding="utf-8")
    print(meres, end="", flush=True)


if __name__ == "__main__":
    main()
    sys.stdout.flush()
    os._exit(0)
