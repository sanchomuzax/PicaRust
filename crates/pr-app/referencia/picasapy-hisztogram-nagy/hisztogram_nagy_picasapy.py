"""A #716 nagy képes görbéi és dobozképe a PicasaPy futásából.

A binek a PicasaPy saját előnézeti útján (`EditPreviewProvider.register`, majd
`histogram_for`) készülnek, a képernyőkép a futó PicasaPy ablakából.

Használat a munkafa gyökeréből:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
      "$HOME/Documents/PicasaPy/.venv/bin/python" -B \
      crates/pr-app/referencia/picasapy-hisztogram-nagy/hisztogram_nagy_picasapy.py \
      --picasapy "$HOME/.local/share/picarust-merce/picasapy" \
      --munka .tmp/hisztogram-nagy \
      --kimenet crates/pr-app/referencia/picasapy-hisztogram-nagy
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
import hisztogram_picasapy as alap  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

#: A 2560 fölötti kép: a hosszabb oldal pontosan a kétszerese, ezért a 2x2-es
#: blokkok kicsinyítése mindkét programban képpontra ugyanaz.
NAGY_SZEL, NAGY_MAG = 5120, 2880
#: A teljes felbontást igénylő lánc próbaképe: egy képpontos csíkok.
CSIK_SZEL, CSIK_MAG = 4000, 100
#: `fullres` jelzésű, nulla erősséggel a képet változatlanul hagyó szűrő.
TELJES_LANC = "unsharp2=1,0.000000;"
DERITOFENY = 0.5
ABLAK = (1000, 680)
EREDETI_KEPTAR_KESZIT = racs.keptar_keszit


def nagy_minta():
    import numpy as np

    y, x = np.mgrid[0 : NAGY_MAG // 2, 0 : NAGY_SZEL // 2]
    kep = np.empty((NAGY_MAG // 2, NAGY_SZEL // 2, 3), dtype=np.uint8)
    kep[:, :, 0] = (x * 32 // (NAGY_SZEL // 2)) * 8
    kep[:, :, 1] = (y * 32 // (NAGY_MAG // 2)) * 8
    # az 5 értékű kék minta a ritkított mintavételben is minden értékét megtartja,
    # tetszőleges kicsinyítésnél viszont köztes értékekké mosódik
    kep[:, :, 2] = ((x * 7 + y * 3) % 5) * 60
    return kep.repeat(2, axis=0).repeat(2, axis=1)


def csik_minta():
    import numpy as np

    kep = np.zeros((CSIK_MAG, CSIK_SZEL, 3), dtype=np.uint8)
    kep[:, ::4] = 255
    return kep


def binek_irasa(kimenet: Path, nev: str, binek) -> None:
    (kimenet / nev).write_text(
        "".join(
            f"{csatorna}\t{index}\t{float(ertek):.17g}\n"
            for csatorna in ("r", "g", "b")
            for index, ertek in enumerate(binek[csatorna])
            if ertek
        ),
        encoding="utf-8",
    )


def bineket_mer(munka: Path, kimenet: Path) -> None:
    import numpy as np
    from picasapy.app.edit_preview import EditPreviewProvider
    from picasapy.app.edit_preview_source import _decode_source
    from picasapy.ini.filters import parse_filters

    nagy = kimenet / "minta.png"
    csik = kimenet / "fullres-minta.png"
    # a 2560-as dekódolás a blokkok pontos felezése, nincs köztes érték
    assert np.array_equal(_decode_source(nagy), nagy_minta()[::2, ::2])

    szolgaltato = EditPreviewProvider()
    szolgaltato.register("invert", nagy, parse_filters("Invert=1;"))
    binek_irasa(kimenet, "gorbe-invert.tsv", szolgaltato.histogram_for("invert"))
    szolgaltato.register("kicsi", csik, ())
    szolgaltato.register("teljes", csik, parse_filters(TELJES_LANC))
    kicsi = szolgaltato.histogram_for("kicsi")
    teljes = szolgaltato.histogram_for("teljes")
    assert kicsi != teljes, "a teljes felbontású görbe nem különbözik a 2560-astól"
    binek_irasa(kimenet, "gorbe-fullres.tsv", teljes)
    print("picasapy_binek=kesz")


def keptar_keszit(gyoker: Path, picasapy: Path):
    from PIL import Image

    kepek = EREDETI_KEPTAR_KESZIT(gyoker, picasapy)
    (gyoker / "2024-nyar" / "kep-0.jpg").unlink()
    ut = gyoker / "2024-nyar" / "kep-0.png"
    Image.fromarray(nagy_minta(), mode="RGB").save(ut, format="PNG", optimize=True)
    ido = 1_700_000_000
    os.utime(ut, (ido, ido))
    return kepek


def var_allando_gorbere(qt_app, doboz, regi, masodperc: float = 60.0):
    """Megvárja, amíg a doboz adata eltér a régitől, és fél másodpercig állandó."""
    hatarido = time.monotonic() + masodperc
    utolso, ota = None, time.monotonic()
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        adat = doboz.property("histogramData")
        if adat != utolso:
            utolso, ota = adat, time.monotonic()
        elif adat != regi and time.monotonic() - ota > 0.5:
            return adat
        time.sleep(0.02)
    raise RuntimeError("időtúllépés: a Derítőfény görbéje")


def dobozt_fenykepez(picasapy: Path, munka: Path, kimenet: Path) -> None:
    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    try:
        bineket_mer(munka, kimenet)
        ablak.resize(*ABLAK)
        alap.varj(qt_app, lambda: round(ablak.height()) == ABLAK[1], "ablakméret")
        alap.varj(qt_app, lambda: state.controller.photos.rowCount() > 0, "a képmodell")
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)
        cel = alap.qml_vizualis_elem(ablak.contentItem(), "thumbMouseArea", 0)
        if cel is None:
            raise RuntimeError("a rács első bélyegképe nem található")
        sarok = cel.mapToScene(QPointF(0, 0))
        pont = QPoint(
            round(float(sarok.x()) + float(cel.property("width")) / 2),
            round(float(sarok.y()) + float(cel.property("height")) / 2),
        )
        QTest.mouseDClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
        alap.varj(
            qt_app,
            lambda: ablak.findChild(QObject, "photoViewer") is not None
            and bool(state.edit_controller._photo_id),
            "a képnéző megnyitása",
            60.0,
        )
        doboz = alap.qml_vizualis_elem(ablak.contentItem(), "viewerHistogramBox")
        if doboz is None:
            raise RuntimeError("a HistogramBox nem található a képnézőben")
        nyitaskor = var_allando_gorbere(qt_app, doboz, None)
        state.edit_controller.previewFixesFill(DERITOFENY)
        adat = var_allando_gorbere(qt_app, doboz, nyitaskor)
        binek_irasa(kimenet, "gorbe-derito.tsv", adat)
        kep = racs._var_allando_kepre(qt_app, ablak)
        if not kep.save(str(kimenet / "picasapy-hisztogram-nagy-680.png")):
            raise RuntimeError("a képernyőkép nem menthető")
        sarok = doboz.mapToScene(QPointF(0, 0))
        geometria = (
            f"{ABLAK[1]} {round(sarok.x())} {round(sarok.y())} "
            f"{round(doboz.property('width'))} {round(doboz.property('height'))}\n"
        )
        (kimenet / "geometria.txt").write_text(geometria, encoding="utf-8")
        print(f"picasapy_doboz={geometria.strip()}")
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path, default=Path(__file__).resolve().parent)
    args = parser.parse_args()
    from PIL import Image

    kimenet = args.kimenet.resolve()
    kimenet.mkdir(parents=True, exist_ok=True)
    Image.fromarray(nagy_minta(), mode="RGB").save(kimenet / "minta.png", optimize=True)
    Image.fromarray(csik_minta(), mode="RGB").save(
        kimenet / "fullres-minta.png", optimize=True
    )
    dobozt_fenykepez(args.picasapy.expanduser().resolve(), args.munka.resolve(), kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
