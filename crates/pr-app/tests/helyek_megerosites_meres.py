"""A PicasaPy geotag- és helymódosítási megerősítő párbeszédeinek mérése (#334).

Futtatás a repó gyökeréből:

    python3 -B crates/pr-app/tests/helyek_megerosites_meres.py \
        --picasapy /ut/a/PicasaPy > crates/pr-app/tests/data/helyek_megerosites_mintak.rs

Összevetés a beágyazott táblával:

    python3 -B crates/pr-app/tests/helyek_megerosites_meres.py \
        --picasapy /ut/a/PicasaPy \
        --check crates/pr-app/tests/data/helyek_megerosites_mintak.rs

A valódi `MainDialogs.qml` + `ConfirmDialog.qml` + `GeoMixin` (`geo_controller.py`)
+ `ConfirmSettingsBridge` fut offscreen módban, angol és magyar fordítással.
A lemezre csak a QML-fordítás (`.qm`) és az ideiglenes `QSettings` `.ini` kerül
egy átmeneti mappába.
"""

from __future__ import annotations

import argparse
import difflib
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace

sys.dont_write_bytecode = True


def _szoveg(ertek: str) -> str:
    kimenet = ['"']
    for karakter in ertek:
        if karakter == "\\":
            kimenet.append("\\\\")
        elif karakter == '"':
            kimenet.append('\\"')
        elif karakter == "\n":
            kimenet.append("\\n")
        elif karakter == "\r":
            kimenet.append("\\r")
        elif karakter == "\t":
            kimenet.append("\\t")
        elif ord(karakter) < 32 or ord(karakter) == 127:
            kimenet.append(f"\\u{{{ord(karakter):x}}}")
        else:
            kimenet.append(karakter)
    kimenet.append('"')
    return "".join(kimenet)


def _lista_szoveg(elemek: list[str] | tuple[str, ...]) -> str:
    return "&[" + ", ".join(_szoveg(elem) for elem in elemek) + "]"


def _lista_bool(elemek: list[bool] | tuple[bool, ...]) -> str:
    return "&[" + ", ".join("true" if b else "false" for b in elemek) + "]"


def _fordit_qm(picasapy: Path, temp: Path) -> Path:
    ts = picasapy / "src/picasapy/app/i18n/picasapy_hu.ts"
    qm = temp / "picasapy_hu.qm"
    eredmeny = subprocess.run(
        ["pyside6-lrelease", "-silent", str(ts), "-qm", str(qm)],
        capture_output=True,
        text=True,
        check=False,
    )
    if eredmeny.returncode != 0 or not qm.exists():
        raise RuntimeError(f"pyside6-lrelease hiba: {eredmeny.stderr}")
    return qm


def _mer(picasapy: Path) -> str:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"

    src_dir = picasapy / "src"
    if str(src_dir) not in sys.path:
        sys.path.insert(0, str(src_dir))

    from picasapy.app.confirm_settings_bridge import ConfirmSettingsBridge
    from picasapy.app.geo_controller import (
        HELY_MODOSITAS_KUSZOB,
        HELY_TORLES_KUSZOB,
        GeoMixin,
    )
    from PySide6.QtCore import (
        QCoreApplication,
        QMetaObject,
        QObject,
        QSettings,
        QTranslator,
        QUrl,
        Slot,
    )
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlApplicationEngine

    class MeresVezerlo(GeoMixin, QObject):
        def __init__(self, photos: list[SimpleNamespace]) -> None:
            super().__init__()
            self._photos = SimpleNamespace(photos=photos)
            self.hivasok: list[tuple[object, ...]] = []

        @Slot(list, float, float)
        def setGeotagRows(self, rows, latitude: float, longitude: float) -> None:
            self.hivasok.append(("set", tuple(int(r) for r in rows), latitude, longitude))

        @Slot(list)
        def clearGeotagRows(self, rows) -> None:
            self.hivasok.append(("clear", tuple(int(r) for r in rows)))

    with tempfile.TemporaryDirectory(prefix="pr_helyek_meres_") as tmp_dir:
        tmp = Path(tmp_dir)
        qm_path = _fordit_qm(picasapy, tmp)
        _app = QGuiApplication.instance() or QGuiApplication([])

        def nyelv_meres(magyar: bool):
            translator = None
            if magyar:
                translator = QTranslator()
                if not translator.load(str(qm_path)):
                    raise RuntimeError("A magyar .qm nem tölthető be")
                QCoreApplication.installTranslator(translator)

            engine = QQmlApplicationEngine()
            qml_dir = src_dir / "picasapy/app/qml"
            engine.addImportPath(str(qml_dir))

            # 0..19 geotag=van, 20..39 geotag=None (20..24-ben EXIF GPS is van, de ini nincs)
            photos = []
            for i in range(40):
                if i < 20:
                    photos.append(SimpleNamespace(geotag="47.497900,19.040200", exif_lat=None, exif_lon=None))
                elif i < 25:
                    photos.append(SimpleNamespace(geotag=None, exif_lat=47.5, exif_lon=19.0))
                else:
                    photos.append(SimpleNamespace(geotag=None, exif_lat=None, exif_lon=None))

            ctl = MeresVezerlo(photos)
            settings_path = tmp / ("hu.ini" if magyar else "en.ini")
            settings = QSettings(str(settings_path), QSettings.Format.IniFormat)
            cs = ConfirmSettingsBridge(settings)
            engine.rootContext().setContextProperty("controller", ctl)
            engine.rootContext().setContextProperty("confirmSettings", cs)

            qml_code = """
import QtQuick
import QtQuick.Controls
import PicasaPy
ApplicationWindow {
    width: 800
    height: 600
    visible: false
    MainDialogs {
        id: mainDialogs
        objectName: "mainDialogs"
        anchors.fill: parent
    }
}
"""
            engine.loadData(qml_code.encode("utf-8"), QUrl.fromLocalFile(str(qml_dir / "Main.qml")))
            if not engine.rootObjects():
                raise RuntimeError("A MainDialogs tesztablak nem töltődött be")
            win = engine.rootObjects()[0]
            md = win.findChild(QObject, "mainDialogs")

            def biztosit(loader_name: str, dialog_name: str) -> QObject:
                loader = md.findChild(QObject, loader_name)
                QMetaObject.invokeMethod(loader, "ensure")
                dlg = md.findChild(QObject, dialog_name)
                if dlg is None:
                    raise RuntimeError(f"Hiányzó párbeszéd: {dialog_name}")
                return dlg

            clear_dlg = biztosit("clearGeotagDialogLoader", "clearGeotagConfirm")
            panel_clear_dlg = biztosit("panelClearGeotagDialogLoader", "panelClearGeotagConfirm")
            set_dlg = biztosit("setGeotagDialogLoader", "setGeotagConfirm")
            drop_dlg = biztosit("dropGeotagDialogLoader", "dropGeotagConfirm")

            def hivas_str(hivas: tuple[object, ...] | None) -> str:
                if hivas is None:
                    return ""
                if hivas[0] == "clear":
                    return f"clear({len(hivas[1])})"
                return f"set({len(hivas[1])},{hivas[2]:.4f},{hivas[3]:.4f})"

            def futtat_esetet(
                nev: str,
                muvelet: str,
                kijelolt_geok: list[bool],
                elnyomva: bool,
                valasz: str,
                pipa: bool,
            ) -> dict[str, object]:
                # Képlista az eset pontos geo-eloszlásával:
                # True -> 0..19, False -> 25..39 (ha csak EXIF kellene, külön eset méri)
                rows: list[int] = []
                geo_idx = 0
                nem_geo_idx = 25
                for geo in kijelolt_geok:
                    if geo:
                        rows.append(geo_idx)
                        geo_idx += 1
                    else:
                        rows.append(nem_geo_idx)
                        nem_geo_idx += 1

                # Reset állapot
                for kulcs in ("clearGeotag", "panelClearGeotag", "setGeotag"):
                    cs.setSuppressed(kulcs, False)
                ctl.hivasok.clear()

                if muvelet == "menu_clear":
                    if elnyomva:
                        cs.setSuppressed("clearGeotag", True)
                    dlg = clear_dlg
                    prefix = "clearGeotag"
                    dlg.openFor(rows)
                elif muvelet == "panel_clear":
                    if elnyomva:
                        cs.setSuppressed("panelClearGeotag", True)
                    dlg = panel_clear_dlg
                    prefix = "panelClearGeotag"
                    dlg.futtasd(rows)
                elif muvelet == "set_geotag":
                    if elnyomva:
                        cs.setSuppressed("setGeotag", True)
                    dlg = set_dlg
                    prefix = "setGeotag"
                    dlg.futtasd(rows, 47.4979, 19.0402)
                elif muvelet == "drop_geotag":
                    dlg = drop_dlg
                    prefix = "dropGeotag"
                    dlg.futtasd(rows, 47.4979, 19.0402)
                else:
                    raise ValueError(f"Ismeretlen művelet: {muvelet}")

                nyilt = bool(dlg.property("visible"))
                azonnali = hivas_str(ctl.hivasok[0]) if (not nyilt and ctl.hivasok) else ""

                cim = ""
                uzenet = ""
                gombok: list[str] = []
                van_pipa = False
                pipa_felirat = ""
                dontes_kulcs = ""
                valasztas_utani = ""
                elnyomas_utana = False

                if nyilt:
                    cim = str(dlg.property("title") or "")
                    uzenet = str(dlg.property("message") or "")
                    if muvelet == "drop_geotag":
                        yes_btn = dlg.findChild(QObject, "dropGeotagYesButton")
                        cancel_btn = dlg.findChild(QObject, "dropGeotagCancelButton")
                        gombok = [str(yes_btn.property("text")), str(cancel_btn.property("text"))]
                        van_pipa = False
                        pipa_felirat = ""
                        dontes_kulcs = ""
                        if valasz == "accept":
                            QMetaObject.invokeMethod(yes_btn, "click")
                        elif valasz == "cancel":
                            QMetaObject.invokeMethod(cancel_btn, "click")
                    else:
                        yes_btn = dlg.findChild(QObject, f"{prefix}YesButton")
                        no_btn = dlg.findChild(QObject, f"{prefix}NoButton")
                        cancel_btn = dlg.findChild(QObject, f"{prefix}CancelButton")
                        rem_chk = dlg.findChild(QObject, f"{prefix}RememberCheck")
                        gombok = [
                            str(yes_btn.property("text")),
                            str(no_btn.property("text")),
                            str(cancel_btn.property("text")),
                        ]
                        van_pipa = bool(rem_chk.property("visible"))
                        pipa_felirat = str(rem_chk.property("text"))
                        dontes_kulcs = str(dlg.property("decisionKey") or "")
                        if pipa:
                            rem_chk.setProperty("checked", True)
                        if valasz == "accept":
                            QMetaObject.invokeMethod(yes_btn, "click")
                        elif valasz == "deny":
                            QMetaObject.invokeMethod(no_btn, "click")
                        elif valasz == "cancel":
                            QMetaObject.invokeMethod(cancel_btn, "click")
                        if dontes_kulcs:
                            elnyomas_utana = bool(cs.isSuppressed(dontes_kulcs))

                    if ctl.hivasok:
                        valasztas_utani = hivas_str(ctl.hivasok[0])
                    if dlg.property("visible"):
                        dlg.close()

                return {
                    "nev": nev,
                    "muvelet": muvelet,
                    "kijelolt_geok": kijelolt_geok,
                    "elnyomva": elnyomva,
                    "valasz": valasz,
                    "pipa": pipa,
                    "nyilt": nyilt,
                    "cim": cim,
                    "uzenet": uzenet,
                    "gombok": gombok,
                    "van_pipa": van_pipa,
                    "pipa_felirat": pipa_felirat,
                    "dontes_kulcs": dontes_kulcs,
                    "azonnali": azonnali,
                    "valasztas_utani": valasztas_utani,
                    "elnyomas_utana": elnyomas_utana,
                }

            esetek_spec: list[tuple[str, str, list[bool], bool, str, bool]] = [
                # Üres kijelölések
                ("ures_menu_torles", "menu_clear", [], False, "none", False),
                ("ures_panel_torles", "panel_clear", [], False, "none", False),
                ("ures_hely_beallitas", "set_geotag", [], False, "none", False),
                ("ures_terkep_ejtes", "drop_geotag", [], False, "none", False),
                # Menü: Clear Geotags
                ("menu_torles_1_cimetlen_elfogad", "menu_clear", [False], False, "accept", False),
                ("menu_torles_2_geotagos_nem", "menu_clear", [True, True], False, "deny", True),
                ("menu_torles_2_geotagos_megse", "menu_clear", [True, True], False, "cancel", True),
                ("menu_torles_pipa_elnyom", "menu_clear", [True], False, "accept", True),
                ("menu_torles_elnyomva", "menu_clear", [True], True, "none", False),
                # Panel: Clear Geotags (> 5 geotagged)
                ("panel_torles_0_geo_5_kijelolt", "panel_clear", [False] * 5, False, "none", False),
                ("panel_torles_5_geo_10_kijelolt", "panel_clear", [True] * 5 + [False] * 5, False, "none", False),
                ("panel_torles_6_geo_10_kijelolt_elfogad", "panel_clear", [True] * 6 + [False] * 4, False, "accept", False),
                ("panel_torles_6_geo_nem", "panel_clear", [True] * 6, False, "deny", True),
                ("panel_torles_6_geo_megse", "panel_clear", [True] * 6, False, "cancel", True),
                ("panel_torles_6_geo_pipa_elnyom", "panel_clear", [True] * 6, False, "accept", True),
                ("panel_torles_6_geo_elnyomva", "panel_clear", [True] * 6, True, "none", False),
                # Panel: Set Geotag / Change Location (> 20 selected)
                ("hely_beallitas_1_kep", "set_geotag", [False], False, "none", False),
                ("hely_beallitas_20_kijelolt_mind_geo", "set_geotag", [True] * 20, False, "none", False),
                ("hely_beallitas_21_kijelolt_0_geo_elfogad", "set_geotag", [False] * 21, False, "accept", False),
                ("hely_beallitas_21_nem", "set_geotag", [False] * 21, False, "deny", True),
                ("hely_beallitas_21_megse", "set_geotag", [False] * 21, False, "cancel", True),
                ("hely_beallitas_21_pipa_elnyom", "set_geotag", [False] * 21, False, "accept", True),
                ("hely_beallitas_21_elnyomva", "set_geotag", [False] * 21, True, "none", False),
                # Térképre ejtés: dropGeotagConfirm
                ("ejtes_1_cimetlen_ok", "drop_geotag", [False], False, "accept", False),
                ("ejtes_1_geotagos_ok", "drop_geotag", [True], False, "accept", False),
                ("ejtes_3_cimetlen_megse", "drop_geotag", [False, False, False], False, "cancel", False),
                ("ejtes_3_vegyes_ok", "drop_geotag", [True, False, False], False, "accept", False),
                ("ejtes_25_vegyes_ok", "drop_geotag", [True] + [False] * 24, False, "accept", False),
            ]

            eredmenyek = [futtat_esetet(*spec) for spec in esetek_spec]

            # Külön próba: az EXIF GPS önmagában (geotag=None) nem számít geocímkézettnek a PicasaPy számlálójában
            exif_csak_db = ctl.geotaggedCount([20, 21, 22, 23, 24])
            ctl.hivasok.clear()
            panel_clear_dlg.futtasd([20, 21, 22, 23, 24, 0])  # 5 EXIF-only + 1 ini geotag = 1
            exif_csak_nyilt = bool(panel_clear_dlg.property("visible"))

            del win, engine
            if translator is not None:
                QCoreApplication.removeTranslator(translator)

            return eredmenyek, exif_csak_db, exif_csak_nyilt

        angol, exif_db, exif_nyilt = nyelv_meres(False)
        magyar, _, _ = nyelv_meres(True)

    sorok = [
        "// A PicasaPy futtatásával mért geotag-megerősítési minták (#334).",
        "// Forrás: `crates/pr-app/tests/helyek_megerosites_meres.py`.",
        "// Ne szerkeszd kézzel!",
        "",
        f"pub const MERT_MODOSITAS_KUSZOB: usize = {HELY_MODOSITAS_KUSZOB};",
        f"pub const MERT_TORLES_KUSZOB: usize = {HELY_TORLES_KUSZOB};",
        f"pub const MERT_EXIF_CSAK_GEOTAGGED_COUNT: usize = {exif_db};",
        f"pub const MERT_EXIF_CSAK_PANEL_CLEAR_NYILT: bool = {'true' if exif_nyilt else 'false'};",
        "",
        "#[derive(Clone, Copy, Debug)]",
        "pub struct MeroEset {",
        "    pub nev: &'static str,",
        "    pub muvelet: &'static str,",
        "    pub kijelolt_geok: &'static [bool],",
        "    pub elnyomva: bool,",
        "    pub valasz: &'static str,",
        "    pub pipa: bool,",
        "    pub nyilt: bool,",
        "    pub cim_angol: &'static str,",
        "    pub cim_magyar: &'static str,",
        "    pub uzenet_angol: &'static str,",
        "    pub uzenet_magyar: &'static str,",
        "    pub gombok_angol: &'static [&'static str],",
        "    pub gombok_magyar: &'static [&'static str],",
        "    pub van_pipa: bool,",
        "    pub pipa_angol: &'static str,",
        "    pub pipa_magyar: &'static str,",
        "    pub dontes_kulcs: &'static str,",
        "    pub azonnali: &'static str,",
        "    pub valasztas_utani: &'static str,",
        "    pub elnyomas_utana: bool,",
        "}",
        "",
        "pub const MERT_ESETEK: &[MeroEset] = &[",
    ]

    for en, hu in zip(angol, magyar, strict=True):
        sorok.extend([
            "    MeroEset {",
            f"        nev: {_szoveg(str(en['nev']))},",
            f"        muvelet: {_szoveg(str(en['muvelet']))},",
            f"        kijelolt_geok: {_lista_bool(en['kijelolt_geok'])},",
            f"        elnyomva: {'true' if en['elnyomva'] else 'false'},",
            f"        valasz: {_szoveg(str(en['valasz']))},",
            f"        pipa: {'true' if en['pipa'] else 'false'},",
            f"        nyilt: {'true' if en['nyilt'] else 'false'},",
            f"        cim_angol: {_szoveg(str(en['cim']))},",
            f"        cim_magyar: {_szoveg(str(hu['cim']))},",
            f"        uzenet_angol: {_szoveg(str(en['uzenet']))},",
            f"        uzenet_magyar: {_szoveg(str(hu['uzenet']))},",
            f"        gombok_angol: {_lista_szoveg(en['gombok'])},",
            f"        gombok_magyar: {_lista_szoveg(hu['gombok'])},",
            f"        van_pipa: {'true' if en['van_pipa'] else 'false'},",
            f"        pipa_angol: {_szoveg(str(en['pipa_felirat']))},",
            f"        pipa_magyar: {_szoveg(str(hu['pipa_felirat']))},",
            f"        dontes_kulcs: {_szoveg(str(en['dontes_kulcs']))},",
            f"        azonnali: {_szoveg(str(en['azonnali']))},",
            f"        valasztas_utani: {_szoveg(str(en['valasztas_utani']))},",
            f"        elnyomas_utana: {'true' if en['elnyomas_utana'] else 'false'},",
            "    },",
        ])

    sorok.append("];")
    return "\n".join(sorok) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--check", type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()

    generalt = _mer(args.picasapy.resolve())
    if args.check is not None:
        meglevo = args.check.read_text(encoding="utf-8")
        if meglevo != generalt:
            diff = "".join(
                difflib.unified_diff(
                    meglevo.splitlines(keepends=True),
                    generalt.splitlines(keepends=True),
                    fromfile=str(args.check),
                    tofile="mért",
                )
            )
            sys.stderr.write(diff)
            return 1
        return 0
    if args.out is not None:
        args.out.write_text(generalt, encoding="utf-8")
        return 0
    sys.stdout.write(generalt)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
