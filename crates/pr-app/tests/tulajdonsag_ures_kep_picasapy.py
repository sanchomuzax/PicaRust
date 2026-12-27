"""A Tulajdonságok panel PicasaPy-képe kijelölés nélkül (#905): `ures.png`, a panel 276x70-es sávja a szöveggel."""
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
    ablak.setProperty("activeDrawerTab", "properties")
    ath._var(qt_app, 40)
    panel = tk._keres(ablak, "propertiesPanel")
    if panel.property("hasSelection"):
        raise RuntimeError("van kijelölt kép")
    szoveg = next(e for e in tk._bejar(panel) if e.property("visible")
                  and str(e.property("text") or "").startswith("Jelölj ki"))
    print("panel", tk._hely(panel), "szöveg", tk._hely(szoveg))
    QTest.mouseMove(ablak, QPointF(10, 670).toPoint())
    kep = racs._var_allando_kepre(qt_app, ablak)
    kep.copy(722, 300, 276, 70).save(str(kimenet / "ures.png"))
finally:
    state.controller.shutdown()
    state.screen_capture_controller.shutdown()
    state.edit_controller.cancelPendingPreview()
    state.edit_controller.waitForBackgroundWorkers(2.0)
    from picasapy.app import application as app_mod
    app_mod._shutdown_application_qml(state, 0)
