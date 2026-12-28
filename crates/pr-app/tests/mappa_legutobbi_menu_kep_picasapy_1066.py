"""A #1066 PicasaPy-képe: a Mappa menü nyitott Rendezés almenüje ki- és bepipált állapotban.

Valódi egérkattintás nyitja a menüsor Mappa menüjét és a Rendezés almenüt; a bepipált állapotot a
Legutóbbi változtatások tételre kattintás adja. A kép az almenü hátterének területe.
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
from pathlib import Path

TESZTEK = Path(__file__).resolve().parent
sys.path.insert(0, str(TESZTEK))
import megnyitas_ezzel_kep_picasapy as alap

os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["QT_QUICK_BACKEND"] = "software"
os.environ["QML_DISABLE_DISK_CACHE"] = "1"
from PySide6.QtCore import QPointF
from PySide6.QtGui import QGuiApplication


def main(picasapy: Path, munka: Path, kimenet: Path) -> None:
    gyoker = picasapy.resolve()
    munka = munka.resolve()
    kimenet = kimenet.resolve()
    shutil.rmtree(munka, ignore_errors=True)
    munka.mkdir(parents=True)
    # a célmappa a követett referencia: nem törlődik, a kép felülíródik
    kimenet.mkdir(parents=True, exist_ok=True)
    os.environ["PICASAPY_ROOT"] = str(gyoker)
    sys.path[:0] = [str(gyoker / "src"), str(gyoker / "tests" / "app" / "qml_functional")]
    sys.path.append(str(gyoker / "tests"))
    sys.path.append(str(gyoker))
    sys.path.extend(filter(None, os.environ.get("PYTEST_HELY", "").split(os.pathsep)))

    import picasapy.app.application as app_module
    from app.qml_functional.conftest import _build_qml_app
    from picasapy.app.application_services import _install_translator
    from tests.app.qml_functional._felsomenupontok_helpers_4329 import _kattints, _objektum
    from tests.app.qml_functional._fomenu_4420_menu import _megnyit
    from tests.app.qml_functional._nezet_menu_5150_helpers import almenu_sora

    app_module.allitsd_be_a_stilust()
    alkalmazas = QGuiApplication.instance() or QGuiApplication(["1066-legutobbi-menu"])
    app_module._install_ui_font(alkalmazas)
    if _install_translator(alkalmazas, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")
    epito = _build_qml_app(
        alkalmazas,
        munka,
        kepeket_keszit=alap.keptar_keszit("jpg"),
        belyegkep_meret=256,
        valodi_belyegkep=True,
    )
    ablak, vezerlo, _motor = next(epito)
    try:
        vezerlo._reload_after_sync()
        vezerlo.selectFolder(str(munka / "kepek" / "nyar"))
        ablak.resize(1000, 680)
        ablak.show()
        ablak.requestActivate()
        alap.var_allando_kepre(alkalmazas, ablak)
        menusor = ablak.property("menuBar")
        for allapot in ("kikapcsolva", "bekapcsolva"):
            menu = _megnyit(menusor, alkalmazas, "&Mappa")
            sor, almenu = almenu_sora(ablak, menu, "menuFolderSortBy")
            _kattints(alkalmazas, sor)
            alap.varj(alkalmazas, lambda: almenu.property("opened"), "Rendezés almenü")
            tetel = _objektum(ablak, "menuFolderSortByChanged")
            if bool(tetel.property("checked")) != (allapot == "bekapcsolva"):
                raise RuntimeError(f"a pipa állapota nem {allapot}")
            panel = almenu.property("background")
            hely = panel.mapToScene(QPointF(0, 0))
            x, y = round(hely.x()), round(hely.y())
            sz, m = round(panel.width()), round(panel.height())
            kep = alap.var_allando_kepre(alkalmazas, panel.window())
            ki = kimenet / f"rendezes-{allapot}.png"
            if not kep.copy(x, y, sz, m).save(str(ki)):
                raise RuntimeError(f"nem menthető: {ki}")
            print(f"MENU_GEO {allapot} {x},{y},{sz}x{m} dpr={kep.devicePixelRatio()}")
            _kattints(alkalmazas, tetel)
            alap.varj(alkalmazas, lambda: not menu.property("opened"), "menü bezárva")
    finally:
        epito.close()


if __name__ == "__main__":
    alap_ut = Path(__file__).resolve().parents[1]  # crates/pr-app
    parser = argparse.ArgumentParser(description="A #1066 Rendezés almenü PicasaPy-képei.")
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=alap_ut / "referencia" / "picasapy-mappa-legutobbi",
    )
    args = parser.parse_args()
    main(args.picasapy, args.munka, args.kimenet)
