"""A #992 Geocímkék törlése kérdésének PicasaPy-offscreen referenciája.

Magyar főablak 1000x680-ban, a közös próbaképtárral. A szkript az első képet
kijelöli, megnyitja a valódi `clearGeotagConfirm` párbeszédet, és a párbeszéd
kivágását menti `ablak.png` néven a kimeneti mappába. Mellé a
`geometria.txt` a párbeszéd helyét írja (`ablak x y szélesség magasság`).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/geocimke_torles_kep_picasapy_992.py \
        --picasapy <PicasaPy> --munka .tmp/geocimke-torles-992 \
        --kimenet crates/pr-app/referencia/picasapy-geocimke-torles-992
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import athelyezes_kep_picasapy as ath  # noqa: E402


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--picasapy", type=Path, required=True)
    ertelmezo.add_argument("--munka", type=Path, required=True)
    ertelmezo.add_argument("--kimenet", type=Path, required=True)
    args = ertelmezo.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, _state, ablak, _keptar = ath._indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )

    from PySide6.QtCore import QObject, QRect, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    def kifejezes(targy, szoveg: str):
        kif = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = kif.evaluate()
        if kif.hasError():
            raise RuntimeError(kif.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def keres(nev: str):
        return ablak.findChild(QObject, nev)

    # az első kép kijelölése valódi kattintással, mint a többi mérőben
    from PySide6.QtCore import QPoint

    QTest.mouseClick(
        ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier,
        QPoint(*ath.KEP_PONT),
    )
    ath._var(qt_app, 30)
    assert kifejezes(ablak, "selectedIndexes=[0]; selectedIndex=0; selectedIndex") >= 0

    # a párbeszédek lusta betöltésűek: a betöltő ensure() hívása nyitja meg
    parbeszed = keres("clearGeotagConfirm")
    if parbeszed is None:
        betolto = keres("clearGeotagDialogLoader")
        if betolto is None:
            raise RuntimeError("a clearGeotagDialogLoader nem talalhato")
        kifejezes(betolto, "ensure()")
        ath._var(qt_app, 20)
        parbeszed = keres("clearGeotagConfirm")
    if parbeszed is None:
        raise RuntimeError("a clearGeotagConfirm nem talalhato")
    parbeszed.openFor([0])
    ath._var(qt_app, 40)
    if not parbeszed.property("visible"):
        raise RuntimeError("a clearGeotagConfirm nem nyilt meg")
    cim = str(parbeszed.property("title") or "")
    uzenet = str(parbeszed.property("message") or "")
    gombok = []
    for nev in ("clearGeotagYesButton", "clearGeotagNoButton", "clearGeotagCancelButton"):
        gomb = parbeszed.findChild(QObject, nev)
        if gomb is None:
            raise RuntimeError(f"a {nev} nem talalhato")
        gombok.append(str(gomb.property("text")))
    jelolo = parbeszed.findChild(QObject, "clearGeotagRememberCheck")
    if jelolo is None or not jelolo.property("visible"):
        raise RuntimeError("a clearGeotagRememberCheck nem lathato")
    print(f"cim={cim!r} uzenet={uzenet!r} gombok={gombok!r} jelolo={jelolo.property('text')!r}")

    x = kifejezes(parbeszed, "contentItem.parent.mapToItem(null, 0, 0).x")
    y = kifejezes(parbeszed, "contentItem.parent.mapToItem(null, 0, 0).y")
    szel = kifejezes(parbeszed, "width")
    mag = kifejezes(parbeszed, "height")
    sor = f"ablak {x:.0f} {y:.0f} {szel:.0f} {mag:.0f}"
    (args.kimenet / "geometria.txt").write_text(sor + "\n", encoding="utf-8")
    print(sor)
    # rámutatás-árnyék ne legyen a képen: az egér a bal alsó sarokba kerül
    QTest.mouseMove(ablak, QPoint(5, 675))
    ath._var(qt_app, 10)
    kep = ablak.grabWindow().copy(QRect(round(x), round(y), round(szel), round(mag)))
    if not kep.save(str(args.kimenet / "ablak.png")):
        raise RuntimeError("az ablak.png nem mentheto")
    os._exit(0)


if __name__ == "__main__":
    sys.exit(main())
