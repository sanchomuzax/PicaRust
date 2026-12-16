"""A #546 szerkesztőpanel PicasaPy-oldali offscreen képmérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (`1000x680`, magyar felülettel,
Open Sans betűvel), megnyitja az első fotót a nézőben, és menti:
- `picasapy-szerkeszto-alap.png`: alapállapot (nyitott szerkesztőpanel, felső sáv);
- `picasapy-szerkeszto-effekt.png`: az Automatikus szín csempére kattintás után;
- `geometria.txt`: a főbb felületi elemek jelenetbeli (x, y, szélesség, magasság) mérete.

Használat:

    python3 crates/pr-app/tests/szerkeszto_kep_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/picasapy-szerkeszto \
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
import talca_csuszka_picasapy as talca  # noqa: E402


def _elem_geometria(ablak, nev: str) -> tuple[int, int, int, int]:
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

        # Várunk, amíg a néző betölti a képet és elindul a szerkesztő.
        hatarido = time.monotonic() + 10.0
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            if int(viewer.property("currentIndex")) == 0 and bool(state.edit_controller._photo_id):
                break
            time.sleep(0.05)
        if not state.edit_controller._photo_id:
            viewer.beginEditCurrent()
            qt_app.processEvents()
        alap_kep = racs._var_allando_kepre(qt_app, ablak)
        alap_kep.save(str(kimenet / "picasapy-szerkeszto-alap.png"))

        nevek = [
            "viewerTopBar",
            "viewerBackButton",
            "viewerBackIcon",
            "viewerEditorPanel",
            "editTabBar",
            "editTabFixes",
            "editTabFinetune",
            "editTabEffects",
            "editTabEffects2",
            "editTabEffects3",
            "editTabEffects4",
            "fixesToolGrid",
            "editToolCrop",
            "editToolTilt",
            "editToolRedeye",
            "editToolEnhance",
            "editToolAutolight",
            "editToolAutocolor",
            "editToolRetouch",
            "editToolText",
            "fixesFillLightIcon",
            "fixesFillLightLabel",
            "fixesFillSlider",
            "editorGlobalUndoRow",
            "editUndoButton",
            "editRedoButton",
        ]
        geometria_sorok = []
        for nev in nevek:
            x, y, szel, mag = _elem_geometria(ablak, nev)
            sor = f"{nev} {x} {y} {szel} {mag}"
            geometria_sorok.append(sor)
            print(sor)

        # Valódi kattintás az Automatikus szín csempére.
        cx, cy, csz, cmag = _elem_geometria(ablak, "editToolAutocolor")
        QTest.mouseClick(
            ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(cx + csz // 2, cy + cmag // 2),
        )
        effekt_kep = racs._var_allando_kepre(qt_app, ablak)
        effekt_kep.save(str(kimenet / "picasapy-szerkeszto-effekt.png"))

        (kimenet / "geometria.txt").write_text(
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
