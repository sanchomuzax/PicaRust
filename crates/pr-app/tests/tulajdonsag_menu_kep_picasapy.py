"""A Tulajdonságok panel jobb gombos menüjének PicasaPy-képe (#972)."""
import argparse, os, shutil
from pathlib import Path
import athelyezes_kep_picasapy as ath
import racs_kep_picasapy as racs
import tulajdonsag_kep_picasapy as tk

parser = argparse.ArgumentParser()
parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
parser.add_argument("--munka", required=True, type=Path)
parser.add_argument("--kimenet", type=Path, default=Path("crates/pr-app/referencia/picasapy-tulajdonsagok"))
args = parser.parse_args()
picasapy, munka, kimenet = args.picasapy.resolve(), args.munka.resolve(), args.kimenet.resolve()
minta = kimenet / "minta"
if munka.exists():
    shutil.rmtree(munka)
munka.mkdir(parents=True)
ath.racs.keptar_keszit = lambda keptar, _p: tk._keptar_masol(minta, keptar)
qt_app, state, ablak, _keptar = ath._indit(picasapy, munka)
try:
    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtTest import QTest
    tk._semleges_utvonal()
    if state.controller.photos.rowCount() != len(tk.FAJLOK):
        state.controller._reload(); ath._var(qt_app, 30)
    terulet = next(e for e in tk._bejar(ablak) if e.objectName() == "thumbMouseArea"
                   and e.parent() is not None and int(e.parent().property("index")) == 0)
    x, y, sz, m = tk._hely(terulet)
    pont = QPointF(x + sz / 2, y + m / 2).toPoint()
    QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    ath._var(qt_app, 20)
    QTest.keyClick(ablak, Qt.Key.Key_Return, Qt.KeyboardModifier.AltModifier)
    ath._var(qt_app, 40)
    assert ablak.property("activeDrawerTab") == "properties"
    panel = tk._keres(ablak, "propertiesPanel")
    # a "Fényképezőgép dátuma" sor: a tétele mindkét programban élő; a menü a kurzorhoz nyílik, ami
    # offscreen módban a bal felső sarok, ezért csak a menü tartalma mérhető, a helye nem
    lista = tk._keres(panel, "propertyList")
    sor = next(e for e in tk._bejar(lista) if e.property("text") == "Fényképezőgép dátuma").parentItem()
    x, y, sz, m = tk._hely(sor)
    pont = QPointF(x + sz / 2, y + m / 2).toPoint()
    QTest.mouseMove(ablak, pont); qt_app.processEvents()
    QTest.mouseClick(ablak, Qt.MouseButton.RightButton, Qt.KeyboardModifier.NoModifier, pont)
    ath._var(qt_app, 30)
    kep = racs._var_allando_kepre(qt_app, ablak)
    tetel = tk._keres(ablak, "propertiesMenuAdjustTimestamp")
    x, y, sz, m = (round(ertek) for ertek in tk._hely(tetel))
    kep.copy(x, y, sz, m).save(str(kimenet / "menu-datum.png"))
    print(f"kész: menu-datum.png, a tétel {x} {y} {sz} {m}")
finally:
    state.controller.shutdown()
    state.screen_capture_controller.shutdown()
    state.edit_controller.cancelPendingPreview()
    state.edit_controller.waitForBackgroundWorkers(2.0)
    from picasapy.app import application as app_mod
    app_mod._shutdown_application_qml(state, 0)
