"""A #1000 összegző hibaablakának PicasaPy-képe.

A referencia a 1000x680-as magyar PicasaPy offscreen futtatásból készül (`Open Sans`):
három kijelölt fájlból kettő hiányzik, egy valódi, a Fájl menü megnyitása
(`openPhotosInDefaultEditor`) ezért a „A fájlművelet nem sikerült” cím alatt a
2/3 összegző üzenetet mutatja. A valódi fájl megnyitása helyettesített:
program nem indul, a hiányzó fájl a helyettesített megnyitásnál is hibának számít. A mentett
kép az ablak lapjának kivágása (`osszegzo-hiba.png`), a helyét a `geometria.txt`
rögzíti. A PicaRust oldali párja az `az_osszegzo_hibaablak_kepe_egyezik_a_picasapyval`
próba, amely ebből a képből méri a FELULETHUSEG sort.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/osszegzo_hibaablak_kep_picasapy_1000.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-osszegzo-hibaablak-1000 \\
        --kimenet crates/pr-app/referencia/picasapy-osszegzo-hibaablak-1000
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import megnyitas_ezzel_kep_picasapy as alap
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

# a PySide az ablakburkolót törölheti, ezért minden használt ablak életben marad
_ELTARTOTT: list = []
VART_SZOVEG = "2/3"


def _varj(qt_app, feltetel, nev: str, timeout: float = 15.0):
    hatarido = time.monotonic() + timeout
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        ertek = feltetel()
        if ertek:
            return ertek
        time.sleep(0.02)
    raise RuntimeError(f"időtúllépés: {nev}")


def _helyettesitett_megnyitas() -> None:
    """Program nem indul: a valódi fájl megnyitása siker, a hiányzó fájlé hiba."""

    def popen(argv, **_kapcsolok):
        for elem in argv:
            ut = Path(str(elem))
            if ut.suffix.lower() in (".jpg", ".jpeg", ".png") and not ut.is_file():
                raise FileNotFoundError(str(ut))
        return None

    subprocess.Popen = popen  # type: ignore[misc]
    try:
        from picasapy.fileops import open_with

        open_with._popen = popen
    except Exception:
        pass
    try:
        from PySide6.QtGui import QDesktopServices

        def open_url(url) -> bool:
            ut = Path(url.toLocalFile())
            return ut.is_file()

        QDesktopServices.openUrl = staticmethod(open_url)  # type: ignore[misc]
        # a vezérlő a függvényt a betöltésekor a saját nevére köti
        from picasapy.app import fileops_controller

        fileops_controller._open_url = open_url
    except Exception:
        pass


def main(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    _app_mod, state, qt_app, elso = talca._alkalmazas_felepit(picasapy, munka)
    _ELTARTOTT.append(elso)
    from PySide6.QtCore import QPoint, QPointF
    from PySide6.QtQml import QQmlExpression, qmlContext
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

    keptar = munka / "keptar"
    valodi = sorted(keptar.rglob("*.jpg"))
    if not valodi:
        raise RuntimeError(f"nincs valódi kép a képtárban: {keptar}")
    utak = [str(munka / "hianyzo-1.jpg"), str(valodi[0]), str(munka / "hianyzo-2.jpg")]
    for ut in (utak[0], utak[2]):
        if Path(ut).exists():
            raise RuntimeError(f"a hiányzó fájl mégis létezik: {ut}")

    _helyettesitett_megnyitas()
    kifejezes = QQmlExpression(
        qmlContext(ablakot()),
        ablakot(),
        f"fileOpsController.openPhotosInDefaultEditor({json.dumps(utak)})",
    )
    kifejezes.evaluate()
    if kifejezes.hasError():
        raise RuntimeError(kifejezes.error().toString())

    parbeszed = _varj(
        qt_app, lambda: alap.keresd(ablakot(), "fileOpsErrorDialog"), "hibaablak"
    )
    _ELTARTOTT.append(parbeszed)
    _varj(qt_app, lambda: parbeszed.property("opened"), "a hibaablak megnyílása")

    szovegek = [
        str(elem.property("text"))
        for elem in alap.bejar(ablakot())
        if isinstance(elem.property("text"), str) and elem.property("text")
    ]
    if not any(VART_SZOVEG in szoveg for szoveg in szovegek):
        raise RuntimeError(f"nincs {VART_SZOVEG} üzenet, a szövegek: {szovegek!r}")

    # az egér ne álljon a gomb fölött a képen
    QTest.mouseMove(ablakot(), QPoint(900, 400))
    for _ in range(10):
        qt_app.processEvents()
        time.sleep(0.02)

    panel = parbeszed.property("background")
    win = panel.window()
    _ELTARTOTT.append(win)
    sarok = panel.mapToScene(QPointF(0, 0))
    x, y = round(sarok.x()), round(sarok.y())
    w, h = round(panel.width()), round(panel.height())
    kep = racs._var_allando_kepre(qt_app, win)
    if not kep.copy(x, y, w, h).save(str(kimenet / "osszegzo-hiba.png")):
        raise RuntimeError("nem menthető: osszegzo-hiba.png")
    geometria = [f"osszegzo-hiba.png {x},{y},{w}x{h}"]
    geometria += [f"szoveg {szoveg!r}" for szoveg in szovegek if VART_SZOVEG in szoveg]
    (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    print("\n".join(geometria), flush=True)
    print(f"HIBAABLAK_IMAGE osszegzo-hiba.png {w}x{h} at ({x},{y})", flush=True)


if __name__ == "__main__":
    alap_ut = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(
            os.environ.get("PICASAPY_ROOT") or Path.home() / ".local/share/picarust-merce/picasapy"
        ),
    )
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=alap_ut / "referencia" / "picasapy-osszegzo-hibaablak-1000",
    )
    args = parser.parse_args()
    main(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    sys.stdout.flush()
    os._exit(0)
