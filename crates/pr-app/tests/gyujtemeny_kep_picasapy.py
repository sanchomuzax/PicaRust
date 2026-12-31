"""A #904 saját gyűjtemények PicasaPy-oldali referenciaképei (offscreen, 1000x680).

Kétmappás próbaképtáron (a `2025-tel` mappa az `Utazás` gyűjteményben) menti a
saját gyűjtemény fejlécét a mappasorával, az „Új gyűjtemény” névkérőt üresen és
foglalt névvel, valamint a törlés és a bezárás kérdését. Az `--oldalsav` kapcsolóval
(külön futás) a hasáb egybefüggő képét menti a Projektek fejlécétől az Egyebek
utolsó soráig, bekapcsolt Rejtett képekkel.

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python \
        crates/pr-app/tests/gyujtemeny_kep_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/gyujtemeny_meres \
        --kimenet crates/pr-app/referencia/picasapy-gyujtemeny
    (és ugyanez `--oldalsav` kapcsolóval, `--munka .tmp/gyujtemeny_oldalsav`)
"""

from __future__ import annotations

import argparse
import os
import signal
import shutil
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402

GYUJTEMENY = "Utazás"
REJTETT_IRASI_HIBA = (
    "A mappa rejtett, de a Picasa számára nem sikerült rejtettként megjelölni "
    "(a .picasa.ini nem írható)."
)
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
    print(f"{cel.name}: hely=({x},{y}), meret={w}x{h}", flush=True)


def _parbeszed_kivag(ablak, parbeszed, cel: Path) -> None:
    x = round(float(parbeszed.property("x")))
    y = round(float(parbeszed.property("y")))
    w = round(float(parbeszed.property("width")))
    h = round(float(parbeszed.property("height")))
    ablak.grabWindow().copy(x, y, w, h).save(str(cel))
    print(f"{cel.name}: hely=({x},{y}), meret={w}x{h}", flush=True)


def program_indit(picasapy: Path, munka: Path, keptar_epit, beallitasok=None):
    """A PicasaPy főablaka offscreen, a `keptar_epit` által elkészített képtárral.

    Visszaadja a Qt alkalmazást, az ablakot, az indítási állapotot és a képtárat.
    """
    src = str(racs._picasapy_src(picasapy))
    if src not in sys.path:
        sys.path.insert(0, src)
    if munka.exists():
        shutil.rmtree(munka)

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
    keptar_epit(keptar)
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
    alap = {
        "general/language": "hu",
        "general/language_asked": True,
        "view/paneSort": "name",
        "view/folderTreeView": False,
        "view/thumbCaption": "none",
    }
    for kulcs, ertek in {**alap, **(beallitasok or {})}.items():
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

    return qt_app, ablak, state, keptar


def _utazas_keptar(picasapy: Path):
    def epit(keptar: Path) -> None:
        racs.keptar_keszit(keptar, picasapy)
        (keptar / "2025-tel" / ".picasa.ini").write_text(
            f"[Picasa]\nP2category={GYUJTEMENY}\n", encoding="utf-8"
        )

    return epit


# a teljes hasáb képtára: minden szakaszba jut egy mappa
OLDALSAV_MAPPAK = (
    ("2022-titkos", "Hidden Folders"),
    ("2023-projekt", "Projects (internal)"),
    ("2024-egyeb", "Other Stuff"),
    ("2025-tel", GYUJTEMENY),
    ("2026-nyar", None),
)


def _oldalsav_keptar(keptar: Path) -> None:
    from PIL import Image

    for mappa, kategoria in OLDALSAV_MAPPAK:
        cel = keptar / mappa
        cel.mkdir(parents=True)
        Image.new("RGB", (320, 240), (120, 160, 210)).save(cel / "kep.jpg", "JPEG")
        if kategoria:
            (cel / ".picasa.ini").write_text(
                f"[Picasa]\nP2category={kategoria}\n", encoding="utf-8"
            )


def oldalsav_kepet_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    """A hasáb a Projektek fejlécétől az Egyebek utolsó soráig, egy kivágásban."""
    kimenet.mkdir(parents=True, exist_ok=True)
    beallitasok = {
        "view/showHidden": True,
        "view/collection/projects/collapsed": False,
        "view/collection/other/collapsed": False,
    }
    qt_app, ablak, state, keptar = program_indit(
        picasapy, munka, _oldalsav_keptar, beallitasok
    )
    from PySide6.QtCore import QPointF

    try:
        _var(qt_app, 1.0)
        fejlec = _keres(ablak, "projectsHeaderRow")
        utolso = _keres(ablak, f"otherStuffFolder_{keptar / '2024-egyeb'}")
        if fejlec is None or utolso is None:
            raise RuntimeError("a Projektek fejlece vagy az Egyebek sora nincs meg")
        sarok = fejlec.mapToScene(QPointF(0, 0))
        alja = utolso.mapToScene(QPointF(0, 0)).y() + utolso.property("height")
        x, y = round(sarok.x()), round(sarok.y())
        w, h = round(fejlec.property("width")), round(alja) - y
        cel = kimenet / "picasapy-gyujtemeny-oldalsav.png"
        ablak.grabWindow().copy(x, y, w, h).save(str(cel))
        print(f"{cel.name}: hely=({x},{y}), meret={w}x{h}", flush=True)
    finally:
        state.controller.waitForBackgroundWorkers(5000)


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, ablak, state, keptar = program_indit(picasapy, munka, _utazas_keptar(picasapy))
    from PySide6.QtCore import Q_ARG, QMetaObject, QObject, Qt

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


def maradek_kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    """A gyűjteménymenü és a sikertelen elrejtés PicasaPy-képe (#904)."""
    kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, ablak, state, keptar = program_indit(
        picasapy, munka, _utazas_keptar(picasapy)
    )
    from PySide6.QtCore import QMetaObject, QPointF, Qt

    mappa = keptar / "2025-tel"
    menu = _keres(ablak, "folderContextMenu")
    if menu is None:
        raise RuntimeError("a folderContextMenu nem található")
    menu.setProperty("folderPath", str(mappa))
    menu.setProperty("customCollections", [{"name": GYUJTEMENY, "folders": 1}])
    menu.setProperty("currentCollection", state.controller.folderCollectionName(str(mappa)))
    if not QMetaObject.invokeMethod(menu, "popup", Qt.ConnectionType.DirectConnection):
        raise RuntimeError("a folderContextMenu nem nyílt meg")
    _var(qt_app)
    mozgatas = _keres(ablak, "folderContextMenuMoveToCollection")
    if mozgatas is None or not QMetaObject.invokeMethod(
        mozgatas, "open", Qt.ConnectionType.DirectConnection
    ):
        raise RuntimeError("az Áthelyezés gyűjteménybe almenü nem nyílt meg")
    _var(qt_app)
    elso = _keres(ablak, "folderContextMenuMoveToCollectionBuiltin_ExportedPictures")
    if elso is None or not hasattr(elso, "mapToScene"):
        raise RuntimeError("az áthelyezési almenü első sora nem rajzolódott ki")
    sarok = elso.mapToScene(QPointF(0, 0))
    elso.forceActiveFocus()
    _var(qt_app, 0.2)
    x, y = round(sarok.x()) - 1, round(sarok.y()) - 1
    menu_kep = ablak.grabWindow().copy(
        x, y, round(float(mozgatas.property("width"))), round(float(mozgatas.property("height")))
    )
    menu_fajl = kimenet / "picasapy-gyujtemeny-athelyezes-menu.png"
    if not menu_kep.save(str(menu_fajl)):
        raise RuntimeError("az áthelyezési almenü képe nem menthető")
    print(
        f"{menu_fajl.name}: hely=({x},{y}), "
        f"meret={menu_kep.width()}x{menu_kep.height()}",
        flush=True,
    )
    QMetaObject.invokeMethod(mozgatas, "close", Qt.ConnectionType.DirectConnection)
    QMetaObject.invokeMethod(menu, "close", Qt.ConnectionType.DirectConnection)
    _var(qt_app)

    # Ugyanazt a PicasaPy jelzést adjuk ki, amelyet az írási hiba útja használ.
    state.controller.folderHideFailed.emit(str(mappa), "write-failed-hide")
    _var(qt_app)
    banner = _keres(ablak, "errorBanner")
    szoveg = _keres(ablak, "errorBannerText")
    if banner is None or szoveg is None or str(szoveg.property("text")) != REJTETT_IRASI_HIBA:
        raise RuntimeError("az elrejtési írási hiba PicasaPy-üzenete nem látszik")
    sarok = banner.mapToScene(QPointF(0, 0))
    x, y = round(sarok.x()), round(sarok.y())
    uzenet_kep = ablak.grabWindow().copy(
        x, y, round(float(banner.property("width"))), round(float(banner.property("height")))
    )
    uzenet_fajl = kimenet / "picasapy-gyujtemeny-rejtett-uzenet.png"
    if not uzenet_kep.save(str(uzenet_fajl)):
        raise RuntimeError("az elrejtési hibaüzenet képe nem menthető")
    print(
        f"{uzenet_fajl.name}: hely=({x},{y}), "
        f"meret={uzenet_kep.width()}x{uzenet_kep.height()}",
        flush=True,
    )


def main() -> int:
    signal.alarm(300)
    elemzo = argparse.ArgumentParser()
    elemzo.add_argument("--picasapy", type=Path, required=True)
    elemzo.add_argument("--munka", type=Path, required=True)
    elemzo.add_argument("--kimenet", type=Path, required=True)
    elemzo.add_argument("--oldalsav", action="store_true")
    elemzo.add_argument("--maradek", action="store_true")
    args = elemzo.parse_args()
    keszit = (
        maradek_kepeket_keszit
        if args.maradek
        else oldalsav_kepet_keszit
        if args.oldalsav
        else kepeket_keszit
    )
    keszit(args.picasapy, args.munka.resolve(), args.kimenet)
    return 0


if __name__ == "__main__":
    kod = main()
    os._exit(kod)
