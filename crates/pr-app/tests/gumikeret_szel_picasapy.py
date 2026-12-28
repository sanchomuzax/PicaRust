"""A gumikeret széli görgetésének és Escape-jének mérése a futó PicasaPy-n (#1039).

Hatvan kép egy mappában, 1000x680-as főablak. A húzás az első sor alatti üres sávból
indul, az egér a rács alsó (majd a felső) szélén és azon túl áll két másodpercig. Kiírja a
görgetés helyét és a kijelölt képek számát, majd az Escape előtti és utáni állapotot.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/gumikeret_szel_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/gumikeret_szel --kimenet meres.txt
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

KEZDO = (276, 300)
KOZEPEN = (700, 420)
#: a rács alja 562, a teteje 77 képpont; az állapotsor a rács alatt van
ALLASOK = (("also-szel", (700, 555)), ("rács-alatt", (700, 582)), ("felso-szel", (700, 82)))


def keptar_keszit(gyoker: Path, _picasapy: Path) -> None:
    from PIL import Image

    mappa = gyoker / "kepek"
    mappa.mkdir(parents=True, exist_ok=True)
    for sorszam in range(60):
        ut = mappa / f"kep-{sorszam:02}.png"
        Image.new("RGB", (640, 480), (40, 90, 160)).save(ut)
        os.utime(ut, (racs.ALAP_IDO, racs.ALAP_IDO))


def _elemek(gyoker):
    yield gyoker
    for gyerek in gyoker.childItems():
        yield from _elemek(gyerek)


def meres(picasapy: Path, munka: Path) -> list[str]:
    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    sorok: list[str] = []
    try:
        from PySide6.QtCore import QPoint, Qt
        from PySide6.QtTest import QTest

        if state.controller.photos.rowCount() == 0:
            state.controller._reload()
        ablak.requestActivate()
        racs._var_allando_kepre(qt_app, ablak)
        gorgetok = [
            e
            for e in _elemek(ablak.contentItem())
            if e.isVisible() and e.property("contentY") is not None and e.width() > 500
        ]
        for e in gorgetok:
            sorok.append(f"gorgeto {e.objectName()} {e.width():.0f}x{e.height():.0f}")

        def jar(mp: float) -> None:
            veg = time.monotonic() + mp
            while time.monotonic() < veg:
                qt_app.processEvents()
                time.sleep(0.01)

        def allapot(nev: str) -> None:
            helyek = ",".join(f"{e.property('contentY'):.0f}" for e in gorgetok)
            ertek = ablak.property("selectedIndexes")
            ertek = ertek.toVariant() if hasattr(ertek, "toVariant") else ertek
            kijelolt = -1 if ertek is None else len(ertek)
            kereses = state.controller.property("searchQuery")
            sorok.append(f"{nev}: gorgetes={helyek} kijelolt={kijelolt} kereses={kereses!r}")
            ablak.grabWindow().save(str(munka / f"{nev}.png"))

        bal, nincs = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
        allapot("nyugalom")
        QTest.mousePress(ablak, bal, nincs, QPoint(*KEZDO))
        for hely in ((300, 320), (500, 380), KOZEPEN):
            QTest.mouseMove(ablak, QPoint(*hely))
            jar(0.05)
        allapot("huzas")
        for nev, hely in ALLASOK:
            QTest.mouseMove(ablak, QPoint(*hely))
            jar(2.0)
            allapot(nev)
        QTest.mouseMove(ablak, QPoint(*KOZEPEN))
        jar(0.1)
        allapot("escape-elott")
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        jar(0.3)
        allapot("escape-utan")
        QTest.mouseMove(ablak, QPoint(KOZEPEN[0] + 20, KOZEPEN[1] + 10))
        jar(0.3)
        allapot("escape-utani-mozgas")
        QTest.mouseRelease(ablak, bal, nincs, QPoint(KOZEPEN[0] + 20, KOZEPEN[1] + 10))
        jar(0.3)
        allapot("felengedes")
        # ugyanez úgy, hogy a rácsé a billentyűfókusz: előbb kattintás egy képre
        QTest.mouseClick(ablak, bal, nincs, QPoint(900, 310))
        jar(0.6)
        allapot("fokusz")
        QTest.mousePress(ablak, bal, nincs, QPoint(*KEZDO))
        for hely in ((300, 320), (500, 380), KOZEPEN):
            QTest.mouseMove(ablak, QPoint(*hely))
            jar(0.05)
        allapot("fokusz-huzas")
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        jar(0.3)
        allapot("fokusz-escape")
        QTest.mouseMove(ablak, QPoint(KOZEPEN[0] + 20, KOZEPEN[1] + 10))
        jar(0.3)
        allapot("fokusz-escape-utani-mozgas")
        QTest.mouseRelease(ablak, bal, nincs, QPoint(KOZEPEN[0] + 20, KOZEPEN[1] + 10))
        jar(0.3)
        allapot("fokusz-felengedes")
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        jar(0.3)
        allapot("felengedes-utani-escape")
        # aktív keresés mellett: a keresőmezőbe írt szó után húzás és Escape
        QTest.mouseClick(ablak, bal, nincs, QPoint(780, 48))
        for betu in "kep":
            QTest.keyClick(ablak, betu)
        jar(2.0)
        QTest.keyClick(ablak, Qt.Key.Key_Escape)  # a nyitott javaslatlistát zárja, a keresés él
        jar(0.3)
        QTest.mouseClick(ablak, bal, nincs, QPoint(900, 380))
        jar(0.6)
        allapot("kereses")
        QTest.mousePress(ablak, bal, nincs, QPoint(*KEZDO))
        for hely in ((300, 320), (500, 380), KOZEPEN):
            QTest.mouseMove(ablak, QPoint(*hely))
            jar(0.05)
        allapot("kereses-huzas")
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        jar(0.5)
        allapot("kereses-escape")
        QTest.mouseMove(ablak, QPoint(KOZEPEN[0] + 20, KOZEPEN[1] + 10))
        jar(0.3)
        allapot("kereses-escape-utani-mozgas")
        QTest.mouseRelease(ablak, bal, nincs, QPoint(KOZEPEN[0] + 20, KOZEPEN[1] + 10))
        jar(0.3)
        allapot("kereses-felengedes")
        return sorok
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    sorok = meres(args.picasapy.expanduser().resolve(), args.munka.resolve())
    args.kimenet.write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))


if __name__ == "__main__":
    main()
