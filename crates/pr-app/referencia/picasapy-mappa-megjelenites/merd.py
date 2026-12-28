"""#942: a függőben rejtett mappa helyi menüjének megjelenítő tétele a PicasaPy offscreen képéről.

A rejtés a `.picasa.ini` helyén álló mappa miatt marad függőben (mint a próbában), a menü a
vezérlő `isFolderHidden` válaszával nyílik (PicasaPy `openFolderContextMenu`).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-mappa-megjelenites/merd.py \
        --picasapy <PicasaPy> --munka .tmp/picasapy-mappa-megjelenites
"""

from __future__ import annotations

import argparse
import shutil
import sys
from pathlib import Path

ITT = Path(__file__).resolve().parent
sys.path.insert(0, str(ITT.parents[1] / "tests"))

import athelyezes_kep_picasapy as inditas  # noqa: E402

TETEL = "folderMenuHideFolder"


def main() -> None:
    ertelmezo = argparse.ArgumentParser()
    ertelmezo.add_argument("--picasapy", type=Path, required=True)
    ertelmezo.add_argument("--munka", type=Path, required=True)
    kapcsolok = ertelmezo.parse_args()
    munka = kapcsolok.munka.resolve()
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    app, state, ablak, keptar = inditas._indit(kapcsolok.picasapy.resolve(), munka)

    from PySide6.QtCore import QObject, QPointF
    from PySide6.QtQml import QQmlExpression, qmlContext

    vezerlo = state.controller
    mappa = sorted(m for m in keptar.iterdir() if m.is_dir())[0]
    ini = mappa / ".picasa.ini"
    ini.unlink(missing_ok=True)
    ini.mkdir()
    vezerlo.toggleFolderHidden(str(mappa))
    vezerlo.setShowHidden(True)
    inditas._var(app, 50)
    rejtett = vezerlo.isFolderHidden(str(mappa))
    if not rejtett:
        raise RuntimeError("a mappa nem lett rejtett")

    menu = ablak.findChildren(QObject, "folderContextMenu")[0]
    menu.setProperty("folderPath", str(mappa))
    menu.setProperty("folderHidden", rejtett)

    def futtat(kifejezes: str) -> None:
        eredmeny = QQmlExpression(qmlContext(menu), menu, kifejezes)
        eredmeny.evaluate()
        if eredmeny.hasError():
            raise RuntimeError(eredmeny.error().toString())

    futtat("popup(20, 60)")
    inditas._var(app, 50)
    tetel = ablak.findChildren(QObject, TETEL)[0]
    hely = tetel.mapToScene(QPointF(0, 0))
    x, y = round(hely.x()), round(hely.y())
    szeles, magas = round(tetel.width()), round(tetel.height())
    ablak.grabWindow().copy(x, y, szeles, magas).save(str(ITT / "helyi-menu-megjelenites.png"))
    print(f"{TETEL} {x} {y} {szeles} {magas} felirat={tetel.property('text')}")


if __name__ == "__main__":
    main()
