"""A Mentés (#872) PicasaPy-mércéje.

1. `bemenet.jpg` és `mentett.jpg`: szintetikus kép, és amit a PicasaPy mentése
   (`_render_for_save` + `save_edited`) csinál belőle `sepia` szűrővel és
   negyedfordulattal.
2. `ablak.png`: a magyar főablak egy kijelölt, szerkesztett képpel (a mappafejléc
   Mentés gombja), `kerdes.png`: ugyanez a Ctrl+S utáni kérdéssel.
3. `geometria.txt`: a gomb és a párbeszéd helye.
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

SZELES, MAGAS = 1000, 680


def mentes_merce(munka: Path, kimenet: Path) -> None:
    import cv2
    import numpy as np
    from picasapy.app.save_render import _render_for_save
    from picasapy.edit.save import save_edited
    from picasapy.edit.session import EditSession

    mappa = munka / "mentes"
    mappa.mkdir(parents=True)
    y, x = np.mgrid[0:240, 0:320]
    kep = np.dstack([(x * 255) // 319, (y * 255) // 239, ((x // 40 + y // 40) % 2) * 200])
    cv2.imwrite(str(mappa / "a.jpg"), kep.astype(np.uint8), [cv2.IMWRITE_JPEG_QUALITY, 95])
    shutil.copy2(mappa / "a.jpg", kimenet / "bemenet.jpg")
    (mappa / ".picasa.ini").write_bytes(b"[a.jpg]\r\nfilters=sepia=1;\r\nrotate=rotate(1)\r\n")
    kesz = _render_for_save(mappa / "a.jpg", 1, "sepia=1;", 0)
    save_edited(mappa / "a.jpg", kesz, EditSession.from_value("sepia=1;"))
    shutil.copy2(mappa / "a.jpg", kimenet / "mentett.jpg")


def keresd(elem, nev: str):
    if elem.objectName() == nev:
        return elem
    for gyerek in elem.childItems():
        talalat = keresd(gyerek, nev)
        if talalat is not None:
            return talalat
    return None


def felulet_merce(picasapy: Path, munka: Path, kimenet: Path) -> None:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    for kulcs in ("HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME"):
        os.environ[kulcs] = str(munka / kulcs.lower())
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)

    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
    import racs_kep_picasapy as racs

    keptar = munka / "keptar"
    racs.keptar_keszit(keptar, picasapy)
    ini = keptar / "2024-nyar" / ".picasa.ini"
    ini.write_text("[kep-0.jpg]\nfilters=sepia=1;\n", encoding="utf-8")
    (munka / "xdg_config_home" / "picasapy").mkdir(parents=True, exist_ok=True)
    (munka / "xdg_config_home" / "picasapy" / "WatchedFolders.txt").write_text(
        f"{keptar}\n", encoding="utf-8"
    )

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree
    from PySide6.QtCore import QObject, QPoint, QPointF, QSettings, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtTest import QTest

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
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
    ablak.resize(SZELES, MAGAS)
    ablak.show()
    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)

    def var(mp: float = 1.0) -> None:
        hatarido = time.monotonic() + mp
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            time.sleep(0.02)

    kesz = [False]
    state.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    state.controller.start()
    hatarido = time.monotonic() + 20.0
    while not kesz[0] and time.monotonic() < hatarido:
        var(0.05)
    var(2.0)
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
        var(1.0)

    sorok = []
    ablak.setProperty("selectedIndexes", [0])
    ablak.setProperty("selectedIndex", 0)
    var(1.5)
    gomb = keresd(ablak.contentItem(), "headerSaveEditsButton")
    if gomb is None:
        raise RuntimeError("a fejléc Mentés gombja nem található")
    hely = gomb.mapToScene(QPointF(0, 0))
    sorok.append(
        f"gomb={hely.x():.0f},{hely.y():.0f},{gomb.width():.0f}x{gomb.height():.0f} "
        f"engedelyezett={gomb.property('enabled')} felirat={gomb.property('text')}"
    )
    ablak.grabWindow().save(str(kimenet / "ablak.png"))

    QTest.mouseClick(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(int(hely.x() + gomb.width() / 2), int(hely.y() + gomb.height() / 2)),
    )
    var(1.5)
    parbeszed = ablak.findChild(QObject, "saveConfirmDialog")
    if parbeszed is None or not parbeszed.property("visible"):
        raise RuntimeError("a megerősítő kérdés nem nyílt meg")
    lap = parbeszed.property("background")
    p = lap.mapToScene(QPointF(0, 0))
    sorok.append(f"parbeszed={p.x():.0f},{p.y():.0f},{lap.width():.0f}x{lap.height():.0f}")
    ablak.grabWindow().save(str(kimenet / "kerdes.png"))
    (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    kimenet = args.kimenet.resolve()
    sys.path.insert(0, str(picasapy / "src"))
    shutil.rmtree(munka, ignore_errors=True)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    mentes_merce(munka, kimenet)
    felulet_merce(picasapy, munka, kimenet)
    shutil.rmtree(munka)


if __name__ == "__main__":
    main()
