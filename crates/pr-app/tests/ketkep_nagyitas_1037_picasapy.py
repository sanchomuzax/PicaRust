"""A #1037 kétképes nagyítás PicasaPy-oldali mérője.

A/B nézetben a bal, kijelölt felet tényleges méretre, majd nagyobbra nagyítja, és valódi
egérhúzással mozgatja a jobb félről, a két fél közti résről és a margóról. A képek a
`picasapy-ketkep` mintái mellé kerülnek, a húzások és a margóra adott kattintás hatását a
`viselkedes-1037.txt` rögzíti.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import ketkep_kep_picasapy as ketkep  # noqa: E402
import nezo_felsosav_kep_picasapy_609 as sav  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

MINTAKEP = "minta-1037.jpg"
JOBB_KEP = (815, 317)
RES = (639, 317)
FELSO_MARGO = (465, 95)
JOBB_MARGO = (815, 95)


def _mintakep(ut: Path) -> None:
    """40 képpontos, egyenként más színű kockák: rajtuk az elmozdulás képpontra látszik."""
    from PIL import Image

    kep = Image.new("RGB", (320, 240))
    for y in range(6):
        for x in range(8):
            szin = (40 + 25 * x, 40 + 30 * y, 220 if (x + y) % 2 else 40)
            kep.paste(szin, (40 * x, 40 * y, 40 * x + 40, 40 * y + 40))
    kep.save(ut, "JPEG", quality=95, subsampling=0)


def _mintas_keptar(kimenet: Path):
    """A próbák közös képtára, amelyben az első kép a kockás minta."""
    eredeti = racs.keptar_keszit

    def keszit(gyoker, picasapy, *tovabbi):
        eredmeny = eredeti(gyoker, picasapy, *tovabbi)
        ut = gyoker / "2024-nyar" / "kep-0.jpg"
        ido = ut.stat().st_mtime
        ut.write_bytes((kimenet / MINTAKEP).read_bytes())
        os.utime(ut, (ido, ido))
        return eredmeny

    return keszit


def _huz(alkalmazas, ablak, honnan, dx: int, dy: int) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    bal = Qt.MouseButton.LeftButton
    nincs = Qt.KeyboardModifier.NoModifier
    kezdet = QPoint(*honnan)
    QTest.mouseMove(ablak, kezdet)
    QTest.mousePress(ablak, bal, nincs, kezdet)
    # legalább 5 képpontos lépések: a PicasaPy lépésenként dönt húzás és kattintás között
    for lepes in range(1, 3):
        QTest.mouseMove(ablak, kezdet + QPoint(dx * lepes // 2, dy * lepes // 2))
        ketkep._var(alkalmazas, 1)
    QTest.mouseRelease(ablak, bal, nincs, kezdet + QPoint(dx, dy))
    ketkep._var(alkalmazas)


def _allas(nezo) -> str:
    return (
        f"{ketkep._allas(nezo)} pan={float(nezo.property('panX')):g},"
        f"{float(nezo.property('panY')):g}"
    )


def _margo_kattintasok(alkalmazas, ablak, nezo, nev: str) -> list[str]:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    sorok = []
    for cel, pont in (("jobb", JOBB_MARGO), ("bal", FELSO_MARGO)):
        QTest.mouseClick(
            ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(*pont),
        )
        ketkep._var(alkalmazas, 40)
        sorok.append(f"margo-kattintas {nev} {cel} {pont}: {_allas(nezo)}")
    return sorok


def merest_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import QPoint
    from PySide6.QtTest import QTest

    kimenet.mkdir(parents=True, exist_ok=True)
    _mintakep(kimenet / MINTAKEP)
    racs.keptar_keszit = _mintas_keptar(kimenet)
    _mod, allapot, alkalmazas, ablak = talca._alkalmazas_felepit(picasapy, munka)
    sorok: list[str] = []
    try:
        sav._nyit_racs_dupla_kattintassal(alkalmazas, ablak, allapot.controller, allapot)
        ablak.resize(ketkep.SZELES, ketkep.MAGAS)
        ketkep._var(alkalmazas, 40)
        nezo = sav._elem(ablak, "photoViewer")
        felre = QPoint(10, ketkep.MAGAS - 5)
        ketkep._kattint(alkalmazas, ablak, sav._elem(ablak, "viewerLayoutAb"))

        # a másik fél üres margójára kattintás nagyítás nélkül, aztán vissza a balra
        sorok += _margo_kattintasok(alkalmazas, ablak, nezo, "illesztve")
        # 0,5: tényleges méret; a mintakép ennél kisebb a félnél, ezért a húzás méréséhez
        # ennél nagyobb nagyítás kell
        for nev, ertek in (("tenyleges", 0.5), ("nagyitva", 0.75)):
            nezo.setProperty("zoomValue", ertek)
            ketkep._var(alkalmazas)
            # az áttekintő ablak külön jegy (#1071): a saját gombjával bezárva mérünk
            if sav._elem(ablak, "zoomNavigator").property("visible"):
                ketkep._kattint(alkalmazas, ablak, sav._elem(ablak, "zoomNavigatorCloseButton"))
            QTest.mouseMove(ablak, felre)
            ketkep._var(alkalmazas, 60)
            sorok.append(f"{nev}: {_allas(nezo)}")
            sorok += ketkep._geometria(ablak, ketkep.ELEMEK[1:6])
            ketkep._ment(alkalmazas, ablak, kimenet / f"picasapy-ketkep-ab-{nev}.png")

        sorok += _margo_kattintasok(alkalmazas, ablak, nezo, "nagyitva")
        for nev, honnan, dx, dy in (
            ("jobb-kep", JOBB_KEP, 60, 30),
            ("res", RES, 20, 0),
            ("felso-margo", FELSO_MARGO, 10, 0),
        ):
            _huz(alkalmazas, ablak, honnan, dx, dy)
            sorok.append(f"huzas {nev} {honnan} +{dx},+{dy}: {_allas(nezo)}")
            if nev == "jobb-kep":
                QTest.mouseMove(ablak, felre)
                ketkep._var(alkalmazas, 40)
                ketkep._ment(
                    alkalmazas, ablak, kimenet / "picasapy-ketkep-ab-nagyitva-huzva.png"
                )
        _huz(alkalmazas, ablak, JOBB_KEP, 150, 300)
        sorok.append(f"huzas a hataron tul: {_allas(nezo)}")
    finally:
        (kimenet / "viselkedes-1037.txt").write_text(
            "\n".join(sorok) + "\n", encoding="utf-8"
        )
        ablak.close()


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--picasapy", type=Path, required=True)
    p.add_argument("--munka", type=Path, required=True)
    p.add_argument("--kimenet", type=Path, required=True)
    a = p.parse_args()
    merest_keszit(a.picasapy, a.munka, a.kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
