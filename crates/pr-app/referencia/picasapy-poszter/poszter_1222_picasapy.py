"""A #1222 Poszterbeállítások PicasaPy-oldali offscreen referenciamérője.

A PicasaPy saját `PosterCreateDialog.qml` ablakát tölti be a futó magyar
PicasaPy-ban offscreen, Open Sans betűkészlettel, majd CSAK a szélességeket,
magasságokat és helyeket állítja át az eredeti Picasa 3.9 angol felületéről
mért geometriára (172x158 belső terület; `docs/picarust/meresek/1222-poszter/`),
a leghosszabb magyar címkéhez növelve a belső szélességet.

Átírt értékek és okuk:
- `posterDialog.padding` (`leftPadding`/`rightPadding`/`topPadding`/`bottomPadding`):
  6 -> 0, és a vezérlők szülője a párbeszéd kerete (`contentItem.parent`), hogy
  a QML Layout kötései ne írják felül a mért koordinátákat és margókat.
- `posterDialog.header.height`: 29 -> 28 (`tomorit.slint` / `beallitasok.slint`
  28 képpontos címsor-mintája szerint; alatta kezdődik a belső terület).
- `posterDialog.width`: 440 -> 194 (10 px bal margó + 79 px "Poszterméret:"
  + 5 px köz + 90 px mért legördülő + 10 px jobb margó).
- `posterDialog.height`: 206 -> 218 (28 px címsor + 190 px belső terület:
  9 px felső margó + 68 px 4 soros Open Sans tipp + 7 px köz + 20 px
  Poszterméret legördülő + 5 px köz + 20 px Papírméret legördülő + 3 px köz
  + 13 px jelölő + 15 px köz + 21 px gombsor + 9 px alsó margó).
- `posterTip`: x=10, y=37 (28+9), width=174 (194-20), height=68 (4 sor * 17 px).
- `posterSizeLabel` / `posterPaperLabel`: jobbra igazítva a legördülő elé
  5 px közzel (`x = 94 - 5 - szelesseg`), y=114 és y=139 (28+86 és 28+111).
- `posterSizeBox` / `posterPaperBox`: 430x21 és 443x21 -> 90x20 (mért méret),
  x=94 (194-100, 10 px jobb margó), y=112 és y=137 (28+84 és 28+109, 25 px lépés).
- `posterOverlapCheck`: `indicator` 14x14 -> 13x13, padding 0, spacing 4,
  vízszintesen középre igazítva (`x = round((194 - szelesseg) / 2)`), y=160
  (28+132, 23 px lépés a második legördülő tetejétől).
- `posterAcceptButton` / `posterCancelButton`: 38x29 és 57x29 -> 75x21 (mért
  gombsor), 9 px jobb margóval és 4 px közzel (`x = 31` és `x = 110`),
  y=188 (28+160, 28 px lépés a jelölő tetejétől, 9 px alsó margó).

Használat (a repó gyökeréből):

    python3 -B crates/pr-app/referencia/picasapy-poszter/poszter_1222_picasapy.py \
        --picasapy ~/.local/share/picarust-merce/picasapy \
        --munka .tmp/meres_1222
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))

import athelyezes_kep_picasapy as ath

CIM_MAG = 28
BELSO_SZEL = 194
BELSO_MAG = 190
TELJES_SZEL = BELSO_SZEL
TELJES_MAG = CIM_MAG + BELSO_MAG


def _elrendezes_alkalmaz(dlg, frame) -> dict[str, object]:
    from PySide6.QtCore import QObject

    def keres(nev: str):
        targy = dlg.findChild(QObject, nev)
        if targy is None:
            raise RuntimeError(f"hiányzó elem: {nev}")
        return targy

    hdr = dlg.property("header")
    tip = keres("posterTip")
    sz_lbl = keres("posterSizeLabel")
    sz_box = keres("posterSizeBox")
    pp_lbl = keres("posterPaperLabel")
    pp_box = keres("posterPaperBox")
    chk = keres("posterOverlapCheck")
    ok_btn = keres("posterAcceptButton")
    cn_btn = keres("posterCancelButton")

    for tul in ("padding", "topPadding", "bottomPadding", "leftPadding", "rightPadding"):
        dlg.setProperty(tul, 0)
    hdr.setHeight(CIM_MAG)
    dlg.setProperty("width", TELJES_SZEL)
    dlg.setProperty("height", TELJES_MAG)

    for elem in (tip, sz_lbl, sz_box, pp_lbl, pp_box, chk, ok_btn, cn_btn):
        elem.setParentItem(frame)

    tip.setX(10)
    tip.setY(CIM_MAG + 9)
    tip.setWidth(BELSO_SZEL - 20)
    tip.setHeight(68)

    dd_x = BELSO_SZEL - 100  # 94: 90 px legördülő + 10 px jobb margó
    sz_lbl.setX(round(dd_x - 5 - sz_lbl.implicitWidth()))
    sz_lbl.setY(CIM_MAG + 84 + 2)
    sz_box.setX(dd_x)
    sz_box.setY(CIM_MAG + 84)
    sz_box.setWidth(90)
    sz_box.setHeight(20)

    pp_lbl.setX(round(dd_x - 5 - pp_lbl.implicitWidth()))
    pp_lbl.setY(CIM_MAG + 109 + 2)
    pp_box.setX(dd_x)
    pp_box.setY(CIM_MAG + 109)
    pp_box.setWidth(90)
    pp_box.setHeight(20)

    ind = chk.property("indicator")
    ind.setWidth(13)
    ind.setHeight(13)
    for tul in ("leftPadding", "rightPadding", "topPadding", "bottomPadding"):
        chk.setProperty(tul, 0)
    chk.setProperty("spacing", 4)
    chk_szel = round(chk.implicitWidth())
    chk.setX(round((BELSO_SZEL - chk_szel) / 2))
    chk.setY(CIM_MAG + 132)
    chk.setWidth(chk_szel)
    chk.setHeight(17)

    ok_btn.setX(BELSO_SZEL - 163)
    ok_btn.setY(CIM_MAG + 160)
    ok_btn.setWidth(75)
    ok_btn.setHeight(21)

    cn_btn.setX(BELSO_SZEL - 84)
    cn_btn.setY(CIM_MAG + 160)
    cn_btn.setWidth(75)
    cn_btn.setHeight(21)

    return {
        "tip": tip,
        "sz_lbl": sz_lbl,
        "sz_box": sz_box,
        "pp_lbl": pp_lbl,
        "pp_box": pp_box,
        "chk": chk,
        "chk_ind": ind,
        "ok_btn": ok_btn,
        "cn_btn": cn_btn,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path, default=Path(__file__).resolve().parent)
    args = parser.parse_args()

    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    kimenet = args.kimenet.resolve()
    kimenet.mkdir(parents=True, exist_ok=True)

    qt_app, _state, ablak, _keptar = ath._indit(picasapy, munka)

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    def kifejezes(targy, szoveg: str):
        e = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = e.evaluate()
        if e.hasError():
            raise RuntimeError(e.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def keres(gyoker: QObject, nev: str):
        targy = gyoker.findChild(QObject, nev)
        if targy is None:
            raise RuntimeError(f"nincs ilyen elem: {nev}")
        return targy

    bal = Qt.MouseButton.LeftButton
    nincs = Qt.KeyboardModifier.NoModifier

    # Első kép kijelölése
    utak: list[str] = []
    for _ in range(60):
        ath._var(qt_app, 25)
        QTest.mouseClick(ablak, bal, nincs, QPoint(*ath.KEP_PONT))
        ath._var(qt_app)
        utak = str(kifejezes(ablak, "photoActionPaths().join('\\n')")).splitlines()
        if utak:
            break
    if not utak:
        raise RuntimeError("nem sikerült kijelölni képet")

    tetel = keres(ablak, "menuCreatePoster")
    kifejezes(tetel, "triggered()")
    ath._var(qt_app, 30)
    dlg = keres(ablak, "posterDialog")
    if not dlg.property("visible"):
        raise RuntimeError("a PosterCreateDialog nem nyílt meg")

    ci = dlg.property("contentItem")
    frame = ci.parentItem()
    elemek = _elrendezes_alkalmaz(dlg, frame)
    ath._var(qt_app, 20)

    # A középre igazítás frissítése az új mérethez
    dlg.setProperty("x", round((ablak.width() - TELJES_SZEL) / 2))
    dlg.setProperty("y", round((ablak.height() - TELJES_MAG) / 2))
    ath._var(qt_app, 10)

    fp = frame.mapToScene(QPointF(0, 0))
    dx, dy = round(fp.x()), round(fp.y())

    def ment(nev: str, x: int, y: int, sz: int, m: int) -> None:
        kep = ablak.grabWindow().copy(x, y, sz, m)
        if not kep.save(str(kimenet / f"{nev}.png")):
            raise RuntimeError(f"nem menthető: {nev}")

    ment("parbeszed-1222", dx, dy, TELJES_SZEL, TELJES_MAG)

    geometria = [f"posterDialog {dx} {dy} {TELJES_SZEL} {TELJES_MAG}"]
    for kulcs, elem in elemek.items():
        pt = elem.mapToItem(frame, QPointF(0, 0))
        geometria.append(
            f"{kulcs} {pt.x():.1f} {pt.y():.1f} {elem.width():.1f} {elem.height():.1f}"
        )

    # A két lenyíló lista nyitva
    for kulcs, lista_kep in (("sz_box", "lista-meret-1222"), ("pp_box", "lista-papir-1222")):
        box = elemek[kulcs]
        pt = box.mapToScene(QPointF(box.width() / 2, box.height() / 2))
        QTest.mouseClick(ablak, bal, nincs, QPoint(int(pt.x()), int(pt.y())))
        ath._var(qt_app, 30)
        px = round(kifejezes(box, "popup.contentItem.parent.mapToItem(null, 0, 0).x"))
        py = round(kifejezes(box, "popup.contentItem.parent.mapToItem(null, 0, 0).y"))
        psz = round(kifejezes(box, "popup.width"))
        pm = round(kifejezes(box, "popup.height"))
        geometria.append(f"{lista_kep} {px - dx} {py - dy} {psz} {pm}")
        ment(lista_kep, px, py, psz, pm)
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        ath._var(qt_app, 10)

    # Fókuszállapotok (0..4)
    VEZERLOK = ("posterSizeBox", "posterPaperBox", "posterOverlapCheck",
                "posterAcceptButton", "posterCancelButton")
    for i, cel in enumerate(VEZERLOK):
        for _ in range(8):
            QTest.keyClick(ablak, Qt.Key.Key_Tab)
            ath._var(qt_app, 4)
            aktiv = ablak.activeFocusItem()
            talalt = ""
            while aktiv is not None:
                if aktiv.objectName().startswith("poster"):
                    talalt = aktiv.objectName()
                    break
                aktiv = aktiv.parentItem()
            if talalt == cel:
                break
        else:
            raise RuntimeError(f"nem érhető el Tab-bal: {cel}")
        ath._var(qt_app, 10)
        ment(f"fokusz-1222-{i}", dx, dy, TELJES_SZEL, TELJES_MAG)

    szoveg = "\n".join(geometria) + "\n"
    (kimenet / "geometria-1222.txt").write_text(szoveg, encoding="utf-8")
    print(szoveg, flush=True)
    os._exit(0)


if __name__ == "__main__":
    main()
