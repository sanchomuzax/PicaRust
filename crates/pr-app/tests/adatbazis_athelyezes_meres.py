#!/usr/bin/env python3
"""A PicasaPy adatbázis-áthelyezési párbeszédének futtatott mérése.

Futtatás a PicasaPy saját Python-környezetével:

    python -B crates/pr-app/tests/adatbazis_athelyezes_meres.py \
        --picasapy-root <PicasaPy gyökér>
    python -B crates/pr-app/tests/adatbazis_athelyezes_meres.py \
        --picasapy-root <PicasaPy gyökér> --check

A mérő a valódi `MoveDatabaseDialog.qml`-t és `RelocateController`-t futtatja,
az ideiglenes fájlokat a PicaRust munkafa `.tmp` mappájában tartja. A `--check`
kapcsoló a Rust-teszt beágyazott tábláját bájtra veti össze a friss méréssel.
"""

from __future__ import annotations

import argparse
import os
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

_REPO = Path(__file__).resolve().parents[3]
_IDEIGLENES = _REPO / ".tmp"
_TESZT = _REPO / "crates/pr-app/src/adatbazis_athelyezes_tesztek.rs"
_KEZDET = "// <picasapy-athelyezes-meres>\n"
_VEG = "// </picasapy-athelyezes-meres>\n"


def _kod(szoveg: str) -> str:
    """Rust-szövegliterál készítése egyszerű mérési értékhez."""
    return '"' + szoveg.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _hiba_kod(uzenet: str | None) -> str:
    if uzenet is None:
        return "nincs"
    if "Choose a new database location first" in uzenet:
        return "nincs_hely"
    if "inside the current database folder" in uzenet:
        return "forrason_belul"
    if "not a folder" in uzenet:
        return "nem_mappa"
    if "not empty" in uzenet:
        return "nem_ures"
    if "network drive" in uzenet:
        return "halozati"
    raise RuntimeError(f"Ismeretlen PicasaPy-hibaüzenet: {uzenet}")


def _ellenorzes_kod(hiba: str) -> str:
    if hiba in {"nincs", "nincs_hely"}:
        return "elfogadhato"
    return hiba


def _meresi_tabla(picasapy: Path) -> str:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ.setdefault("QML_DISABLE_DISK_CACHE", "1")
    os.environ["XDG_CACHE_HOME"] = str(_IDEIGLENES / "xdg-cache")
    sys.path.insert(0, str(picasapy / "src"))

    from PySide6.QtCore import QMetaObject, QObject, QUrl, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlComponent, QQmlEngine

    from picasapy.app import application
    from picasapy.app.data_location import read_pending_root
    from picasapy.app.relocate_controller import RelocateController
    from picasapy.perf import tesztuzem
    from unittest.mock import patch

    if not Path(application.__file__).resolve().is_relative_to(picasapy.resolve()):
        raise RuntimeError(f"Nem a megadott PicasaPy töltődött be: {application.__file__}")

    app = QGuiApplication.instance() or QGuiApplication([])

    def gyermek(ablak: QObject, nev: str) -> QObject:
        talalat = ablak.findChild(QObject, nev)
        if talalat is None:
            raise RuntimeError(f"Hiányzó QML-vezérlő: {nev}")
        return talalat

    def kattint(ablak: QObject, nev: str) -> None:
        siker = QMetaObject.invokeMethod(
            gyermek(ablak, nev), "clicked", Qt.ConnectionType.DirectConnection
        )
        if not siker:
            raise RuntimeError(f"Nem hívható a QML-gomb: {nev}")

    meresek: list[dict[str, object]] = []
    _IDEIGLENES.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="adatbazis-athelyezes-327-", dir=_IDEIGLENES) as ideiglenes:
        gyoker = Path(ideiglenes)
        jelenlegi = gyoker / "jelenlegi"
        gyorsitotar = gyoker / "cache" / "thumbs"
        jelenlegi.mkdir()
        gyorsitotar.mkdir(parents=True)
        (jelenlegi / "index.db").write_bytes(b"mintadat")

        celok = {
            "ures": None,
            "alapertelmezett": jelenlegi,
            "uj_mappa": gyoker / "uj-mappa",
            "ures_mappa": gyoker / "ures-mappa",
            "fajl": gyoker / "cel-fajl",
            "nem_ures": gyoker / "nem-ures",
            "forrason_belul": jelenlegi / "beljebb",
            "gyorsitotar_alatt": gyorsitotar / "beljebb",
            "halozati": gyoker / "halozati-cel",
            "szokoz": "   ",
            "file_url": gyoker / "url-mappa",
            "elojegyzes_csere": gyoker / "masodik-mappa",
            "elojegyzes_hiba": gyoker / "uj-mappa",
        }
        celok["ures_mappa"].mkdir()
        celok["fajl"].write_text("fájl", encoding="utf-8")
        celok["nem_ures"].mkdir()
        (celok["nem_ures"] / "adat.txt").write_text("adat", encoding="utf-8")
        celok["halozati"].mkdir()

        esetek = (
            "ures",
            "alapertelmezett",
            "uj_mappa",
            "ures_mappa",
            "fajl",
            "nem_ures",
            "forrason_belul",
            "gyorsitotar_alatt",
            "halozati",
            "szokoz",
            "file_url",
            "elojegyzes_csere",
            "elojegyzes_hiba",
        )

        for sorszam, nev in enumerate(esetek):
            config = gyoker / "beallitas" / str(sorszam)
            vezerlo = RelocateController(jelenlegi / "index.db", gyorsitotar, config)
            hiba_uzenetek: list[str] = []
            siker_uzenetek: list[str] = []
            vezerlo.relocateFailed.connect(hiba_uzenetek.append)
            vezerlo.relocateScheduled.connect(siker_uzenetek.append)

            motor = QQmlEngine()
            motor.addImportPath(str(application._APP_DIR / "qml"))
            motor.rootContext().setContextProperty("relocateController", vezerlo)
            komponens = QQmlComponent(
                motor,
                str(application._APP_DIR / "qml" / "PicasaPy" / "MoveDatabaseDialog.qml"),
            )
            elem = komponens.create()
            if elem is None:
                raise RuntimeError("A MoveDatabaseDialog.qml nem tölthető be")
            app.processEvents()

            kezdeti_gomb = bool(gyermek(elem, "moveDatabaseMoveButton").property("enabled"))
            if nev == "alapertelmezett":
                kattint(elem, "moveDatabaseDefaultButton")
            elif nev in {"elojegyzes_csere", "elojegyzes_hiba"}:
                elem.setProperty("newLocation", str(gyoker / "uj-mappa"))
            elif nev == "file_url":
                elem.setProperty(
                    "newLocation", QUrl.fromLocalFile(str(celok[nev])).toString()
                )
            elif nev != "ures":
                elem.setProperty("newLocation", str(celok[nev]))
            app.processEvents()
            valasztas_utan = bool(gyermek(elem, "moveDatabaseMoveButton").property("enabled"))

            if nev == "ures":
                pass
            elif nev == "halozati":
                with patch(
                    "picasapy.perf.tesztuzem.tarolo_tipusa",
                    lambda _ut: tesztuzem.TAROLO_HALOZATI,
                ):
                    kattint(elem, "moveDatabaseMoveButton")
            else:
                kattint(elem, "moveDatabaseMoveButton")
            app.processEvents()
            if nev == "elojegyzes_csere":
                vezerlo.startRelocate(str(celok[nev]))
                app.processEvents()
            elif nev == "elojegyzes_hiba":
                vezerlo.startRelocate(str(jelenlegi / "beljebb"))
                app.processEvents()

            pending = read_pending_root(config)
            hiba = _hiba_kod(hiba_uzenetek[-1] if hiba_uzenetek else None)
            ellenorzes = "nincs" if nev == "ures" else _ellenorzes_kod(hiba)
            hiba_latszik = bool(gyermek(elem, "moveDatabaseErrorText").property("visible"))
            gomb_utana = bool(gyermek(elem, "moveDatabaseMoveButton").property("enabled"))
            visszavonas_latszik = bool(
                gyermek(elem, "moveDatabaseUndoScheduleButton").property("visible")
            )
            vart_ut = celok[nev]
            if pending is None:
                elojegyzett = False
                if siker_uzenetek:
                    raise RuntimeError("A PicasaPy előjegyzési jelzést adott tárolt cél nélkül")
                visszavonas_utan_torol = False
                visszavonas_utan_gomb = gomb_utana
            else:
                elojegyzett = pending == vart_ut
                if nev == "elojegyzes_hiba":
                    elojegyzett = pending == gyoker / "uj-mappa"
                if not elojegyzett:
                    raise RuntimeError(f"A PicasaPy más célt jegyzett elő: {pending}")
                vart_siker = [str(pending)]
                if nev == "elojegyzes_csere":
                    vart_siker.insert(0, str(gyoker / "uj-mappa"))
                if siker_uzenetek != vart_siker:
                    raise RuntimeError(f"Eltér az előjegyzési jelzés és a tárolt cél: {siker_uzenetek}")
                if visszavonas_latszik:
                    kattint(elem, "moveDatabaseUndoScheduleButton")
                    app.processEvents()
                    visszavonas_utan_torol = read_pending_root(config) is None
                    visszavonas_utan_gomb = bool(
                        gyermek(elem, "moveDatabaseMoveButton").property("enabled")
                    )
                else:
                    visszavonas_utan_torol = False
                    visszavonas_utan_gomb = gomb_utana

            meresek.append(
                {
                    "nev": nev,
                    "ellenorzes": ellenorzes,
                    "hiba": hiba,
                    "elojegyzett": elojegyzett,
                    "hiba_latszik": hiba_latszik,
                    "kezdeti_gomb": kezdeti_gomb,
                    "valasztas_utan": valasztas_utan,
                    "gomb_utana": gomb_utana,
                    "visszavonas_latszik": visszavonas_latszik,
                    "visszavonas_utan_torol": visszavonas_utan_torol,
                    "visszavonas_utan_gomb": visszavonas_utan_gomb,
                    "bongeszes": bool(gyermek(elem, "moveDatabaseBrowseButton").property("enabled")),
                    "alapertelmezett_gomb": bool(gyermek(elem, "moveDatabaseDefaultButton").property("enabled")),
                    "bezaras": bool(gyermek(elem, "moveDatabaseCloseButton").property("enabled")),
                    "alap_jelenlegi": nev != "alapertelmezett"
                    or elem.property("newLocation") == vezerlo.currentLocation,
                }
            )
            elem.deleteLater()
            motor.deleteLater()
            app.processEvents()

    sorok = [_KEZDET.rstrip("\n")]
    sorok.append("const MERES_ESETEK: &[MeresEset] = &[")
    for meres in meresek:
        sorok.extend(
            [
                "    MeresEset {",
                f"        nev: {_kod(str(meres['nev']))},",
                f"        ellenorzes: {_kod(str(meres['ellenorzes']))},",
                f"        hiba: {_kod(str(meres['hiba']))},",
                f"        elojegyzett: {str(bool(meres['elojegyzett'])).lower()},",
                f"        hiba_latszik: {str(bool(meres['hiba_latszik'])).lower()},",
                f"        kezdeti_gomb: {str(bool(meres['kezdeti_gomb'])).lower()},",
                f"        valasztas_utan: {str(bool(meres['valasztas_utan'])).lower()},",
                f"        gomb_utana: {str(bool(meres['gomb_utana'])).lower()},",
                f"        visszavonas_latszik: {str(bool(meres['visszavonas_latszik'])).lower()},",
                f"        visszavonas_utan_torol: {str(bool(meres['visszavonas_utan_torol'])).lower()},",
                f"        visszavonas_utan_gomb: {str(bool(meres['visszavonas_utan_gomb'])).lower()},",
                f"        bongeszes: {str(bool(meres['bongeszes'])).lower()},",
                f"        alapertelmezett_gomb: {str(bool(meres['alapertelmezett_gomb'])).lower()},",
                f"        bezaras: {str(bool(meres['bezaras'])).lower()},",
                f"        alap_jelenlegi: {str(bool(meres['alap_jelenlegi'])).lower()},",
                "    },",
            ]
        )
    sorok.extend(["];"])
    sorok.append(_VEG.rstrip("\n"))
    return "\n".join(sorok) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--picasapy-root",
        type=Path,
        default=os.environ.get("PICASAPY_ROOT"),
    )
    parser.add_argument("--check", action="store_true", help="csak összevetés")
    args = parser.parse_args()
    if args.picasapy_root is None:
        parser.error("Add meg a --picasapy-root kapcsolót vagy a PICASAPY_ROOT változót")
    picasapy = Path(args.picasapy_root).resolve()
    if not (picasapy / "src/picasapy/app/relocate_controller.py").is_file():
        parser.error("a megadott út nem PicasaPy forrásgyökér")

    uj_tabla = _meresi_tabla(picasapy)
    if not _TESZT.is_file():
        parser.error(f"hiányzik a Rust-teszt: {_TESZT}")
    regi = _TESZT.read_text(encoding="utf-8")
    kezdet = regi.find(_KEZDET)
    veg = regi.find(_VEG)
    if kezdet < 0 or veg < 0 or veg < kezdet:
        parser.error("a Rust-tesztből hiányzik a mérési tábla két jelölője")
    teljes = regi[:kezdet] + uj_tabla + regi[veg + len(_VEG):]
    if args.check:
        if regi != teljes:
            print("A beágyazott PicasaPy-mérési tábla eltér.", file=sys.stderr)
            return 1
        print("A beágyazott PicasaPy-mérési tábla egyezik.")
        return 0
    _TESZT.write_text(teljes, encoding="utf-8")
    print(f"A mérési tábla frissült: {_TESZT.relative_to(_REPO)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
