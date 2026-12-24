"""A #597 Szöveg panel PicasaPy-oldali offscreen referenciaképe.

Felépíti a futó PicasaPy főablakát kijelző nélkül (1000x680, magyar felülettel),
megnyitja az első fotót a nézőben, valódi kattintással bekapcsolja a Szöveg
eszközt (`editToolText` csempe), és menti:
- `picasapy-szovegpanel.png`: a teljes ablak a nyitott Szöveg panellel
  (`EditorTextPanel.qml`, objectName `textColumn`);
- `picasapy-szovegpanel-magas.png`: ugyanez 1000x920-as ablakban, mert
  680-as magasságnál a bal fiók alján ülő hisztogram-doboz
  (`viewerHistogramBox`, 238x144) a panel alsó részére (Átlátszóság,
  Alkalmaz/Mégse, Mindent töröl) ráfed; magasabb ablakban a panel
  változatlan helyen, teljesen látszik;
- `geometria.txt`: a panel és fő elemei jelenetbeli (x, y, szélesség, magasság)
  mérete, `név x y szélesség magasság` soronként.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/szovegpanel_kep_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/picasapy-szovegpanel
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

NEVEK = [
    "viewerEditorPanel",
    "editToolText",
    "textColumn",
    "textPanelHeader",
    "textCopyCaptionButton",
    "textFontLabel",
    "textFontFamilyBox",
    "textSizeLabel",
    "textFontSizeBox",
    "textStyleLabel",
    "textBoldButton",
    "textItalicButton",
    "textUnderlineButton",
    "textAlignLabel",
    "textAlign_left",
    "textAlign_center",
    "textAlign_right",
    "textFillColorSwatches",
    "textOutlineColorSwatches",
    "textFillDisabledCheck",
    "textOutlineThicknessSlider",
    "textTransparencyLabel",
    "textOpacitySlider",
    "textApplyButton",
    "textCancelButton",
    "textRemoveAllButton",
    "viewerHistogramBox",
]


def _geometria(ablak, nev: str) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QObject, QPointF

    elem = ablak.findChild(QObject, nev)
    if elem is None:
        raise RuntimeError(f"nem talalhato QML elem: {nev}")
    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        round(float(sarok.x())),
        round(float(sarok.y())),
        round(float(elem.property("width"))),
        round(float(elem.property("height"))),
    )


def _var(qt_app, feltetel, leiras: str, hatarido_s: float = 10.0) -> None:
    hatarido = time.monotonic() + hatarido_s
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if feltetel():
            return
        time.sleep(0.05)
    raise RuntimeError(f"idotullepes: {leiras}")


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject, QPoint, Qt
    from PySide6.QtTest import QTest

    try:
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.openPhotoViewer(0)

        _var(
            qt_app,
            lambda: ablak.findChild(QObject, "photoViewer") is not None
            and ablak.findChild(QObject, "viewerEditorPanel") is not None,
            "a nezo betoltese",
        )
        viewer = ablak.findChild(QObject, "photoViewer")
        # A szerkesztő-mérő mintája: ha a szerkesztő nem indul magától,
        # a néző `beginEditCurrent` hívása indítja.
        hatarido = time.monotonic() + 10.0
        while time.monotonic() < hatarido and not state.edit_controller._photo_id:
            qt_app.processEvents()
            time.sleep(0.05)
        if not state.edit_controller._photo_id:
            viewer.beginEditCurrent()
        _var(
            qt_app,
            lambda: int(viewer.property("currentIndex")) == 0
            and bool(state.edit_controller._photo_id),
            "a szerkeszto inditasa",
        )

        # Valódi kattintás a Szöveg csempére.
        cx, cy, csz, cmag = _geometria(ablak, "editToolText")
        QTest.mouseClick(
            ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(cx + csz // 2, cy + cmag // 2),
        )
        panel = ablak.findChild(QObject, "viewerEditorPanel")
        _var(qt_app, lambda: bool(panel.property("textActive")), "a Szoveg panel megnyilasa")
        oszlop = ablak.findChild(QObject, "textColumn")
        if oszlop is None or not bool(oszlop.property("visible")):
            raise RuntimeError("a textColumn nem latszik")

        # Rámutatás-árnyék és súgó ne legyen a képen: az egér a menüsor üres
        # részére kerül.
        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        if not kep.save(str(kimenet / "picasapy-szovegpanel.png")):
            raise RuntimeError("nem mentheto: picasapy-szovegpanel.png")

        sorok = []
        for nev in NEVEK:
            x, y, szel, mag = _geometria(ablak, nev)
            sor = f"{nev} {x} {y} {szel} {mag}"
            sorok.append(sor)
            print(sor)

        # Magasabb ablak: a hisztogram-doboz lejjebb kerül, a panel egésze
        # látszik; a panel helye és mérete változatlan kell legyen.
        ablak.resize(racs.SZELES, 920)
        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        if not kep.save(str(kimenet / "picasapy-szovegpanel-magas.png")):
            raise RuntimeError("nem mentheto: picasapy-szovegpanel-magas.png")
        for nev in ("textColumn", "viewerHistogramBox"):
            x, y, szel, mag = _geometria(ablak, nev)
            sor = f"{nev}-magas {x} {y} {szel} {mag}"
            sorok.append(sor)
            print(sor)
        (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")

    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ["PICASAPY_ROOT"])
        if os.environ.get("PICASAPY_ROOT")
        else Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-szovegpanel",
    )
    args = parser.parse_args()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
