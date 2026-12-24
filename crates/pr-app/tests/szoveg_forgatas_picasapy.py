"""A #725 kijelölt képfeliratának PicasaPy offscreen képreferenciája."""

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
    from PySide6.QtCore import QObject, QPoint, QPointF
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
        hatarido = time.monotonic() + 10.0
        while time.monotonic() < hatarido and not state.edit_controller._photo_id:
            qt_app.processEvents()
            time.sleep(0.05)
        if not state.edit_controller._photo_id:
            viewer.beginEditCurrent()
        _var(qt_app, lambda: bool(state.edit_controller._photo_id), "az aktiv foto betoltese")

        panel = ablak.findChild(QObject, "viewerEditorPanel")
        panel.setProperty("textActive", True)
        edit = state.edit_controller
        edit.enterTextTool()
        edit.setTextDraft("Forgatás")
        edit.setTextFontFamily("Open Sans")
        edit.setTextFontSize(48)
        edit.previewTextPlacement(0.5, 0.35)
        edit.applyText()
        _var(qt_app, lambda: len(edit.property("textOverlayItems")) == 1, "a felirat mentese")
        edit.selectTextOverlay(0)

        knob = ablak.findChild(QObject, "textRotationKnob_0")
        if knob is None:
            raise RuntimeError("a kijelolt felirat forgatokorongja nem talalhato")
        center = knob.mapToScene(
            QPointF(float(knob.property("width")) / 2, float(knob.property("height")) / 2)
        )
        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        x, y = round(center.x()) - 90, round(center.y()) - 90
        if x < 0 or y < 0 or x + 180 > kep.width() or y + 180 > kep.height():
            raise RuntimeError(f"a korong 180x180-as kivagasa kivul esik: ({x},{y})")
        if not kep.copy(x, y, 180, 180).save(str(kimenet / "kijelolt-korong.png")):
            raise RuntimeError("nem mentheto: kijelolt-korong.png")
        (kimenet / "geometria.txt").write_text(
            f"korong-kozepe={center.x():.1f},{center.y():.1f}\n"
            f"kivagas={x},{y},180x180\n",
            encoding="utf-8",
        )
        print(f"korong-kozepe={center.x():.1f},{center.y():.1f}")
        print(f"kivagas={x},{y},180x180")
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve()
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
