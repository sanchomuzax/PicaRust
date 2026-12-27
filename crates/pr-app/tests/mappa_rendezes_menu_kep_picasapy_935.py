from __future__ import annotations

import os
import sys
import time
import argparse
import shutil
from pathlib import Path

TESZTEK = Path(__file__).resolve().parent
sys.path.insert(0, str(TESZTEK))
import megnyitas_ezzel_kep_picasapy as alap

os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["QT_QUICK_BACKEND"] = "software"
os.environ["QML_DISABLE_DISK_CACHE"] = "1"
from PySide6.QtCore import Q_ARG, QMetaObject, QPoint, QPointF, Qt
from PySide6.QtGui import QGuiApplication
from PySide6.QtTest import QTest
from PySide6.QtQuick import QQuickItem


def _varj(alkalmazas, feltetel, nev: str):
    hatarido = time.monotonic() + 10
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        ertek = feltetel()
        if ertek:
            return ertek
        time.sleep(0.02)
    raise RuntimeError(f"időtúllépés: {nev}")


def _submenu_sor(menu, submenu):
    cim = submenu.property("title")
    pending = [menu.property("contentItem")]
    while pending:
        elem = pending.pop()
        if (
            "MenuItem" in elem.metaObject().className()
            and elem.property("text") == cim
            and not elem.objectName()
        ):
            return elem
        pending.extend(elem.childItems())
    raise RuntimeError(f"hiányzó almenüsor: {cim!r}")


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
    sys.path.extend(filter(None, os.environ.get("PYTEST_HELY", "").split(os.pathsep)))

    import picasapy.app.application as app_module
    from app.qml_functional.conftest import _build_qml_app
    from picasapy.app.application_services import _install_translator

    app_module.allitsd_be_a_stilust()
    alkalmazas = QGuiApplication.instance() or QGuiApplication(["935-mappa-rendezes-menu"])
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
        cel = munka / "kepek" / "nyar"
        vezerlo.selectFolder(str(cel))
        ablak.resize(1000, 680)
        ablak.show()
        alap.var_allando_kepre(alkalmazas, ablak)
        if not QMetaObject.invokeMethod(
            ablak,
            "openFolderContextMenu",
            Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", str(cel)),
        ):
            raise RuntimeError("nem nyitható meg a mappa helyi menüje")
        menu = _varj(alkalmazas, lambda: alap.keresd(ablak, "folderContextMenu"), "helyi menü")
        _varj(alkalmazas, lambda: menu.property("visible"), "helyi menü látható")
        submenu = alap.keresd(ablak, "folderMenuSortBy")
        if submenu is None:
            raise RuntimeError("hiányzik a Rendezés almenü")
        row = _submenu_sor(menu, submenu)
        point = row.mapToScene(QPointF(row.width() / 2, row.height() / 2))
        QTest.mouseClick(
            row.window(), Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier,
            QPoint(round(point.x()), round(point.y())),
        )
        _varj(alkalmazas, lambda: submenu.property("visible"), "Rendezés almenü látható")
        panel = submenu.property("background")
        panel_window = panel.window()
        area = panel.mapToScene(QPointF(0, 0))
        x, y = round(area.x()), round(area.y())
        w, h = round(panel.width()), round(panel.height())
        image = alap.var_allando_kepre(alkalmazas, panel_window)
        out = kimenet / "rendezes-almenu.png"
        image.copy(x, y, w, h).save(str(out))
        print(f"MENU_GEO {x},{y},{w}x{h} dpr={image.devicePixelRatio()}")
        for name in (
            "folderMenuSortByName", "folderMenuSortByDate", "folderMenuSortBySize",
            "folderMenuSortByColor", "folderMenuSortByPriority", "folderMenuSortReverse",
        ):
            item = alap.keresd(ablak, name)
            if item is None:
                raise RuntimeError(f"hiányzik a menüpont: {name}")
            print(
                f"MENU_ROW {name} text={item.property('text')!r} "
                f"rect={item.x()},{item.y()},{item.width()}x{item.height()}"
            )
        print(f"MENU_IMAGE {out} bytes={out.stat().st_size}")
    finally:
        epito.close()


if __name__ == "__main__":
    alap_ut = Path(__file__).resolve().parents[1]  # crates/pr-app
    parser = argparse.ArgumentParser(description="A #935 Rendezés almenü PicasaPy-képe.")
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=alap_ut / "referencia" / "picasapy-mappa-rendezes",
    )
    args = parser.parse_args()
    main(args.picasapy, args.munka, args.kimenet)
