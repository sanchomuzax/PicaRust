#!/usr/bin/env python3
"""A régi Picasa mappáinak PicasaPy-mérése (#333).

Futtatás a PicasaPy saját Pythonjával:

    PYTHONDONTWRITEBYTECODE=1 python -B crates/pr-app/tests/picasa_atvetel_meres.py

A futtatás a PicasaPy felderítőjét (`scanner/discovery.py`), két párbeszédét
(`PicasaImportDialog.qml`, `PicasaDataImportDialog.qml`) és a valódi vezérlőit
(`DiscoveryController`, `PicasaImportController`) méri. Minden tesztmappa a
munkafa `.tmp/` könyvtárába kerül. A `--check` csak összeveti a beágyazott
Rust-táblát a friss méréssel.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path

sys.dont_write_bytecode = True

_MUNKAFA = Path(__file__).resolve().parents[3]
_ALAP_PICASAPY = Path.home() / "Documents" / "PicasaPy"
_TABLA = _MUNKAFA / "crates/pr-app/tests/data/picasa_atvetel_meres_tesztek.rs"
_FEJLEC = """\
// GENERÁLT FÁJL: a `tests/picasa_atvetel_meres.py` futtatott PicasaPy-kimenete.
// Kézzel ne szerkeszd; a mérő `--check` kapcsolója bájtra veti össze.
"""


def _picasapy_commit(gyoker: Path) -> str:
    if (gyoker / ".git").exists():
        eredmeny = subprocess.run(
            ["git", "-C", str(gyoker), "rev-parse", "--short=9", "HEAD"],
            check=True,
            capture_output=True,
            text=True,
        )
        return eredmeny.stdout.strip()
    if _TABLA.is_file():
        szoveg = _TABLA.read_text(encoding="utf-8")
        talalat = re.search(r'pub const PICASAPY_COMMIT: &str = "([^"]+)";', szoveg)
        if talalat:
            return talalat.group(1)
    return "pillanatkep"


def _rust_str(ertek: str) -> str:
    tiszta = (
        ertek.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")
    )
    return f'"{tiszta}"'

def _rust_opt_str(ertek: str | None) -> str:
    return "None" if ertek is None else f"Some({_rust_str(ertek)})"

@contextmanager
def _csere(objektum, nev: str, uj):
    regi = getattr(objektum, nev)
    setattr(objektum, nev, uj)
    try:
        yield
    finally:
        setattr(objektum, nev, regi)

def _varj_feldolgozasra(alkalmazas, vezérlő, feltetel=None) -> None:
    vezérlő.waitForBackgroundWorkers(timeout_s=5.0)
    for _ in range(10):
        alkalmazas.processEvents()
        if feltetel is None or feltetel():
            break


def _keresesi_meres(gyoker: Path, root: Path) -> dict[str, object]:
    from picasapy.scanner import discovery

    kereses_root = root / "kereses"
    localappdata = kereses_root / "WinLocalAppData"
    home = kereses_root / "Home"
    wineprefix = kereses_root / "CustomPrefix"
    windows_old = kereses_root / "WindowsOld"
    extra_direct = kereses_root / "ExtraDirect" / "Picasa2Albums"
    extra_google = kereses_root / "ExtraGoogle"
    extra_appdata = kereses_root / "ExtraAppData"

    # Natív Windows
    for p in (
        localappdata / "Google" / "Picasa2",
        localappdata / "Google" / "Picasa2Albums",
    ):
        p.mkdir(parents=True, exist_ok=True)
    (localappdata / "Google" / "Picasa2Albums" / "WatchedFolders.txt").write_text(
        "/win/fotok\n", encoding="utf-8"
    )

    # Wine (~/.wine): két felhasználó, az egyiknél XP, a másiknál Vista+ útvonal
    anna_appdata = (
        home / ".wine" / "drive_c" / "users" / "anna" / "Local Settings" / "Application Data"
    )
    bela_appdata = home / ".wine" / "drive_c" / "users" / "bela" / "AppData" / "Local"
    for p in (
        anna_appdata / "Google" / "Picasa2",
        anna_appdata / "Google" / "Picasa2Albums",
        bela_appdata / "Google" / "Picasa2Albums",
    ):
        p.mkdir(parents=True, exist_ok=True)
    (anna_appdata / "Google" / "Picasa2Albums" / "WatchedFolders.txt").write_text(
        "/anna/fotok\n", encoding="utf-8"
    )
    (bela_appdata / "Google" / "Picasa2Albums" / "WatchedFolders.txt").write_text(
        "/bela/fotok\n", encoding="utf-8"
    )

    # Külön WINEPREFIX, kisbetűs alkönyvtárakkal
    kata_picasa2 = (
        wineprefix / "drive_c" / "users" / "kata" / "AppData" / "Local" / "google" / "picasa2"
    )
    kata_picasa2.mkdir(parents=True, exist_ok=True)

    # Korábbi Windows (Windows.old): XP és Vista+ profil
    xp_picasa2 = (
        windows_old
        / "Documents and Settings"
        / "xpuser"
        / "Local Settings"
        / "Application Data"
        / "Google"
        / "Picasa2"
    )
    vista_albums = (
        windows_old / "Users" / "vistauser" / "AppData" / "Local" / "Google" / "Picasa2Albums"
    )
    xp_picasa2.mkdir(parents=True, exist_ok=True)
    vista_albums.mkdir(parents=True, exist_ok=True)
    (vista_albums / "watchedfolders.txt").write_text("/vista/fotok\n", encoding="utf-8")

    # Kézi jelöltek:
    # 1. közvetlen Picasa2Albums (WatchedFolders.txt-vel, picasa2_dir=None marad!)
    extra_direct.mkdir(parents=True, exist_ok=True)
    (extra_direct / "WatchedFolders.txt").write_text("/extra/direct\n", encoding="utf-8")
    # 2. közvetlen Google mappa
    (extra_google / "Picasa2").mkdir(parents=True, exist_ok=True)
    (extra_google / "Picasa2Albums").mkdir(parents=True, exist_ok=True)
    # 3. AppData szülő
    (extra_appdata / "Google" / "Picasa2").mkdir(parents=True, exist_ok=True)
    # 4. Duplikátum (anna Picasa2Albums mappája közvetlenül megadva)
    dup_anna = anna_appdata / "Google" / "Picasa2Albums"

    def _rel(path: Path | None) -> str | None:
        if path is None:
            return None
        return "$/" + path.relative_to(kereses_root).as_posix()

    def _serialize(items):
        return [
            (
                item.label.replace(str(kereses_root), "$"),
                _rel(item.picasa2_dir),
                _rel(item.picasa2albums_dir),
                _rel(item.watched_folders_file),
            )
            for item in items
        ]

    extras = (extra_direct, extra_google, extra_appdata, dup_anna)
    with _csere(discovery, "_platform", lambda: "linux"):
        with _csere(os, "environ", {}):
            linux_talalatok = discovery.discover_installations(
                extra_candidates=extras,
                home=home,
                wineprefix=wineprefix,
                windows_old=windows_old,
                localappdata=None,
            )
    with _csere(discovery, "_platform", lambda: "win32"):
        with _csere(os, "environ", {"LOCALAPPDATA": str(localappdata)}):
            win_talalatok = discovery.discover_installations(
                extra_candidates=extras,
                home=home,
                wineprefix=wineprefix,
                windows_old=windows_old,
                localappdata=None,
            )

    return {
        "discovery_linux": _serialize(linux_talalatok),
        "discovery_windows": _serialize(win_talalatok),
    }


def _qml_meres(gyoker: Path, root: Path) -> dict[str, object]:
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QT_QUICK_BACKEND", "software")
    os.environ.setdefault("QML_DISABLE_DISK_CACHE", "1")
    os.environ["TMPDIR"] = str(_MUNKAFA / ".tmp")
    os.environ["XDG_CACHE_HOME"] = str(_MUNKAFA / ".tmp" / "picasa-atvetel-cache")

    from PySide6 import QtQuick  # noqa: F401 - QQuickItem konverter regisztrálása
    from PySide6.QtCore import QMetaObject, QObject, Qt, QUrl, Slot
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent, QQmlEngine

    from picasapy.app import discovery_controller as dc_mod
    from picasapy.app.discovery_controller import DiscoveryController
    from picasapy.app.picasa_import_controller import PicasaImportController
    from picasapy.pmpimport.db3_atvetel import AtvetelJelentes
    from picasapy.pmpimport.remap import PathRemapper
    from picasapy.scanner.discovery import PicasaInstallation, discover_installations

    class MemoriaBeallitas:
        def __init__(self, initial=None):
            self.data = dict(initial or {})

        def value(self, key, default=None):
            return self.data.get(key, default)

        def setValue(self, key, value):
            self.data[key] = value

    class Mappavezerlo(QObject):
        @Slot(str)
        def addWatchedFolder(self, path):
            self.hozzaadott.append(path)

        def __init__(self):
            super().__init__()
            self.hozzaadott: list[str] = []

    alkalmazas = QGuiApplication.instance() or QGuiApplication([])
    engine = QQmlApplicationEngine()
    engine.addImportPath(str(gyoker / "src/picasapy/app/qml"))
    komponensek = []
    gyokerek = []

    def create_cpp(component: QQmlComponent) -> QObject:
        if component.isError():
            raise RuntimeError("\n".join(error.toString() for error in component.errors()))
        obj = component.create()
        if obj is None:
            raise RuntimeError("\n".join(error.toString() for error in component.errors()))
        QQmlEngine.setObjectOwnership(obj, QQmlEngine.ObjectOwnership.CppOwnership)
        gyokerek.append(obj)
        return obj

    def ajanlat_dialogus():
        wrapper = QQmlComponent(engine)
        wrapper.setData(
            b"""\
import QtQuick
import QtQuick.Window
import PicasaPy 1.0
Window {
    id: host
    visible: true
    width: 800
    height: 600
    property alias picasaDialog: importDialog
    PicasaImportDialog { id: importDialog; anchors.centerIn: parent }
}
""",
            QUrl(),
        )
        komponensek.append(wrapper)
        host = create_cpp(wrapper)
        dialog = host.findChild(QObject, "picasaImportDialog")
        if dialog is None:
            raise RuntimeError("A Picasa import dialógus nem található a mérőablakban.")
        return dialog

    # 1. Felállítjuk a zárt teszttelepítéseket (duplikált javaslatokkal és csak-Albums ággal)
    appdata = root / "Local"
    google = appdata / "Google"
    picasa2 = google / "Picasa2"
    albums = google / "Picasa2Albums"
    csak_albums_dir = root / "CsakAlbums"
    valid = root / "fotok"
    invalid = root / "hianyzik"
    for folder in (picasa2, albums, csak_albums_dir, valid):
        folder.mkdir(parents=True, exist_ok=True)
    watched_1 = albums / "WatchedFolders.txt"
    watched_1.write_text(f"{valid}\n{invalid}\n", encoding="utf-8")
    watched_2 = csak_albums_dir / "WatchedFolders.txt"
    watched_2.write_text(f"{valid}\n", encoding="utf-8")

    with _csere(dc_mod, "alapertelmezett_lekepezes", PathRemapper.azonos_lekepezes):
        installations_albums_first = (
            PicasaInstallation(
                label="CsakAlbums",
                picasa2_dir=None,
                picasa2albums_dir=csak_albums_dir,
                watched_folders_file=watched_2,
            ),
            *discover_installations(
                extra_candidates=(appdata,),
                home=root / "ures-home",
                wineprefix=root / "ures-prefix",
                windows_old=root / "ures-windows-old",
                localappdata=root / "ures-local-appdata",
            ),
        )
        assert len(installations_albums_first) == 2

        # 2. Valódi DiscoveryController mérése
        atvett_gyokerek: list[str] = []
        settings = MemoriaBeallitas()
        finder = DiscoveryController(
            add_folder=lambda p: atvett_gyokerek.append(p),
            settings=settings,
        )
        folder_controller = Mappavezerlo()
        engine.rootContext().setContextProperty("discoveryController", finder)
        engine.rootContext().setContextProperty("controller", folder_controller)

        # startupOfferDone értelmezése különböző beállítás-értékekre
        parse_cases = []
        for kulcs_ertek in (None, False, True, "true", "1", "  TRUE  ", "yes", "0", "false"):
            proba_beallitas = None if kulcs_ertek is None else MemoriaBeallitas(
                {DiscoveryController.STARTUP_OFFER_KEY: kulcs_ertek}
            )
            proba_dc = DiscoveryController(add_folder=lambda _: None, settings=proba_beallitas)
            parse_cases.append(
                (
                    "None" if kulcs_ertek is None else str(kulcs_ertek),
                    bool(proba_dc._startup_offer_done()),
                )
            )

        dialog = ajanlat_dialogus()
        adopt = dialog.findChild(QObject, "picasaImportAdoptButton")
        lista = dialog.findChild(QObject, "picasaImportFolderList")
        status_label = dialog.findChild(QObject, "picasaImportStatus")
        assert adopt is not None and lista is not None and status_label is not None

        # A PicasaImportDialog gombjainak felkutatása szöveg alapján
        gombok = dialog.findChildren(QObject)
        browse_btn = next(
            g for g in gombok if g.property("text") == "Browse manually..." and g.metaObject().className().startswith("PicasaButton")
        )
        not_now_btn = next(
            g for g in gombok if g.property("text") == "Not now" and g.metaObject().className().startswith("PicasaButton")
        )

        # Induláskori felfedezés találattal (valódi DiscoveryController + worker)
        with _csere(dc_mod, "discover_installations", lambda: installations_albums_first):
            finder.discoverAtStartup()
            _varj_feldolgozasra(alkalmazas, finder, lambda: bool(dialog.property("visible")))
        startup_with_installation_visible = bool(dialog.property("visible"))
        startup_key_set_after_first = bool(settings.value(DiscoveryController.STARTUP_OFFER_KEY))
        dedup_count = int(lista.property("count"))

        # Második discoverAtStartup() már nem indul el
        hivasok_2 = []
        with _csere(dc_mod, "discover_installations", lambda: (hivasok_2.append(1) or ())):
            finder.discoverAtStartup()
            _varj_feldolgozasra(alkalmazas, finder)
        second_startup_runs = len(hivasok_2) > 0

        # Vegyes kijelölés: a második sort (invalid) kikapcsoljuk, Adopt -> csak a valid megy át
        dialog.close()
        alkalmazas.processEvents()
        with _csere(dc_mod, "discover_installations", lambda: installations_albums_first):
            finder.openImportDialog()
            _varj_feldolgozasra(alkalmazas, finder, lambda: int(lista.property("count")) == 2)
        def _osszes_item(elem):
            lista_ki = [elem]
            for gyerek in elem.childItems():
                lista_ki.extend(_osszes_item(gyerek))
            return lista_ki

        content_item = lista.property("contentItem")
        checkboxok = []
        for _ in range(20):
            alkalmazas.processEvents()
            checkboxok = [
                g
                for g in _osszes_item(content_item)
                if g.property("checked") is not None
                and hasattr(g, "toggled")
                and g.parentItem() is not None
                and g.parentItem().property("index") in (0, 1)
            ]
            if len(checkboxok) == 2:
                break
        assert len(checkboxok) == 2, f"talalt checkboxok: {[c.metaObject().className() for c in checkboxok]}"
        invalid_cb = next(
            cb for cb in checkboxok
            if cb.parentItem() is not None and cb.parentItem().property("path") == str(invalid)
        )
        invalid_cb.click()
        alkalmazas.processEvents()
        assert not bool(invalid_cb.property("checked"))
        atvett_gyokerek.clear()
        QMetaObject.invokeMethod(adopt, "clicked", Qt.ConnectionType.DirectConnection)
        alkalmazas.processEvents()
        partial_adopt_paths = list(atvett_gyokerek)
        assert partial_adopt_paths == [str(valid)], f"partial_adopt_paths={partial_adopt_paths}"
        partial_adopt_closes = not bool(dialog.property("visible"))

        # Érvénytelen mappa kijelölve továbbadódik
        with _csere(dc_mod, "discover_installations", lambda: installations_albums_first):
            dialog.openAndDiscover()
            _varj_feldolgozasra(alkalmazas, finder, lambda: int(lista.property("count")) == 2)
        atvett_gyokerek.clear()
        QMetaObject.invokeMethod(adopt, "clicked", Qt.ConnectionType.DirectConnection)
        alkalmazas.processEvents()
        adopt_enabled_invalid = bool(adopt.property("enabled"))
        adopt_invalid_forwarded = str(invalid) in atvett_gyokerek

        # adoptWatchedFolders üres útvonalat szűri
        atvett_gyokerek.clear()
        finder.adoptWatchedFolders(["", str(valid)])
        adopt_skips_empty = atvett_gyokerek == [str(valid)]

        # Not now bezár és nem vesz át semmit
        with _csere(dc_mod, "discover_installations", lambda: installations_albums_first):
            dialog.openAndDiscover()
            _varj_feldolgozasra(alkalmazas, finder, lambda: int(lista.property("count")) == 2)
        atvett_gyokerek.clear()
        QMetaObject.invokeMethod(not_now_btn, "clicked", Qt.ConnectionType.DirectConnection)
        alkalmazas.processEvents()
        not_now_closes = not bool(dialog.property("visible"))
        not_now_adopted_none = len(atvett_gyokerek) == 0

        # Induláskori felfedezés találat nélkül: láthatatlan, de startupOfferDone=True
        settings_empty = MemoriaBeallitas()
        finder_empty = DiscoveryController(add_folder=lambda _: None, settings=settings_empty)
        engine.rootContext().setContextProperty("discoveryController", finder_empty)
        with _csere(dc_mod, "discover_installations", lambda: ()):
            finder_empty.discoverAtStartup()
            _varj_feldolgozasra(alkalmazas, finder_empty)
        startup_without_installation_visible = bool(dialog.property("visible"))
        startup_done_even_without_match = bool(
            settings_empty.value(DiscoveryController.STARTUP_OFFER_KEY)
        )

        # Induláskori hiba elnyelése vs interaktív hiba
        def _hibas_felderito():
            raise OSError("teszt hiba")

        with _csere(dc_mod, "discover_installations", _hibas_felderito):
            finder_err = DiscoveryController(add_folder=lambda _: None, settings=MemoriaBeallitas())
            engine.rootContext().setContextProperty("discoveryController", finder_err)
            finder_err.discoverAtStartup()
            _varj_feldolgozasra(alkalmazas, finder_err)
            startup_error_visible = bool(dialog.property("visible"))
            startup_error_text = str(dialog.property("discoveryError"))

            # Interaktív nyitás még startupOfferDone=True mellett is fut
            finder_err.openImportDialog()
            _varj_feldolgozasra(
                alkalmazas,
                finder_err,
                lambda: len(str(dialog.property("discoveryError"))) > 0,
            )
            interactive_error_text = str(dialog.property("discoveryError"))

        # Üres hibaszöveg nem hagyja hibaállapotban a statusLabel-t
        dialog.setProperty("discoveryError", "")
        alkalmazas.processEvents()
        empty_error_status = str(status_label.property("text"))

        # Nincs javaslat (interaktív üres keresés)
        engine.rootContext().setContextProperty("discoveryController", finder)
        with _csere(dc_mod, "discover_installations", lambda: ()):
            dialog.openAndDiscover()
            _varj_feldolgozasra(
                alkalmazas,
                finder,
                lambda: not bool(dialog.property("searching")) and bool(dialog.property("searched")),
            )
        no_proposals_adopt_enabled = bool(adopt.property("enabled"))
        no_proposals_status = str(status_label.property("text"))

        finder.waitForBackgroundWorkers(timeout_s=5.0)
        finder_empty.waitForBackgroundWorkers(timeout_s=5.0)
        finder_err.waitForBackgroundWorkers(timeout_s=5.0)

    # 3. Valódi PicasaImportController + PicasaDataImportDialog.qml mérése
    csak_albums_controller = PicasaImportController(
        felderito=lambda: (
            PicasaInstallation(
                label="CsakAlbums",
                picasa2_dir=None,
                picasa2albums_dir=csak_albums_dir,
                watched_folders_file=watched_2,
            ),
        )
    )
    only_albums_detected = csak_albums_controller.detectedDataFolder()

    hivasok: list[tuple[str, ...]] = []
    hiba_mod = {"dob": False}

    def _meres_olvaso(db3, remapper):
        hivasok.append(("olvaso", str(db3)))
        if hiba_mod["dob"]:
            raise RuntimeError("db3 hiba")
        return ()

    def _meres_atvevo(rekordok):
        hivasok.append(("atvevo",))
        return AtvetelJelentes(mappak=2, kulcsszo=3, hely=1, arc=4, kihagyott=5)

    real_data_controller = PicasaImportController(
        felderito=lambda: installations_albums_first,
        olvaso=_meres_olvaso,
        atvevo=_meres_atvevo,
    )
    detected_folder = real_data_controller.detectedDataFolder()
    url_local_from_file = real_data_controller.localPathFromUrl(QUrl.fromLocalFile(str(picasa2)))
    url_local_percent = real_data_controller.localPathFromUrl(
        QUrl("file:///picasa/Picasa2%20Adat")
    )
    url_non_file = real_data_controller.localPathFromUrl(QUrl("https://example.com/Picasa2"))

    engine.rootContext().setContextProperty("picasaImportController", real_data_controller)
    data_qml = gyoker / "src/picasapy/app/qml/PicasaPy/PicasaDataImportDialog.qml"
    data_component = QQmlComponent(engine, QUrl.fromLocalFile(str(data_qml)))
    komponensek.append(data_component)
    data_dialog = create_cpp(data_component)

    data_dialog.open()
    alkalmazas.processEvents()
    source_field = data_dialog.findChild(QObject, "picasaImportSourceFolderField")
    import_button = data_dialog.findChild(QObject, "picasaImportStartButton")
    close_button = data_dialog.findChild(QObject, "picasaImportCloseButton")
    browse_button = data_dialog.findChild(QObject, "picasaImportBrowseButton")
    source_folder_dialog = data_dialog.findChild(QObject, "picasaImportSourceFolderDialog")
    headline = data_dialog.findChild(QObject, "picasaImportHeadline")
    result_label = data_dialog.findChild(QObject, "picasaImportResult")
    assert all(
        x is not None
        for x in (
            source_field,
            import_button,
            close_button,
            browse_button,
            source_folder_dialog,
            headline,
            result_label,
        )
    )

    prefilled = str(source_field.property("text"))
    idle_headline = str(headline.property("text"))
    close_idle_text = str(close_button.property("text"))
    close_idle_enabled = bool(close_button.property("enabled"))
    browse_idle_enabled = bool(browse_button.property("enabled"))
    folder_dialog_title = str(source_folder_dialog.property("title"))

    # Tallózott mappa kiválasztása bezárás nélkül írja be a helyi utat
    manual_picked_dir = root / "KezzelValasztott"
    manual_picked_dir.mkdir(parents=True, exist_ok=True)
    source_folder_dialog.open()
    alkalmazas.processEvents()
    source_folder_dialog.setProperty("selectedFolder", QUrl.fromLocalFile(str(manual_picked_dir)))
    source_folder_dialog.accepted.emit()
    source_folder_dialog.close()
    alkalmazas.processEvents()
    browse_updated_field = str(source_field.property("text"))
    browse_keeps_dialog_open = bool(data_dialog.property("visible"))

    # Futás közbeni gombállapotok
    real_data_controller._set_running(True)
    alkalmazas.processEvents()
    import_disabled_while_running = not bool(import_button.property("enabled"))
    close_running_text = str(close_button.property("text"))
    close_running_enabled = bool(close_button.property("enabled"))
    browse_running_enabled = bool(browse_button.property("enabled"))
    running_headline = str(headline.property("text"))
    real_data_controller._set_running(False)
    alkalmazas.processEvents()

    # Üres mezővel: automatikus import az első felismert Picasa2 mappán
    source_field.setProperty("text", "   ")
    empty_source_enabled = bool(import_button.property("enabled"))
    hivasok.clear()
    data_dialog.startImport()
    _varj_feldolgozasra(alkalmazas, real_data_controller, lambda: bool(data_dialog.property("finished")))
    empty_source_called_picasa2 = ("olvaso", str(picasa2)) in hivasok
    finished_headline = str(headline.property("text"))
    finished_result_visible = bool(result_label.property("visible"))
    finished_result_text = str(result_label.property("text"))

    # Nem létező útvonallal is engedélyezett, és kézi import indul
    invalid_manual = _MUNKAFA / ".tmp" / "picasa-mappa-hianyzik"
    source_field.setProperty("text", str(invalid_manual))
    invalid_source_enabled = bool(import_button.property("enabled"))
    hivasok.clear()
    data_dialog.startImport()
    _varj_feldolgozasra(alkalmazas, real_data_controller, lambda: bool(data_dialog.property("finished")))
    invalid_source_called_manual = ("olvaso", str(invalid_manual)) in hivasok

    # Hibakódok és egyedi hiba a valódi vezérlőn
    real_data_controller.startManualImport("", "Z:\\", "")
    alkalmazas.processEvents()
    err_manual_source = str(data_dialog.property("lastError"))
    err_manual_source_headline = str(headline.property("text"))

    real_data_controller.startManualImport(str(picasa2), "Z:\\", "")
    alkalmazas.processEvents()
    err_manual_mapping = str(data_dialog.property("lastError"))
    err_manual_mapping_headline = str(headline.property("text"))

    hiba_mod["dob"] = True
    data_dialog.startImport()
    _varj_feldolgozasra(
        alkalmazas,
        real_data_controller,
        lambda: len(str(data_dialog.property("lastError"))) > 0,
    )
    err_runtime_text = str(data_dialog.property("lastError"))
    err_runtime_headline = str(headline.property("text"))
    hiba_mod["dob"] = False

    # Nincs telepítés ág (noInstallationFound -> nothingFound)
    empty_data_controller = PicasaImportController(felderito=lambda: ())
    engine.rootContext().setContextProperty("picasaImportController", empty_data_controller)
    data_dialog.open()
    source_field.setProperty("text", "")
    data_dialog.startImport()
    _varj_feldolgozasra(
        alkalmazas,
        empty_data_controller,
        lambda: bool(data_dialog.property("nothingFound")),
    )
    nothing_found_flag = bool(data_dialog.property("nothingFound"))
    nothing_found_headline = str(headline.property("text"))

    # OK gomb bezárja az ablakot
    QMetaObject.invokeMethod(close_button, "clicked", Qt.ConnectionType.DirectConnection)
    alkalmazas.processEvents()
    close_ok_closes = not bool(data_dialog.property("visible"))

    real_data_controller.waitForBackgroundWorkers(timeout_s=5.0)
    empty_data_controller.waitForBackgroundWorkers(timeout_s=5.0)
    data_dialog.close()
    dialog.close()
    engine.deleteLater()
    alkalmazas.processEvents()

    return {
        "startup_offer_key": DiscoveryController.STARTUP_OFFER_KEY,
        "startup_offer_parse_cases": parse_cases,
        "startup_with_installation_visible": startup_with_installation_visible,
        "startup_key_set_after_first": startup_key_set_after_first,
        "second_startup_runs": second_startup_runs,
        "startup_without_installation_visible": startup_without_installation_visible,
        "startup_done_even_without_match": startup_done_even_without_match,
        "startup_error_visible": startup_error_visible,
        "startup_error_text": startup_error_text,
        "interactive_error_text": interactive_error_text,
        "empty_error_status_not_empty": len(empty_error_status) > 0,
        "dedup_count": dedup_count,
        "partial_adopt_only_valid": partial_adopt_paths == [str(valid)],
        "partial_adopt_closes": partial_adopt_closes,
        "adopt_skips_empty": adopt_skips_empty,
        "not_now_closes": not_now_closes,
        "not_now_adopted_none": not_now_adopted_none,
        "invalid_folder_exists": invalid.is_dir(),
        "adopt_enabled_with_invalid_folder": adopt_enabled_invalid,
        "adopt_forwards_invalid_folder": adopt_invalid_forwarded,
        "no_proposals_adopt_enabled": no_proposals_adopt_enabled,
        "no_proposals_shows_manual_hint": "browse for its folder by hand" in no_proposals_status,
        "only_albums_detected_empty": only_albums_detected == "",
        "detected_folder_is_first_picasa2": detected_folder == str(picasa2),
        "data_dialog_prefills_detected_folder": prefilled == str(picasa2),
        "url_local_from_file_matches": url_local_from_file == str(picasa2),
        "url_local_percent": url_local_percent,
        "url_non_file": url_non_file,
        "browse_idle_enabled": browse_idle_enabled,
        "browse_running_enabled": browse_running_enabled,
        "folder_dialog_title": folder_dialog_title,
        "browse_updated_field": browse_updated_field == str(manual_picked_dir),
        "browse_keeps_dialog_open": browse_keeps_dialog_open,
        "close_idle_text": close_idle_text,
        "close_idle_enabled": close_idle_enabled,
        "close_running_text": close_running_text,
        "close_running_enabled": close_running_enabled,
        "close_ok_closes": close_ok_closes,
        "idle_headline": idle_headline,
        "running_headline": running_headline,
        "finished_headline": finished_headline,
        "finished_result_visible": finished_result_visible,
        "finished_result_text": finished_result_text,
        "nothing_found_flag": nothing_found_flag,
        "nothing_found_headline": nothing_found_headline,
        "err_manual_source": err_manual_source,
        "err_manual_source_headline": err_manual_source_headline,
        "err_manual_mapping": err_manual_mapping,
        "err_manual_mapping_headline": err_manual_mapping_headline,
        "err_runtime_text": err_runtime_text,
        "err_runtime_headline": err_runtime_headline,
        "import_enabled_with_empty_source": empty_source_enabled,
        "empty_source_action": "auto" if empty_source_called_picasa2 else "other",
        "import_enabled_with_invalid_source": invalid_source_enabled,
        "invalid_source_action": "manual" if invalid_source_called_manual else "other",
        "import_disabled_while_running": import_disabled_while_running,
    }


def _mappaszuro_meres(gyoker: Path, root: Path) -> dict[str, object]:
    """A valódi `AppController.addWatchedFolder` döntései (nem kicserélt csonk).

    Az Átvétel gomb és a kézi tallózás a PicasaPyban ezen a függvényen át
    fogadja be a mappát: a döntést (üres, már figyelt gyökér, nem mappa) a
    vezérlő hozza, és `watchedFolderRejected` jelzéssel indokolja."""
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QT_QUICK_BACKEND", "software")
    os.environ.setdefault("QML_DISABLE_DISK_CACHE", "1")

    from PySide6.QtCore import QSettings
    from PySide6.QtGui import QGuiApplication

    from picasapy.app.controller import AppController
    from picasapy.app.thumbnail_provider import ThumbnailProvider
    from picasapy.index import open_index, sync_tree
    from picasapy.thumbs import ThumbnailCache

    alkalmazas = QGuiApplication.instance() or QGuiApplication([])
    szuro = root / "szuro"
    konyvtar = szuro / "kepek"
    almappa = konyvtar / "alma"
    uj_mappa = szuro / "masik"
    hianyzo = szuro / "nincs-ilyen"
    for mappa in (konyvtar, almappa, uj_mappa):
        mappa.mkdir(parents=True, exist_ok=True)
    adatbazis = szuro / "index.db"
    with open_index(adatbazis) as kapcsolat:
        sync_tree(kapcsolat, konyvtar)
    beallitas = QSettings(str(szuro / "s.ini"), QSettings.Format.IniFormat)
    vezerlo = AppController(
        adatbazis,
        (str(konyvtar),),
        ThumbnailProvider(ThumbnailCache(szuro / "th", size=32)),
        settings=beallitas,
    )
    elutasitasok: list[tuple[str, str]] = []
    vezerlo.watchedFolderRejected.connect(lambda ut, ok: elutasitasok.append((ut, ok)))

    def proba(ut: str) -> tuple[bool, str]:
        elotte_gyokerek = len(vezerlo._roots)
        elotte_elutasitasok = len(elutasitasok)
        vezerlo.addWatchedFolder(ut)
        _varj_feldolgozasra(alkalmazas, vezerlo)
        okok = [ok for _, ok in elutasitasok[elotte_elutasitasok:]]
        return len(vezerlo._roots) > elotte_gyokerek, (okok[0] if okok else "")

    ures_felvett, ures_ok = proba("")
    azonos_felvett, azonos_ok = proba(str(konyvtar))
    almappa_felvett, almappa_ok = proba(str(almappa))
    hianyzo_felvett, hianyzo_ok = proba(str(hianyzo))
    uj_felvett, uj_ok = proba(str(uj_mappa))
    ismetelt_felvett, ismetelt_ok = proba(str(uj_mappa))
    vezerlo.waitForBackgroundWorkers(timeout_s=10.0)
    alkalmazas.processEvents()
    return {
        "watched_filter_empty_accepted": ures_felvett,
        "watched_filter_empty_reason": ures_ok,
        "watched_filter_same_root_accepted": azonos_felvett,
        "watched_filter_same_root_reason": azonos_ok,
        "watched_filter_subfolder_accepted": almappa_felvett,
        "watched_filter_subfolder_reason": almappa_ok,
        "watched_filter_missing_accepted": hianyzo_felvett,
        "watched_filter_missing_reason": hianyzo_ok,
        "watched_filter_new_folder_accepted": uj_felvett,
        "watched_filter_new_folder_reason": uj_ok,
        "watched_filter_repeat_accepted": ismetelt_felvett,
        "watched_filter_repeat_reason": ismetelt_ok,
    }


def meres(gyoker: Path) -> dict[str, object]:
    sys.path.insert(0, str(gyoker / "src"))

    scratch = _MUNKAFA / ".tmp"
    scratch.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="picasa-atvetel-", dir=scratch) as ideiglenes:
        root = Path(ideiglenes)
        kereses = _keresesi_meres(gyoker, root)
        qml = _qml_meres(gyoker, root)
        mappaszuro = _mappaszuro_meres(gyoker, root)
        return {"commit": _picasapy_commit(gyoker), **kereses, **qml, **mappaszuro}


def rust_tabla(adatok: dict[str, object]) -> str:
    sorok = [_FEJLEC, f'pub const PICASAPY_COMMIT: &str = {_rust_str(str(adatok["commit"]))};\n']
    kihagy = {"commit", "startup_offer_parse_cases", "discovery_linux", "discovery_windows"}
    for key, val in adatok.items():
        if key in kihagy:
            continue
        if isinstance(val, bool):
            sorok.append(f"pub const {key.upper()}: bool = {str(val).lower()};\n")
        elif isinstance(val, int):
            sorok.append(f"pub const {key.upper()}: usize = {val};\n")
        elif isinstance(val, str):
            egysoros = f"pub const {key.upper()}: &str = {_rust_str(val)};\n"
            if len(egysoros.rstrip("\n")) > 100:
                sorok.append(f"pub const {key.upper()}: &str =\n    {_rust_str(val)};\n")
            else:
                sorok.append(egysoros)

    sorok.append("pub const STARTUP_OFFER_PARSE_CASES: &[(&str, bool)] = &[\n")
    for nyers, vart in adatok["startup_offer_parse_cases"]:
        sorok.append(f"    ({_rust_str(nyers)}, {str(vart).lower()}),\n")
    sorok.append("];\n")

    sorok.append(
        "pub type TelepitesMinta = (\n"
        "    &'static str,\n"
        "    Option<&'static str>,\n"
        "    Option<&'static str>,\n"
        "    Option<&'static str>,\n"
        ");\n"
    )
    for kulcs, nev in (("discovery_linux", "DISCOVERY_LINUX_MINTA"), ("discovery_windows", "DISCOVERY_WINDOWS_MINTA")):
        sorok.append(f"pub const {nev}: &[TelepitesMinta] = &[\n")
        for cimke, p2, p2a, wf in adatok[kulcs]:
            sorok.append(f"    ({_rust_str(cimke)}, {_rust_opt_str(p2)}, {_rust_opt_str(p2a)}, {_rust_opt_str(wf)}),\n")
        sorok.append("];\n")
    return "".join(sorok)

def main() -> int:
    elemzo = argparse.ArgumentParser(description=__doc__)
    elemzo.add_argument("--picasapy-root", type=Path, default=_ALAP_PICASAPY)
    elemzo.add_argument("--check", action="store_true", help="csak összevetés a beágyazott táblával")
    elemzo.add_argument("--output", type=Path, default=_TABLA)
    args = elemzo.parse_args()
    gyoker = args.picasapy_root.resolve()
    if not (gyoker / "src/picasapy/app/qml/PicasaPy/PicasaImportDialog.qml").is_file():
        raise SystemExit(f"A PicasaPy párbeszédei nem találhatók: {gyoker}")
    kimenet = rust_tabla(meres(gyoker))
    if args.check:
        try:
            jelenlegi = args.output.read_text(encoding="utf-8")
        except OSError as hiba:
            print(f"A beágyazott Rust-tábla nem olvasható: {hiba}", file=sys.stderr)
            return 1
        if jelenlegi != kimenet:
            print("A beágyazott Rust-tábla eltér a futtatott PicasaPy-méréstől.", file=sys.stderr)
            return 1
        print(f"PicasaPy-mérés egyezik: {adatok_nev(kimenet)}")
        return 0
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(kimenet, encoding="utf-8")
    print(f"Mért PicasaPy-tábla írva: {args.output.relative_to(_MUNKAFA)}")
    return 0


def adatok_nev(tabla: str) -> str:
    return next(sor.split('"')[1] for sor in tabla.splitlines() if sor.startswith("pub const PICASAPY_COMMIT"))


if __name__ == "__main__":
    raise SystemExit(main())
