"""A #738 oldalsáv-referenciája: a Projektek gyűjtemény nyitva, egy exportált mappával.

Magyar PicasaPy-főablak 1000x680-ban, a rácsmérő szintetikus képtárán; a `ProjectsSection.qml`
kivágása kerül a `projektek.png` fájlba. A PicaRust-próba ugyanazt az állapotot állítja elő:
egy `Nyaralas` nevű exportált mappa, semmi nincs kijelölve.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-projektek/kep_picasapy.py --munka .meres/738-projektek
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
import athelyezes_kep_picasapy as alap  # noqa: E402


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

    from PySide6.QtCore import QObject, QPoint, QRect
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    def kifejezes(targy, szoveg: str):
        e = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = e.evaluate()
        if e.hasError():
            raise RuntimeError(e.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    szakasz = ablak.findChild(QObject, "projectsSection")
    if szakasz is None:
        raise RuntimeError("nincs projectsSection")
    szakasz.setProperty("exportedFolders", [{"path": "/kepek/Nyaralas", "name": "Nyaralas"}])
    szakasz.setProperty("collapsed", False)
    QTest.mouseMove(ablak, QPoint(900, 675))
    alap._var(qt_app, 30)
    x = kifejezes(szakasz, "mapToItem(null, 0, 0).x")
    y = kifejezes(szakasz, "mapToItem(null, 0, 0).y")
    sz, m = kifejezes(szakasz, "width"), kifejezes(szakasz, "height")
    print(f"projektek {x:.0f} {y:.0f} {sz:.0f} {m:.0f}", flush=True)
    kep = ablak.grabWindow().copy(QRect(round(x), round(y), round(sz), round(m)))
    if not kep.save(str(args.kimenet / "projektek.png")):
        raise RuntimeError("nem menthető")
    os._exit(0)


if __name__ == "__main__":
    main()
