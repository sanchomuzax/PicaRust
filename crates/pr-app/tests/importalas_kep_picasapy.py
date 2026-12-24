"""A #629 Importálás panel PicasaPy-offscreen referenciái (#629).

Magyar főablak:
- `picasapy-toolbar.png` (1000x680): a főablak eszköztárának Importálás gombja;
- `picasapy-importalas-ures.png` (1013x800, a panel legkisebb szélessége): a megnyitott üres panel;
- `picasapy-importalas-forras.png` (1013x800): beolvasott forrásmappával (1 duplikátum + 2 új fotó),
  kézi mappanévvel (`Nyaralas`) és előnézettel;
- `picasapy-importalas-kijelolt.png` (1013x800): ugyanez, miután a második kép (`uj1.jpg`) ki lett
  jelölve; az offscreen Open Sans a pipa jelét nem rajzolja ki, csak a kijelölő keret látszik;
- `picasapy-import-bezaras.png`: a futó háttérmunka melletti kilépési kérdés (#685);
- `picasapy-import-sugo-opciok.png` és `picasapy-import-gorgetosav.png`: az "Opciók" buboréksúgója
  és 14 képnél a bélyegrács görgetősávja (#685);
- `picasapy-import-video-raw.png` (`--csak-video-raw` kapcsolóval, külön indítás): nem dekódolható
  videó és előnézet nélküli RAW a rácsban (#685);
- `geometria.txt`: a mért vezérlők `név x y szélesség magasság` sorai.

Használat:

    python3 -B crates/pr-app/tests/importalas_kep_picasapy.py \
        --picasapy "$PICASAPY_ROOT" \
        --munka .tmp/picasapy-importalas \
        --kimenet crates/pr-app/referencia/picasapy-importalas

A videó/RAW képhez ugyanez a parancs a `--csak-video-raw` kapcsolóval még egyszer.
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

import racs_kep_picasapy as racs

ABlak_SZELES = 1000
TOOLBAR_MAGAS = 680
PANEL_MAGAS = 800

GEOMETRIA = (
    "toolbarImportButton",
    "importSourceDialog",
    "importSourceFromMenu",
    "importSourcePathText",
    "importSourceMediaFilterBox",
    "importSourceAutoExcludeCheckBox",
    "importSourceUploadCheckBox",
    "importSourceOptionsButton",
    "importSourceExcludeAllButton",
    "importSourceIncludeAllButton",
    "importSourcePreviousButton",
    "importSourceNextButton",
    "importSourcePreviewGrid",
    "importSourceLargePreviewPane",
    "importSourceLargePreviewControls",
    "importSourceFolderMenu",
    "importSourceRecentDestBox",
    "importSourceResizeBox",
    "importSourceChooseDestButton",
    "importSourceDestPathText",
    "importSourceNamingManualRadio",
    "importSourceManualNameField",
    "importSourceManualTipText",
    "importSourceNamingByDateRadio",
    "importSourceNamingTodayRadio",
    "importSourceAfterLeaveRadio",
    "importSourceAfterDeleteCopiedRadio",
    "importSourceAfterDeleteAllRadio",
    "importSourceStartButton",
    "importSourceSelectedButton",
    "importSourceCloseButton",
)


def _var(alkalmazas, db: int = 20) -> None:
    for _ in range(db):
        alkalmazas.processEvents()
        time.sleep(0.02)


def _varj_feltetelre(alkalmazas, feltetel, masodperc: float = 10.0) -> None:
    hatarido = time.monotonic() + masodperc
    while not feltetel() and time.monotonic() < hatarido:
        alkalmazas.processEvents()
        time.sleep(0.02)
    if not feltetel():
        raise RuntimeError("Idotullepes a feltetelre varva")


def _ment_jpg(ut: Path, meret: tuple[int, int], szin: tuple[int, int, int]) -> None:
    from PIL import Image

    ut.parent.mkdir(parents=True, exist_ok=True)
    Image.new("RGB", meret, szin).save(ut, format="JPEG", quality=92)


def _bejar(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from _bejar(gyerek)


def _geometria_sorok(ablak, elemek_nevei: tuple[str, ...]) -> list[str]:
    from PySide6.QtCore import QPointF

    talalt = {}
    for e in _bejar(ablak.contentItem()):
        nev = e.objectName()
        if nev and nev not in talalt:
            talalt[nev] = e
    sorok: list[str] = []
    for nev in elemek_nevei:
        elem = talalt.get(nev)
        if elem is None:
            sorok.append(f"{nev} - - - -")
            continue
        sarok = elem.mapToScene(QPointF(0, 0))
        sorok.append(
            f"{nev} {sarok.x():.1f} {sarok.y():.1f} {elem.width():.1f} {elem.height():.1f}"
        )
    return sorok


def _elem(ablak, nev: str):
    return next(e for e in _bejar(ablak.contentItem()) if e.objectName() == nev)


def _sugo_es_gorgetosav(qt_app, ablak, dialog, munka: Path, kimenet: Path) -> list[str]:
    """Az "Opciók" gomb buboréksúgója és 14 képnél a bélyegrács görgetősávja (#685).

    Az offscreen platform nem ad rámutatást, ezért a súgót a gomb csatolt
    `ToolTip.show` hívása nyitja meg, a saját `helpText` feliratával.
    """
    from PySide6.QtCore import QPointF
    from PySide6.QtQml import QQmlExpression, qmlContext

    sorok: list[str] = []

    gomb = _elem(ablak, "importSourceOptionsButton")
    kifejezes = QQmlExpression(qmlContext(gomb), gomb, "ToolTip.show(helpText, 100000)")
    kifejezes.evaluate()
    if kifejezes.hasError():
        raise RuntimeError(kifejezes.error().toString())
    _var(qt_app, 40)
    hatter = _elem(ablak, "picasaToolTipHatter")
    sarok = hatter.mapToScene(QPointF(0, 0))
    hely = (round(sarok.x()), round(sarok.y()), round(hatter.width()), round(hatter.height()))
    ablak.grabWindow().copy(*hely).save(str(kimenet / "picasapy-import-sugo-opciok.png"))
    sorok.append("sugo-opciok {} {} {} {}".format(*hely))
    QQmlExpression(qmlContext(gomb), gomb, "ToolTip.hide()").evaluate()
    _var(qt_app, 20)

    forras = munka / "forras14"
    _ment_jpg(forras / "dup1.jpg", (240, 180), (40, 100, 170))
    for sorszam in range(13):
        _ment_jpg(forras / f"uj{sorszam:02}.jpg", (240, 180), (10 + sorszam * 15, 80, 120))
    dialog.useSourceFolder(str(forras), False)
    _varj_feltetelre(
        qt_app,
        lambda: not bool(dialog.property("scanning"))
        and int(dialog.property("previewCount")) == 14,
        20.0,
    )
    _var(qt_app, 45)
    racs = _elem(ablak, "importSourcePreviewGrid")
    sarok = racs.mapToScene(QPointF(0, 0))
    hely = (
        round(sarok.x() + racs.width()) - 10,
        round(sarok.y()),
        10,
        round(racs.height()),
    )
    ablak.grabWindow().copy(*hely).save(str(kimenet / "picasapy-import-gorgetosav.png"))
    sorok.append("gorgetosav {} {} {} {}".format(*hely))

    return sorok


def _video_raw(qt_app, ablak, dialog, munka: Path, kimenet: Path) -> None:
    """Nem dekódolható videó és előnézet nélküli RAW a rácsban: a PicasaPy helykitöltője (#685).

    Külön indításban fut: ugyanabban a folyamatban a bélyegkép-szolgáltató az azonos URL-ű korábbi
    forrás képeit adná vissza.
    """
    from PySide6.QtCore import QPointF

    forras = munka / "forras_video"
    forras.mkdir(parents=True, exist_ok=True)
    (forras / "minta.mp4").write_bytes(b"video without a frame")
    (forras / "minta.nef").write_bytes(b"raw without a preview")
    dialog.useSourceFolder(str(forras), False)
    _varj_feltetelre(
        qt_app,
        lambda: not bool(dialog.property("scanning"))
        and int(dialog.property("previewCount")) == 2,
        20.0,
    )
    _var(qt_app, 150)
    racs = _elem(ablak, "importSourcePreviewGrid")
    sarok = racs.mapToScene(QPointF(0, 0))
    hely = (round(sarok.x()) + 2, round(sarok.y()) + 4, 152, 72)
    kimenet.mkdir(parents=True, exist_ok=True)
    ablak.grabWindow().copy(*hely).save(str(kimenet / "picasapy-import-video-raw.png"))
    print("video-raw {} {} {} {}".format(*hely))


def kepet_keszit(picasapy: Path, munka: Path, kimenet: Path, csak_video_raw: bool) -> None:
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
    forras = munka / "forras"
    cel = munka / "cel"
    keptar.mkdir(parents=True, exist_ok=True)
    forras.mkdir(parents=True, exist_ok=True)
    cel.mkdir(parents=True, exist_ok=True)

    _ment_jpg(keptar / "Album1" / "dup1.jpg", (240, 180), (40, 100, 170))
    _ment_jpg(forras / "dup1.jpg", (240, 180), (40, 100, 170))
    _ment_jpg(forras / "uj1.jpg", (240, 180), (190, 45, 45))
    _ment_jpg(forras / "uj2.jpg", (180, 240), (45, 160, 65))

    beallitas = munka / "xdg_config" / "picasapy"
    beallitas.mkdir(parents=True, exist_ok=True)
    (beallitas / "WatchedFolders.txt").write_text(f"{keptar}\n", encoding="utf-8")

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree
    from PySide6.QtCore import QPoint, QPointF, QSettings, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtTest import QTest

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
        ("import/defaultdestination", ""),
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
    ablak.resize(ABlak_SZELES, TOOLBAR_MAGAS)
    ablak.show()

    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)
    kesz = [False]
    state.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    state.controller.start()
    _varj_feltetelre(qt_app, lambda: kesz[0], 20.0)
    _var(qt_app, 30)

    kimenet.mkdir(parents=True, exist_ok=True)
    kep_toolbar = ablak.grabWindow()
    if (kep_toolbar.width(), kep_toolbar.height()) != (ABlak_SZELES, TOOLBAR_MAGAS):
        raise RuntimeError("varatlan toolbar kepmeret")
    kep_toolbar.save(str(kimenet / "picasapy-toolbar.png"))

    geometria_toolbar = _geometria_sorok(ablak, ("toolbarImportButton",))

    # Nyitas az eszkoztar Importalas gombjara valo kattintassal 1000x800-as ablakban
    ablak.resize(ABlak_SZELES, PANEL_MAGAS)
    _var(qt_app, 20)
    import_gomb = next(
        e for e in _bejar(ablak.contentItem()) if e.objectName() == "toolbarImportButton"
    )
    kozep = import_gomb.mapToScene(
        QPointF(import_gomb.width() / 2, import_gomb.height() / 2)
    )
    QTest.mouseClick(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(int(kozep.x()), int(kozep.y())),
    )
    _varj_feltetelre(qt_app, lambda: bool(ablak.property("importPanelOpen")), 5.0)
    _var(qt_app, 30)

    dialog = next(
        e for e in _bejar(ablak.contentItem()) if e.objectName() == "importSourceDialog"
    )
    if csak_video_raw:
        _video_raw(qt_app, ablak, dialog, munka, kimenet)
        ablak.setProperty("visible", False)
        _var(qt_app, 5)
        return
    dialog.setProperty("destFolder", "")
    _var(qt_app, 25)
    kep_ures = ablak.grabWindow()
    kep_ures.save(str(kimenet / "picasapy-importalas-ures.png"))
    geometria_ures = _geometria_sorok(ablak, GEOMETRIA)

    # Forrasmappa beolvasasa + kezi mappanev
    dialog.setProperty("destFolder", str(cel))
    dialog.useSourceFolder(str(forras), False)
    _varj_feltetelre(
        qt_app,
        lambda: not bool(dialog.property("scanning"))
        and int(dialog.property("previewCount")) == 3,
        10.0,
    )
    dialog.setProperty("manualFolderName", "Nyaralas")
    _var(qt_app, 45)
    # A nagy előnézet alatti teljes útvonal a gépfüggő (és személyes) mappát írná a
    # verziózott képre: semleges relatív név kerül a helyére.
    fajlinfo = next(
        e for e in _bejar(ablak.contentItem())
        if e.objectName() == "importSourceFileInfoText"
    )
    fajlinfo.setProperty("text", "forras/dup1.jpg")
    _var(qt_app, 10)
    kep_forras = ablak.grabWindow()
    kep_forras.save(str(kimenet / "picasapy-importalas-forras.png"))
    geometria_forras = _geometria_sorok(ablak, GEOMETRIA)

    # Kijelolt belyegkep: a masodik kep (az elso uj) kijelolese, zold pipaval (#629)
    dialog.togglePreviewSelection(str(forras / "uj1.jpg"), 1)
    _var(qt_app, 30)
    kep_kijelolt = ablak.grabWindow()
    kep_kijelolt.save(str(kimenet / "picasapy-importalas-kijelolt.png"))

    # Folyó háttérmunka melletti bezárási kérdés (#685): a PicasaPy valódi
    # `MainWindowCommands.kilepes` párbeszédét nyitjuk meg, és csak magát a
    # párbeszéd 332x134 képpontos területét mentjük. A főablak mögötte gépútvonalat
    # is mutat, ezért a teljes kép nem kerül a referenciák közé.
    exit_loader = next(
        e for e in _bejar(ablak.contentItem()) if e.objectName() == "exitConfirmDialogLoader"
    )
    exit_loader.askExit()
    _varj_feltetelre(qt_app, lambda: exit_loader.property("item") is not None, 5.0)
    _var(qt_app, 5)
    ablak.grabWindow().copy(341, 334, 332, 134).save(
        str(kimenet / "picasapy-import-bezaras.png")
    )
    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    _var(qt_app, 15)

    # Import előtti bezárási kérdés (#777): nyitott panelnél, még nem importált képekkel.
    bef_loader = _elem(ablak, "importBeforeCloseDialogLoader")
    ablak.kilepes()
    _varj_feltetelre(
        qt_app,
        lambda: bef_loader.property("item") is not None
        and bool(bef_loader.property("item").property("visible")),
        5.0,
    )
    _var(qt_app, 15)
    igen_gomb = _elem(ablak, "importBeforeCloseYesButton")
    dial_tartalom = igen_gomb.parentItem().parentItem().parentItem()
    sarok = dial_tartalom.mapToScene(QPointF(0, 0))
    dial_x = round(sarok.x()) - 6
    dial_y = round(sarok.y()) - 6
    dial_szel = round(dial_tartalom.width()) + 12
    dial_mag = round(dial_tartalom.height()) + 12
    ablak.grabWindow().copy(dial_x, dial_y, dial_szel, dial_mag).save(
        str(kimenet / "picasapy-import-bezaras-elott.png")
    )
    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    _var(qt_app, 15)

    geometria_685 = _sugo_es_gorgetosav(qt_app, ablak, dialog, munka, kimenet)
    geometria_685.append(f"bezaras-elott {dial_x} {dial_y} {dial_szel} {dial_mag}")

    szoveg = ["# toolbar (1000x680)"] + geometria_toolbar
    szoveg += ["", f"# ures ({kep_ures.width()}x{kep_ures.height()})"] + geometria_ures
    szoveg += ["", f"# forras ({kep_forras.width()}x{kep_forras.height()})"] + geometria_forras
    szoveg += ["", "# sugo es gorgetosav (#685), kivagas: x y szelesseg magassag"] + geometria_685
    (kimenet / "geometria.txt").write_text("\n".join(szoveg) + "\n", encoding="utf-8")

    ablak.setProperty("visible", False)
    _var(qt_app, 5)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", ".")),
        help="a PicasaPy forras vagy gyoker utvonala",
    )
    parser.add_argument("--munka", required=True, type=Path, help="munkamappa")
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-importalas",
        help="kimeneti referenciamappa",
    )
    parser.add_argument(
        "--csak-video-raw",
        action="store_true",
        help="csak a videó és az előnézet nélküli RAW rácsképe (külön indítás)",
    )
    args = parser.parse_args()
    kepet_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka,
        args.kimenet.resolve(),
        args.csak_video_raw,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
