"""A #1003 Fájltípusok fül és RAW ablak PicasaPy-oldali mérője és referenciakép-készítője.

A PicasaPy `OptionsDialog.qml` ablakát (680x460) magyar felülettel és Open Sans betűvel a
Fájltípusok fülön rajzolja ki, valamint a RAW formátumok ablakával együtt. A `geometria.txt` az
elemek helyét, az `enter.txt` az Enter és az Esc viselkedését írja a RAW hivatkozás egeres
használata körül.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/fajltipusok_kep_picasapy_1003.py --munka .tmp/meres-fajltipusok
"""

from __future__ import annotations

import argparse
import os
import signal
import sys
from pathlib import Path

# A PicasaPy leállása beragadhat: a futás legfeljebb öt percig tarthat.
signal.alarm(300)

ELEMEK = [
    "optionsTabBar",
    "optionsTabFileTypes",
    "optionsTabStack",
    "optionsFileTypesHeading",
    "optionsFileTypeBmpCheck",
    "optionsFileTypeGifCheck",
    "optionsFileTypePngCheck",
    "optionsFileTypeTgaCheck",
    "optionsFileTypeTiffCheck",
    "optionsFileTypeWebpCheck",
    "optionsFileTypePsdCheck",
    "optionsFileTypeRawCheck",
    "optionsFileTypeSupportedFormatsOpenParen",
    "optionsFileTypeSupportedFormatsLink",
    "optionsFileTypeMoviesCheck",
    "optionsFileTypeQuickTimeCheck",
    "optionsOkButton",
    "optionsCancelButton",
]


def _bejar(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from _bejar(gyerek)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-fajltipusok-1003",
    )
    args = parser.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)

    import athelyezes_kep_picasapy as ath

    qt_app, _state, ablak, _keptar = ath._indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    def kifejezes(targy: QObject, forras: str):
        expr = QQmlExpression(qmlContext(targy), targy, forras)
        ertek = expr.evaluate()
        if expr.hasError():
            raise RuntimeError(expr.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def varj(db: int = 20) -> None:
        ath._var(qt_app, db)

    def megnyit():
        kifejezes(ablak, "optionsDialog.open()")
        varj(30)
        for w in qt_app.topLevelWindows():
            if w.objectName() == "optionsDialog":
                break
        else:
            raise RuntimeError("az OptionsDialog nem nyílt meg")
        # a DeferredDialog burkoló miatt a fület a fülsoron váltjuk
        for elem in _bejar(w.contentItem()):
            if elem.objectName() == "optionsTabBar":
                elem.setProperty("currentIndex", 2)
                break
        else:
            raise RuntimeError("hiányzik a fülsor")
        varj(30)
        return w

    dlg = megnyit()
    talalt: dict[str, object] = {}
    for elem in _bejar(dlg.contentItem()):
        nev = elem.objectName()
        if nev in ELEMEK and nev not in talalt:
            talalt[nev] = elem

    def hely(elem):
        pont = elem.mapToScene(QPointF(0, 0))
        return pont.x(), pont.y(), elem.width(), elem.height()

    def kozep(nev: str) -> QPoint:
        x, y, szel, mag = hely(talalt[nev])
        return QPoint(round(x + szel / 2), round(y + mag / 2))

    sorok = [f"optionsDialog 0 0 {dlg.width()} {dlg.height()}"]
    for nev in ELEMEK:
        elem = talalt.get(nev)
        if elem is None:
            sorok.append(f"{nev} HIANYZIK")
            continue
        x, y, szel, mag = hely(elem)
        sorok.append(
            f"{nev} {x:.1f} {y:.1f} {szel:.1f} {mag:.1f} "
            f"vis={int(elem.isVisible())} en={int(elem.isEnabled())}"
        )

    if not dlg.grabWindow().save(str(args.kimenet / "fajltipusok.png")):
        raise RuntimeError("nem menthető a fül képe")

    raw = dlg.findChild(QObject, "optionsFileTypeSupportedRawFormatsDialog")
    if raw is None:
        raise RuntimeError("hiányzik a RAW ablak")

    def raw_nyitva() -> bool:
        return bool(raw.property("visible"))

    enter = []

    def allapot(mikor: str) -> None:
        fokusz = dlg.activeFocusItem()
        nev = fokusz.objectName() if fokusz is not None else "nincs"
        if fokusz is not None and not nev:
            nev = fokusz.metaObject().className().split("_QMLTYPE")[0]
        enter.append(
            f"{mikor}: ablak={int(dlg.isVisible())} raw={int(raw_nyitva())} fokusz={nev}"
        )

    def kattint(pont: QPoint) -> None:
        QTest.mouseClick(dlg, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
        varj(20)

    def bill(gomb) -> None:
        QTest.keyClick(dlg, gomb)
        varj(20)

    allapot("megnyitva")
    kattint(kozep("optionsFileTypeSupportedFormatsLink"))
    allapot("a link egeres kattintása után")
    if not raw_nyitva():
        raise RuntimeError("a link kattintásra nem nyitotta meg a RAW ablakot")
    varj(30)
    if not dlg.grabWindow().save(str(args.kimenet / "raw-ablak.png")):
        raise RuntimeError("nem menthető a RAW ablak képe")

    for nev in ("contentItem.parent", "header", "footer", "contentItem"):
        ertek = kifejezes(
            raw,
            f"var e = {nev}; var p = e.mapToItem(null, 0, 0); "
            "p.x + ' ' + p.y + ' ' + e.width + ' ' + e.height",
        )
        sorok.append(f"raw.{nev} {ertek}")
    gombok = kifejezes(
        raw,
        "var s = ''; for (var i = 0; i < footer.contentChildren.length; ++i) { "
        "var g = footer.contentChildren[i]; var p = g.mapToItem(null, 0, 0); "
        "s += p.x + ' ' + p.y + ' ' + g.width + ' ' + g.height + ' ' + g.text + ';' } s",
    )
    sorok.append(f"raw.gombok {gombok}")
    sorok.append(f"raw.cim {kifejezes(raw, 'title')}")
    sorok.append(f"raw.szoveg {kifejezes(raw, 'contentItem.text')}")

    # Enter nyitott RAW ablakon
    bill(Qt.Key.Key_Return)
    allapot("Enter nyitott RAW ablakon")
    if raw_nyitva():
        bill(Qt.Key.Key_Escape)
        allapot("Esc a nyitott RAW ablakon")
    if not dlg.isVisible():
        dlg = megnyit()

    # Szóköz nyitott RAW ablakon
    kattint(kozep("optionsFileTypeSupportedFormatsLink"))
    bill(Qt.Key.Key_Space)
    allapot("Szóköz nyitott RAW ablakon")
    if raw_nyitva():
        bill(Qt.Key.Key_Escape)
    if not dlg.isVisible():
        dlg = megnyit()

    # a RAW ablak OK gombjára kattintás után az Enter
    kattint(kozep("optionsFileTypeSupportedFormatsLink"))
    ok_ertek = kifejezes(
        raw,
        "var g = footer.contentChildren[0]; var p = g.mapToItem(null, 0, 0); "
        "(p.x + g.width / 2) + ' ' + (p.y + g.height / 2)",
    )
    okx, oky = (float(s) for s in str(ok_ertek).split())
    kattint(QPoint(round(okx), round(oky)))
    allapot("a RAW ablak OK gombja után")
    bill(Qt.Key.Key_Return)
    allapot("Enter az egeres RAW használat után")
    if not dlg.isVisible():
        dlg = megnyit()

    # a linkre Tabbal jutva az Enter
    for _ in range(40):
        bill(Qt.Key.Key_Tab)
        fokusz = dlg.activeFocusItem()
        if fokusz is not None and fokusz.objectName() == "optionsFileTypeSupportedFormatsLink":
            break
    allapot("Tab a linkre")
    bill(Qt.Key.Key_Space)
    allapot("Szóköz a Tabbal fókuszált linken")
    if raw_nyitva():
        bill(Qt.Key.Key_Escape)
    bill(Qt.Key.Key_Return)
    allapot("Enter a Tabbal fókuszált linken")
    if raw_nyitva():
        bill(Qt.Key.Key_Escape)
        allapot("Esc a billentyűvel nyitott RAW ablakon")

    (args.kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    (args.kimenet / "enter.txt").write_text("\n".join(enter) + "\n", encoding="utf-8")
    print("\n".join(sorok), flush=True)
    print("--- enter ---", flush=True)
    print("\n".join(enter), flush=True)
    os._exit(0)


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    main()
