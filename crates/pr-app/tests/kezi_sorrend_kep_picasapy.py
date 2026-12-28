"""A húzással átrendezett rács PicasaPy-oldali offscreen referenciája (#970).

Egy mappa három eltérő színű, 640x480-as képpel; a főablak `1000x680`, magyar felület. A
harmadik képre kattintva, majd az első elé ejtve (a rács `ejtsdAzAtrendezest` függvénye, az
ejtés helyével) a sorrend 3-1-2 lesz.
- `elotte.png`: a mappa bélyegképsora a kattintás után;
- `utana.png`: ugyanaz az ejtés után. A kivágás helye: `TERULET`.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/kezi_sorrend_kep_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/kezi_sorrend_munka
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

KESZLET = "picasapy-kezi-sorrend"
HARMADIK_KEP = (720, 300)
SEMLEGES_HELY = (640, 480)
TERULET = (280, 240, 530, 132)
FOLYAM_SZELES = 700
KEPEK = (("a.png", (200, 40, 40)), ("b.png", (40, 160, 60)), ("c.png", (40, 70, 200)))


def keptar_keszit(gyoker: Path, _picasapy: Path) -> None:
    from PIL import Image

    mappa = gyoker / "csalad"
    mappa.mkdir(parents=True, exist_ok=True)
    for nev, szin in KEPEK:
        Image.new("RGB", (640, 480), szin).save(mappa / nev)
        os.utime(mappa / nev, (racs.ALAP_IDO, racs.ALAP_IDO))


def racs_elemek(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from racs_elemek(gyerek)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    try:
        from PySide6.QtCore import Q_ARG, QMetaObject, QPoint, Qt
        from PySide6.QtTest import QTest

        if state.controller.photos.rowCount() == 0:
            state.controller._reload()
        ablak.requestActivate()
        racs._var_allando_kepre(qt_app, ablak)
        QTest.mouseClick(
            ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(*HARMADIK_KEP)
        )
        QTest.mouseMove(ablak, QPoint(*SEMLEGES_HELY))
        elotte = racs._var_allando_kepre(qt_app, ablak)
        feed = next(
            (e for e in racs_elemek(ablak.contentItem()) if hasattr(e, "ejtsdAzAtrendezest")), None
        )
        if feed is None:
            raise RuntimeError("a képfolyam nem található")
        # az ejtés pontja a képfolyam saját koordinátájában: az első cella közepe
        QMetaObject.invokeMethod(
            feed,
            "ejtsdAzAtrendezest",
            *(Q_ARG("QVariant", ertek) for ertek in (0, 3, FOLYAM_SZELES, 60, 60, [])),
        )
        for _ in range(5):
            qt_app.processEvents()
        utana = racs._var_allando_kepre(qt_app, ablak)
        if elotte == utana:
            raise RuntimeError("az ejtés nem változtatott a képen")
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
