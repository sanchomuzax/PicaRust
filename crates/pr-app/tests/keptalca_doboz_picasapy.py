"""A #967 képtálca-dobozának PicasaPy-oldali offscreen mérője.

Öt állapotot ment a teljes, 1000x680-as ablakról (magyar felülettel): üres tálca, három kijelölt
kép, egy megtartott kép, nyitott „Albumhoz adás” menü, ürítés-kérdés. A `helyek.txt` a doboz, a gombok, a menü és a párbeszéd
helyét adja ablakkoordinátában.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/keptalca_doboz_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/talca_munka \
        --kimenet crates/pr-app/referencia/picasapy-keptalca-967
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

GOMBOK = ("trayScratchBack", "trayHoldButton", "trayClearButton", "trayAddToButton")


def _var(qt_app) -> None:
    for _ in range(15):
        qt_app.processEvents()
        time.sleep(0.02)


def _hely(ablak, nev: str) -> str:
    from PySide6.QtCore import QObject, QPointF

    elem = ablak.findChild(QObject, nev)
    if elem is None:
        raise RuntimeError(f"a {nev} nem talalhato")
    sarok = elem.mapToScene(QPointF(0, 0))
    return f"{nev}={sarok.x():.0f},{sarok.y():.0f},{elem.property('width'):.0f}x{elem.property('height'):.0f}"


def _kattint(qt_app, ablak, nev: str) -> None:
    from PySide6.QtCore import QObject, QPointF, Qt
    from PySide6.QtTest import QTest

    elem = ablak.findChild(QObject, nev)
    if elem is None:
        raise RuntimeError(f"a {nev} nem talalhato")
    kozep = elem.mapToScene(QPointF(elem.property("width") / 2, elem.property("height") / 2))
    QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, kozep.toPoint())
    _var(qt_app)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    def ment(nev: str) -> None:
        racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / f"{nev}.png"))

    def kijelol(sorok: list[int]) -> None:
        ablak.setProperty("selectedIndexes", sorok)
        _var(qt_app)

    try:
        # a rács a szinkron után is üres maradhat (racs_kep_picasapy.py ugyanígy tölti újra)
        if state.controller.photos.rowCount() == 0:
            state.controller._reload()
            _var(qt_app)
        if state.controller.photos.rowCount() < 3:
            raise RuntimeError("a racs nem toltodott be")
        sorok = [_hely(ablak, nev) for nev in GOMBOK]
        ment("ures")
        kijelol([0, 1, 2])
        ment("harom")
        _kattint(qt_app, ablak, "trayAddToButton")
        from PySide6.QtCore import QObject, QPointF

        menu = ablak.findChild(QObject, "trayAddToMenu")
        _var(qt_app)
        for nev, elem in (
            ("menu_hatter", menu.property("background")),
            ("menu_tartalom", menu.property("contentItem")),
        ):
            sarok = elem.mapToScene(QPointF(0, 0))
            sorok.append(
                f"{nev}={sarok.x():.0f},{sarok.y():.0f},"
                f"{elem.property('width'):.0f}x{elem.property('height'):.0f}"
            )
        ment("menu")
        menu.close()
        _var(qt_app)
        _kattint(qt_app, ablak, "trayClearButton")
        parbeszed = ablak.findChild(QObject, "trayClearConfirmDialog")
        for nev, elem in (
            ("urites_hatter", parbeszed.property("background")),
            ("urites_igen", ablak.findChild(QObject, "trayClearConfirmYesButton")),
            ("urites_megse", ablak.findChild(QObject, "trayClearConfirmNoButton")),
        ):
            sarok = elem.mapToScene(QPointF(0, 0))
            sorok.append(
                f"{nev}={sarok.x():.0f},{sarok.y():.0f},"
                f"{elem.property('width'):.0f}x{elem.property('height'):.0f}"
            )
        ment("urites")
        parbeszed.close()
        _var(qt_app)
        kijelol([0])
        _kattint(qt_app, ablak, "trayHoldButton")
        kijelol([])
        ment("tartott")
        (kimenet / "helyek.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--picasapy", type=Path, required=True)
    ertelmezo.add_argument("--munka", type=Path, required=True)
    ertelmezo.add_argument("--kimenet", type=Path, required=True)
    args = ertelmezo.parse_args()
    meres(args.picasapy.resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    sys.exit(main())
