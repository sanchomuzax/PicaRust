"""A #722 PicasaPy-offscreen referenciája: a végleges törlés külön kérdése (`ImmediateDeleteDialog`).

Magyar főablak 1000x680-ban, a párbeszéd nyitáskor a Mégse gombot fókuszálja; a szkript ezt
ellenőrzi is, mielőtt képet vesz. A kép mellé a `geometria-azonnali.txt` a párbeszéd és a két
gomb helyét írja (`név x y szélesség magasság`).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software PICASAPY_ROOT=<PicasaPy> \
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/torles_azonnali_kep_picasapy.py
"""

import os
import sys
from pathlib import Path

sys.path.insert(0, "crates/pr-app/tests")
import athelyezes_kep_picasapy as ath
from PySide6.QtCore import QObject, QPoint, Qt
from PySide6.QtQml import QQmlExpression, qmlContext
from PySide6.QtTest import QTest

picasapy = Path(os.environ.get("PICASAPY_ROOT", ".")).expanduser().resolve()
munka = Path(os.environ.get("TORLES_MUNKA", ".meres/picasapy-torles-azonnali")).resolve()
kimenet = Path("crates/pr-app/referencia/picasapy-torles")
kimenet.mkdir(parents=True, exist_ok=True)
qt_app, state, ablak, keptar = ath._indit(picasapy, munka)


def kifejezes(targy, szoveg):
    kif = QQmlExpression(qmlContext(targy), targy, szoveg)
    ertek = kif.evaluate()
    assert not kif.hasError(), kif.error().toString()
    return ertek[0] if isinstance(ertek, tuple) else ertek


QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier,
                 QPoint(*ath.KEP_PONT))
ath._var(qt_app, 30)
assert kifejezes(ablak, "selectedIndexes=[0]; selectedIndex=0; selectedIndex") >= 0
parbeszedek = kifejezes(ablak, "fileOpsDialogs.ensure()")
kep = str(keptar / "2024-nyar" / "kep-0.jpg")
kifejezes(parbeszedek, f'askImmediateDeletion("{kep}")')
ath._var(qt_app, 40)
d = parbeszedek.findChild(QObject, "immediateDeleteDialog")
assert d is not None and d.property("visible")
megse = d.findChild(QObject, "immediateDeleteCancelButton")
torles = d.findChild(QObject, "immediateDeleteYesButton")
assert megse is not None and torles is not None
assert megse.property("activeFocus"), "a Mégse gomb nincs fókuszban"
sorok = []
for nev, targy, hely in (
    ("parbeszed", d, "contentItem.parent.mapToItem(null, 0, 0)"),
    ("torles", torles, "mapToItem(null, 0, 0)"),
    ("megse", megse, "mapToItem(null, 0, 0)"),
):
    x = kifejezes(targy, f"{hely}.x")
    y = kifejezes(targy, f"{hely}.y")
    szel = kifejezes(targy, "width")
    mag = kifejezes(targy, "height")
    sorok.append(f"{nev} {x:.0f} {y:.0f} {szel:.0f} {mag:.0f}")
(kimenet / "geometria-azonnali.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
assert ablak.grabWindow().save(str(kimenet / "picasapy-torles-azonnali.png"))
os._exit(0)
