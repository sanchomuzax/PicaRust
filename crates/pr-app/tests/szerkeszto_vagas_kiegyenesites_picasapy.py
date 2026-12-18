"""A #552 Vágás és Kiegyenesítés eszköz PicasaPy-oldali offscreen képmérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (`1000x680`, magyar felülettel,
Open Sans betűvel), megnyitja az első fotót a nézőben, és menti:
- `picasapy-szerkeszto-vagas-alap.png`: a Fotó vágása panel alapállapota;
- `picasapy-szerkeszto-vagas-lista.png`: a képarány-legördülő kinyitva;
- `picasapy-szerkeszto-vagas-kijeloles.png`: húzott vágáskerettel a képen;
- `picasapy-szerkeszto-kiegyenesites.png`: a Kiegyenesítés rácsa és csúszkája (0-nál);
- `picasapy-szerkeszto-kiegyenesites-huzva.png`: a Kiegyenesítés csúszkája elhúzva;
- `geometria-vagas-kiegyenesites.txt`: a főbb felületi elemek jelenetbeli geometriája.

Használat:

    python3 crates/pr-app/tests/szerkeszto_vagas_kiegyenesites_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/picasapy-vagas-kiegyenesites \
        --kimenet crates/pr-app/referencia/picasapy-szerkeszto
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
import szerkeszto_kep_picasapy as szerk  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402


def _kattint_elem(qt_app, ablak, nev: str) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    x, y, szel, mag = szerk._elem_geometria(ablak, nev)
    QTest.mouseClick(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(x + szel // 2, y + mag // 2),
    )
    return (x, y, szel, mag)


def _huz(qt_app, ablak, x1: int, y1: int, x2: int, y2: int, lepesek: int = 8) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(x1, y1))
    qt_app.processEvents()
    for i in range(1, lepesek + 1):
        px = round(x1 + (x2 - x1) * (i / lepesek))
        py = round(y1 + (y2 - y1) * (i / lepesek))
        QTest.mouseMove(ablak, QPoint(px, py))
        qt_app.processEvents()
        time.sleep(0.015)
    QTest.mouseRelease(
        ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(x2, y2)
    )
    qt_app.processEvents()


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject

    try:
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.openPhotoViewer(0)

        hatarido = time.monotonic() + 10.0
        viewer = None
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            viewer = ablak.findChild(QObject, "photoViewer")
            if viewer is not None and ablak.findChild(QObject, "viewerEditorPanel") is not None:
                break
            time.sleep(0.05)
        if viewer is None:
            raise RuntimeError("a photoViewer nem toltodott be")

        hatarido = time.monotonic() + 10.0
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            if int(viewer.property("currentIndex")) == 0 and bool(state.edit_controller._photo_id):
                break
            time.sleep(0.05)
        if not state.edit_controller._photo_id:
            viewer.beginEditCurrent()
            qt_app.processEvents()
        racs._var_allando_kepre(qt_app, ablak)

        geometria_sorok = []

        # 1. Vágás eszköz megnyitása
        _kattint_elem(qt_app, ablak, "editToolCrop")
        vagas_alap = racs._var_allando_kepre(qt_app, ablak)
        vagas_alap.save(str(kimenet / "picasapy-szerkeszto-vagas-alap.png"))

        vagas_nevek = [
            "cropColumn",
            "cropGuideText",
            "cropAspectComboRow",
            "cropAspectCombo",
            "cropDeleteCustom",
            "cropSuggestionRow",
            "cropSuggestion0",
            "cropSuggestion1",
            "cropSuggestion2",
            "cropRotateButton",
            "cropPreviewButton",
            "cropResetButton",
            "cropApplyButton",
            "cropCancelButton",
            "cropOverlay",
        ]
        for nev in vagas_nevek:
            x, y, szel, mag = szerk._elem_geometria(ablak, nev)
            sor = f"{nev} {x} {y} {szel} {mag}"
            geometria_sorok.append(sor)
            print(sor)

        # 2. Képarány-legördülő kinyitása
        _kattint_elem(qt_app, ablak, "cropAspectCombo")
        vagas_lista = racs._var_allando_kepre(qt_app, ablak)
        vagas_lista.save(str(kimenet / "picasapy-szerkeszto-vagas-lista.png"))
        for nev in ("cropAspectList", "cropAspectColumn", "cropAspectAddRow"):
            x, y, szel, mag = szerk._elem_geometria(ablak, nev)
            sor = f"{nev} {x} {y} {szel} {mag}"
            geometria_sorok.append(sor)
            print(sor)

        # Bezárjuk a listát, majd kijelölést húzunk a képen
        _kattint_elem(qt_app, ablak, "cropAspectCombo")
        racs._var_allando_kepre(qt_app, ablak)
        ox, oy, osz, omag = szerk._elem_geometria(ablak, "cropOverlay")
        _huz(
            qt_app,
            ablak,
            ox + round(osz * 0.2),
            oy + round(omag * 0.2),
            ox + round(osz * 0.75),
            oy + round(omag * 0.75),
        )
        vagas_kijel = racs._var_allando_kepre(qt_app, ablak)
        vagas_kijel.save(str(kimenet / "picasapy-szerkeszto-vagas-kijeloles.png"))
        x, y, szel, mag = szerk._elem_geometria(ablak, "cropSelection")
        sor = f"cropSelection {x} {y} {szel} {mag}"
        geometria_sorok.append(sor)
        print(sor)

        # Kilépés a Vágásból (Mégse)
        _kattint_elem(qt_app, ablak, "cropCancelButton")
        racs._var_allando_kepre(qt_app, ablak)

        # 3. Kiegyenesítés megnyitása
        _kattint_elem(qt_app, ablak, "editToolTilt")
        kiegy_alap = racs._var_allando_kepre(qt_app, ablak)
        kiegy_alap.save(str(kimenet / "picasapy-szerkeszto-kiegyenesites.png"))

        for nev in (
            "straightenGridOverlay",
            "editorToolBar",
            "toolSliderContainer",
            "tiltSlider",
            "tiltApplyGapSpacer",
            "tiltApplyButton",
            "tiltCancelButton",
        ):
            x, y, szel, mag = szerk._elem_geometria(ablak, nev)
            sor = f"{nev} {x} {y} {szel} {mag}"
            geometria_sorok.append(sor)
            print(sor)

        # 4. Kiegyenesítés csúszka elhúzása
        sx, sy, ssz, smag = szerk._elem_geometria(ablak, "tiltSlider")
        _huz(qt_app, ablak, sx + ssz // 2, sy + smag // 2, sx + round(ssz * 0.8), sy + smag // 2)
        kiegy_huzva = racs._var_allando_kepre(qt_app, ablak)
        kiegy_huzva.save(str(kimenet / "picasapy-szerkeszto-kiegyenesites-huzva.png"))

        (kimenet / "geometria-vagas-kiegyenesites.txt").write_text(
            "\n".join(geometria_sorok) + "\n", encoding="utf-8"
        )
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
        / "picasapy-szerkeszto",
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
