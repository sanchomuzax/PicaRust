#!/usr/bin/env python3
"""A #874 mérése: a kép melletti sávra adott kattintás nyitott eszköz mellett a futó PicasaPy-ban.

Offscreen, valódi egéreseményekkel. A Szöveg és a Vágás eszköznél nézi, hogy a sávra
kattintva bezárul-e a néző, be- és kikapcsolt egykattintásos kilépéssel.

Futtatás (a repó gyökeréből):

  QT_QPA_PLATFORM=offscreen <venv>/bin/python -B \\
      crates/pr-app/tests/eszkoz_mellekattintas_picasapy.py \\
      --picasapy <PicasaPy-forrás> --munka .tmp/mellekattintas \\
      --kimenet crates/pr-app/referencia/picasapy-eszkoz-mellekattintas-874
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
from pathlib import Path

sys.dont_write_bytecode = True

import szoveg_esc_715_picasapy as szoveg
import vorosszem_esc_715_picasapy as kozos

ELVART = [
    "eset=szoveg-egykattintas-1-elotte nezo_nyitva=1 szoveg=1 vagas=0",
    "eset=szoveg-egykattintas-1-utana nezo_nyitva=0 szoveg=0 vagas=0",
    "eset=vagas-egykattintas-1-elotte nezo_nyitva=1 szoveg=0 vagas=1",
    "eset=vagas-egykattintas-1-utana nezo_nyitva=1 szoveg=0 vagas=1",
    "eset=szoveg-egykattintas-0-elotte nezo_nyitva=1 szoveg=1 vagas=0",
    "eset=szoveg-egykattintas-0-utana nezo_nyitva=1 szoveg=1 vagas=0",
    "eset=vagas-egykattintas-0-elotte nezo_nyitva=1 szoveg=0 vagas=1",
    "eset=vagas-egykattintas-0-utana nezo_nyitva=1 szoveg=0 vagas=1",
]


def sav_pontja(ablak):
    """A képterületnek a kirajzolt képen kívüli pontja (a nagyobbik üres sáv közepe)."""
    from PySide6.QtCore import QPointF

    kep = kozos.elem(ablak, "viewerImage")
    szel, mag = kep.width(), kep.height()
    fest_szel, fest_mag = kep.property("paintedWidth"), kep.property("paintedHeight")
    assert szel > 0 and mag > 0, f"üres képterület: {szel}x{mag}"
    assert fest_szel > 0 and fest_mag > 0, f"nincs kirajzolt kép: {fest_szel}x{fest_mag}"
    oldalt, fent = (szel - fest_szel) / 2, (mag - fest_mag) / 2
    assert oldalt > 2 or fent > 2, f"nincs sáv a kép mellett: oldalt={oldalt}, fent={fent}"
    pont = QPointF(oldalt / 2, mag / 2) if oldalt > fent else QPointF(szel / 2, fent / 2)
    assert 0 <= pont.x() < szel and 0 <= pont.y() < mag, f"a pont a nézőn kívül esik: {pont}"
    kepen_belul = oldalt <= pont.x() <= szel - oldalt and fent <= pont.y() <= mag - fent
    assert not kepen_belul, f"a pont nem a sávra, hanem a képre esik: {pont}"
    szoveg_terulet = kozos.elem(ablak, "textClickArea")
    if szoveg_terulet is not None and szoveg_terulet.isVisible():
        hely = szoveg_terulet.mapFromItem(kep, pont)
        assert not (
            0 <= hely.x() < szoveg_terulet.width() and 0 <= hely.y() < szoveg_terulet.height()
        ), f"a pont a szövegterületre esik: {hely}"
    print(f"kep={szel}x{mag} festett={fest_szel}x{fest_mag}")
    return kep.mapToScene(pont).toPoint()


def egy_kattintas(app, ablak, pont) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    semleges = Qt.KeyboardModifier.NoModifier
    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, semleges, pont)
    kozos.porgess(app, 0.03)
    QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, semleges, pont)


def allapot(ablak, eset: str) -> str:
    panel = kozos.elem(ablak, "viewerEditorPanel")
    return (
        f"eset={eset} nezo_nyitva={int(ablak.property('viewerOpen') is True)} "
        f"szoveg={int(panel.property('textActive') is True)} "
        f"vagas={int(panel.property('cropActive') is True)}"
    )


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtTest import QTest

    shutil.rmtree(munka, ignore_errors=True)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    app, ablak, program, _ = kozos.program_indul(picasapy, munka)
    ablak.requestActivate()
    kozos.porgess(app, 0.2)
    sorok: list[str] = []
    for be in (True, False):
        program.controller.setSingleClickExitEnabled(be)
        for nev, gomb, jelzo in (
            ("szoveg", "editToolText", "textActive"),
            ("vagas", "editToolCrop", "cropActive"),
        ):
            kozos.bezar(app, ablak)
            kozos.porgess(app, 1.0)
            ablak.requestActivate()
            kozos.nezo_nyitas(app, ablak, 0)
            kozos.porgess(app, 3.0)
            szoveg.eszkoz_nyit(app, ablak, gomb, jelzo)
            kozos.porgess(app, 1.0)
            pont = sav_pontja(ablak)
            QTest.mouseMove(ablak, pont)
            kozos.porgess(app, 0.3)
            egy_kattintas(app, ablak, pont)
            kozos.porgess(app, 0.1)
            sorok.append(allapot(ablak, f"{nev}-egykattintas-{int(be)}-elotte"))
            kozos.porgess(app, 1.5)
            sorok.append(allapot(ablak, f"{nev}-egykattintas-{int(be)}-utana"))

    assert sorok == ELVART, f"eltérés a várt eredménytől:\nvart={ELVART}\nkapott={sorok}"
    kiirt = "\n".join(sorok) + "\n"
    (kimenet / "meres.txt").write_text(kiirt, encoding="utf-8")
    print(kiirt, end="")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    meres(*(p.expanduser().resolve() for p in (args.picasapy, args.munka, args.kimenet)))
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    raise SystemExit(main())
