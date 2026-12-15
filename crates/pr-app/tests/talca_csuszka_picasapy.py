"""A #415 alsó tálca bélyegméret-csúszkájának PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (`1000x680`, magyar felülettel), és
- három bélyegméretnél (72, 144, 256) menti a teljes ablak képernyőképét;
- valódi egéresemények (`QTest`) kattintásaival kimeri, hogy a csúszka egy-egy ablakbeli
  x ponton milyen bélyegméretet ad (`viselkedes.txt`), és nyomva tartva a fogantyút, mi a
  fogantyú képe (`picasapy-talca-nyomva.png`).

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/talca_csuszka_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/talca_munka --kimenet crates/pr-app/referencia/picasapy-talca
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

MERETEK = (72, 144, 256)
# a csúszka foglalata ablakszélesség 1000-nél: x 598…725, a vájat közepe y 606
KATTINTAS_X = (590, 598, 602, 606, 620, 641, 649, 662, 700, 716, 721, 725, 735)
KATTINTAS_Y = 606


def _alkalmazas_felepit(picasapy: Path, munka: Path):
    """A fő ablak felépítése, a `racs_kep_picasapy.kepeket_keszit` indítási lépései szerint."""
    src = str(racs._picasapy_src(picasapy))
    if src not in sys.path:
        sys.path.insert(0, src)
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)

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
    racs.keptar_keszit(keptar, picasapy)
    (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
    (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
        str(keptar) + "\n", encoding="utf-8"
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
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar forditas nem toltheto be")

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
        raise RuntimeError("a Main.qml betoltese sikertelen")

    ablak = state.engine.rootObjects()[0]
    ablak.resize(racs.SZELES, racs.MAGAS)
    ablak.show()
    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)
    kesz = [False]
    state.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    state.controller.start()
    hatarido = time.monotonic() + 20.0
    while not kesz[0] and time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.02)
    for _ in range(20):
        qt_app.processEvents()
        time.sleep(0.02)
    return app_mod, state, qt_app, ablak


def _beallit_meretet(qt_app, ablak, meret: int) -> None:
    ablak.setProperty("thumbSize", meret)
    for _ in range(10):
        qt_app.processEvents()
        time.sleep(0.02)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = _alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    try:
        for meret in MERETEK:
            _beallit_meretet(qt_app, ablak, meret)
            kep = racs._var_allando_kepre(qt_app, ablak)
            kep.save(str(kimenet / f"picasapy-talca-{meret}.png"))

        csuszka = ablak.findChild(QObject, "traySizeSlider")
        if csuszka is None:
            raise RuntimeError("a traySizeSlider nem talalhato")
        sarok = csuszka.mapToScene(QPointF(0, 0))
        sorok = [
            f"csuszka_sarok={sarok.x():.1f},{sarok.y():.1f} "
            f"meret={csuszka.property('width'):.1f}x{csuszka.property('height'):.1f} "
            f"from={csuszka.property('from'):.0f} to={csuszka.property('to'):.0f} "
            f"stepSize={csuszka.property('stepSize'):.1f}"
        ]
        # kattintás a vájatra: a foglalat bal széle x 598, a fogantyú 16 széles
        for x in KATTINTAS_X:
            _beallit_meretet(qt_app, ablak, 144)
            QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(x, KATTINTAS_Y))
            qt_app.processEvents()
            sorok.append(f"kattintas x={x} y={KATTINTAS_Y} -> thumbSize={ablak.property('thumbSize')}")

        # húzás a fogantyú közepéről (649, 606) a megadott x-ig; a fogantyú széléről is
        for kezdo, veg in ((649, 700), (649, 560), (644, 700), (654, 700)):
            _beallit_meretet(qt_app, ablak, 144)
            QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(kezdo, KATTINTAS_Y))
            QTest.mouseMove(ablak, QPoint(veg, KATTINTAS_Y))
            qt_app.processEvents()
            ertek = ablak.property("thumbSize")
            QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(veg, KATTINTAS_Y))
            sorok.append(f"huzas {kezdo} -> {veg}: thumbSize={ertek}")

        # a nyomott fogantyú képe: lenyomás a fogantyún, felengedés nélkül
        _beallit_meretet(qt_app, ablak, 144)
        QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(649, KATTINTAS_Y))
        kep = racs._var_allando_kepre(qt_app, ablak)
        kep.save(str(kimenet / "picasapy-talca-nyomva.png"))
        QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(649, KATTINTAS_Y))

        # a foglalat és a tálcadoboz helye más ablakszélességeknél (jobbra horgonyzott csúszka)
        for szelesseg in (800, 1000, 1200):
            ablak.resize(szelesseg, racs.MAGAS)
            for _ in range(10):
                qt_app.processEvents()
                time.sleep(0.02)
            doboz = ablak.findChild(QObject, "trayScratchBack")
            cs = csuszka.mapToScene(QPointF(0, 0))
            db = doboz.mapToScene(QPointF(0, 0)) if doboz is not None else QPointF(-1, -1)
            sorok.append(
                f"ablak {szelesseg}x{racs.MAGAS}: csuszka=({cs.x():.1f},{cs.y():.1f}) "
                f"doboz=({db.x():.1f},{db.y():.1f}) "
                f"{doboz.property('width'):.1f}x{doboz.property('height'):.1f}"
            )
        ablak.resize(racs.SZELES, racs.MAGAS)
        (kimenet / "viselkedes.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", ".")),
        help="a PicasaPy forras vagy gyoker utvonala",
    )
    parser.add_argument("--munka", type=Path, required=True, help="ideiglenes munkamappa")
    parser.add_argument("--kimenet", type=Path, required=True, help="kimeneti kepmappa")
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
