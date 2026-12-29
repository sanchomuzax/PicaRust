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
ALLO_MINTAKEP = "minta-1037-allo.jpg"
NAGY_FEKVO = (1600, 1200)
NAGY_ALLO = (1000, 1400)
JOBB_KEP = (815, 317)
RES = (639, 317)
FELSO_MARGO = (465, 95)
JOBB_MARGO = (815, 95)


def _mintakep(ut: Path, allo: bool = False, meret: tuple[int, int] | None = None) -> None:
    """40 képpontos, egyenként más színű kockák: rajtuk az elmozdulás képpontra látszik."""
    from PIL import Image

    kep = Image.new("RGB", (320, 240))
    for y in range(6):
        for x in range(8):
            szin = (40 + 25 * x, 40 + 30 * y, 220 if (x + y) % 2 else 40)
            kep.paste(szin, (40 * x, 40 * y, 40 * x + 40, 40 * y + 40))
    if allo:
        kep = kep.transpose(Image.Transpose.ROTATE_90)
    if meret:
        kep = kep.resize(meret, Image.Resampling.NEAREST)
    kep.save(ut, "JPEG", quality=95, subsampling=0)


def _mintas_keptar(minta: Path, nevek: tuple[str, ...]):
    """A próbák közös képtára, amelyben a megnevezett képek a kockás minta."""
    eredeti = racs.keptar_keszit

    def keszit(gyoker, picasapy, *tovabbi):
        eredmeny = eredeti(gyoker, picasapy, *tovabbi)
        for nev in nevek:
            ut = gyoker / "2024-nyar" / nev
            ido = ut.stat().st_mtime
            ut.write_bytes(minta.read_bytes())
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


def _kattint_ide(alkalmazas, ablak, pont, dupla: bool = False) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    muvelet = QTest.mouseDClick if dupla else QTest.mouseClick
    if dupla:
        # valódi dupla kattintás: a második lenyomás előtt egy teljes kattintás áll
        QTest.mouseClick(
            ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(*pont),
        )
    muvelet(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(*pont),
    )
    ketkep._var(alkalmazas, 40)


def _nagyit(alkalmazas, ablak, nezo, ertek: float) -> None:
    nezo.setProperty("zoomValue", ertek)
    ketkep._var(alkalmazas)
    # az áttekintő ablak külön jegy (#1071): a saját gombjával bezárva mérünk
    if sav._elem(ablak, "zoomNavigator").property("visible"):
        ketkep._kattint(alkalmazas, ablak, sav._elem(ablak, "zoomNavigatorCloseButton"))


def _margo_kattintasok(alkalmazas, ablak, nezo, nev: str) -> list[str]:
    sorok = []
    for cel, pont in (("jobb", JOBB_MARGO), ("bal", FELSO_MARGO)):
        _kattint_ide(alkalmazas, ablak, pont)
        sorok.append(f"margo-kattintas {nev} {cel} {pont}: {_allas(nezo)}")
    return sorok


def merest_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import QPoint
    from PySide6.QtTest import QTest

    kimenet.mkdir(parents=True, exist_ok=True)
    _mintakep(kimenet / MINTAKEP)
    racs.keptar_keszit = _mintas_keptar(kimenet / MINTAKEP, ("kep-0.jpg",))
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
            _nagyit(alkalmazas, ablak, nezo, ertek)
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
        _kattint_ide(alkalmazas, ablak, RES)
        sorok.append(f"kattintas a resre: {_allas(nezo)}")
        for nev, pont in (("res", RES), ("jobb-kep", JOBB_KEP)):
            _kattint_ide(alkalmazas, ablak, pont, dupla=True)
            sorok.append(f"dupla kattintas {nev}: {_allas(nezo)}")
            _nagyit(alkalmazas, ablak, nezo, 0.75)
    finally:
        (kimenet / "viselkedes-1037.txt").write_text(
            "\n".join(sorok) + "\n", encoding="utf-8"
        )
        ablak.close()


def allo_merest_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    """Két egyforma álló kép: a jelvény fölöttük fenntartott sávot kap."""
    from PySide6.QtCore import QPoint
    from PySide6.QtTest import QTest

    kimenet.mkdir(parents=True, exist_ok=True)
    minta = kimenet / ALLO_MINTAKEP
    _mintakep(minta, allo=True)
    racs.keptar_keszit = _mintas_keptar(minta, ("kep-0.jpg", "kep-1.jpg"))
    _mod, allapot, alkalmazas, ablak = talca._alkalmazas_felepit(picasapy, munka)
    sorok: list[str] = []
    try:
        sav._nyit_racs_dupla_kattintassal(alkalmazas, ablak, allapot.controller, allapot)
        ablak.resize(ketkep.SZELES, ketkep.MAGAS)
        ketkep._var(alkalmazas, 40)
        nezo = sav._elem(ablak, "photoViewer")
        for mod in ("viewerLayoutAb", "viewerLayoutAa"):
            sorok.append(f"[{mod}]")
            ketkep._kattint(alkalmazas, ablak, sav._elem(ablak, mod))
            ketkep._var(alkalmazas, 40)
            sorok += ketkep._geometria(ablak, ketkep.ELEMEK[1:6])
            for ertek in (0.0, 0.75):
                _nagyit(alkalmazas, ablak, nezo, ertek)
                # a jelvény sávja a másik fél fölött, aztán a másik képre
                for nev, pont in (("sav", JOBB_MARGO), ("kep", JOBB_KEP)):
                    _kattint_ide(alkalmazas, ablak, pont)
                    sorok.append(f"kattintas {ertek} jobb {nev} {pont}: {_allas(nezo)}")
                _kattint_ide(alkalmazas, ablak, (465, 317))
                sorok.append(f"vissza {ertek}: {_allas(nezo)}")
            _huz(alkalmazas, ablak, JOBB_KEP, 40, 30)
            sorok.append(f"huzas +40,+30: {_allas(nezo)}")
            if mod == "viewerLayoutAb":
                QTest.mouseMove(ablak, QPoint(10, ketkep.MAGAS - 5))
                ketkep._ment(alkalmazas, ablak, kimenet / "picasapy-ketkep-allo-huzva.png")
            _kattint_ide(alkalmazas, ablak, JOBB_KEP)
            sorok.append(f"valtas eltolva: {_allas(nezo)}")
            _kattint_ide(alkalmazas, ablak, (465, 317))
            sorok.append(f"valtas vissza: {_allas(nezo)}")
            for dy in (300, -300, -300):
                _huz(alkalmazas, ablak, (815, 317), 170, dy // 2)
                sorok.append(f"huzas +170,{dy // 2}: {_allas(nezo)}")
            _nagyit(alkalmazas, ablak, nezo, 0.0)
            ketkep._kattint(alkalmazas, ablak, sav._elem(ablak, "viewerLayoutOnly1up"))
    finally:
        (kimenet / "viselkedes-1037-allo.txt").write_text(
            "\n".join(sorok) + "\n", encoding="utf-8"
        )
        ablak.close()


def nagy_merest_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    """Két eltérő méretű, a félnél nagyobb kép: az eltolás félváltáskor a határra vágódik."""
    kimenet.mkdir(parents=True, exist_ok=True)
    fekvo, allo = munka.parent / "nagy-fekvo.jpg", munka.parent / "nagy-allo.jpg"
    _mintakep(fekvo, meret=NAGY_FEKVO)
    _mintakep(allo, meret=NAGY_ALLO)
    eredeti = racs.keptar_keszit
    racs.keptar_keszit = _mintas_keptar(fekvo, ("kep-0.jpg",))
    racs.keptar_keszit = _mintas_keptar(allo, ("kep-1.jpg",))
    _mod, allapot, alkalmazas, ablak = talca._alkalmazas_felepit(picasapy, munka)
    racs.keptar_keszit = eredeti
    sorok: list[str] = []
    try:
        sav._nyit_racs_dupla_kattintassal(alkalmazas, ablak, allapot.controller, allapot)
        ablak.resize(ketkep.SZELES, ketkep.MAGAS)
        ketkep._var(alkalmazas, 40)
        nezo = sav._elem(ablak, "photoViewer")
        ketkep._kattint(alkalmazas, ablak, sav._elem(ablak, "viewerLayoutAb"))
        for ertek in (0.5, 0.6):
            _nagyit(alkalmazas, ablak, nezo, ertek)
            for _ in range(3):
                _huz(alkalmazas, ablak, JOBB_KEP, 160, 100)
            sorok.append(f"{ertek} huzas 3x +160,+100: {_allas(nezo)}")
            for nev, pont in (("jobb", JOBB_KEP), ("bal", (465, 317))):
                _kattint_ide(alkalmazas, ablak, pont)
                ketkep._var(alkalmazas, 60)
                sorok.append(f"{ertek} valtas {nev}: {_allas(nezo)}")
        ketkep._kattint(alkalmazas, ablak, sav._elem(ablak, "viewerSwapLayout"))
        ketkep._var(alkalmazas, 40)
        _nagyit(alkalmazas, ablak, nezo, 0.5)
        sorok.append(f"fuggoleges: {_allas(nezo)}")
        sorok += ketkep._geometria(ablak, ketkep.ELEMEK[1:6])
        for _ in range(6):
            _huz(alkalmazas, ablak, (700, 440), 160, 90)
        sorok.append(f"fuggoleges huzas a hatarig: {_allas(nezo)}")
        _kattint_ide(alkalmazas, ablak, (700, 440))
        ketkep._var(alkalmazas, 60)
        sorok.append(f"fuggoleges valtas: {_allas(nezo)}")
    finally:
        (kimenet / "viselkedes-1037-nagy.txt").write_text(
            "\n".join(sorok) + "\n", encoding="utf-8"
        )
        ablak.close()


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--picasapy", type=Path, required=True)
    p.add_argument("--munka", type=Path, required=True)
    p.add_argument("--kimenet", type=Path, required=True)
    p.add_argument("--allo", action="store_true", help="két álló képpel mér")
    p.add_argument("--nagy", action="store_true", help="két nagy, eltérő méretű képpel mér")
    a = p.parse_args()
    meres = merest_keszit
    if a.allo:
        meres = allo_merest_keszit
    elif a.nagy:
        meres = nagy_merest_keszit
    meres(a.picasapy, a.munka, a.kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
