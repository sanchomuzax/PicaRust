"""A #1001 bal fiók PicasaPy-képei nyitott és zárt fiók mellett.

A referencia a 1000x680-as magyar PicasaPy offscreen futtatásból készül: a néző
nyitott bal fiók mellett (`1000/picasapy-bal-fiok-nyitva.png`), majd a peremgomb
valódi kattintása után zárt fiók mellett (`1000/picasapy-bal-fiok-zarva.png`). A
peremgomb és a szerkesztőpanel helyét a `geometria.txt` rögzíti, a PicaRust
képes próbája a gomb területét és a zárt fiók melletti sávot veti össze ezekkel.

A `--picasapy` a teljes PicasaPy-munkafa legyen, mert a mérő a
`tests/app/conftest.py` segédei is kellenek hozzá.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/bal_fiok_kep_picasapy_1001.py \\
        --picasapy "$HOME/Documents/PicasaPy" \\
        --munka .tmp/picasapy-bal-fiok-1001 \\
        --kimenet crates/pr-app/referencia/picasapy-bal-fiok-1001
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import nezo_enter_584_picasapy as kozos  # noqa: E402


def _hely(elem) -> tuple[float, float, float, float]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return sarok.x(), sarok.y(), elem.width(), elem.height()


def _peremgomb(ablak):
    """A bal fiók peremgombja név szerint (PicasaPy `toggle_left_drawer`)."""
    elem = kozos._elem(ablak, "toggle_left_drawer")
    return elem, _hely(elem)


def _eger_el(qt_app, ablak) -> None:
    from PySide6.QtCore import QPoint
    from PySide6.QtTest import QTest

    QTest.mouseMove(ablak, QPoint(900, 400))
    for _ in range(10):
        qt_app.processEvents()
        time.sleep(0.02)


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    (kimenet / "1000").mkdir(parents=True, exist_ok=True)
    qt_app, probapad, ablak, _c, _lib, _e = kozos._build_qml_app(picasapy, munka)
    try:
        _viewer, panel = kozos._nezo_nyitas_valodi_enter(qt_app, ablak, 0)
        kozos._varj(qt_app, "a szerkesztőpanel látszik", lambda: panel.isVisible())
        kep = kozos._elem(ablak, "viewerImage")
        kozos._varj(
            qt_app,
            "a nagy kép betöltődik",
            lambda: kep.property("progress") == 1.0,
            30.0,
        )
        gomb, gomb_hely = _peremgomb(ablak)
        panel_hely = _hely(panel)
        _eger_el(qt_app, ablak)
        kozos._kepmentes(
            qt_app, ablak, kimenet / "1000" / "picasapy-bal-fiok-nyitva.png"
        )

        # a peremgomb valódi kattintással zárja a fiókot, az átmenet lejár
        from PySide6.QtCore import QPoint, Qt
        from PySide6.QtTest import QTest

        x, y, szel, mag = gomb_hely
        kozep = QPoint(round(x + szel / 2), round(y + mag / 2))
        QTest.mouseClick(
            ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, kozep
        )
        for _ in range(40):
            qt_app.processEvents()
            time.sleep(0.05)
        gomb_zarva, gomb_hely_zarva = _peremgomb(ablak)
        if gomb_hely_zarva[0] > 10:
            raise RuntimeError(
                "a peremgomb kattintása nem zárta a fiókot: %r" % (gomb_hely_zarva,)
            )
        _ = gomb_zarva
        panel_hely_zarva = _hely(panel)
        _eger_el(qt_app, ablak)
        kozos._kepmentes(
            qt_app, ablak, kimenet / "1000" / "picasapy-bal-fiok-zarva.png"
        )

        sorok = [
            "gomb-nyitva %.1f,%.1f,%.1fx%.1f" % gomb_hely,
            "panel-nyitva %.1f,%.1f,%.1fx%.1f" % panel_hely,
            "gomb-zarva %.1f,%.1f,%.1fx%.1f" % gomb_hely_zarva,
            "panel-zarva %.1f,%.1f,%.1fx%.1f" % panel_hely_zarva,
        ]
        (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        for sor in sorok:
            print(sor, flush=True)
    finally:
        try:
            next(probapad)
        except StopIteration:
            pass


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(
            os.environ.get("PICASAPY_ROOT") or Path.home() / "Documents" / "PicasaPy"
        ),
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-bal-fiok-1001",
    )
    args = parser.parse_args()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
