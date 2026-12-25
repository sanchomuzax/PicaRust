"""A #716 valódi JPEG-fotós, nem egész arányú PicasaPy-görbemérése.

Használat a munkafa gyökeréből:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
      "$HOME/Documents/PicasaPy/.venv/bin/python" -B \
      crates/pr-app/tests/hisztogram_jpeg_716_picasapy.py \
      --picasapy "$HOME/Documents/PicasaPy" --munka .tmp/716-jpeg \
      --kimenet crates/pr-app/referencia/picasapy-hisztogram-jpeg-716
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import hisztogram_picasapy as alap  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

ABLAK = (1000, 680)
MINTA_MERET = (3201, 2137)
TELJES_LANC = "unsharp2=1,0.000000;"
EREDETI_KEPTAR_KESZIT = racs.keptar_keszit


def meresi_minta(gyoker: Path, kimenet: Path) -> Path:
    """A rögzített CC0-fotóból JPEG-et készít, amely 2560-nál nem egész aránnyal kisebb."""
    from PIL import Image

    forras = gyoker / "referencia" / "picasapy-nezo-627" / "minta.jpg"
    cel = kimenet / "minta-jpeg.jpg"
    with Image.open(forras) as kep:
        kep.convert("RGB").resize(MINTA_MERET, Image.Resampling.LANCZOS).save(
            cel, format="JPEG", quality=91, optimize=True
        )
    return cel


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


def gorbek_merese(foto: Path, kimenet: Path) -> None:
    from picasapy.app.edit_preview import EditPreviewProvider
    from picasapy.ini.filters import parse_filters

    szolgaltato = EditPreviewProvider()
    esetek = (
        ("gorbe-jpeg.tsv", ""),
        ("gorbe-jpeg-invert.tsv", "Invert=1;"),
        ("gorbe-jpeg-fullres.tsv", TELJES_LANC),
    )
    binek = {}
    for nev, lanc in esetek:
        kulcs = nev.removesuffix(".tsv")
        szolgaltato.register(kulcs, foto, parse_filters(lanc))
        binek[nev] = szolgaltato.histogram_for(kulcs)
        binek_irasa(kimenet, nev, binek[nev])
    assert binek["gorbe-jpeg.tsv"] != binek["gorbe-jpeg-fullres.tsv"], (
        "a fotó nem különbözteti meg a 2560-as és a fullres görbét"
    )
    assert binek["gorbe-jpeg.tsv"] != binek["gorbe-jpeg-invert.tsv"], (
        "az invertált fotógörbe nem különbözik a nyitási görbétől"
    )
    print("picasapy_jpeg_gorbek=kesz")


def var_allando_gorbere(qt_app, doboz, masodperc: float = 60.0):
    hatarido = time.monotonic() + masodperc
    utolso, ota = None, time.monotonic()
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        adat = doboz.property("histogramData")
        if adat != utolso:
            utolso, ota = adat, time.monotonic()
        elif adat is not None and time.monotonic() - ota > 0.5:
            return adat
        time.sleep(0.02)
    raise RuntimeError("időtúllépés: a nyitási JPEG-görbe")


def picasapy_keptar(foto: Path):
    def keptar_keszit(gyoker: Path, picasapy: Path):
        kepek = EREDETI_KEPTAR_KESZIT(gyoker, picasapy)
        cel = gyoker / "2024-nyar" / "kep-0.jpg"
        shutil.copyfile(foto, cel)
        os.utime(cel, (1_700_000_000, 1_700_000_000))
        return kepek

    return keptar_keszit


def dobozt_fenykepez(picasapy: Path, foto: Path, munka: Path, kimenet: Path) -> None:
    racs.keptar_keszit = picasapy_keptar(foto)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    try:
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
        var_allando_gorbere(qt_app, doboz)
        kep = racs._var_allando_kepre(qt_app, ablak)
        if not kep.save(str(kimenet / "picasapy-jpeg-nyitaskor-680.png")):
            raise RuntimeError("a JPEG nyitási képernyőkép nem menthető")
        sarok = doboz.mapToScene(QPointF(0, 0))
        (kimenet / "geometria.txt").write_text(
            f"{ABLAK[1]} {round(sarok.x())} {round(sarok.y())} "
            f"{round(doboz.property('width'))} {round(doboz.property('height'))}\n",
            encoding="utf-8",
        )
        print("picasapy_jpeg_doboz=kesz")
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
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    args.munka.mkdir(parents=True, exist_ok=True)
    args.kimenet.mkdir(parents=True, exist_ok=True)
    gyoker = Path(__file__).resolve().parents[1]
    sys.path.insert(0, str(args.picasapy.expanduser().resolve() / "src"))
    foto = meresi_minta(gyoker, args.kimenet)
    gorbek_merese(foto, args.kimenet)
    dobozt_fenykepez(args.picasapy.expanduser().resolve(), foto, args.munka.resolve(), args.kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
