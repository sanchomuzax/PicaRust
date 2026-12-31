import os, signal
signal.alarm(300)

import argparse
import sys
import time
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca


def varj(qt_app, feltetel, nev: str) -> None:
    hatarido = time.monotonic() + 15.0
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if feltetel():
            return
        time.sleep(0.02)
    raise RuntimeError(f"időtúllépés: {nev}")


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import QObject, QPoint, QPointF
    from PySide6.QtTest import QTest

    kimenet.mkdir(parents=True, exist_ok=True)
    keptar_keszit = racs.keptar_keszit

    def keptar_helyadattal(gyoker: Path, picasapy_gyoker: Path):
        kepek = keptar_keszit(gyoker, picasapy_gyoker)
        (gyoker / "2024-nyar" / ".picasa.ini").write_text(
            "[kep-0.jpg]\ngeotag=47.5,19.05\n", encoding="utf-8"
        )
        return kepek

    racs.keptar_keszit = keptar_helyadattal
    app_mod, allapot, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    try:
        ablak.resize(1000, 680)
        varj(qt_app, lambda: ablak.width() == 1000 and ablak.height() == 680, "1000x680-as ablak")
        zona = ablak.findChild(QObject, "toolbarFilterZone")
        if zona is None:
            raise RuntimeError("a toolbarFilterZone nem található")
        for szelesseg, vart in ((674, False), (675, True)):
            ablak.resize(szelesseg, 680)
            varj(
                qt_app,
                lambda szelesseg=szelesseg, vart=vart: ablak.width() == szelesseg
                and bool(zona.property("visible")) is vart,
                f"a szűrőzóna állapota {szelesseg} px-nél",
            )
            print(f"FILTER_WIDTH {szelesseg} visible={int(bool(zona.property('visible')))}", flush=True)
        ablak.resize(1000, 680)
        varj(qt_app, lambda: ablak.width() == 1000, "visszaállított ablakméret")

        csillag = ablak.findChild(QObject, "starFilterButton")
        geo = ablak.findChild(QObject, "geoFilter")
        hatter = ablak.findChild(QObject, "geoFilterBackground")
        if csillag is None or geo is None or hatter is None:
            raise RuntimeError("a helyadat-szűrő valamelyik eleme nem található")
        kezd = csillag.mapToScene(QPointF(0, 0))
        veg = geo.mapToScene(QPointF(0, 0))
        x, y = round(kezd.x()), round(kezd.y())
        szeles, magas = round(veg.x() + geo.width()) - x, round(csillag.height())
        if szeles != 97 or magas != 20:
            raise RuntimeError(f"váratlan szűrősor-méret: {szeles}x{magas} ({x},{y})")

        varj(qt_app, lambda: geo.property("ctlHasGeo") is True, "helyadatos képek betöltése")

        def mentsd(nev: str, celre: bool) -> None:
            alap_hatter = hatter.property("color") if celre else None
            QTest.mouseMove(ablak, QPoint(10, 300) if not celre else QPoint(round(veg.x() + 11), round(veg.y() + 10)))
            if celre:
                varj(qt_app, lambda: hatter.property("color") != alap_hatter, "letiltott gomb rámutatása")
            kep = racs._var_allando_kepre(qt_app, ablak)
            kep.copy(x, y, szeles, magas).save(str(kimenet / f"{nev}.png"))

        mentsd("kikapcsolt", False)
        allapot.controller.showGeotagged()
        varj(qt_app, lambda: allapot.controller.buttonFilterName == "geo", "geo-szűrő bekapcsolása")
        mentsd("bekapcsolt", False)
        allapot.controller.clearFilter()
        geosor = next(
            i
            for i, foto in enumerate(allapot.controller.photos.photos)
            if foto.name == "kep-0.jpg"
        )
        allapot.controller.clearGeotagRows([geosor])
        varj(qt_app, lambda: geo.property("ctlHasGeo") is False, "geo-szűrő letiltása")
        mentsd("letiltott", False)
        mentsd("letiltott-ramutatva", True)
        print(f"HOVER_BACKGROUND {hatter.property('color')}", flush=True)
        (kimenet / "geometria.txt").write_text(
            f"szuro_sor={x},{y},{szeles}x{magas}\n"
            "szelessegi_hatar=675\n"
            f"geo_gomb={round(veg.x())},{round(veg.y())},{round(geo.width())}x{round(geo.height())}\n",
            encoding="utf-8",
        )
        print((kimenet / "geometria.txt").read_text(encoding="utf-8"), flush=True)
    finally:
        allapot.controller.shutdown()
        allapot.screen_capture_controller.shutdown()
        allapot.edit_controller.cancelPendingPreview()
        allapot.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(allapot, 0)


def main() -> None:
    parser = argparse.ArgumentParser(description="A #974 helyadat-szűrő futó PicasaPy-képmérése")
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    meres(args.picasapy.resolve(), args.munka.resolve(), args.kimenet.resolve())


if __name__ == "__main__":
    try:
        main()
    except BaseException:
        traceback.print_exc(file=sys.stdout)
        sys.stdout.flush()
        os._exit(1)
    print("PicasaPy helyadat-mérés kész", flush=True)
    os._exit(0)
