"""A #966 gumikeret és rámutatási keret PicasaPy-referenciaképei.

Magyar főablak 1000x680-ban, a rácsmérő szintetikus képtárán. Valódi
egéreseményekkel: rámutatás az első bélyegképre (a kártya bal keretének
9x130-as kivágása a környezetével, `ramutatasi-keret.png`), majd gumikeret húzása az
üres cellák fölött (a sáv 280x100-as kivágása, `gumikeret.png`).
A `geometria.txt` a kivágások helyét írja ablakkoordinátában.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/gumikeret_kep_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/picasapy-gumikeret
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path

import athelyezes_kep_picasapy as ath

REPO = Path(__file__).resolve().parents[1]
# az első bélyegkép közepe és a gumikeret két sarka az üres cellák fölött
KEP_PONT = (320, 250)
KERET = (660, 420, 940, 520)


def _bejar(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from _bejar(gyerek)


def meres(picasapy: Path, kimenet: Path, munka: Path) -> None:
    qt_app, _state, ablak, _keptar = ath._indit(picasapy, munka)

    from PySide6.QtCore import QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    kimenet.mkdir(parents=True, exist_ok=True)
    sorok: list[str] = []

    # rámutatás az első bélyegképre, a kártya bal kerete
    QTest.mouseMove(ablak, QPoint(*KEP_PONT))
    ath._var(qt_app, 40)
    keretek = []
    for _ in range(100):
        keretek = [
            e
            for e in _bejar(ablak.contentItem())
            if e.objectName() == "thumbFrame" and e.isVisible() and e.width() > 100
        ]
        if keretek:
            break
        ath._var(qt_app, 10)
    if not keretek:
        raise RuntimeError("nincs látható bélyegkép-keret")
    keret = min(
        keretek,
        key=lambda e: abs(e.mapToScene(QPointF(0, 0)).x() - 286)
        + abs(e.mapToScene(QPointF(0, 0)).y() - 229),
    )
    pont = keret.mapToScene(QPointF(0, 0))
    x, y = round(pont.x()), round(pont.y())
    if not ablak.grabWindow().copy(x - 4, y - 6, 9, 130).save(
        str(kimenet / "ramutatasi-keret.png")
    ):
        raise RuntimeError("nem menthető: ramutatasi-keret")
    sorok.append(f"ramutatasi-keret {x - 4} {y - 6} 9 130")

    # gumikeret az üres cellák fölött, felengedés előtt
    x1, y1, x2, y2 = KERET
    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier,
                     QPoint(x1, y1))
    QTest.mouseMove(ablak, QPoint(x2, y2))
    ath._var(qt_app, 40)
    if not ablak.grabWindow().copy(x1, y1, x2 - x1, y2 - y1).save(
        str(kimenet / "gumikeret.png")
    ):
        raise RuntimeError("nem menthető: gumikeret")
    sorok.append(f"gumikeret {x1} {y1} {x2 - x1} {y2 - y1}")
    QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton,
                       Qt.KeyboardModifier.NoModifier, QPoint(x2, y2))
    (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    ablak.setProperty("visible", False)
    ath._var(qt_app, 5)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet", type=Path, default=REPO / "referencia" / "picasapy-gumikeret"
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.kimenet.resolve(), args.munka.resolve())


if __name__ == "__main__":
    main()
