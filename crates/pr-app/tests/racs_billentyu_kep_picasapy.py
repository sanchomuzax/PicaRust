"""A billentyűvel léptetett rácskijelölés PicasaPy-oldali offscreen referenciája (#1023).

A `kereses_felulet_tesztek.rs` képtárának első mappája azonos arányú és színű, de 640x480-as
képekkel (a 48x36-osat a PicasaPy nem mutatja); a főablak `1000x680`, magyar felület. Kattintás az első
képre, majd valódi Jobbra és Shift+Jobbra; utána a második és a harmadik kép kijelölt.
- `elotte.png`: a mappa bélyegképsora a kattintás után, az első kép kijelölt;
- `utana.png`: ugyanaz a két billentyű után. A kivágás helye: `TERULET`.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/racs_billentyu_kep_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/billentyu_munka
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

KESZLET = "picasapy-racs-billentyu"
ELSO_KEP = (360, 300)
SEMLEGES_HELY = (640, 480)
TERULET = (280, 240, 530, 132)
KEPEK = ("kutya.png", "tenger-este.png", "Árvíz.png")


def keptar_keszit(gyoker: Path, _picasapy: Path) -> None:
    from PIL import Image

    mappa = gyoker / "csalad"
    mappa.mkdir(parents=True, exist_ok=True)
    for nev in KEPEK:
        Image.new("RGB", (640, 480), (40, 90, 160)).save(mappa / nev)
        os.utime(mappa / nev, (racs.ALAP_IDO, racs.ALAP_IDO))


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    try:
        from PySide6.QtCore import QPoint, Qt
        from PySide6.QtTest import QTest

        if state.controller.photos.rowCount() == 0:
            state.controller._reload()
        ablak.requestActivate()
        racs._var_allando_kepre(qt_app, ablak)
        QTest.mouseClick(
            ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(*ELSO_KEP)
        )
        QTest.mouseMove(ablak, QPoint(*SEMLEGES_HELY))
        elotte = racs._var_allando_kepre(qt_app, ablak)
        for modosito in (
            Qt.KeyboardModifier.NoModifier,
            Qt.KeyboardModifier.ShiftModifier,
        ):
            QTest.keyClick(ablak, Qt.Key.Key_Right, modosito)
            for _ in range(5):
                qt_app.processEvents()
        utana = racs._var_allando_kepre(qt_app, ablak)
        if elotte == utana:
            raise RuntimeError("a billentyűk nem változtattak a képen")
        for nev, kep in (("elotte", elotte), ("utana", utana)):
            if not kep.copy(*TERULET).save(str(kimenet / f"{nev}.png")):
                raise RuntimeError("a képernyőkép nem menthető")
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / KESZLET,
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())


if __name__ == "__main__":
    main()
