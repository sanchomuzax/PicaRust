"""A #1020 ablakra húzásának PicasaPy-referenciája.

Magyar főablak 1000x680-ban. Külső húzás eseményei (QDragEnterEvent, QDropEvent) az
ablakra: a keret bal szélének és bal alsó sarkának kivágása húzás közben (`keret.png`,
`keret-sarok.png`), majd nem támogatott fájl ejtése. A `geometria.txt` a kivágások, a réteg
és a buborék helyét írja ablakkoordinátában, és a buborék szövegét.

A buborékról nincs kép: a PicasaPy háttere (`#000000b3`, QML-ben az első bájt az átlátszóság)
teljesen átlátszó, a fehér szöveg a világos felületen nem látszik.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/huzas_1020_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/picasapy-huzas
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path

import athelyezes_kep_picasapy as ath

REPO = Path(__file__).resolve().parents[1]
PONT = (500, 400)
BAL_SZEL = (0, 300, 12, 100)


def _ment(ablak, kimenet: Path, nev: str, hely: tuple[int, int, int, int]) -> str:
    if not ablak.grabWindow().copy(*hely).save(str(kimenet / f"{nev}.png")):
        raise RuntimeError(f"nem menthető: {nev}")
    return f"{nev} {hely[0]} {hely[1]} {hely[2]} {hely[3]}"


def _hely(elem, origo) -> tuple[int, int, int, int]:
    pont = elem.mapToScene(origo)
    return (round(pont.x()), round(pont.y()), round(elem.property("width")),
            round(elem.property("height")))


def meres(picasapy: Path, kimenet: Path, munka: Path) -> None:
    qt_app, _state, ablak, _keptar = ath._indit(picasapy, munka)

    from PySide6.QtCore import QCoreApplication, QMimeData, QObject, QPoint, QPointF, Qt, QUrl
    from PySide6.QtGui import QDragEnterEvent, QDragMoveEvent, QDropEvent

    kimenet.mkdir(parents=True, exist_ok=True)
    jegyzet = munka / "jegyzet.txt"
    jegyzet.write_text("szöveg", encoding="utf-8")
    adat = QMimeData()
    adat.setUrls([QUrl.fromLocalFile(str(jegyzet))])
    gomb, modosito = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
    masolas = Qt.DropAction.CopyAction
    belepes = QDragEnterEvent(QPoint(*PONT), masolas, adat, gomb, modosito)
    QCoreApplication.sendEvent(ablak, belepes)
    QCoreApplication.sendEvent(ablak, QDragMoveEvent(QPoint(*PONT), masolas, adat, gomb, modosito))
    ath._var(qt_app, 20)
    sorok = [_ment(ablak, kimenet, "keret", BAL_SZEL)]
    reteg = ablak.findChild(QObject, "importDropArea")
    x, y, sz, ma = _hely(reteg, QPointF(0, 0))
    sorok.append(f"reteg {x} {y} {sz} {ma}")
    sorok.append(_ment(ablak, kimenet, "keret-sarok", (x, y + ma - 12, 12, 12)))

    QCoreApplication.sendEvent(ablak, QDropEvent(QPointF(*PONT), masolas, adat, gomb, modosito))
    buborek = ablak.findChild(QObject, "dropFeedback")
    for _ in range(100):
        ath._var(qt_app, 5)
        if buborek.property("visible"):
            break
    else:
        raise RuntimeError("a buborék nem jelent meg")
    sorok.append("buborek {} {} {} {}".format(*_hely(buborek, QPointF(0, 0))))
    sorok.append(f"szoveg {buborek.property('message')}")
    sorok.append(f"hatter {buborek.property('color').name(buborek.property('color').NameFormat.HexArgb)}")
    (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    ablak.setProperty("visible", False)
    ath._var(qt_app, 5)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet", type=Path, default=REPO / "referencia" / "picasapy-huzas-1020"
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.kimenet.resolve(), args.munka.resolve())


if __name__ == "__main__":
    main()
