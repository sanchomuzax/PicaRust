"""A #610 képaláírás-sáv PicasaPy-oldali, offscreen mérője és képkészítője.

A magyar PicasaPy főablakát indítja szintetikus képtáron, a képnézőt valódi
Enterrel nyitja, majd kimenti a sáv kivágásait három ablakméretben, a
viselkedés mért sorait (`meres.txt`) és a geometriát (`geometria.txt`).

Használat:
    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/kepalairas_picasapy.py \
        --picasapy <PicasaPy> --munka .meres/kepalairas --kimenet \
        crates/pr-app/referencia/picasapy-kepalairas
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True

MERETEK = ((1000, 680), (1280, 800), (900, 640))
ALAP_IDO = 1_700_000_000
FELIRAT = "Tóparti nyár a hegyek alatt"


def _varj(app, leiras: str, feltetel, ido: float = 12.0) -> None:
    hatarido = time.monotonic() + ido
    while time.monotonic() < hatarido:
        app.processEvents()
        if feltetel():
            return
        time.sleep(0.01)
    raise RuntimeError(f"ido alatt nem allt elo: {leiras}")


def _pumpal(app, masodperc: float) -> None:
    hatarido = time.monotonic() + masodperc
    while time.monotonic() < hatarido:
        app.processEvents()
        time.sleep(0.01)


def _keptar(gyoker: Path) -> None:
    from PIL import Image
    from picasapy.metadata.iptc_writer import write_iptc_caption

    mappa = gyoker / "nyar"
    mappa.mkdir(parents=True, exist_ok=True)
    for i, (nev, szin) in enumerate(
        (
            ("a-ures.jpg", (70, 110, 160)),
            ("b-felirat.jpg", (170, 60, 50)),
            ("c-ini.png", (60, 140, 90)),
            ("d-vedett.jpg", (190, 150, 40)),
        )
    ):
        ut = mappa / nev
        kep = Image.new("RGB", (640, 480), szin)
        if nev.endswith(".png"):
            kep.save(ut, "PNG")
        else:
            kep.save(ut, "JPEG", quality=92)
        if nev == "b-felirat.jpg":
            write_iptc_caption(ut, FELIRAT)
        ido = ALAP_IDO + i
        os.utime(ut, (ido, ido))
    (mappa / ".picasa.ini").write_bytes(
        "[c-ini.png]\r\ncaption=Régi felirat\r\n".encode("utf-8")
    )
    (mappa / "d-vedett.jpg").chmod(0o444)


def _indit(picasapy: Path, munka: Path):
    for kulcs, konyvtar in (
        ("HOME", "home"),
        ("XDG_CONFIG_HOME", "xdg_config"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
    ):
        os.environ[kulcs] = str(munka / konyvtar)
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    keptar = munka / "keptar"
    _keptar(keptar)
    (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
    (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
        f"{keptar}\n", encoding="utf-8"
    )

    from PySide6.QtCore import QSettings, Qt
    from PySide6.QtGui import QGuiApplication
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
        raise RuntimeError("a magyar forditas nem toltheto be")
    beallitas = QSettings("PicasaPy", "PicasaPy")
    for kulcs, ertek in (
        ("general/language", "hu"),
        ("general/language_asked", True),
        ("view/paneSort", "name"),
        ("view/folderTreeView", False),
        ("view/thumbCaption", "none"),
    ):
        beallitas.setValue(kulcs, ertek)
    beallitas.sync()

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
        raise RuntimeError("a Main.qml betoltese sikertelen")
    ablak = state.engine.rootObjects()[0]
    ablak.resize(*MERETEK[0])
    ablak.show()
    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)
    kesz = [False]
    state.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    state.controller.start()
    _varj(qt_app, "a beolvasas befejezodik", lambda: kesz[0], 25.0)
    _pumpal(qt_app, 0.5)
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
        _pumpal(qt_app, 0.5)
    return qt_app, state, ablak, keptar / "nyar"


def _elem(gyoker, nev: str):
    from PySide6.QtCore import QObject

    elem = gyoker.findChild(QObject, nev)
    if elem is None:
        raise RuntimeError(f"hianyzik a QML elem: {nev}")
    return elem


def _doboz(elem) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        round(sarok.x()),
        round(sarok.y()),
        round(float(elem.property("width"))),
        round(float(elem.property("height"))),
    )


def _kattint_pont(ablak, app, x: int, y: int) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    _pumpal(app, 0.45)  # a dupla kattintas idoablaka
    QTest.mouseClick(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(x, y),
    )
    _pumpal(app, 0.1)


def _kattint(ablak, app, nev: str) -> None:
    x, y, szel, mag = _doboz(_elem(ablak, nev))
    _kattint_pont(ablak, app, x + szel // 2, y + mag // 2)


def _gepel(ablak, app, szoveg: str) -> None:
    from PySide6.QtCore import QEvent, Qt
    from PySide6.QtGui import QGuiApplication, QKeyEvent

    for jel in szoveg:
        for fajta in (QEvent.Type.KeyPress, QEvent.Type.KeyRelease):
            esemeny = QKeyEvent(
                fajta, Qt.Key.Key_unknown, Qt.KeyboardModifier.NoModifier, jel
            )
            QGuiApplication.sendEvent(ablak, esemeny)
    app.processEvents()


def _bill(ablak, app, kulcs) -> None:
    from PySide6.QtTest import QTest

    QTest.keyClick(ablak, kulcs)
    _pumpal(app, 0.15)


def _minden_kijelol(ablak, app) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    QTest.keyClick(ablak, Qt.Key.Key_A, Qt.KeyboardModifier.ControlModifier)
    app.processEvents()


def _allando_kep(app, ablak):
    hatarido = time.monotonic() + 20.0
    elozo, egyezes = None, 0
    kep = ablak.grabWindow()
    while time.monotonic() < hatarido:
        app.processEvents()
        time.sleep(0.05)
        kep = ablak.grabWindow()
        egyezes = egyezes + 1 if elozo is not None and kep == elozo else 0
        elozo = kep
        if egyezes >= 6:
            break
    return kep


def _sav_kep(app, ablak, kimenet: Path, nev: str, geometria: list[str]) -> None:
    """A feliratsáv kivágása: a fotóterület teljes szélessége, az alsó 21 px."""
    bar = _elem(ablak, "captionBar")
    x, y, szel, mag = _doboz(bar)
    gomb = _doboz(_elem(ablak, "captionToggleButton"))
    if not bar.property("visible"):
        # rejtett sávnál a kivágás a kapcsoló gomb sorából jön
        y = gomb[1] + gomb[3] + 4 - 21
        mag = 21
    kep = _allando_kep(app, ablak)
    kep.copy(x, y, szel, mag).save(str(kimenet / f"{nev}.png"), "PNG")
    elemek = [f"{nev} ablak={ablak.width()}x{ablak.height()} sav={x},{y},{szel}x{mag}"]
    for elemnev in ("captionField", "captionToggleButton", "captionTrashButton"):
        elemek.append(f"{elemnev}={','.join(map(str, _doboz(_elem(ablak, elemnev))))}")
    geometria.append(" ".join(elemek))


def _ir_allapot(sorok: list[str], nev: str, **ertekek) -> None:
    sorok.append(nev + " " + " ".join(f"{k}={v!r}" for k, v in ertekek.items()))


def _ini(mappa: Path) -> str:
    ut = mappa / ".picasa.ini"
    if not ut.is_file():
        return ""
    szoveg = ut.read_bytes().decode("utf-8", "replace")
    import re

    return re.sub(r"backuphash=\d+", "backuphash=N", szoveg)


def _iptc(ut: Path):
    from picasapy.metadata import read_file_metadata

    return read_file_metadata(ut).caption


def merj(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        for ut in munka.rglob("*"):
            if ut.is_file():
                ut.chmod(0o644)
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(picasapy / "src"))
    app, state, ablak, mappa = _indit(picasapy, munka)
    from PySide6.QtCore import QObject, QPoint, QPointF, QSettings, Qt
    from PySide6.QtTest import QTest

    geometria: list[str] = []
    meres: list[str] = []
    try:
        racs = _elem(ablak, "photoGrid")
        _varj(app, "a racs kepei", lambda: state.controller.photos.rowCount() >= 4)
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs.forceActiveFocus()
        app.processEvents()
        _bill(ablak, app, Qt.Key.Key_Return)
        nezo = _elem(ablak, "photoViewer")
        _varj(app, "a nezo nyitva", lambda: ablak.property("viewerOpen") is True)
        mezo = _elem(ablak, "captionField")
        helyorzo = _elem(ablak, "captionPlaceholder")
        kuka = _elem(ablak, "captionTrashButton")

        def index() -> int:
            return nezo.property("currentIndex")

        def lapoz(cel: int) -> None:
            if ablak.property("viewerOpen") is not True:
                # az Enter visszavitt a racsba: ujra valodi Enterrel nyitunk
                ablak.setProperty("selectedIndexes", [cel])
                ablak.setProperty("selectedIndex", cel)
                racs.forceActiveFocus()
                _bill(ablak, app, Qt.Key.Key_Return)
                _varj(app, "a nezo ujra nyitva", lambda: ablak.property("viewerOpen") is True)
            nezo.setProperty("currentIndex", cel)
            _pumpal(app, 0.4)

        def allapot(nev: str) -> None:
            _ir_allapot(
                meres,
                nev,
                index=index(),
                mezo=mezo.property("text"),
                fokusz=mezo.property("activeFocus"),
                helyorzo=helyorzo.property("visible"),
                kuka=kuka.property("enabled"),
                nyitva=ablak.property("viewerOpen"),
            )

        allapot("megnyitas-ures")
        for szel, mag in MERETEK:
            ablak.resize(szel, mag)
            _pumpal(app, 0.6)
            _sav_kep(app, ablak, kimenet, f"ures-{szel}x{mag}", geometria)
        ablak.resize(*MERETEK[0])
        _pumpal(app, 0.5)

        lapoz(1)
        allapot("megnyitas-felirattal")
        _sav_kep(app, ablak, kimenet, "felirat-1000x680", geometria)
        _allando_kep(app, ablak).save(str(kimenet / "ablak-felirat.png"), "PNG")
        lapoz(2)
        allapot("megnyitas-png-ini")

        # kattintas, gepeles, nyil es Enter
        lapoz(0)
        _kattint(ablak, app, "captionField")
        allapot("kattintas-utan")
        _gepel(ablak, app, "Uj felirat")
        allapot("gepeles-utan")
        _bill(ablak, app, Qt.Key.Key_Left)
        _bill(ablak, app, Qt.Key.Key_Right)
        _bill(ablak, app, Qt.Key.Key_Right)
        _bill(ablak, app, Qt.Key.Key_Space)
        _bill(ablak, app, Qt.Key.Key_Delete)
        allapot("nyil-szokoz-delete-szerkesztes-kozben")
        _sav_kep(app, ablak, kimenet, "szerkesztes-1000x680", geometria)
        _minden_kijelol(ablak, app)
        _gepel(ablak, app, "  Uj felirat  ")
        _bill(ablak, app, Qt.Key.Key_Return)
        _pumpal(app, 1.0)
        allapot("enter-utan")
        lapoz(0)
        _ir_allapot(
            meres,
            "enter-utan-lemez",
            iptc=_iptc(mappa / "a-ures.jpg"),
            ini=_ini(mappa),
        )

        # Esc elveti
        _kattint(ablak, app, "captionField")
        _minden_kijelol(ablak, app)
        _gepel(ablak, app, "eldobando")
        _bill(ablak, app, Qt.Key.Key_Escape)
        _pumpal(app, 0.6)
        allapot("esc-utan")
        _ir_allapot(meres, "esc-utan-lemez", iptc=_iptc(mappa / "a-ures.jpg"))

        # valtozatlan szoveg nem ir
        lapoz(0)
        mtime = (mappa / "a-ures.jpg").stat().st_mtime_ns
        _kattint(ablak, app, "captionField")
        _bill(ablak, app, Qt.Key.Key_Return)
        _pumpal(app, 0.6)
        _ir_allapot(
            meres,
            "valtozatlan-enter",
            irt=(mappa / "a-ures.jpg").stat().st_mtime_ns != mtime,
        )

        # a fotora kattintas ment
        lapoz(2)
        _kattint(ablak, app, "captionField")
        _minden_kijelol(ablak, app)
        _gepel(ablak, app, "PNG felirat")
        x, y, szel, mag = _doboz(mezo)
        _kattint_pont(ablak, app, 640, 300)
        _pumpal(app, 1.0)
        allapot("fotora-kattintas-utan")
        _ir_allapot(meres, "fotora-kattintas-lemez", ini=_ini(mappa))

        # lapozas a felso sav nyilaval mentes a regi kepre
        lapoz(0)
        _kattint(ablak, app, "captionField")
        _minden_kijelol(ablak, app)
        _gepel(ablak, app, "lapozas elott")
        _kattint(ablak, app, "viewerNextButton")
        _pumpal(app, 1.0)
        allapot("kovetkezo-gomb-utan")
        _ir_allapot(
            meres,
            "kovetkezo-gomb-lemez",
            regi=_iptc(mappa / "a-ures.jpg"),
            uj=_iptc(mappa / "b-felirat.jpg"),
        )

        # irasvedett JPEG: ini
        lapoz(3)
        _kattint(ablak, app, "captionField")
        _gepel(ablak, app, "vedett felirat")
        _bill(ablak, app, Qt.Key.Key_Return)
        _pumpal(app, 1.0)
        _ir_allapot(
            meres,
            "vedett-enter",
            nyitva=ablak.property("viewerOpen"),
        )
        _ir_allapot(
            meres,
            "vedett-lemez",
            iptc=_iptc(mappa / "d-vedett.jpg"),
            ini=_ini(mappa),
        )

        # ures szoveg torli
        lapoz(2)
        _kattint(ablak, app, "captionField")
        _minden_kijelol(ablak, app)
        _bill(ablak, app, Qt.Key.Key_Delete)
        _bill(ablak, app, Qt.Key.Key_Return)
        _pumpal(app, 1.0)
        allapot("ures-enter-utan")
        _ir_allapot(meres, "ures-enter-lemez", ini=_ini(mappa))

        # a kuka: kerdes, Nem, majd Igen
        lapoz(1)
        _kattint(ablak, app, "captionTrashButton")
        _varj(
            app,
            "a torles kerdese",
            lambda: _elem(ablak, "captionTrashDialog").property("opened"),
        )
        dialog = _elem(ablak, "captionTrashDialog")
        hatter = dialog.property("background")
        fokusz = app.focusWindow().activeFocusItem() if app.focusWindow() else None
        _ir_allapot(
            meres,
            "kuka-kerdes",
            cim=dialog.property("title"),
            uzenet=_elem(ablak, "captionTrashMessageLabel").property("text"),
            igen=_elem(ablak, "captionTrashYesButton").property("text"),
            nem=_elem(ablak, "captionTrashNoButton").property("text"),
            fokusz=None if fokusz is None else fokusz.objectName(),
        )
        kep = _allando_kep(app, ablak)
        dx, dy, dsz, dm = _doboz(hatter)
        kep.copy(dx, dy, dsz, dm).save(str(kimenet / "kuka-kerdes.png"), "PNG")
        geometria.append(f"kuka-kerdes doboz={dx},{dy},{dsz}x{dm}")
        for elemnev in (
            "captionTrashMessageLabel",
            "captionTrashYesButton",
            "captionTrashNoButton",
        ):
            geometria.append(
                f"kuka-kerdes {elemnev}={','.join(map(str, _doboz(_elem(ablak, elemnev))))}"
            )
        _bill(ablak, app, Qt.Key.Key_Return)
        _pumpal(app, 0.6)
        _ir_allapot(
            meres,
            "kuka-enter-utan",
            nyitva=dialog.property("opened"),
            iptc=_iptc(mappa / "b-felirat.jpg"),
        )
        _kattint(ablak, app, "captionTrashButton")
        _varj(app, "a kerdes ujra", lambda: dialog.property("opened"))
        _bill(ablak, app, Qt.Key.Key_Escape)
        _pumpal(app, 0.6)
        _ir_allapot(
            meres,
            "kuka-esc-utan",
            nyitva=dialog.property("opened"),
            nezo=ablak.property("viewerOpen"),
        )
        _kattint(ablak, app, "captionTrashButton")
        _varj(app, "a kerdes harmadszor", lambda: dialog.property("opened"))
        _kattint(ablak, app, "captionTrashYesButton")
        _pumpal(app, 1.0)
        allapot("kuka-igen-utan")
        _ir_allapot(meres, "kuka-igen-lemez", iptc=_iptc(mappa / "b-felirat.jpg"))

        # a kapcsolo
        _kattint(ablak, app, "captionToggleButton")
        _pumpal(app, 0.6)
        _ir_allapot(
            meres,
            "kapcsolo-ki",
            sav=_elem(ablak, "captionBar").property("visible"),
            gomb=_elem(ablak, "captionToggleButton").property("visible"),
            beallitas=QSettings("PicasaPy", "PicasaPy").value("view/captionVisible"),
        )
        _sav_kep(app, ablak, kimenet, "rejtett-1000x680", geometria)
        _kattint(ablak, app, "captionToggleButton")
        _pumpal(app, 0.6)
        _ir_allapot(
            meres,
            "kapcsolo-be",
            sav=_elem(ablak, "captionBar").property("visible"),
            beallitas=QSettings("PicasaPy", "PicasaPy").value("view/captionVisible"),
        )
    finally:
        (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", "utf-8")
        (kimenet / "meres.txt").write_text(
            "\n".join(meres).replace(str(munka), "<munka>") + "\n", "utf-8"
        )
        for sor in meres + geometria:
            print(sor)
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    merj(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
