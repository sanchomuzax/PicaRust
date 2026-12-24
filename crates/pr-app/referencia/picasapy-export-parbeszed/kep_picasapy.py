"""A #738 PicasaPy-offscreen referenciái: az Exportálás párbeszéd, a felülírás kérdése és az
eredmény ablaka.

Magyar főablak 1000x680-ban, a rácsmérő szintetikus képtárán. A képek mellé a `geometria.txt`
a párbeszédek helyét írja (`név x y szélesség magasság`). A PicaRust-próba ugyanazt az állapotot
állítja elő: hely `/kepek/Exportálások`, mappanév `Nyaralas`, egy exportált kép.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-export-parbeszed/kep_picasapy.py --munka .tmp/738-kep
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
import athelyezes_kep_picasapy as alap  # noqa: E402

HELY = "/kepek/Exportálások"
NEV = "Nyaralas"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path, default=Path(__file__).resolve().parent)
    args = parser.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, _state, ablak, _keptar = alap._indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )

    from PySide6.QtCore import QObject, QPoint, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    geometria: list[str] = []

    def kifejezes(targy, szoveg: str):
        e = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = e.evaluate()
        if e.hasError():
            raise RuntimeError(e.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def rogzit(nev: str, d) -> None:
        alap._var(qt_app, 30)
        if not d.property("visible"):
            raise RuntimeError(f"nem nyílt meg: {nev}")
        x = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).x")
        y = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).y")
        sz, m = kifejezes(d, "width"), kifejezes(d, "height")
        geometria.append(f"{nev} {x:.0f} {y:.0f} {sz:.0f} {m:.0f}")
        QTest.mouseMove(ablak, QPoint(5, 675))
        alap._var(qt_app, 5)
        if not ablak.grabWindow().save(str(args.kimenet / f"{nev}.png")):
            raise RuntimeError(f"nem menthető: {nev}")

    gomb, modosito = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
    QTest.mouseClick(ablak, gomb, modosito, QPoint(*alap.KEP_PONT))
    alap._var(qt_app, 30)
    parbeszedek = kifejezes(ablak, "exportDialogs.ensure()")
    alap._var(qt_app, 10)
    kifejezes(parbeszedek, "openForSelection([0])")

    def keres(nev: str) -> QObject:
        targy = parbeszedek.findChild(QObject, nev)
        if targy is None:
            raise RuntimeError(f"nincs ilyen elem: {nev}")
        return targy

    fo = keres("exportDialog")
    alap._var(qt_app, 30)
    fo.setProperty("targetFolder", HELY)
    mezo = keres("exportFolderNameField")
    mezo.setProperty("text", NEV)
    kifejezes(mezo, "forceActiveFocus()")
    kifejezes(mezo, "selectAll()")
    rogzit("export-parbeszed", fo)
    kifejezes(fo, "close()")
    alap._var(qt_app, 20)

    kerdes = keres("exportOverwriteDialog")
    kifejezes(kerdes, "open()")
    rogzit("felulirasi-kerdes", kerdes)
    kifejezes(kerdes, "close()")
    alap._var(qt_app, 20)

    eredmeny = keres("exportResultDialog")
    kifejezes(parbeszedek, "jelezdAzExportVeget(1, 0)")
    rogzit("eredmeny", eredmeny)

    (args.kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    print("\n".join(geometria))
    os._exit(0)


if __name__ == "__main__":
    main()
