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


#: A végállapot-forgatókönyvek bemeneti képének fájlideje (2020-01-02 03:04:05 UTC).
BEMENET_IDO_NS = 1_577_934_245 * 1_000_000_000
BEMENET_INI = (
    "[kep.jpg]\r\nfilters=sepia=1;\r\nstar=yes\r\nidegen=érték\r\n"
    "[masik.jpg]\r\nstar=yes\r\n"
).encode("utf-8")

# a `mentes_eredeti_tesztek.rs` feliratával azonos érték
FELIRAT_SOROK = (
    "text=1;135;12;PicasaPy7327;Times;0.316406,0.144531,0.033333,0.000000;"
    "v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,700,256,49152;;\r\n"
    "textactive=1\r\n"
).encode("utf-8")


def ini_modositas(ini: Path, sorok: bytes) -> None:
    """Más program sorai a `kep.jpg` szakasz elejére, ahogy mentés után keletkezhetnek."""
    elotte = ini.read_bytes()
    fejlec = b"[kep.jpg]\r\n"
    if fejlec not in elotte:
        raise RuntimeError("a kep.jpg szakasz nem található")
    ini.write_bytes(elotte.replace(fejlec, fejlec + sorok))


def vegallapot(munka: Path, kimenet: Path, bemenet: Path, nev: str) -> None:
    """A futó PicasaPy `undo_save` és `revert` művelete utáni lemezállapot."""
    import cv2
    from picasapy.edit.save import revert, save_edited, undo_save
    from picasapy.edit.session import EditSession

    mappa = munka / nev
    shutil.rmtree(mappa, ignore_errors=True)
    mappa.mkdir(parents=True)
    foto = mappa / "kep.jpg"
    shutil.copyfile(bemenet, foto)
    os.utime(foto, ns=(BEMENET_IDO_NS, BEMENET_IDO_NS))
    ini = mappa / ".picasa.ini"
    ini.write_bytes(BEMENET_INI)
    if nev == "feliratos":
        ini_modositas(ini, FELIRAT_SOROK)
    kep = cv2.imread(str(foto), cv2.IMREAD_COLOR)
    save_edited(foto, 255 - kep, EditSession.from_value("sepia=1;"))
    elvart = bemenet.read_bytes()
    eredeti_ini = mappa / ".picasaoriginals" / ".picasa.ini"
    if nev == "feliratos":
        # a PicaRust (és az eredeti Picasa) mentése a ráégetett feliratot az eredetik
        # ini-jébe teszi át; a `save_edited` ezt a hívójára hagyja
        ini.write_bytes(ini.read_bytes().replace(FELIRAT_SOROK, b""))
        ini_modositas(eredeti_ini, FELIRAT_SOROK)
    if nev == "visszaallitas":
        revert(foto)
    else:
        if nev == "ketszeri":
            elvart = foto.read_bytes()
            ini_modositas(ini, b"filters=bw=1;\r\n")
            save_edited(foto, kep, EditSession.from_value("bw=1;"))
        if nev == "utolagos":
            ini_modositas(
                ini,
                b"rotate=rotate(1)\r\ncrop=rect64(20002000e000e000)\r\n"
                b"originhash=abc123\r\ntext=0,0;utolag;\r\n",
            )
        undo_save(foto)

    cel = kimenet / "vegallapot" / nev
    cel.mkdir(parents=True, exist_ok=True)
    (cel / "mappa.ini").write_bytes(ini.read_bytes())
    (cel / "eredetik.ini").write_bytes(
        eredeti_ini.read_bytes() if eredeti_ini.is_file() else b""
    )
    eredetik = sorted(
        ut.relative_to(mappa).as_posix()
        for dir_name in ("Originals", ".picasaoriginals")
        for ut in (mappa / dir_name).rglob("*.jpg")
    )
    (cel / "allapot.txt").write_text(
        f"kep={'vart' if foto.read_bytes() == elvart else 'mas'}\n"
        f"ido={'bemenet' if foto.stat().st_mtime_ns == BEMENET_IDO_NS else 'uj'}\n"
        f"eredetik={','.join(eredetik)}\n",
        encoding="utf-8",
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    parser.add_argument(
        "--csak-vegallapot",
        action="store_true",
        help="csak a lemezállapotok, felület és képek nélkül",
    )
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
    # előbb az ürítés, utána a saját mappák: így a PicasaPy tényleg elszigetelten fut
    shutil.rmtree(munka, ignore_errors=True)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    for kulcs in ("HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME"):
        os.environ[kulcs] = str(munka / kulcs.lower())
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(picasapy / "src"))
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
    bemenet = (
        Path(__file__).resolve().parents[2]
        / "referencia"
        / "picasapy-mentes-872"
        / "bemenet.jpg"
    )
    for nev in ("visszavonas", "visszaallitas", "ketszeri", "utolagos", "feliratos"):
        vegallapot(munka / "vegallapot", kimenet, bemenet, nev)
    if args.csak_vegallapot:
        return

    import racs_kep_picasapy as racs
    import cv2
    from picasapy.app.save_render import _render_for_save
    from picasapy.edit.save import save_edited
    from picasapy.edit.session import EditSession

    keptar = munka / "keptar"
    racs.keptar_keszit(keptar, picasapy)
    foto = keptar / "2024-nyar" / "kep-0.jpg"
    mappa = foto.parent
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
    confirm = ablak.findChild(QObject, "revertConfirmDialog")
    if confirm is None:
        raise RuntimeError("a Visszaállítás kérdése nem épült fel")
    sorok = []
    # több kijelölt kép: nincs Mentés visszavonása gomb és magyarázó sor
    dialogs.openRevert([foto_sor, 0 if foto_sor else 1])
    var(qt_app, lambda: bool(confirm.property("opened")), "a többes kérdés nem nyílt meg")
    ablak.grabWindow().save(str(kimenet / "kerdes-tobb.png"))
    geometria(sorok, "kerdes-tobb", confirm, QPointF)
    QMetaObject.invokeMethod(confirm, "close", Qt.ConnectionType.DirectConnection)
    var(qt_app, lambda: not confirm.property("visible"), "a többes kérdés nem zárult be")
    dialogs.openRevert([foto_sor])
    undo = ablak.findChild(QObject, "revertUndoSaveButton")
    var(
        qt_app,
        lambda: bool(confirm.property("visible")) and undo is not None and bool(undo.property("visible")),
        "a Visszaállítás kérdése vagy a Mentés visszavonása gomb nem jelent meg",
    )
    ablak.grabWindow().save(str(kimenet / "kerdes.png"))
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
