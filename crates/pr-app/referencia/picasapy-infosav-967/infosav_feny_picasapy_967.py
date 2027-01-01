"""A #967 infósáv fény sávja, PicasaPy-oldali offscreen mérés.

A teljes, 1000x680-as ablak magyar felületén az infósáv (`trayInfoBar`) fény sávját
(`busySweep`) rögzített helyzetben menti: a sáv látható, az animátora áll, a bal széle
x = 400 (a hullám fele: -200 + 0,5 * 1200), a felirat üres. A mentett kép az infósáv
1000x14-es kivágása (`infosav-feny.png`), a helyét a `geometria.txt` rögzíti. A
PicaRust oldali képpróba ugyanezt a helyzetet állítja be (`hatter-hullam = 0,5`).

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/referencia/picasapy-infosav-967/infosav_feny_picasapy_967.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-infosav-967 \\
        --kimenet crates/pr-app/referencia/picasapy-infosav-967
"""

from __future__ import annotations

import argparse
import os
import signal
import sys
import time
from pathlib import Path

signal.alarm(300)

# a segédek a tests mappában vannak, a szkript a referencia mellett él (#967)
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

# a PySide az ablakburkolót törölheti, ezért minden használt ablak életben marad
_ELTARTOTT: list = []
# a rögzített helyzet: a fény sáv bal széle, a hullám felénél
FENY_X = 400


def _var(qt_app) -> None:
    for _ in range(15):
        qt_app.processEvents()
        time.sleep(0.02)


def _elem(ablak, nev: str):
    from PySide6.QtCore import QObject

    elem = ablak.findChild(QObject, nev)
    if elem is None:
        raise RuntimeError(f"a {nev} nem található")
    _ELTARTOTT.append(elem)
    return elem


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    _ELTARTOTT.append(ablak)
    try:
        if state.controller.photos.rowCount() == 0:
            state.controller._reload()
            _var(qt_app)
        sav = _elem(ablak, "trayInfoBar")
        feny = _elem(ablak, "busySweep")
        felirat = _elem(ablak, "trayInfoText")
        # valódi munka a közös nyilvántartásban: a látható kötés ezt olvassa, a
        # visible kézi állítása önmagában üres képet adna (#967)
        from picasapy.app.busy_registry import get_app_busy_registry

        jegy = get_app_busy_registry().begin("")
        _ELTARTOTT.append(jegy)
        for _ in range(40):
            _var(qt_app)
            if feny.property("visible"):
                break
        if not feny.property("visible"):
            raise RuntimeError("a fény sáv nem jelent meg valódi munkára")
        # rögzített helyzet: az animátor áll, a fény sáv a helyén marad
        animatorok = [
            gyermek
            for gyermek in feny.children()
            if "Animator" in gyermek.metaObject().className()
        ]
        if not animatorok:
            raise RuntimeError("a fény sáv animátora nem található")
        for animator in animatorok:
            animator.setProperty("running", False)
        feny.setProperty("x", FENY_X)
        _var(qt_app)
        _var(qt_app)
        # a felirat elrejtve: a szövegkötése a képkészítés alatt visszaírná a
        # kijelölés szövegét, a Rust oldalon üres felirattal mérünk (#967)
        felirat.setProperty("visible", False)
        _var(qt_app)
        if felirat.property("visible"):
            raise RuntimeError("az infósáv felirata nem rejthető el")
        if round(feny.property("x")) != FENY_X or not feny.property("visible"):
            raise RuntimeError("a fény sáv helyzete nem a mért")
        if any(animator.property("running") for animator in animatorok):
            raise RuntimeError("a fény sáv animátora nem állt meg")

        from PySide6.QtCore import QPointF

        sarok = sav.mapToScene(QPointF(0, 0))
        x, y = round(sarok.x()), round(sarok.y())
        szel, mag = round(sav.width()), round(sav.height())
        kep = racs._var_allando_kepre(qt_app, ablak)
        kivagott = kep.copy(x, y, szel, mag)
        # a kép közepén a fény sáv világosabb a háttérnél, különben
        # a referencia üres és a képpróba semmit nem mérne (#967)
        kozepe = kivagott.pixelColor(FENY_X + 100, mag // 2).red()
        hattere = kivagott.pixelColor(10, mag // 2).red()
        if kozepe - hattere < 30:
            raise RuntimeError(f"a fény sáv nem látszik a képen: {kozepe} és {hattere}")
        if not kivagott.save(str(kimenet / "infosav-feny.png")):
            raise RuntimeError("nem menthető: infosav-feny.png")
        geometria = [
            f"infosav-feny.png {x},{y},{szel}x{mag}",
            f"busySweep x={feny.property('x'):.0f} width={feny.property('width'):.0f}",
        ]
        (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
        print("\n".join(geometria))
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
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    sys.exit(main())
