"""A #548 PicasaPy-offscreen referenciái: a mappasor húzási célként és az áthelyezés párbeszédei.

Magyar főablak 1000x680-ban, a rácsmérő szintetikus képtárán. A képek mellé a
`geometria.txt` a párbeszédek és a célsor helyét írja (`név x y szélesség magasság`).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/athelyezes_kep_picasapy.py --munka .tmp/picasapy-athelyezes

A `--csak-naptar` csak a dátummező lenyíló naptárát veszi fel (`uj-mappa-naptar.png`), a
`--csak-zene` csak az új mappa ablakát bejelölt zenével (`uj-mappa-zene.png`, #562), a
`--csak-atnevezes` csak az Átnevezés ablakát üres és bejelölt jelölőkkel (#702); mindegyik a
`geometria.txt` többi sorát meghagyja.
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

import racs_kep_picasapy as racs

CEL_URL = "file:///kepek/Nyaralas"
# az első bélyegkép közepe az 1000x680-as főablakban
KEP_PONT = (320, 250)


def _var(alkalmazas, db: int = 20) -> None:
    for _ in range(db):
        alkalmazas.processEvents()
        time.sleep(0.02)


def _indit(picasapy: Path, munka: Path):
    """A PicasaPy főablaka a közös próbaképtárral; a lépések a rácsmérőéi."""
    sys.path.insert(0, str(racs._picasapy_src(picasapy)))
    for kulcs, ertek in (
        ("QT_QPA_PLATFORM", "offscreen"),
        ("QT_QUICK_BACKEND", "software"),
        ("QML_DISABLE_DISK_CACHE", "1"),
        ("QT_QPA_PLATFORMTHEME", ""),
    ):
        os.environ[kulcs] = ertek
    for kulcs, nev in (
        ("HOME", "home"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
        ("XDG_CONFIG_HOME", "xdg_config"),
    ):
        os.environ[kulcs] = str(munka / nev)
        (munka / nev).mkdir(parents=True, exist_ok=True)
    keptar = munka / "keptar"
    racs.keptar_keszit(keptar, picasapy)
    beallitas = munka / "xdg_config" / "picasapy"
    beallitas.mkdir(parents=True, exist_ok=True)
    (beallitas / "WatchedFolders.txt").write_text(f"{keptar}\n", encoding="utf-8")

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

    elso = _startup_step_read_arguments(["picasapy", str(keptar)], None)
    timeline, argv = _indulasi_idovonal(elso.argv)
    state = app_mod._startup_step_prepare_state(
        elso, argv, timeline, parse_launch_arguments(argv), argv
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
    kesz = [False]
    state.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    state.controller.start()
    hatarido = time.monotonic() + 20.0
    while not kesz[0] and time.monotonic() < hatarido:
        _var(qt_app, 1)
    _var(qt_app, 40)
    return qt_app, state, ablak, keptar


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    # csak a naptár képe (a többi referencia marad), a geometria sora frissül
    parser.add_argument("--csak-naptar", action="store_true")
    # csak a bejelölt zenéjű ablak (#562): a Tallózás gomb élő állapota
    parser.add_argument("--csak-zene", action="store_true")
    # csak az Átnevezés ablaka (#702)
    parser.add_argument("--csak-atnevezes", action="store_true")
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-athelyezes",
    )
    args = parser.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, state, ablak, keptar = _indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    geometria: list[str] = []

    def kifejezes(targy, szoveg: str):
        e = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = e.evaluate()
        if e.hasError():
            raise RuntimeError(e.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def keres(nev: str) -> QObject:
        targy = parbeszedek.findChild(QObject, nev)
        if targy is None:
            raise RuntimeError(f"nincs ilyen elem: {nev}")
        return targy

    def ment(nev: str) -> None:
        _var(qt_app)
        kep = ablak.grabWindow()
        if not kep.save(str(args.kimenet / f"{nev}.png")):
            raise RuntimeError(f"nem menthető: {nev}")

    def naptar_kep() -> None:
        """A dátummező naptára: valódi kattintás a mező naptárjelére."""
        d = keres("moveToNewFolderDialog")
        kifejezes(d, f'openFor(["{kep}"], "2024-07-15T10:00:00")')
        _var(qt_app, 30)
        jel = d.findChild(QObject, "folderPropertiesDateCalendarButton")
        jx = kifejezes(jel, "mapToItem(null, width / 2, height / 2).x")
        jy = kifejezes(jel, "mapToItem(null, width / 2, height / 2).y")
        gomb, modosito = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
        QTest.mouseClick(ablak, gomb, modosito, QPoint(int(jx), int(jy)))
        _var(qt_app, 30)
        naptar = d.findChild(QObject, "folderPropertiesCalendar")
        if naptar is None or not naptar.property("visible"):
            raise RuntimeError("a naptar nem nyilt meg")
        x = kifejezes(naptar, "contentItem.parent.mapToItem(null, 0, 0).x")
        y = kifejezes(naptar, "contentItem.parent.mapToItem(null, 0, 0).y")
        sz, m = naptar.property("width"), naptar.property("height")
        geometria.append(f"uj-mappa-naptar {x:.0f} {y:.0f} {sz:.0f} {m:.0f}")
        # a súgó ne takarjon a képen: az egér a bal alsó sarokba kerül
        QTest.mouseMove(ablak, QPoint(5, 675))
        ment("uj-mappa-naptar")

    def zene_kep() -> None:
        """Az ablak bejelölt zenével: valódi kattintás a jelölőnégyzetre."""
        d = keres("moveToNewFolderDialog")
        kifejezes(d, f'openFor(["{kep}"], "2024-07-15T10:00:00")')
        _var(qt_app, 30)
        jelolo = d.findChild(QObject, "folderPropertiesUseMusic")
        jx = kifejezes(jelolo, "mapToItem(null, 7, height / 2).x")
        jy = kifejezes(jelolo, "mapToItem(null, 7, height / 2).y")
        gomb, modosito = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
        QTest.mouseClick(ablak, gomb, modosito, QPoint(int(jx), int(jy)))
        _var(qt_app, 30)
        tallozas = d.findChild(QObject, "folderPropertiesMusicBrowseButton")
        if tallozas is None or not tallozas.property("enabled"):
            raise RuntimeError("a Tallozas gomb nem elt fel")
        x = kifejezes(tallozas, "mapToItem(null, 0, 0).x")
        y = kifejezes(tallozas, "mapToItem(null, 0, 0).y")
        sz, m = tallozas.property("width"), tallozas.property("height")
        geometria.append(f"uj-mappa-zene-gomb {x:.0f} {y:.0f} {sz:.0f} {m:.0f}")
        # rámutatás-árnyék ne legyen a képen: az egér a bal alsó sarokba kerül
        QTest.mouseMove(ablak, QPoint(5, 675))
        ment("uj-mappa-zene")
        kifejezes(d, "close()")
        _var(qt_app, 20)

    def geometria_frissit(nev: str) -> None:
        """A `geometria.txt` `nev` sora cserélődik, a többi marad."""
        fajl = args.kimenet / "geometria.txt"
        regi = fajl.read_text(encoding="utf-8").splitlines() if fajl.exists() else []
        sorok = [sor for sor in regi if not sor.startswith(f"{nev} ")]
        fajl.write_text("\n".join(sorok + geometria) + "\n", encoding="utf-8")
        print("\n".join(geometria))

    # a fájlműveleti párbeszédek lusta betöltésűek
    parbeszedek = kifejezes(ablak, "fileOpsDialogs.ensure()")
    _var(qt_app, 10)
    kep = str(keptar / "2024-nyar" / "kep-0.jpg").replace('"', "")
    if args.csak_naptar:
        naptar_kep()
        geometria_frissit("uj-mappa-naptar")
        os._exit(0)
    if args.csak_zene:
        zene_kep()
        geometria_frissit("uj-mappa-zene-gomb")
        os._exit(0)

    if args.csak_atnevezes:
        d = keres("renameManyDialog")
        kifejezes(d, "openFor([0])")
        # a név mind a két képen „kep”, végig kijelölve, ahogy a megnyitás hagyja
        mezo = keres("renameManyField")
        mezo.setProperty("text", "kep")
        kifejezes(mezo, "selectAll()")
        _var(qt_app, 30)
        x = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).x")
        y = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).y")
        sz, m = d.property("width"), d.property("height")
        geometria.append(f"atnevezes {x:.0f} {y:.0f} {sz:.0f} {m:.0f}")
        ment("atnevezes")
        for jelolo in ("renameManyDateCheck", "renameManySizeCheck"):
            keres(jelolo).setProperty("checked", True)
        ment("atnevezes-jelolok")
        print(keres("renameManySampleLabel").property("text"))
        geometria_frissit("atnevezes")
        os._exit(0)

    # a célsor: a második mappa sora, fölötte egy húzás
    def bejar(elem):
        yield elem
        for gyerek in elem.childItems():
            yield from bejar(gyerek)

    sorok = [
        elem
        for elem in bejar(ablak.contentItem())
        if elem.objectName().startswith("folderDropArea_") and elem.objectName().endswith("2025-tel")
    ]
    if not sorok:
        nevek = [e.objectName() for e in bejar(ablak.contentItem()) if "folder" in e.objectName()]
        raise RuntimeError(f"nincs folderDropArea a 2025-tel sorhoz: {sorted(set(nevek))[:20]}")
    terulet = sorok[0]
    sarok = terulet.mapToScene(QPointF(0, 0))
    szel, mag = terulet.property("width"), terulet.property("height")
    geometria.append(f"celsor {sarok.x():.0f} {sarok.y():.0f} {szel:.0f} {mag:.0f}")
    pont = QPoint(int(sarok.x() + szel / 2), int(sarok.y() + mag / 2))
    ment("nyugalmi")
    # valódi egérhúzás az első bélyegképről a mappasorra
    honnan = QPoint(*KEP_PONT)
    gomb, modosito = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
    # a PicasaPy csak a már kijelölt képet húzza: előbb kattintás, majd a dupla
    # kattintás idejének kivárása után lenyomás
    QTest.mouseClick(ablak, gomb, modosito, honnan)
    _var(qt_app, 40)
    QTest.mousePress(ablak, gomb, modosito, honnan, 1000)
    for lepes in range(1, 13):
        kozben = honnan + (pont - honnan) * (lepes / 12)
        QTest.mouseMove(ablak, kozben)
        _var(qt_app, 2)
    if not terulet.property("containsDrag"):
        ment("huzas-hiba")
        raise RuntimeError("a celsor nem erzekeli a huzast")
    ment("huzas-cel")
    QTest.mouseMove(ablak, honnan)
    _var(qt_app, 3)
    QTest.mouseRelease(ablak, gomb, modosito, honnan)
    _var(qt_app, 10)

    def parbeszed(nev: str, nyitas: str, fajlnev: str) -> None:
        d = keres(nev)
        kifejezes(d, nyitas)
        _var(qt_app, 30)
        x = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).x")
        y = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).y")
        sz = kifejezes(d, "width")
        m = kifejezes(d, "height")
        geometria.append(f"{fajlnev} {x:.0f} {y:.0f} {sz:.0f} {m:.0f}")
        ment(fajlnev)
        kifejezes(d, "close()")
        _var(qt_app, 20)

    parbeszed("moveConfirmDialog", f'openFor(["{kep}"], "{CEL_URL}")', "megerosites")
    parbeszed("duplicateNamesDialog", f'openFor("move", ["{kep}"], "{CEL_URL}")', "utkozes")
    parbeszed("batchSummaryDialog", 'showFor("move", 1, 1, 0, "")', "osszegzes")
    parbeszed("batchProgressDialog", f'report("move", "{CEL_URL}", 1, 3, 0)', "halad")
    parbeszed("moveToNewFolderDialog", f'openFor(["{kep}"], "2024-07-15T10:00:00")', "uj-mappa")

    naptar_kep()
    zene_kep()

    (args.kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    print("\n".join(geometria))
    os._exit(0)


if __name__ == "__main__":
    main()
