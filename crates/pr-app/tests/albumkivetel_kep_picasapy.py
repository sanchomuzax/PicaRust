"""A #990 „Eltávolítás az albumból” megerősítő ablakának PicasaPy-referenciaképe.

Magyar főablak 1000x680-ban, a rácsmérő szintetikus képtárán. A PicasaPy
`removeFromAlbumDialog` példánya nyílik meg egy, majd három kijelölt képpel
(`albumkivetel.png`, `albumkivetel-tobb.png`); a kép a teljes ablak, a
`geometria.txt` a párbeszéd és elemei helyét írja
(`név x y szélesség magasság`, ablakkoordinátában).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/albumkivetel_kep_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/picasapy-albumkivetel
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path

import athelyezes_kep_picasapy as ath

REPO = Path(__file__).resolve().parents[1]
ELEMEK = (
    "removeFromAlbumMessageLabel",
    "removeFromAlbumRememberCheck",
    "removeFromAlbumYesButton",
    "removeFromAlbumNoButton",
    "removeFromAlbumCancelButton",
)


def meres(picasapy: Path, kimenet: Path, munka: Path) -> None:
    qt_app, _state, ablak, _keptar = ath._indit(picasapy, munka)

    from PySide6.QtCore import QMetaObject, QObject, QPoint
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    def kifejezes(targy, szoveg: str):
        e = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = e.evaluate()
        if e.hasError():
            raise RuntimeError(e.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def keres(nev: str) -> QObject:
        targy = ablak.findChild(QObject, nev)
        if targy is None:
            raise RuntimeError(f"nincs ilyen elem: {nev}")
        return targy

    def felvetel(nev: str) -> None:
        """A megnyílt ablak képe és geometriája `nev` néven."""
        ath._var(qt_app, 60)
        if not parbeszed.property("opened"):
            raise RuntimeError(f"a megerősítő ablak nem nyílt meg: {nev}")
        # a rámutatás ne jelenjen meg a képen: az egér a bal alsó sarokba kerül
        QTest.mouseMove(ablak, QPoint(5, 675))
        ath._var(qt_app, 40)
        sarok = " ".join(
            str(round(kifejezes(parbeszed, f"background.mapToItem(null, 0, 0).{t}")))
            for t in ("x", "y")
        )
        sorok.append(
            f"{nev} {sarok} {round(parbeszed.property('width'))} "
            f"{round(parbeszed.property('height'))}"
        )
        for elem_nev in ELEMEK:
            elem = keres(elem_nev)
            x = kifejezes(elem, "mapToItem(null, 0, 0).x")
            y = kifejezes(elem, "mapToItem(null, 0, 0).y")
            sorok.append(
                f"{nev}:{elem_nev} {round(x)} {round(y)} {round(elem.property('width'))} "
                f"{round(elem.property('height'))}"
            )
        if not ablak.grabWindow().save(str(kimenet / f"{nev}.png")):
            raise RuntimeError(f"nem menthető: {nev}")

    kimenet.mkdir(parents=True, exist_ok=True)
    sorok: list[str] = []
    toltes = keres("removeFromAlbumDialogLoader")
    QMetaObject.invokeMethod(toltes, "ensure")
    ath._var(qt_app, 10)
    parbeszed = keres("removeFromAlbumDialog")
    kifejezes(parbeszed, 'openFor([0], "alb-proba")')
    felvetel("albumkivetel")
    kifejezes(parbeszed, "close()")
    ath._var(qt_app, 20)
    kifejezes(parbeszed, 'openFor([0, 1, 2], "alb-proba")')
    felvetel("albumkivetel-tobb")
    (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet", type=Path, default=REPO / "referencia" / "picasapy-albumkivetel"
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.kimenet.resolve(), args.munka.resolve())
    # a QML-motor leállása a kijelző nélküli módban hibázhat: a mérés kész
    os._exit(0)


if __name__ == "__main__":
    main()
