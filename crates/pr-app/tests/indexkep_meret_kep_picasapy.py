"""A #528 Kis és Normál indexképek PicasaPy-oldali offscreen referenciája.

A futó PicasaPy főablakán (`1000x680`, magyar felület, a #389 próbaképtára) a Nézet menü két
méretételére valódi egérrel kattint, és mindkét méretnél menti
- a teljes ablakot csukott menüvel (rács és csúszka): `picasapy-<méret>.png`;
- a teljes ablakot a megnyitott Nézet menüvel (pipa): `picasapy-<méret>-menu.png`;
- a menü, a két tétel és a csúszka helyét, valamint a pipák értékét: `geometria.txt`.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/indexkep_meret_kep_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/indexkep_munka \
        --kimenet crates/pr-app/referencia/picasapy-indexkep-meret
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

TETELEK = {96: "menuViewSmallThumbnails", 144: "menuViewNormalThumbnails"}
# ide megy a mutató a képek előtt, a menükön és a rácson kívül
UTVONALON_KIVUL = (racs.SZELES - 10, 660)


def _varj(qt_app, feltetel, mit: str) -> None:
    hatarido = time.monotonic() + 10.0
    while not feltetel():
        if time.monotonic() > hatarido:
            raise RuntimeError(f"időtúllépés: {mit}")
        qt_app.processEvents()
        time.sleep(0.02)


def _kattint(qt_app, ablak, elem) -> None:
    from PySide6.QtCore import QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    kozep = elem.mapToScene(QPointF(elem.property("width") / 2, elem.property("height") / 2))
    pont = QPoint(round(kozep.x()), round(kozep.y()))
    QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    qt_app.processEvents()


def _nezet_menut_nyit(qt_app, ablak):
    """A Nézet menüt a menüsor címére kattintva nyitja meg, és visszaadja."""
    from PySide6.QtCore import QObject

    menu = ablak.findChild(QObject, "menuView")
    fejlec = next(
        (
            elem
            for elem in ablak.findChildren(QObject)
            if elem.inherits("QQuickMenuBarItem")
            and str(elem.property("text")) in ("&Nézet", "&View")
        ),
        None,
    )
    if menu is None or fejlec is None:
        raise RuntimeError("a Nézet menü vagy a címe nem található")
    _kattint(qt_app, ablak, fejlec)
    _varj(qt_app, lambda: menu.property("opened") is True, "a Nézet menü nem nyílt meg")
    return menu


def _teglalap(elem) -> str:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        f"{round(sarok.x())},{round(sarok.y())},"
        f"{round(elem.property('width'))},{round(elem.property('height'))}"
    )


def _mutatot_elvisz(ablak) -> None:
    from PySide6.QtCore import QPoint
    from PySide6.QtTest import QTest

    QTest.mouseMove(ablak, QPoint(*UTVONALON_KIVUL))


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QObject

    try:
        # a fotómodell a szinkron után nem mindig töltődik be magától (lásd `racs.kepeket_keszit`)
        if state.controller.photos.rowCount() == 0:
            state.controller._reload()
        kepek_db = len(racs.KEPEK)
        _varj(qt_app, lambda: state.controller.photos.rowCount() == kepek_db, "üres a rács")

        sorok: list[str] = []
        for meret, azonosito in TETELEK.items():
            _nezet_menut_nyit(qt_app, ablak)
            tetel = ablak.findChild(QObject, azonosito)
            if tetel is None:
                raise RuntimeError(f"nincs {azonosito} tétel")
            _kattint(qt_app, ablak, tetel)
            _varj(qt_app, lambda: ablak.property("thumbSize") == meret, f"a méret nem {meret}")
            _mutatot_elvisz(ablak)
            kep = racs._var_allando_kepre(qt_app, ablak)
            kep.save(str(kimenet / f"picasapy-{meret}.png"))

            menu = _nezet_menut_nyit(qt_app, ablak)
            _mutatot_elvisz(ablak)
            kep = racs._var_allando_kepre(qt_app, ablak)
            kep.save(str(kimenet / f"picasapy-{meret}-menu.png"))
            elemek = {nev: ablak.findChild(QObject, nev) for nev in TETELEK.values()}
            pipak = " ".join(f"{nev}={elem.property('checked')}" for nev, elem in elemek.items())
            sorok.append(f"meret={meret} {pipak}")
            sorok.append(f"menu_{meret}={_teglalap(menu.property('background'))}")
            for nev, elem in elemek.items():
                sorok.append(f"{nev}_{meret}={_teglalap(elem)}")
            menu.close()
            _varj(qt_app, lambda: menu.property("opened") is not True, "a menü nem zárult be")

            csuszka = ablak.findChild(QObject, "traySizeSlider")
            if csuszka is None:
                raise RuntimeError("a traySizeSlider nem található")
            sorok.append(f"csuszka_{meret}={_teglalap(csuszka)}")
        (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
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
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-indexkep-meret",
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())


if __name__ == "__main__":
    main()
