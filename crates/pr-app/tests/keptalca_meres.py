"""A PicasaPy képtálca-vezérlőjének és QML-állapotainak fej nélküli mérése."""

from __future__ import annotations

import os
import re
import sys
import tempfile
from collections.abc import Callable
from dataclasses import dataclass
from functools import partial
from itertools import count
from pathlib import Path
from typing import Any

sys.dont_write_bytecode = True

# Csak a bájtkód-tiltás után importálható, különben `__pycache__` maradna.
from keptalca_celpont_meres import (
    befoglalo_kiegeszitese,
    celpont_tabla,
    qml_kifejezes,
)


def _format_bool(value: object) -> str:
    return "true" if bool(value) else "false"


_MEROKEPEK = (("a.jpg", "image"), ("b.jpg", "image"), ("v.mp4", "video"))
_BESZURAS = (
    "INSERT INTO photos (id, folder_id, name, kind, size, mtime_ns) "
    "VALUES (?, 1, ?, ?, 100, 1)"
)


@dataclass(frozen=True)
class _Meres:
    """A törlés és a Clear utáni mérések környezete (22. sortól)."""

    ctl: Any
    host: Any
    db_path: Path
    open_index: Callable[[Path], Any]
    make_rec: Callable[[int, str, str], Any]
    rogzit: Callable[[str], None]
    azonositok: count

    def racs(self, sorok: list[int]) -> None:
        self.host.setProperty("selectedIndexes", sorok)
        self.host.setProperty("selectedIndex", sorok[0] if sorok else -1)

    def uj_konyvtar(self) -> None:
        """Üres tálca és friss a, b, v rekordok, új azonosítókkal."""
        self.racs([])
        self.ctl.clearHeld()
        uj = [(next(self.azonositok), name, kind) for name, kind in _MEROKEPEK]
        with self.open_index(self.db_path) as conn:
            conn.execute("DELETE FROM photos")
            conn.executemany(_BESZURAS, uj)
            conn.commit()
        self.ctl.photos.set_photos([self.make_rec(*adat) for adat in uj])

    def torol(self, name: str) -> None:
        """A kép törlése a képtárból: az indexből és a rácsmodellből is."""
        rekord = next(r for r in self.ctl.photos.photos if r.name == name)
        with self.open_index(self.db_path) as conn:
            conn.execute("DELETE FROM photos WHERE id = ?", (rekord.id,))
            conn.commit()
        if not self.ctl.photos.remove_by_path(f"/album/{name}"):
            raise RuntimeError(f"A rácsból nem törölhető: {name}")

    def visszatesz(self, name: str, kind: str) -> None:
        """Ugyanazon az útvonalon új rekord (új azonosítóval) jelenik meg."""
        adat = (next(self.azonositok), name, kind)
        with self.open_index(self.db_path) as conn:
            conn.execute(_BESZURAS, adat)
            conn.commit()
        self.ctl.photos.set_photos([*self.ctl.photos.photos, self.make_rec(*adat)])

    def menu(self, object_name: str) -> None:
        """A tálca valódi QML helyi menüjének tételét váltja ki."""
        tetel = self.host.findChild(self.ctl.qobject_tipus, object_name)
        if tetel is None:
            raise RuntimeError(f"Hiányzó QML-elem: {object_name}")
        tetel.triggered.emit()


def _torolt_kijelolt_es_horgony(m: _Meres) -> None:
    """22-30: a törölt elem a tálca kijelöltje, illetve horgonya."""
    m.uj_konyvtar()
    m.ctl.holdRows([0, 1, 2])
    m.ctl.selectTrayIndex(1, False, False)
    m.rogzit("22_torles_elott_a_kozepso_kijelolt_es_horgony")
    m.torol("b.jpg")
    m.rogzit("23_a_kijelolt_es_horgony_kep_torlese")
    m.ctl.selectTrayIndex(0, False, True)
    m.rogzit("24_torles_utan_shift_a_megmaradt_horgonytol")

    m.uj_konyvtar()
    m.ctl.holdRows([0, 1, 2])
    m.ctl.selectTrayIndex(1, False, False)
    m.torol("b.jpg")
    m.menu("trayMenuRemoveSelection")
    m.rogzit("25_torles_utan_az_eltavolitas_a_szomszedot_viszi")

    m.uj_konyvtar()
    m.ctl.holdRows([0, 1, 2])
    m.ctl.selectTrayIndex(0, False, False)
    m.ctl.selectTrayIndex(1, True, False)
    m.ctl.selectTrayIndex(1, True, False)
    m.torol("b.jpg")
    m.rogzit("26_csak_a_horgony_kep_torlese")
    m.ctl.selectTrayIndex(0, False, True)
    m.rogzit("27_torolt_horgony_utan_shift")

    m.uj_konyvtar()
    m.ctl.holdRows([0, 1])
    m.ctl.selectTrayIndex(1, False, False)
    m.torol("b.jpg")
    m.rogzit("28_az_utolso_kijelolt_kep_torlese")
    m.racs([0])
    m.menu("trayMenuRemoveSelection")
    m.rogzit("29_tartomanyon_kivuli_kijelolesnel_az_eltavolitas_nem_hat")
    m.ctl.holdRows([1])
    m.rogzit("30_uj_elemen_ujra_latszik_a_regi_index")


def _urites_es_talcakijeloles(m: _Meres) -> None:
    """31-34: a Clear nem nyúl a tálca kijelöléséhez és horgonyához."""
    m.racs([])
    m.ctl.clearHeld()
    m.rogzit("31_clear_utan_a_kijeloles_nem_latszik")
    m.ctl.holdRows([0, 1])
    m.rogzit("32_clear_utani_uj_elemeken_a_regi_kijeloles")
    m.ctl.selectTrayIndex(0, False, True)
    m.rogzit("33_clear_utan_a_horgony_is_megmaradt")

    m.ctl.selectTrayIndex(1, False, False)
    m.ctl.clearHeld()
    m.racs([0])
    m.menu("trayMenuRemoveSelection")
    m.rogzit("34_clear_utan_tartomanyon_kivul_az_eltavolitas_nem_hat")


def _szellem_parancsok_ellenorzese(ctl: Any) -> None:
    """Csak szellemelemmel: az albumhoz adás nem tesz semmit, a feltöltés üres tálcát jelez."""
    if ctl.heldCount != 1 or list(ctl.heldPaths):
        raise RuntimeError("A mérés nem csak szellemelemet tartalmazó tálcán fut")
    if ctl.addHeldToAlbum("meresi-album"):
        raise RuntimeError("Az albumhoz adás csak szellemelemmel is hatott")
    if ctl.uploadGooglePhotosTray() or ctl.photosUploadError != "empty_tray":
        raise RuntimeError(
            f"A feltöltés nem üres tálcát jelzett: {ctl.photosUploadError!r}"
        )


def _szellemelemek(m: _Meres) -> None:
    """35-38: a nem tartott, a felhasznált és a visszakerülő szellemelem."""
    m.uj_konyvtar()
    m.racs([0])
    m.torol("a.jpg")
    m.rogzit("35_tukrozott_kep_torlese")
    _szellem_parancsok_ellenorzese(m.ctl)
    m.racs([])
    m.rogzit("36_kijelolesvaltas_elsopri_a_nem_tartott_szellemet")

    m.uj_konyvtar()
    m.racs([0])
    m.ctl.setTrayUsedRows([0], True)
    m.torol("a.jpg")
    m.racs([])
    m.rogzit("37_a_felhasznalt_szellem_megmarad")

    m.uj_konyvtar()
    m.ctl.holdRows([1])
    m.torol("b.jpg")
    m.visszatesz("b.jpg", "image")
    m.ctl.holdRows([m.ctl.photos.rowOfPath("/album/b.jpg")])
    m.rogzit("38_visszakerulo_utvonal_uj_elem")


def _measured_table(root: Path) -> dict[str, str]:
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    sys.path.insert(0, str(root / "src"))

    from picasapy.app.photo_grid_model import PhotoGridModel
    from picasapy.app.tray_controller import TrayMixin
    from picasapy.index import open_index
    from picasapy.index.queries import PhotoRecord
    from PySide6.QtCore import (
        Property,
        QCoreApplication,
        QObject,
        QSettings,
        QUrl,
        Signal,
        Slot,
    )
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlComponent, QQmlEngine

    class MeresiVezerlo(TrayMixin, QObject):
        qobject_tipus = QObject
        albumsChanged = Signal()
        currentAlbumTokenChanged = Signal()
        currentPersonNameChanged = Signal()
        isWorkingChanged = Signal()

        def __init__(self, db_path: Path, settings_path: Path, photos: PhotoGridModel):
            super().__init__()
            self._db_path = db_path
            self._settings_path = settings_path
            self._photos = photos
            self._albums = []
            self._current_album_token = ""
            self._current_person_name = ""
            #: A csillag- és forgatásgombok hívásai a célpontméréshez.
            self.hivasok: list[tuple[str, list[int]]] = []

        def _get_settings(self) -> QSettings:
            return QSettings(str(self._settings_path), QSettings.Format.IniFormat)

        def _without_disabled_filetypes(self, records):
            return list(records)

        @Property(QObject, constant=True)
        def photos(self):
            return self._photos

        @Property("QVariant", notify=albumsChanged)
        def albums(self):
            return self._albums

        @Property(str, notify=currentAlbumTokenChanged)
        def currentAlbumToken(self):
            return self._current_album_token

        @Property(str, notify=currentPersonNameChanged)
        def currentPersonName(self):
            return self._current_person_name

        @Property(bool, notify=isWorkingChanged)
        def isWorking(self):
            return False

        @Property(str, constant=True)
        def statusActivityText(self):
            return ""

        @Property(bool, constant=True)
        def collageRendering(self):
            return False

        @Property(bool, constant=True)
        def viewerInfoShort(self):
            return False

        @Property(str, constant=True)
        def statusText(self):
            return ""

        @Slot(int, result=str)
        def photoInfo(self, _row):
            return ""

        @Slot("QVariantList", result=str)
        def selectionInfo(self, _rows):
            return ""

        @Slot(int, result=str)
        def viewerInfo(self, _row):
            return ""

        @Slot(int)
        def toggleStar(self, row):
            self.hivasok.append(("csillag", [row]))

        @Slot("QVariantList")
        def toggleStarMany(self, rows):
            self.hivasok.append(("csillag", list(rows)))

        @Slot(int)
        def rotateLeft(self, row):
            self.hivasok.append(("balra", [row]))

        @Slot("QVariantList")
        def rotateLeftMany(self, rows):
            self.hivasok.append(("balra", list(rows)))

        @Slot(int)
        def rotateRight(self, row):
            self.hivasok.append(("jobbra", [row]))

        @Slot("QVariantList")
        def rotateRightMany(self, rows):
            self.hivasok.append(("jobbra", list(rows)))

    app = QGuiApplication.instance() or QGuiApplication([])

    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        db_path = tmp_path / "index.db"
        settings_path = tmp_path / "settings.ini"
        with open_index(db_path) as conn:
            conn.execute("INSERT INTO folders (id, path) VALUES (1, '/album')")
            for pid, name, kind in [
                (1, "a.jpg", "image"),
                (2, "b.jpg", "image"),
                (3, "v.mp4", "video"),
            ]:
                conn.execute(
                    "INSERT INTO photos (id, folder_id, name, kind, size, mtime_ns) "
                    "VALUES (?, 1, ?, ?, 100, 1)",
                    (pid, name, kind),
                )
            conn.commit()

        def make_rec(pid: int, name: str, kind: str) -> PhotoRecord:
            return PhotoRecord(
                id=pid,
                folder_path="/album",
                name=name,
                kind=kind,
                size=100,
                mtime_ns=1,
                star=False,
                caption=None,
                keywords=None,
                rotate_steps=0,
                filters=None,
                taken_at=None,
                orientation=1,
                width=100,
                height=100,
            )

        photos = PhotoGridModel()
        photos.set_photos(
            [
                make_rec(1, "a.jpg", "image"),
                make_rec(2, "b.jpg", "image"),
                make_rec(3, "v.mp4", "video"),
            ]
        )
        ctl = MeresiVezerlo(db_path, settings_path, photos)

        engine = QQmlEngine()
        qml_root = root / "src/picasapy/app/qml"
        engine.addImportPath(str(qml_root))
        engine.rootContext().setContextProperty("controller", ctl)

        harness_qml = """
import QtQuick
import PicasaPy
import "selection.js" as Selection

Item {
    id: host
    width: 1200
    height: 200
    property var selectedIndexes: []
    property int selectedIndex: -1
    property bool viewerOpen: false
    property int viewerIndex: -1
    property bool viewerZoomAvailable: false
    property bool _szovegmezoneVanFokusz: false
    property bool loupeActive: false
    property int thumbSize: 128
    property string activeDrawerTab: ""
    property bool libraryFrameVisible: true
    property bool quickViewerLaunch: false
    property var hostController: controller
    property var hostWindow: host
    property var window: host
    property var slideshow: null
    property int megnyitottSor: -1

    function ensurePhotoViewer() {
        return { currentIndex: host.viewerIndex,
                 _kijeloltSort: function() { return host.viewerIndex } }
    }
    function openPhotoViewer(sor) { host.megnyitottSor = sor }
    function _groupRows() { return [] }
    //@BEFOGLALO@

    TrayBar {
        id: trayBar
        objectName: "trayBar"
        width: 1200
        appWindow: host
        viewerIndex: host.viewerIndex
        viewerZoomAvailable: host.viewerZoomAvailable
        property var hostController: controller
        property var hostWindow: host
        //@TALCA@
    }
}
"""
        comp = QQmlComponent(engine)
        harness_qml = befoglalo_kiegeszitese(harness_qml, qml_root)
        comp.setData(harness_qml.encode("utf-8"), QUrl.fromLocalFile(str(qml_root / "Main.qml")))
        if comp.isError():
            errors = "\n".join(err.toString() for err in comp.errors())
            raise RuntimeError(f"QML hiba:\n{errors}")
        host = comp.create()
        if host is None:
            raise RuntimeError("A TrayBar mérőbefoglaló nem hozható létre")
        QCoreApplication.processEvents()

        rows_out: list[str] = []

        def prop(parent: QObject, obj_name: str, prop_name: str) -> object:
            obj = parent.findChild(QObject, obj_name)
            if obj is None:
                raise RuntimeError(f"Hiányzó QML-elem: {obj_name}")
            return obj.property(prop_name)

        def snap(parent: QObject, label: str) -> None:
            QCoreApplication.processEvents()
            items = ",".join(
                f"{item['name']}:{'H' if item['held'] else 'S'}"
                for item in ctl.trayItems
            )
            held_count = str(ctl.heldCount)
            unused_count = str(ctl.trayUnusedCount)
            tray_sel = ",".join(str(idx) for idx in ctl.traySelectedIndexes)
            flags = [
                _format_bool(prop(parent, "trayHoldButton", "enabled")),
                _format_bool(prop(parent, "trayClearButton", "enabled")),
                _format_bool(prop(parent, "trayAddToButton", "enabled")),
                _format_bool(prop(parent, "trayKeepSelectionShortcut", "enabled")),
                _format_bool(prop(parent, "trayStarButton", "enabled")),
                _format_bool(prop(parent, "trayRotateLeft", "enabled")),
                _format_bool(prop(parent, "trayRotateRight", "enabled")),
                _format_bool(prop(parent, "trayLoupeButton", "visible")),
                _format_bool(prop(parent, "zoomFitButton", "visible")),
                _format_bool(prop(parent, "zoomActualButton", "visible")),
                _format_bool(prop(parent, "trayUploadButton", "enabled")),
                _format_bool(prop(parent, "trayPrintButton", "enabled")),
                _format_bool(prop(parent, "trayEmailButton", "enabled")),
                _format_bool(prop(parent, "trayExportButton", "enabled")),
                _format_bool(prop(parent, "trayOrderButton", "enabled")),
                _format_bool(prop(parent, "trayShareButton", "enabled")),
                _format_bool(prop(parent, "trayBlogButton", "enabled")),
                _format_bool(prop(parent, "trayCollageButton", "enabled")),
                _format_bool(prop(parent, "trayMovieButton", "enabled")),
                _format_bool(prop(parent, "trayMoreButton", "enabled")),
                _format_bool(prop(parent, "trayMenuViewAndEdit", "enabled")),
                _format_bool(prop(parent, "trayMenuKeepSelection", "enabled")),
                _format_bool(prop(parent, "trayMenuRemoveSelection", "enabled")),
                _format_bool(prop(parent, "trayMenuRotateRight", "enabled")),
                _format_bool(prop(parent, "trayMenuRotateLeft", "enabled")),
                _format_bool(prop(parent, "trayMenuLocate", "enabled")),
                _format_bool(prop(parent, "trayMenuProperties", "enabled")),
            ]
            rows_out.append(
                "|".join([label, items, held_count, unused_count, tray_sel, *flags])
            )

        snap(host, "1_kezdo_ures")

        host.setProperty("selectedIndexes", [0])
        host.setProperty("selectedIndex", 0)
        snap(host, "2_egy_kep_kijelolve")

        host.setProperty("selectedIndexes", [2])
        host.setProperty("selectedIndex", 2)
        snap(host, "3_egy_video_kijelolve")

        host.setProperty("selectedIndexes", [0, 2])
        host.setProperty("selectedIndex", 0)
        snap(host, "4_kep_es_video_kijelolve")

        ctl.holdRows([0])
        host.setProperty("selectedIndexes", [1])
        host.setProperty("selectedIndex", 1)
        snap(host, "5_hold_utani_uj_kijeloles")

        host.setProperty("selectedIndexes", [])
        host.setProperty("selectedIndex", -1)
        snap(host, "6_hold_ures_racskijelolessel")

        ctl.selectTrayIndex(0, False, False)
        snap(host, "7_talca_sajat_kijeloles")

        ctl.holdRows([0, 1])
        host.setProperty("selectedIndexes", [2])
        host.setProperty("selectedIndex", 2)
        ctl.selectTrayIndex(0, False, False)
        ctl.selectTrayIndex(2, False, True)
        ctl.selectTrayIndex(1, True, False)
        snap(host, "8_talca_sajat_shift_ctrl")

        ctl.removeTraySelected()
        snap(host, "9_remove_selection_talcarol")

        ctl.removeHeldRows([1])
        host.setProperty("selectedIndexes", [])
        host.setProperty("selectedIndex", -1)
        snap(host, "10_remove_selection_racsbol")

        ctl.holdRows([0, 1])
        host.setProperty("selectedIndexes", [2])
        host.setProperty("selectedIndex", 2)
        with open_index(db_path) as conn:
            conn.execute("DELETE FROM photos WHERE id = 1")
            conn.commit()
        photos.remove_by_path("/album/a.jpg")
        host.setProperty("selectedIndexes", [])
        host.setProperty("selectedIndex", -1)
        snap(host, "11_kep_torlese_utan")

        ctl.clearHeld()
        snap(host, "12_clear_utan")

        host.setProperty("viewerOpen", True)
        host.setProperty("viewerIndex", 0)
        host.setProperty("viewerZoomAvailable", True)
        snap(host, "13_nezo_kep_zoom")

        ctl.holdRows([0])
        snap(host, "14_nezo_tartott_elemmel")

        ctl.clearHeld()
        host.setProperty("viewerIndex", 1)
        host.setProperty("viewerZoomAvailable", False)
        snap(host, "15_nezo_video")

        host.setProperty("viewerIndex", 0)
        host.setProperty("viewerZoomAvailable", False)
        snap(host, "16_nezo_kep_vagas_aktiv")

        # 17: Néző módban a helyi menü „Hold Selection” tétele akkor is megtart,
        # ha a gomb és a Ctrl+H gyorsbillentyű tiltva van.
        host.setProperty("viewerIndex", 0)
        host.setProperty("viewerZoomAvailable", True)
        host.setProperty("selectedIndexes", [1])
        host.setProperty("selectedIndex", 1)
        menu_hold = host.findChild(QObject, "trayMenuKeepSelection")
        if menu_hold is None:
            raise RuntimeError("Hiányzó QML-elem: trayMenuKeepSelection")
        menu_hold.triggered.emit()
        snap(host, "17_nezo_helyi_menu_megtart")

        # 18-19: A tálca saját kijelölése rácsváltozáskor index-alapú marad
        # (a syncSelection nem vezeti át út alapján, még megtartott elemnél sem).
        host.setProperty("viewerOpen", False)
        host.setProperty("viewerIndex", -1)
        host.setProperty("viewerZoomAvailable", False)
        host.setProperty("selectedIndexes", [])
        host.setProperty("selectedIndex", -1)
        ctl.clearHeld()
        host.setProperty("selectedIndexes", [1])
        host.setProperty("selectedIndex", 1)
        ctl.holdRows([0])
        ctl.selectTrayIndex(1, False, False)
        snap(host, "18_talca_kijeloles_elotte_kijelolt_tartott")
        host.setProperty("selectedIndexes", [])
        host.setProperty("selectedIndex", -1)
        snap(host, "19_talca_kijeloles_racsvaltozas_zsugorodva")

        host.setProperty("selectedIndexes", [1])
        host.setProperty("selectedIndex", 1)
        snap(host, "20_talca_kijeloles_racsvaltozas_visszanove")

        # 21: Egyetlen megtartott kép törlése a képtárból:
        # a PicasaPy trayItems üres, de heldCount == 1 marad, így a
        # Clear / Add to / Upload gombok engedélyezettek maradnak.
        # (A Rust modell ezt szellemelemként követi.)
        ctl.clearHeld()
        host.setProperty("selectedIndexes", [])
        host.setProperty("selectedIndex", -1)
        ctl.holdRows([0])
        with open_index(db_path) as conn:
            conn.execute("DELETE FROM photos WHERE id = 2")
            conn.commit()
        photos.remove_by_path("/album/b.jpg")
        snap(host, "21_egyetlen_megtartott_kep_torlese")

        meres = _Meres(
            ctl=ctl,
            host=host,
            db_path=db_path,
            open_index=open_index,
            make_rec=make_rec,
            rogzit=partial(snap, host),
            azonositok=count(4),
        )
        _torolt_kijelolt_es_horgony(meres)
        _urites_es_talcakijeloles(meres)
        _szellemelemek(meres)
        celpontok = celpont_tabla(meres, qml_kifejezes)

        del host
        del engine
        del app

        return {
            "keptalca_meres_tesztek.rs": 'pub const PICASAPY_MERES: &str = r###"'
            + "\n".join(rows_out)
            + '\n"###;\n',
            "keptalca_celpont_tesztek.rs": celpontok,
        }


def _egyezik_a_beagyazottal(fajl: str, tabla: str) -> bool:
    """Igaz, ha a mért tábla betűre azonos a Rust tesztfájlba ágyazottal."""
    forras_ut = Path(__file__).resolve().parents[1] / "src" / fajl
    if not forras_ut.exists():
        return False
    forras = forras_ut.read_text(encoding="utf-8")
    nev = tabla.split(":", 1)[0]
    match = re.search(rf'{nev}: &str = r###"(.*?)"###;', forras, re.DOTALL)
    return match is not None and f'{nev}: &str = r###"{match.group(1)}"###;\n' == tabla


def main() -> int:
    root_value = os.environ.get("PICASAPY_ROOT")
    if not root_value:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    measured = _measured_table(Path(root_value))
    eltero = [
        fajl
        for fajl, tabla in measured.items()
        if not _egyezik_a_beagyazottal(fajl, tabla)
    ]
    sys.stdout.write("".join(measured.values()))
    if eltero:
        print(f"A mért kimenet eltér a Rust tesztbe ágyazott táblától: {eltero}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
