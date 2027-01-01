"""A #1261 mappasor-súgójának PicasaPy-képe.

A referencia a 1000x680-as magyar PicasaPy offscreen futtatásból készül
(`Open Sans`): a lapos mappalista első mappasora fölé áll az egér valódi
mozgással, a 600 ms-os várakozás után megjelenő buborék (`picasaToolTip`)
téglalapja kerül a `sugo.png` képbe, a helyét a `geometria.txt`
rögzíti. A buborék szövege a mappa elérési útja, ezért a `--munka` útja
kötött: a Rust-képpróba ugyanezt a szöveget rajzolja, és a teljes buborékot méri.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/mappa_sugo_kep_picasapy_1261.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka /tmp/meres-1261 \\
        --kimenet crates/pr-app/referencia/picasapy-mappa-sugo-1261
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import megnyitas_ezzel_kep_picasapy as alap
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

_ELTARTOTT: list = []


def _varj(qt_app, feltetel, nev: str, timeout: float = 15.0):
    hatarido = time.monotonic() + timeout
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        ertek = feltetel()
        if ertek:
            return ertek
        time.sleep(0.02)
    raise RuntimeError(f"időtúllépés: {nev}")


def main(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    _app_mod, state, qt_app, elso = talca._alkalmazas_felepit(picasapy, munka)
    _ELTARTOTT.append(elso)
    from PySide6.QtCore import QPoint, QPointF
    from PySide6.QtTest import QTest

    def ablakot():
        ablak = state.engine.rootObjects()[0]
        _ELTARTOTT.append(ablak)
        return ablak

    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
    for _ in range(40):
        qt_app.processEvents()
        time.sleep(0.02)

    # a lapos lista első mappasora: a sor egérterülete a bal hasábban
    sorok = [
        elem
        for elem in alap.bejar(ablakot())
        if elem.objectName() == "folderRowMouse"
        and elem.width() > 100
        and elem.mapToScene(QPointF(0, 0)).x() < 240
    ]
    if not sorok:
        raise RuntimeError("nincs mappasor a bal hasábban")
    sor = min(sorok, key=lambda elem: elem.mapToScene(QPointF(0, 0)).y())
    _ELTARTOTT.append(sor)
    sarok = sor.mapToScene(QPointF(0, 0))
    pont = QPoint(round(sarok.x() + 60), round(sarok.y() + sor.height() / 2))
    QTest.mouseMove(ablakot(), pont)
    # a súgó késleltetése 600 ms, utána a buborék állandósul
    for _ in range(60):
        qt_app.processEvents()
        time.sleep(0.02)

    # a buborék Popup, ezért csak a megjelenített elemek fájában található meg
    def felirat():
        verem = [ablakot().contentItem()]
        while verem:
            elem = verem.pop()
            if elem.objectName() == "picasaToolTipText" and elem.isVisible():
                return elem
            verem.extend(elem.childItems())
        return None

    szoveg_elem = _varj(qt_app, felirat, "súgó buborék")
    sugo = szoveg_elem
    while sugo.parentItem() is not None and "PopupItem" not in sugo.metaObject().className():
        sugo = sugo.parentItem()
    hely = sugo.mapToScene(QPointF(0, 0))
    x, y = round(hely.x()), round(hely.y())
    w, h = round(sugo.width()), round(sugo.height())
    kep = racs._var_allando_kepre(qt_app, ablakot())
    if not kep.copy(x, y, w, h).save(str(kimenet / "sugo.png")):
        raise RuntimeError("nem menthető: sugo.png")
    geo = [
        f"sugo.png {x},{y},{w}x{h}",
        f"sor {round(sarok.x())},{round(sarok.y())},"
        f"{round(sor.width())}x{round(sor.height())}",
    ]
    (kimenet / "geometria.txt").write_text("\n".join(geo) + "\n", encoding="utf-8")
    print("\n".join(geo), flush=True)


if __name__ == "__main__":
    alap_ut = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(
            os.environ.get("PICASAPY_ROOT")
            or Path.home() / ".local/share/picarust-merce/picasapy"
        ),
    )
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=alap_ut / "referencia" / "picasapy-mappa-sugo-1261",
    )
    args = parser.parse_args()
    main(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    sys.stdout.flush()
    os._exit(0)
