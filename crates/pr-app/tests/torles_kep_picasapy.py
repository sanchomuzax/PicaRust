import os, sys
from pathlib import Path
sys.path.insert(0, "crates/pr-app/tests")
import athelyezes_kep_picasapy as ath
from PySide6.QtCore import QObject, QPoint, Qt
from PySide6.QtQml import QQmlExpression, qmlContext
from PySide6.QtTest import QTest
picasapy = Path(os.environ.get("PICASAPY_ROOT", ".")).expanduser().resolve()
munka = Path(os.environ.get("TORLES_MUNKA", ".tmp/picasapy-torles")).resolve()
kimenet = Path("crates/pr-app/referencia/picasapy-torles"); kimenet.mkdir(parents=True, exist_ok=True)
qt_app, state, ablak, keptar = ath._indit(picasapy, munka)
def kifejezes(targy, szoveg):
    e = QQmlExpression(qmlContext(targy), targy, szoveg); ertek = e.evaluate()
    assert not e.hasError(), e.error().toString()
    return ertek[0] if isinstance(ertek, tuple) else ertek
QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(*ath.KEP_PONT))
ath._var(qt_app, 30)
assert kifejezes(ablak, "selectedIndexes=[0]; selectedIndex=0; selectedIndex") >= 0
parbeszedek = kifejezes(ablak, "fileOpsDialogs.ensure()")
kep = str(keptar / "2024-nyar" / "kep-0.jpg")
d = parbeszedek.findChild(QObject, "deleteConfirmDialog"); assert d is not None
kifejezes(d, f'openFor(["{kep}"])'); ath._var(qt_app, 30)
x = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).x")
y = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).y")
sz = kifejezes(d, "width"); m = kifejezes(d, "height")
(kimenet / "geometria.txt").write_text(f"torles-megerosites {x:.0f} {y:.0f} {sz:.0f} {m:.0f}\n", encoding="utf-8")
assert ablak.grabWindow().save(str(kimenet / "picasapy-torles-megerosites.png"))
os._exit(0)
