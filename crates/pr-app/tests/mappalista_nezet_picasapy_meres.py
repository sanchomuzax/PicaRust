"""A mappalista nézetmenüjének futtatott PicasaPy-mérése (#324).

A mérő a PicasaPy valódi kódját futtatja:
- `FolderHierarchyController` (`folder_hierarchy_controller.py`, `folder_hierarchy.py`)
- `FolderViewMixin` (`controller_folder_view_mixin.py`)
- `sorted_folder_rows` (`folder_list_model.py`, `model_helpers.py`)
- `PicasaFolderViewMenu.qml` és `FolderListContextMenu.qml` (a `PicasaViewMenu.qml`-en keresztül)

Futtatás a repó gyökeréből:

    python3 -B crates/pr-app/tests/mappalista_nezet_picasapy_meres.py \\
        --picasapy <PicasaPy gyökér> > crates/pr-app/tests/data/mappalista_nezet_picasapy_meres.rs

Bájtra összevetés a beágyazott táblával:

    python3 -B crates/pr-app/tests/mappalista_nezet_picasapy_meres.py \\
        --picasapy <PicasaPy gyökér> \\
        --check crates/pr-app/tests/data/mappalista_nezet_picasapy_meres.rs
"""

from __future__ import annotations

import argparse
import os
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

sys.dont_write_bytecode = True

GYOKER = Path(__file__).resolve().parents[3]
NS_PER_MP = 1_000_000_000
ALAP_IDO_MP = 1_700_000_000

MENU_TETEL_NEVEK = (
    "menuViewFlatFolderView",
    "menuViewTreeView",
    "menuViewSortByDate",
    "menuViewSortByRecent",
    "menuViewSortBySize",
    "menuViewSortByName",
    "menuViewSortReverse",
    "menuViewShortcutDesktop",
    "menuViewShortcutMyDocuments",
    "menuViewShortcutMyPictures",
    "menuViewShortcutMyComputer",
    "menuViewAlbumThumbnails",
    "menuViewSimplifiedTreeView",
)

HELYI_TETEL_NEVEK = (
    "toolbarFolderListMenuSortByDate",
    "toolbarFolderListMenuSortByChanged",
    "toolbarFolderListMenuSortBySize",
    "toolbarFolderListMenuSortByName",
    "toolbarFolderListMenuSortReverse",
    "toolbarFolderListMenuDesktop",
    "toolbarFolderListMenuMyDocuments",
    "toolbarFolderListMenuMyPictures",
    "toolbarFolderListMenuMyComputer",
    "toolbarFolderListMenuShowThumbnails",
    "toolbarFolderListMenuSimplifiedTree",
)

SAV_QML = """import QtQuick
QtObject {
    property var folderViewCtl: null
    property bool editorActive: false
    property bool libraryPhotoActionsEnabled: false
    property bool propertiesPanelOpen: false
    property bool tagsPanelOpen: false
    property bool peoplePanelOpen: false
    property bool placesPanelOpen: false
    property bool searchOptionsOpen: false
    property int thumbSize: 144
}
"""

MENU_OLVASO_JS = """(function() {
    var out = {};
    function gyujt(menu) {
        if (!menu) return;
        for (var i = 0; i < menu.count; ++i) {
            var item = menu.itemAt(i);
            if (!item) continue;
            if (item.objectName) {
                out[item.objectName] = [Boolean(item.checked), Boolean(item.enabled)];
            }
            var sub = menu.menuAt ? menu.menuAt(i) : null;
            if (sub) gyujt(sub);
        }
    }
    for (var i = 0; i < count; ++i) {
        var sub = menuAt(i);
        if (sub && sub.objectName === "menuViewFolderView") {
            gyujt(sub);
        }
    }
    gyujt(toolbarFolderOptionsMenu);
    return JSON.stringify(out);
})()"""

MENU_KIVALTO_JS_SABLON = """(function() {
    function keres(menu, nev) {
        if (!menu) return null;
        for (var i = 0; i < menu.count; ++i) {
            var item = menu.itemAt(i);
            if (item && item.objectName === nev) return item;
            var sub = menu.menuAt ? menu.menuAt(i) : null;
            if (sub) {
                var talalt = keres(sub, nev);
                if (talalt) return talalt;
            }
        }
        return null;
    }
    for (var i = 0; i < count; ++i) {
        var sub = menuAt(i);
        if (sub && sub.objectName === "menuViewFolderView") {
            var tetel = keres(sub, %s);
            if (tetel) {
                if (!tetel.enabled) return false;
                tetel.click();
                return true;
            }
        }
    }
    var helyi = keres(toolbarFolderOptionsMenu, %s);
    if (helyi) {
        if (!helyi.enabled) return false;
        helyi.click();
        return true;
    }
    return false;
})()"""


def _rust_str(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def _rust_bool(b: bool) -> str:
    return "true" if b else "false"


def _qt_init(picasapy: Path) -> Any:
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QML_DISABLE_DISK_CACHE", "1")
    sys.path.insert(0, str(picasapy / "src"))
    import picasapy as csomag
    from PySide6.QtGui import QGuiApplication

    if not Path(csomag.__file__).resolve().is_relative_to(picasapy):
        raise RuntimeError(f"Nem a kért PicasaPy-fa töltődött be: {csomag.__file__}")
    return QGuiApplication.instance() or QGuiApplication([])


def _vezerlo_osztaly() -> type:
    from picasapy.app.controller_folder_view_mixin import FolderViewMixin
    from picasapy.app.controller_signals import AppControllerSignalsMixin
    from PySide6.QtCore import QObject

    class RendezesiVezerlo(AppControllerSignalsMixin, FolderViewMixin, QObject):
        def __init__(self, settings: Any) -> None:
            super().__init__()
            self._settings = settings

        def _get_settings(self) -> Any:
            return self._settings

        def _reload_folders(self) -> None:
            return None

        def _refresh_view(self) -> None:
            self.statusChanged.emit()

    return RendezesiVezerlo


def _settings_keszlet(munka: Path, nev: str, ertekek: dict[str, Any]) -> Any:
    from PySide6.QtCore import QSettings

    ut = munka / f"settings-{nev}.ini"
    if ut.exists():
        ut.unlink()
    s = QSettings(str(ut), QSettings.Format.IniFormat)
    for k, v in ertekek.items():
        s.setValue(k, v)
    s.sync()
    return s


def _tarolasi_meresek(munka: Path) -> tuple[list[tuple[str, ...]], list[tuple[str, str, str, str, str, str, bool, bool, bool, str, str, bool]]]:
    from picasapy.app.folder_hierarchy_controller import FolderHierarchyController

    RendezesiVezerlo = _vezerlo_osztaly()

    esetek: list[tuple[str, dict[str, Any]]] = [
        ("alap", {}),
        (
            "ervenyes_mind",
            {
                "view/folderTreeView": "true",
                "view/folderSimplified": "1",
                "view/folderAlbumThumbs": "yes",
                "view/folderViewRoot": "",
                "view/paneSort": "name",
                "view/paneSortReverse": "1",
            },
        ),
        (
            "rendszergyoker_felulirja_lapost",
            {
                "view/folderTreeView": "false",
                "view/folderViewRoot": "desktop",
            },
        ),
        (
            "nem_rendszergyoker_token_ures",
            {
                "view/folderTreeView": "false",
                "view/folderViewRoot": "all",
            },
        ),
        (
            "ervenytelen_ertekek",
            {
                "view/folderTreeView": "hibas",
                "view/folderSimplified": "nem",
                "view/folderAlbumThumbs": "2",
                "view/folderViewRoot": "ismeretlen",
                "view/paneSort": "hibas-rendezes",
                "view/paneSortReverse": "yes",
            },
        ),
        (
            "forditott_true_szoveg",
            {
                "view/paneSortReverse": "true",
            },
        ),
    ]

    betoltesek = []
    for nev, adat in esetek:
        s = _settings_keszlet(munka, nev, adat)
        fhc = FolderHierarchyController(settings=s)
        ctrl = RendezesiVezerlo(s)
        betoltesek.append(
            (
                nev,
                str(adat.get("view/folderTreeView", "")),
                str(adat.get("view/folderSimplified", "")),
                str(adat.get("view/folderAlbumThumbs", "")),
                str(adat.get("view/folderViewRoot", "")),
                str(adat.get("view/paneSort", "")),
                str(adat.get("view/paneSortReverse", "")),
                bool(fhc.treeView),
                bool(fhc.simplified),
                bool(fhc.albumThumbs),
                str(fhc.viewRoot),
                str(ctrl.paneSort),
                bool(ctrl.paneSortReverse),
            )
        )

    # Tárolási íráspróbák tiszta beállításról
    s_iras = _settings_keszlet(munka, "iras", {})
    fhc = FolderHierarchyController(settings=s_iras)
    ctrl = RendezesiVezerlo(s_iras)
    irasok = []

    def allapot_sor(lepes: str) -> tuple[str, ...]:
        s_iras.sync()
        return (
            lepes,
            str(s_iras.value("view/folderTreeView", "<nincs>")),
            str(s_iras.value("view/folderSimplified", "<nincs>")),
            str(s_iras.value("view/folderAlbumThumbs", "<nincs>")),
            str(s_iras.value("view/folderViewRoot", "<nincs>")),
            str(s_iras.value("view/paneSort", "<nincs>")),
            str(s_iras.value("view/paneSortReverse", "<nincs>")),
        )

    irasok.append(allapot_sor("kezdet"))
    fhc.setTreeView(True)
    irasok.append(allapot_sor("fa_be"))
    fhc.setSimplified(True)
    irasok.append(allapot_sor("egyszerusitett_be"))
    fhc.setAlbumThumbs(True)
    irasok.append(allapot_sor("belyegkepek_be"))
    ctrl.setPaneSort("size")
    irasok.append(allapot_sor("rendezes_meret"))
    ctrl.togglePaneSortReverse()
    irasok.append(allapot_sor("forditott_be"))
    ctrl.setPaneSort("hibas")
    fhc.setViewRoot("hibas")
    irasok.append(allapot_sor("ervenytelen_valasztas_elvetve"))

    return irasok, betoltesek


def _menu_es_atmenetek(app: Any, picasapy: Path, munka: Path) -> tuple[list[tuple[Any, ...]], list[tuple[str, tuple[str, ...], bool, bool]]]:
    import json

    import picasapy.app.folder_hierarchy_controller as fhc_mod
    from PySide6.QtCore import QUrl
    from PySide6.QtQml import QQmlComponent, QQmlEngine, QQmlExpression

    RendezesiVezerlo = _vezerlo_osztaly()
    desktop_dir = munka / "rendszer" / "AsztalTeszt"
    docs_dir = munka / "rendszer" / "DokumentumokTeszt"
    pics_dir = munka / "rendszer" / "KepekTeszt"
    desktop_dir.mkdir(parents=True, exist_ok=True)
    docs_dir.mkdir(parents=True, exist_ok=True)
    pics_dir.mkdir(parents=True, exist_ok=True)

    elerheto = {"desktop": str(desktop_dir), "mydocs": str(docs_dir), "mypics": str(pics_dir)}
    eredeti_rendszermappa = fhc_mod._rendszermappa
    fhc_mod._rendszermappa = lambda token: elerheto.get(token, "")

    try:
        qml_root = picasapy / "src/picasapy/app/qml"
        engine = QQmlEngine()
        engine.addImportPath(str(qml_root))

        def build_menu(fhc: Any, ctrl: Any) -> tuple[Any, Any, Any]:
            engine.rootContext().setContextProperty("controller", ctrl)
            sav_comp = QQmlComponent(engine)
            sav_comp.setData(SAV_QML.encode("utf-8"), QUrl())
            sav = sav_comp.createWithInitialProperties({"folderViewCtl": fhc})
            menu_comp = QQmlComponent(engine, QUrl.fromLocalFile(str(qml_root / "PicasaPy/PicasaViewMenu.qml")))
            menu = menu_comp.createWithInitialProperties({"controllerRef": ctrl, "bar": sav})
            app.processEvents()
            return menu, sav, (sav_comp, menu_comp)

        def olvas_menut(menu: Any) -> dict[str, list[bool]]:
            app.processEvents()
            expr = QQmlExpression(engine.rootContext(), menu, MENU_OLVASO_JS)
            raw, _ = expr.evaluate()
            if expr.hasError():
                raise RuntimeError(expr.error().toString())
            return json.loads(str(raw))

        def kattint(menu: Any, nev: str) -> None:
            js = MENU_KIVALTO_JS_SABLON % (json.dumps(nev), json.dumps(nev))
            expr = QQmlExpression(engine.rootContext(), menu, js)
            ok, _ = expr.evaluate()
            if expr.hasError() or not ok:
                raise RuntimeError(f"Nem kiváltható: {nev}")
            app.processEvents()

        s = _settings_keszlet(munka, "jelenetek", {})
        fhc = fhc_mod.FolderHierarchyController(settings=s)
        ctrl = RendezesiVezerlo(s)
        revealed: list[str] = []
        fhc.rootFolderRevealed.connect(lambda p: revealed.append(p))
        fhc.setFolders([{"path": str(desktop_dir / "nyar"), "count": 2}])
        menu, sav, _refs = build_menu(fhc, ctrl)

        jelenetek = []

        def rogzit(nev: str) -> None:
            m = olvas_menut(menu)
            # Ellenőrzés: a két menü közös tételeinek pipája/engedélyezése megegyezik
            parok = (
                ("menuViewSortByDate", "toolbarFolderListMenuSortByDate"),
                ("menuViewSortByRecent", "toolbarFolderListMenuSortByChanged"),
                ("menuViewSortBySize", "toolbarFolderListMenuSortBySize"),
                ("menuViewSortByName", "toolbarFolderListMenuSortByName"),
                ("menuViewSortReverse", "toolbarFolderListMenuSortReverse"),
                ("menuViewShortcutDesktop", "toolbarFolderListMenuDesktop"),
                ("menuViewShortcutMyDocuments", "toolbarFolderListMenuMyDocuments"),
                ("menuViewShortcutMyPictures", "toolbarFolderListMenuMyPictures"),
                ("menuViewShortcutMyComputer", "toolbarFolderListMenuMyComputer"),
                ("menuViewAlbumThumbnails", "toolbarFolderListMenuShowThumbnails"),
                ("menuViewSimplifiedTreeView", "toolbarFolderListMenuSimplifiedTree"),
            )
            for fo, helyi in parok:
                if m[fo] != m[helyi]:
                    raise RuntimeError(f"{nev}: eltér a két menü ({fo}={m[fo]} vs {helyi}={m[helyi]})")
            pipak = [m[k][0] for k in MENU_TETEL_NEVEK]
            engedely = [m[k][1] for k in MENU_TETEL_NEVEK]
            utolso_felfedett = revealed[-1] if revealed else ""
            if utolso_felfedett:
                utolso_felfedett = Path(utolso_felfedett).relative_to(munka).as_posix()
            revealed.clear()
            jelenetek.append(
                (
                    nev,
                    bool(fhc.treeView),
                    bool(fhc.simplified),
                    bool(fhc.albumThumbs),
                    str(fhc.viewRoot),
                    str(fhc.rootLabel),
                    str(ctrl.paneSort),
                    bool(ctrl.paneSortReverse),
                    bool(fhc.desktopAvailable),
                    bool(fhc.picturesAvailable),
                    utolso_felfedett,
                    pipak,
                    engedely,
                )
            )

        rogzit("kezdet")
        kattint(menu, "menuViewTreeView")
        rogzit("fa_nezet")
        kattint(menu, "menuViewSimplifiedTreeView")
        rogzit("egyszerusitett_faban")
        kattint(menu, "menuViewFlatFolderView")
        rogzit("laposra_valtva_egyszerusitett_megmarad")
        kattint(menu, "menuViewAlbumThumbnails")
        rogzit("belyegkepek_laposban")
        kattint(menu, "menuViewTreeView")
        rogzit("belyegkepek_faban_szurke")
        kattint(menu, "menuViewShortcutDesktop")
        rogzit("shortcut_desktop")
        kattint(menu, "menuViewTreeView")
        rogzit("fa_kattintas_desktopon_megtartja")
        kattint(menu, "menuViewShortcutMyComputer")
        rogzit("shortcut_my_computer_egyszerusitetten")
        kattint(menu, "menuViewSimplifiedTreeView")
        rogzit("egyszerusitett_ki_all")
        kattint(menu, "menuViewShortcutMyDocuments")
        rogzit("shortcut_mydocs")
        kattint(menu, "menuViewFlatFolderView")
        rogzit("lapos_elhagyja_rendszergyokeret")
        # A My Pictures menütétel csak elérhető képmappánál engedélyezett, ezért valódi click()-hez felvesszük.
        fhc.setFolders([{"path": str(desktop_dir / "nyar"), "count": 2}, {"path": str(pics_dir / "tel"), "count": 1}])
        kattint(menu, "menuViewShortcutMyPictures")
        rogzit("shortcut_mypics")
        kattint(menu, "menuViewSimplifiedTreeView")
        rogzit("egyszerusitett_be_elhagyja_rendszergyokeret")
        kattint(menu, "menuViewSortByRecent")
        rogzit("rendezes_recent")
        kattint(menu, "toolbarFolderListMenuSortReverse")
        rogzit("forditott_be")
        kattint(menu, "menuViewSortBySize")
        rogzit("rendezes_size_forditott_marad")
        kattint(menu, "menuViewSortByName")
        rogzit("rendezes_name_forditott_marad")
        kattint(menu, "menuViewSortByName")
        rogzit("aktiv_rendezes_ujrakattintas")
        kattint(menu, "menuViewFlatFolderView")
        kattint(menu, "menuViewFlatFolderView")
        rogzit("aktiv_nezet_ujrakattintas")

        # Tiltott tételre a valódi click() hatástalan marad (a tree módban letiltott Show Thumbnails).
        kattint(menu, "menuViewTreeView")
        eloszo_thumb = bool(fhc.albumThumbs)
        tiltott_expr = QQmlExpression(
            engine.rootContext(),
            menu,
            MENU_KIVALTO_JS_SABLON % ('"menuViewAlbumThumbnails"', '"menuViewAlbumThumbnails"'),
        )
        tiltott_ok, _ = tiltott_expr.evaluate()
        app.processEvents()
        if tiltott_ok or bool(fhc.albumThumbs) != eloszo_thumb:
            raise RuntimeError("A tiltott menuViewAlbumThumbnails kattintható maradt")
        kattint(menu, "menuViewFlatFolderView")

        # Visszaesés tesztek: hiányzó Pictures -> Documents; hiányzó Desktop -> all.
        # A letiltott menütételek helyett a vezérlő setViewRoot metódusa próbálja a visszaesést.
        elerheto["mypics"] = ""
        fhc.setFolders([{"path": str(desktop_dir / "nyar"), "count": 2}])
        fhc.setViewRoot("mypics")
        rogzit("mypics_hianyzik_mydocs_visszaeses")
        elerheto["desktop"] = ""
        fhc.setFolders([{"path": str(desktop_dir / "nyar"), "count": 2}])
        fhc.setViewRoot("desktop")
        rogzit("desktop_hianyzik_all_visszaeses")

        menu.deleteLater()
        sav.deleteLater()
        app.processEvents()

        # Hibás tárolt rendezés esetén egyik rendezési pipa sem aktív
        s_hibas = _settings_keszlet(munka, "hibas-menu", {"view/paneSort": "hibas-rendezes"})
        fhc_h = fhc_mod.FolderHierarchyController(settings=s_hibas)
        ctrl_h = RendezesiVezerlo(s_hibas)
        menu_h, sav_h, _refs_h = build_menu(fhc_h, ctrl_h)
        m_h = olvas_menut(menu_h)
        jelenetek.append(
            (
                "hibas_tarolt_rendezes",
                bool(fhc_h.treeView),
                bool(fhc_h.simplified),
                bool(fhc_h.albumThumbs),
                str(fhc_h.viewRoot),
                str(fhc_h.rootLabel),
                str(ctrl_h.paneSort),
                bool(ctrl_h.paneSortReverse),
                bool(fhc_h.desktopAvailable),
                bool(fhc_h.picturesAvailable),
                "",
                [m_h[k][0] for k in MENU_TETEL_NEVEK],
                [m_h[k][1] for k in MENU_TETEL_NEVEK],
            )
        )
        menu_h.deleteLater()
        sav_h.deleteLater()
        app.processEvents()

        # Gyorsparancs-elérhetőség határesetei (komponens-határ!)
        elerheto["desktop"] = str(desktop_dir)
        elerheto["mypics"] = str(pics_dir)
        elerheto_esetek = []
        for eset_nev, ut in (
            ("ures_lista", ()),
            ("asztal_alatt", (str(desktop_dir / "kep"),)),
            ("asztal_elotag_mas_mappa", (str(desktop_dir) + "Masolat/kep",)),
            ("kepek_egyezik", (str(pics_dir),)),
            ("kepek_elotag_mas_mappa", (str(pics_dir) + "Masolat",)),
            ("mindketto", (str(desktop_dir / "a"), str(pics_dir / "b"))),
        ):
            fhc_e = fhc_mod.FolderHierarchyController(settings=_settings_keszlet(munka, f"el-{eset_nev}", {}))
            fhc_e.setFolders([{"path": p, "count": 1} for p in ut])
            rel_utak = tuple(Path(p).relative_to(munka).as_posix() for p in ut)
            elerheto_esetek.append((eset_nev, rel_utak, bool(fhc_e.desktopAvailable), bool(fhc_e.picturesAvailable)))

        return jelenetek, elerheto_esetek
    finally:
        fhc_mod._rendszermappa = eredeti_rendszermappa


MINTA_MAPPAPAK: tuple[tuple[str, str | None, int, int], ...] = (
    ("/keptar/Beta", "2022-05-10T10:00:00", 300, ALAP_IDO_MP + 100),
    ("/keptar/alpha", "2024-01-15T12:00:00", 100, ALAP_IDO_MP + 300),
    ("/keptar/Zeta", "2020-03-01T08:00:00", 500, ALAP_IDO_MP + 200),
    ("/keptar/datumnelkuli", None, 200, ALAP_IDO_MP + 50),
)
FA_BEMENET: tuple[tuple[str, int], ...] = (
    ("/keptar/alpha/egy", 2),
    ("/keptar/masik/ketto", 5),
    ("/egyeb/harom", 3),
)
FA_FIGYELT: tuple[str, ...] = ("/keptar/alpha",)


def _mappalista_meresek(munka: Path) -> tuple[list[tuple[str, bool, list[str]]], list[tuple[str, list[tuple[str, str, str, int, int, int]]]]]:
    from picasapy.app.folder_hierarchy_controller import FolderHierarchyController
    from picasapy.app.folder_list_model import sorted_folder_rows
    from picasapy.index import open_index

    db_ut = munka / "mappalista.db"
    with open_index(db_ut) as conn:
        for idx, (ut, datum, meret, valtozas_mp) in enumerate(MINTA_MAPPAPAK, start=1):
            conn.execute(
                "INSERT INTO folders (id, path, date, has_ini, hidden, offline, unread) "
                "VALUES (?, ?, ?, 0, 0, 0, 0)",
                (idx, ut, datum),
            )
            conn.execute(
                "INSERT INTO photos (folder_id, name, kind, size, mtime_ns, hidden) "
                "VALUES (?, ?, 'photo', ?, ?, 0)",
                (idx, f"kep{idx}.jpg", meret, valtozas_mp * NS_PER_MP),
            )
        conn.commit()

        lapos_meresek = []
        for mod_nev in ("date", "changed", "size", "name", "hibas-rendezes"):
            for forditva in (False, True):
                sorok = sorted_folder_rows(conn, mod_nev, forditva, include_hidden=False)
                lapos_meresek.append((mod_nev, forditva, [sor[1] for sor in sorok]))

    fa_bemenet = [{"path": ut, "count": db} for ut, db in FA_BEMENET]
    fa_meresek = []
    for nev, egyszeru in (("fa_teljes", False), ("fa_egyszerusitett", True)):
        fhc = FolderHierarchyController(settings=_settings_keszlet(munka, nev, {}))
        fhc.setFolders(fa_bemenet)
        fhc.setWatchedRoots(list(FA_FIGYELT))
        fhc.setSimplified(egyszeru)
        fhc.expandAll()
        sorok = [
            (
                str(r["kind"]),
                str(r["name"]),
                str(r["path"]),
                int(r["depth"]),
                int(r["count"]),
                int(r["own"]),
            )
            for r in fhc.rows
        ]
        fa_meresek.append((nev, sorok))

    return lapos_meresek, fa_meresek


def tabla_forras(picasapy: Path, munka: Path) -> str:
    app = _qt_init(picasapy)
    irasok, betoltesek = _tarolasi_meresek(munka)
    jelenetek, elerheto_esetek = _menu_es_atmenetek(app, picasapy, munka)
    lapos_meresek, fa_meresek = _mappalista_meresek(munka)

    ki = [
        "// A táblát a mappalista_nezet_picasapy_meres.py futtatott PicasaPy-kimenetből írta.",
        "// Kézzel nem szerkesztendő; a mérő `--check` kapcsolója bájtra veti össze.",
        "",
        "pub struct TaroltBetoltesMinta {",
        "    pub eset: &'static str,",
        "    pub fa_nyers: &'static str,",
        "    pub egyszeru_nyers: &'static str,",
        "    pub belyeg_nyers: &'static str,",
        "    pub gyoker_nyers: &'static str,",
        "    pub rendezes_nyers: &'static str,",
        "    pub forditott_nyers: &'static str,",
        "    pub vart_fa: bool,",
        "    pub vart_egyszeru: bool,",
        "    pub vart_belyeg: bool,",
        "    pub vart_gyoker: &'static str,",
        "    pub vart_rendezes: &'static str,",
        "    pub vart_forditott: bool,",
        "}",
        "",
        "pub const PICASAPY_TAROLAS_BETOLTES: &[TaroltBetoltesMinta] = &[",
    ]
    for b in betoltesek:
        ki.append(
            "    TaroltBetoltesMinta { "
            f"eset: {_rust_str(b[0])}, fa_nyers: {_rust_str(b[1])}, "
            f"egyszeru_nyers: {_rust_str(b[2])}, belyeg_nyers: {_rust_str(b[3])}, "
            f"gyoker_nyers: {_rust_str(b[4])}, rendezes_nyers: {_rust_str(b[5])}, "
            f"forditott_nyers: {_rust_str(b[6])}, vart_fa: {_rust_bool(b[7])}, "
            f"vart_egyszeru: {_rust_bool(b[8])}, vart_belyeg: {_rust_bool(b[9])}, "
            f"vart_gyoker: {_rust_str(b[10])}, vart_rendezes: {_rust_str(b[11])}, "
            f"vart_forditott: {_rust_bool(b[12])} }},"
        )
    ki += ["];", "", "pub const PICASAPY_TAROLAS_IRAS: &[(&str, &str, &str, &str, &str, &str, &str)] = &["]
    for sor in irasok:
        ki.append("    (" + ", ".join(_rust_str(x) for x in sor) + "),")
    ki += [
        "];",
        "",
        "pub const MENU_TETELEK: &[&str] = &[",
        *(f"    {_rust_str(k)}," for k in MENU_TETEL_NEVEK),
        "];",
        "",
        "pub struct JelenetMinta {",
        "    pub nev: &'static str,",
        "    pub fa: bool,",
        "    pub egyszerusitett: bool,",
        "    pub belyegkepek: bool,",
        "    pub gyoker: &'static str,",
        "    pub fejlec: &'static str,",
        "    pub rendezes: &'static str,",
        "    pub forditott: bool,",
        "    pub asztal_elerheto: bool,",
        "    pub kepek_elerheto: bool,",
        "    pub felfedett_rel: &'static str,",
        "    pub pipak: [bool; 13],",
        "    pub engedelyezve: [bool; 13],",
        "}",
        "",
        "pub const PICASAPY_JELENETEK: &[JelenetMinta] = &[",
    ]
    for j in jelenetek:
        pipak = "[" + ", ".join(_rust_bool(p) for p in j[11]) + "]"
        eng = "[" + ", ".join(_rust_bool(e) for e in j[12]) + "]"
        ki.append(
            "    JelenetMinta { "
            f"nev: {_rust_str(j[0])}, fa: {_rust_bool(j[1])}, "
            f"egyszerusitett: {_rust_bool(j[2])}, belyegkepek: {_rust_bool(j[3])}, "
            f"gyoker: {_rust_str(j[4])}, fejlec: {_rust_str(j[5])}, "
            f"rendezes: {_rust_str(j[6])}, forditott: {_rust_bool(j[7])}, "
            f"asztal_elerheto: {_rust_bool(j[8])}, kepek_elerheto: {_rust_bool(j[9])}, "
            f"felfedett_rel: {_rust_str(j[10])}, pipak: {pipak}, engedelyezve: {eng} }},"
        )
    ki += ["];", "", "pub const PICASAPY_GYORSPARANCS_ELERHETOSEG: &[(&str, &[&str], bool, bool)] = &["]
    for nev, rel_utak, asztal, kepek in elerheto_esetek:
        ut_lista = "&[" + ", ".join(_rust_str(u) for u in rel_utak) + "]"
        ki.append(f"    ({_rust_str(nev)}, {ut_lista}, {_rust_bool(asztal)}, {_rust_bool(kepek)}),")
    ki += ["];", "", "pub const PICASAPY_LAPOS_BEMENET: &[(&str, Option<&str>, u64, i128)] = &["]
    for ut, datum, meret, valtozas_mp in MINTA_MAPPAPAK:
        datum_rs = f"Some({_rust_str(datum)})" if datum is not None else "None"
        ki.append(f"    ({_rust_str(ut)}, {datum_rs}, {meret}, {valtozas_mp * NS_PER_MP}),")
    ki += ["];", "", "pub const PICASAPY_LAPOS_SORREND: &[(&str, bool, &[&str])] = &["]
    for mod_nev, forditva, utak in lapos_meresek:
        ut_lista = "&[" + ", ".join(_rust_str(u) for u in utak) + "]"
        ki.append(f"    ({_rust_str(mod_nev)}, {_rust_bool(forditva)}, {ut_lista}),")
    ki += ["];", "", "pub const PICASAPY_FA_BEMENET: &[(&str, u128)] = &["]
    for ut, db in FA_BEMENET:
        ki.append(f"    ({_rust_str(ut)}, {db}),")
    ki += ["];", "", "pub const PICASAPY_FA_FIGYELT: &[&str] = &["]
    for ut in FA_FIGYELT:
        ki.append(f"    {_rust_str(ut)},")
    ki += [
        "];",
        "",
        "pub type FaSorAdat = (&'static str, &'static str, &'static str, usize, u128, u128);",
        "pub const PICASAPY_FA_SOROK: &[(&str, &[FaSorAdat])] = &[",
    ]
    for nev, sorok in fa_meresek:
        elemek = ", ".join(
            f"({_rust_str(k)}, {_rust_str(n)}, {_rust_str(p)}, {d}, {c}, {o})"
            for k, n, p, d, c, o in sorok
        )
        ki.append(f"    ({_rust_str(nev)}, &[{elemek}]),")
    ki += ["];", ""]
    return "\n".join(ki)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", Path.home() / "Documents/PicasaPy")),
        help="a PicasaPy forrásgyökere",
    )
    parser.add_argument("--check", type=Path, help="bájtra összevetés a beágyazott Rust-táblával")
    parser.add_argument("--ki", type=Path, help="kiírás közvetlenül a célfájlba")
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    if not (picasapy / "src" / "picasapy").is_dir():
        parser.error("a --picasapy nem PicasaPy forrásgyökér")
    if hasattr(time, "tzset"):
        os.environ["TZ"] = "UTC0"
        time.tzset()
    ideiglenes = GYOKER / ".tmp"
    ideiglenes.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="mappalista-nezet-324-", dir=ideiglenes) as tmp:
        kimenet = tabla_forras(picasapy, Path(tmp).resolve())
    if args.ki is not None:
        cel = args.ki if args.ki.is_absolute() else GYOKER / args.ki
        cel.parent.mkdir(parents=True, exist_ok=True)
        cel.write_text(kimenet, encoding="utf-8")
        return 0
    if args.check is not None:
        cel = args.check if args.check.is_absolute() else GYOKER / args.check
        if cel.read_text(encoding="utf-8") != kimenet:
            sys.stderr.write("A futtatott PicasaPy-kimenet eltér a beágyazott táblától.\n")
            return 1
        sys.stdout.write("A futtatott PicasaPy-kimenet bájtra egyezik a beágyazott táblával.\n")
        return 0
    sys.stdout.write(kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
