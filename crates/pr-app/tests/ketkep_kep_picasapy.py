"""A #955 kétképes néző PicasaPy-oldali mérője.

A magyar, Open Sans felületet a rács dupla kattintásával nyitja meg, majd
valódi kattintással lép A/B és A/A nézetbe. A kétképes nézetet képként menti,
a két fél, a jelvény és a gombok geometriáját pedig a `geometria.txt` írja le.
A kattintás, a lapozás, a bélyegképsor, a nagyítás és a fókuszváltás hatását
soronként a `viselkedes.txt` rögzíti; a kérdésablakokat és a kétképes gombok
rámutatott rajzát külön kép adja.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import nezo_felsosav_kep_picasapy_609 as sav  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

SZELES = 1000
MAGAS = 680
ELEMEK = (
    "viewerPhotoArea",
    "viewerImageElotteKeret",
    "viewerImageKeret",
    "viewerImageElotte",
    "viewerImage",
    "viewerFocusBadge",
    "viewerLayoutOnly1up",
    "viewerLayoutAb",
    "viewerLayoutAa",
    "viewerSwapFocus",
    "viewerSwapLayout",
    "viewerFilmstrip",
    "viewerNextButton",
)
ABLAKELEMEK = (
    "endEditModalityDialog",
    "endEditModalityApplyButton",
    "endEditModalityDiscardButton",
    "endEditModalityCancelButton",
    "endEditModalityNeKerdezzenCheck",
    "endEditModalityUzenet",
    "aaUtkozesDialog",
    "aaUtkozesElsoButton",
    "aaUtkozesMasodikButton",
    "aaUtkozesMegseButton",
    "aaUtkozesNeKerdezzenCheck",
    "aaUtkozesUzenet",
)


def _var(alkalmazas, lepes: int = 25) -> None:
    import time

    for _ in range(lepes):
        alkalmazas.processEvents()
        time.sleep(0.02)


def _kattint(alkalmazas, ablak, elem) -> None:
    sav._kepnezo_kattintas(alkalmazas, ablak, elem)
    _var(alkalmazas)


def _allas(nezo) -> str:
    return (
        f"mod={nezo.property('layoutMode')} oldal={nezo.property('aktivOldal')} "
        f"bal={nezo.property('currentIndex')} masodik={nezo.property('abMasikSor')} "
        f"zoom={float(nezo.property('zoomFactor')):.3f} "
        f"fuggoleges={nezo.property('fuggolegesElrendezes')}"
    )


def _geometria(ablak, nevek) -> list[str]:
    sorok = []
    for nev in nevek:
        elem = sav._elem(ablak, nev)
        if elem is None:
            sorok.append(f"{nev} hianyzik")
            continue
        try:
            x, y, szel, magas = sav._geometria(elem)
        except (AttributeError, TypeError, RuntimeError):
            sorok.append(f"{nev} geometria nelkul")
            continue
        lathato = elem.property("visible")
        sorok.append(
            f"{nev} x={x:g} y={y:g} w={szel:g} h={magas:g} lathato={lathato}"
        )
    return sorok


def _ment(alkalmazas, ablak, cel: Path) -> None:
    kep = racs._var_allando_kepre(alkalmazas, ablak)
    if not kep.save(str(cel), "PNG"):
        raise RuntimeError(f"A kép nem menthető: {cel}")


def _fokusz(ablak) -> str:
    elem = ablak.activeFocusItem()
    while elem is not None and not elem.objectName():
        elem = elem.parentItem()
    return elem.objectName() if elem is not None else "-"


def _billentyuk(alkalmazas, ablak, parbeszed, metodus, ertekek, cimke) -> list[str]:
    """Az Esc, az Enter és a Tab hatása a kérdésablakon, mindig újranyitva."""
    from PySide6.QtCore import QMetaObject, Q_ARG, Qt
    from PySide6.QtTest import QTest

    kapott: list[str] = []
    jelek = (
        (("eldontve", "megse") if cimke != "aa" else ("valasztva", "megse"))
    )
    for jel in jelek:
        getattr(parbeszed, jel).connect(
            lambda *ertek, jel=jel: kapott.append(f"{jel}{list(ertek)}")
        )
    tab = Qt.Key.Key_Tab
    enter = Qt.Key.Key_Return
    esc = Qt.Key.Key_Escape
    sorok = []
    # a Tab-sorrend: nyitás után egymás utáni Tab-ok fókuszált eleme
    QMetaObject.invokeMethod(parbeszed, metodus, *[Q_ARG("QVariant", e) for e in ertekek])
    _var(alkalmazas, 20)
    sorrend = [_fokusz(ablak)]
    for _ in range(5):
        QTest.keyClick(ablak, tab)
        _var(alkalmazas, 8)
        sorrend.append(_fokusz(ablak))
    sorok.append(f"billentyu {cimke} tab-sorrend: {' > '.join(sorrend)}")
    QMetaObject.invokeMethod(parbeszed, "close")
    _var(alkalmazas, 20)
    # az Esc és az Enter a fókuszt nem mozgatja; a Szóköz a fókuszban lévő elemet nyomja
    for nev, billentyuk in (
        ("esc", (esc,)),
        ("enter", (enter,)),
    ):
        kapott.clear()
        QMetaObject.invokeMethod(parbeszed, metodus, *[Q_ARG("QVariant", e) for e in ertekek])
        _var(alkalmazas, 20)
        for billentyu in billentyuk:
            QTest.keyClick(ablak, billentyu)
            _var(alkalmazas, 8)
        sorok.append(
            f"billentyu {cimke} {nev}: nyitva={parbeszed.property('opened')} "
            f"fokusz={_fokusz(ablak)} valasz={';'.join(kapott)}"
        )
        QMetaObject.invokeMethod(parbeszed, "close")
        _var(alkalmazas, 20)
    return sorok


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtTest import QTest

    kimenet.mkdir(parents=True, exist_ok=True)
    _mod, allapot, alkalmazas, ablak = talca._alkalmazas_felepit(picasapy, munka)
    geometria: list[str] = []
    viselkedes: list[str] = []
    try:
        sav._nyit_racs_dupla_kattintassal(alkalmazas, ablak, allapot.controller, allapot)
        ablak.resize(SZELES, MAGAS)
        _var(alkalmazas, 40)
        nezo = sav._elem(ablak, "photoViewer")
        felre = QPointF(10, MAGAS - 5).toPoint()

        viselkedes.append(f"indulas: {_allas(nezo)}")
        # egy képnél a két kétképes gomb rámutatott rajza
        for nev, elem_nev in (("ab", "viewerLayoutAb"), ("aa", "viewerLayoutAa")):
            x, y, szel, magas = sav._geometria(sav._elem(ablak, elem_nev))
            QTest.mouseMove(ablak, QPointF(x + szel / 2, y + magas / 2).toPoint())
            _var(alkalmazas, 8)
            _ment(alkalmazas, ablak, kimenet / f"picasapy-ketkep-ramutatas-{nev}.png")
        QTest.mouseMove(ablak, felre)
        _var(alkalmazas, 8)
        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerLayoutAb"))
        QTest.mouseMove(ablak, felre)
        _var(alkalmazas, 40)
        viselkedes.append(f"ab-belepes: {_allas(nezo)}")
        geometria.append("[ab]")
        geometria += _geometria(ablak, ELEMEK)
        _ment(alkalmazas, ablak, kimenet / "picasapy-ketkep-ab.png")

        # a jobb fél képére kattintva a fókusz átvált
        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerImage"))
        viselkedes.append(f"ab-jobb-kattintas: {_allas(nezo)}")
        QTest.mouseMove(ablak, felre)
        _var(alkalmazas, 40)
        _ment(alkalmazas, ablak, kimenet / "picasapy-ketkep-ab-jobb.png")
        geometria.append("[ab-jobb]")
        geometria += _geometria(ablak, ELEMEK)

        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerNextButton"))
        viselkedes.append(f"ab-jobb-lapozas-elore: {_allas(nezo)}")
        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerSwapFocus"))
        viselkedes.append(f"ab-fokuszgomb: {_allas(nezo)}")
        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerNextButton"))
        viselkedes.append(f"ab-bal-lapozas-elore: {_allas(nezo)}")

        # bélyegképsor: a harmadik cella kattintása a fókuszban lévő félre hat
        szalag = sav._elem(ablak, "viewerFilmstrip")
        x, y, szel, magas = sav._geometria(szalag)
        QTest.mouseClick(
            ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPointF(x + szel / 2 + 31, y + magas / 2).toPoint(),
        )
        _var(alkalmazas)
        viselkedes.append(f"ab-bal-szalag-kovetkezo: {_allas(nezo)}")

        nezo.setProperty("zoomValue", 0.5)
        _var(alkalmazas)
        viselkedes.append(f"ab-nagyitas-1-1: {_allas(nezo)}")
        geometria.append("[ab-nagyitva]")
        geometria += _geometria(ablak, ELEMEK)
        nezo.setProperty("zoomValue", 0.0)
        _var(alkalmazas)

        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerSwapLayout"))
        viselkedes.append(f"ab-elrendezes: {_allas(nezo)}")
        QTest.mouseMove(ablak, felre)
        _var(alkalmazas, 40)
        geometria.append("[ab-fuggoleges]")
        geometria += _geometria(ablak, ELEMEK)
        _ment(alkalmazas, ablak, kimenet / "picasapy-ketkep-ab-fuggoleges.png")
        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerSwapLayout"))

        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerLayoutOnly1up"))
        viselkedes.append(f"vissza-egy-kepre: {_allas(nezo)}")

        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerLayoutAa"))
        QTest.mouseMove(ablak, felre)
        _var(alkalmazas, 40)
        viselkedes.append(f"aa-belepes: {_allas(nezo)}")
        geometria.append("[aa]")
        geometria += _geometria(ablak, ELEMEK)
        _ment(alkalmazas, ablak, kimenet / "picasapy-ketkep-aa.png")
        _kattint(alkalmazas, ablak, sav._elem(ablak, "viewerLayoutOnly1up"))
        viselkedes.append(f"aa-vissza-egy-kepre: {_allas(nezo)}")

        # a két kérdésablak képe: a párbeszédeket a néző saját objektumai nyitják
        from PySide6.QtCore import QMetaObject, Q_ARG

        kerdesek = (
            ("endEditModalityDialog", "kerdez", (True,), "megse"),
            ("endEditModalityDialog", "kerdez", (False,), "belepes"),
            ("aaUtkozesDialog", "kerdez", (False, "masodik"), "aa"),
        )
        for nev, metodus, ertekek, cimke in kerdesek:
            parbeszed = sav._elem(ablak, nev)
            argumentumok = [Q_ARG("QVariant", ertek) for ertek in ertekek]
            QMetaObject.invokeMethod(parbeszed, metodus, *argumentumok)
            _var(alkalmazas, 50)
            QTest.mouseMove(ablak, felre)
            _var(alkalmazas, 20)
            geometria.append(f"[ablak-{cimke}]")
            geometria += _geometria(ablak, ABLAKELEMEK)
            geometria.append(
                "parbeszed x={} y={} w={} h={}".format(
                    parbeszed.property("x"),
                    parbeszed.property("y"),
                    parbeszed.property("width"),
                    parbeszed.property("height"),
                )
            )
            _ment(alkalmazas, ablak, kimenet / f"picasapy-ketkep-kerdes-{cimke}.png")
            QMetaObject.invokeMethod(parbeszed, "close")
            _var(alkalmazas, 30)
            if cimke == "aa":
                nezo.setProperty("fuggolegesElrendezes", True)
                fuggoleges_argumentumok = [
                    Q_ARG("QVariant", bool(nezo.property("fuggolegesElrendezes"))),
                    Q_ARG("QVariant", "masodik"),
                ]
                QMetaObject.invokeMethod(parbeszed, metodus, *fuggoleges_argumentumok)
                parbeszed.setProperty(
                    "fuggoleges", bool(nezo.property("fuggolegesElrendezes"))
                )
                _var(alkalmazas, 50)
                QTest.mouseMove(ablak, felre)
                _var(alkalmazas, 20)
                geometria.append("[ablak-aa-fuggoleges]")
                geometria += _geometria(ablak, ABLAKELEMEK)
                _ment(
                    alkalmazas,
                    ablak,
                    kimenet / "picasapy-ketkep-kerdes-aa-fuggoleges.png",
                )
                QMetaObject.invokeMethod(parbeszed, "close")
                _var(alkalmazas, 30)
            viselkedes += _billentyuk(alkalmazas, ablak, parbeszed, metodus, ertekek, cimke)
    finally:
        (kimenet / "geometria.txt").write_text(
            "\n".join(geometria) + "\n", encoding="utf-8"
        )
        (kimenet / "viselkedes.txt").write_text(
            "\n".join(viselkedes) + "\n", encoding="utf-8"
        )
        ablak.close()


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--picasapy", type=Path, required=True)
    p.add_argument("--munka", type=Path, required=True)
    p.add_argument("--kimenet", type=Path, required=True)
    a = p.parse_args()
    kepeket_keszit(a.picasapy, a.munka, a.kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
