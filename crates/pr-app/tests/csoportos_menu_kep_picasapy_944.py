import os, signal
signal.alarm(300)

LEIRAS = "A #944 csoportos vörösszem-sora a PicasaPy Kép menüjében, kijelölt képpel, valódi kattintással."

import argparse
import sys
from pathlib import Path

TESZTEK = Path(__file__).resolve().parent
sys.path.insert(0, str(TESZTEK))
import racs_kep_picasapy as racs


def main(picasapy: Path, munka: Path, kimenet: Path) -> None:
    gyoker = picasapy.resolve()
    munka = munka.resolve()
    kimenet = kimenet.resolve()
    munka.mkdir(parents=True, exist_ok=True)
    os.environ["PICASAPY_ROOT"] = str(gyoker)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    # a gép asztali témája nagyobb betűt adna a menünek
    os.environ.pop("QT_QPA_PLATFORMTHEME", None)
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    sys.path[:0] = [
        str(gyoker / "src"),
        str(gyoker / "tests" / "app" / "qml_functional"),
        str(gyoker / "tests"),
    ]

    import picasapy.app.application as app_module
    from app.qml_functional.conftest import _build_qml_app
    from app.qml_functional._fomenu_4420_menu import _megnyit
    from picasapy.app.application_services import _install_translator
    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtTest import QTest
    import shiboken6

    app_module.allitsd_be_a_stilust()
    alkalmazas = QGuiApplication.instance() or QGuiApplication(["csoportos-944-menu"])
    app_module._install_ui_font(alkalmazas)
    if _install_translator(alkalmazas, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")

    def keptar(lib: Path) -> None:
        racs.keptar_keszit(lib, gyoker)

    def objektum(gyoker_obj, nev: str):
        return gyoker_obj.findChild(QObject, nev)

    epito = _build_qml_app(
        alkalmazas,
        munka,
        kepeket_keszit=keptar,
        belyegkep_meret=256,
        valodi_belyegkep=True,
    )
    ablak, _vezerlo, _motor = next(epito)
    try:
        ablak.resize(1000, 680)
        ablak.show()
        for _ in range(3):
            racs._var_allando_kepre(alkalmazas, ablak)
            ablak.setProperty("selectedIndexes", [0])
            ablak.setProperty("selectedIndex", 0)
            menu = _megnyit(ablak.property("menuBar"), alkalmazas, "&Kép")
            if shiboken6.isValid(ablak) and shiboken6.isValid(menu):
                break
            ablak = _motor.rootObjects()[0]
        else:
            raise RuntimeError("a háttérben frissülő főablak nem állapodott meg")
        almenu = objektum(ablak, "menuPictureBatchEdit")

        def bejar(elem):
            yield elem
            for gyerek in elem.childItems():
                yield from bejar(gyerek)

        cim = str(almenu.property("title"))
        sorok = [
            e
            for e in bejar(ablak.contentItem())
            if e.property("text") == cim and e.isVisible() and e.height() > 20
        ]
        nyito = next((e for e in sorok if e.metaObject().indexOfProperty("subMenu") >= 0), None)
        if nyito is None:
            raise RuntimeError("nincs Csoportos szerkesztés sor")
        kozep = nyito.mapToScene(QPointF(nyito.width() / 2, nyito.height() / 2)).toPoint()
        bal, modosito = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
        QTest.mouseClick(nyito.window(), bal, modosito, kozep)
        for _ in range(40):
            alkalmazas.processEvents()
            QTest.qWait(20)
        if not almenu.property("opened"):
            raise RuntimeError("az almenü nem nyílt meg")
        # a mutató a menükön kívül áll, a sor nem kiemelt
        QTest.mouseMove(nyito.window(), QPoint(990, 660))
        tetel = objektum(ablak, "menuBatchAutoRedeye")
        if tetel is None or not bool(tetel.property("enabled")):
            raise RuntimeError("a vörösszem-tétel kijelölt képnél nem él")
        hely = tetel.mapToScene(QPointF(0, 0))
        szelesseg = round(float(tetel.property("width")))
        magassag = round(float(tetel.property("height")))
        kep = racs._var_allando_kepre(alkalmazas, tetel.window())
        dpr = kep.devicePixelRatio()
        x, y = round(hely.x() * dpr), round(hely.y() * dpr)
        szelesseg_px, magassag_px = round(szelesseg * dpr), round(magassag * dpr)
        kimenet.mkdir(parents=True, exist_ok=True)
        ut = kimenet / "vorosszem-sor.png"
        if not kep.copy(x, y, szelesseg_px, magassag_px).save(str(ut)):
            raise RuntimeError(f"a menüsor nem menthető: {ut}")
        print(
            f"CSOPORTOS_MENU_GEO: {x},{y},{szelesseg_px}x{magassag_px} "
            f"dpr={dpr} opened={bool(menu.property('opened'))}",
            flush=True,
        )
    finally:
        epito.close()
    os._exit(0)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=LEIRAS)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    main(args.picasapy, args.munka, args.kimenet)
