"""A rács nagyítójának PicasaPy-képei (#1015).

Magyar főablak 1000x680-ban (`Open Sans`), a rácsmérő szintetikus képtárán, a második
fotó helyén 300x200-as kockamintával, hogy a lencse 1:1-es kivágata mérhető legyen. A kapcsolót
valódi kattintás, a lencsét valódi lenyomás és húzás hozza elő. Kimenet:
`1000/picasapy-ki.png`, `1000/picasapy-be.png`, `1000/picasapy-lencse.png`, és a
`geometria.txt` az elemek helyével.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/racs_nagyito_kep_picasapy_1015.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-racs-nagyito-1015
"""

from __future__ import annotations

import argparse
import os
import shutil
import signal
import sys
from pathlib import Path

signal.alarm(120)
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import athelyezes_kep_picasapy as ath  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402

ELEMEK = ("trayLoupeButton", "trayLoupeIcon", "feedLoupeRing", "feedLoupeImage")
KEP_MERET = (300, 200)


def minta(x: int, y: int) -> tuple[int, int, int]:
    """Nem ismétlődő kockaminta: két képpontos elcsúszás is a határ fölé viszi az eltérést."""
    ox, oy = x // 13, y // 11
    return (ox * 37 + oy * 91) % 256, (ox * 101 + oy * 53) % 256, (ox * 67 + oy * 29) % 256


def _mintakeptar(gyoker: Path, picasapy: Path, *args, **kwargs):
    from PIL import Image

    eredmeny = _eredeti(gyoker, picasapy, *args, **kwargs)
    szel, mag = KEP_MERET
    kep = Image.new("RGB", KEP_MERET)
    kep.putdata([minta(x, y) for y in range(mag) for x in range(szel)])
    kep.save(gyoker / eredmeny[1][0], quality=98, subsampling=0)
    return eredmeny


_eredeti = racs.keptar_keszit


def _lathato_elemek(ablak, nev: str) -> list:
    """A rács elemei csak a látható fában érhetők el, a QObject-szülőkön át nem."""
    talalat, sor = [], [ablak.contentItem()]
    while sor:
        elem = sor.pop()
        if elem.isVisible():
            sor.extend(elem.childItems())
            if elem.objectName() == nev:
                talalat.append(elem)
    return talalat


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    racs.keptar_keszit = _mintakeptar
    qt_app, state, ablak, keptar = ath._indit(picasapy, munka)
    state.controller.selectFolder(str(keptar / "2024-nyar"))
    ath._var(qt_app, 100)

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt, QUrl
    from PySide6.QtTest import QTest

    ki = kimenet / "1000"
    ki.mkdir(parents=True, exist_ok=True)
    geometria: list[str] = []

    def helyek(allapot: str) -> None:
        for nev in ELEMEK:
            for elem in _lathato_elemek(ablak, nev):
                p = elem.mapToScene(QPointF(0, 0))
                geometria.append(
                    f"{allapot} {nev} {p.x():.1f},{p.y():.1f},{elem.width():.1f}x{elem.height():.1f}"
                )

    def ment(nev: str) -> None:
        ath._var(qt_app, 40)
        helyek(nev)
        ablak.grabWindow().save(str(ki / f"picasapy-{nev}.png"))

    QTest.mouseMove(ablak, QPoint(5, 400))
    ment("ki")
    gomb = ablak.findChild(QObject, "trayLoupeButton")
    p = gomb.mapToScene(QPointF(12, 9))
    QTest.mouseClick(
        ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(round(p.x()), round(p.y()))
    )
    if not gomb.property("aktiv"):
        raise RuntimeError("a kattintás nem kapcsolta be a nagyítót")
    QTest.mouseMove(ablak, QPoint(5, 400))
    ment("be")
    # a második cella közepe: a kivágat közepe a kép közepe
    terulet = min(
        _lathato_elemek(ablak, "feedLoupeArea"),
        key=lambda elem: elem.mapToScene(QPointF(0, 0)).y(),
    )
    csoport = terulet
    while csoport is not None and csoport.property("cellWidth") is None:
        csoport = csoport.parentItem()
    cella = csoport.property("cellWidth"), csoport.property("cellHeight")
    sarok = terulet.mapToScene(QPointF(0, 0))
    y = round(sarok.y() + cella[1] / 2)
    honnan = QPoint(round(sarok.x() + cella[0] / 2), y)
    hova = QPoint(round(sarok.x() + cella[0] * 1.5), y)
    geometria.append(f"cella {cella[0]:.1f}x{cella[1]:.1f} kurzor {hova.x()},{hova.y()}")
    QTest.mouseMove(ablak, honnan)
    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, honnan)
    ath._var(qt_app, 5)
    QTest.mouseMove(ablak, hova)
    # A PicasaPy modelljének `itemAt` sorában nincs `fileUrl`, ezért a futó programban a lencse
    # üres marad. A címet itt a mérő adja meg; a kivágás és a rajzolás a PicasaPy saját eleme.
    kep = _lathato_elemek(ablak, "feedLoupeImage")[0]
    kep.setProperty("source", QUrl.fromLocalFile(str(keptar / "2024-nyar" / "kep-1.jpg")))
    ath._var(qt_app, 40)
    if kep.property("progress") != 1.0:
        raise RuntimeError("a lencse képe nem töltődött be")
    ment("lencse")
    (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    print("\n".join(geometria), flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-racs-nagyito-1015",
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
