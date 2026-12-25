"""A #725 kijelölt képfeliratának PicasaPy offscreen képreferenciája.

Ugyanaz az állapot, mint a Rust-próbáé: "Forgatás" felirat (Open Sans, 48) a
320x240-es kép (0,5; 0,35) pontján, kijelölve; majd a fogantyút valódi
egérhúzással 90 fokra forgatva. A kivágás a 0 fokos kék keret
befoglalójának közepére igazodik, mindkét oldalon ugyanígy.
"""

from __future__ import annotations

import argparse
import math
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

KEK = (74, 144, 226)


def _var(qt_app, feltetel, leiras: str, hatarido_s: float = 10.0) -> None:
    hatarido = time.monotonic() + hatarido_s
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if feltetel():
            return
        time.sleep(0.05)
    raise RuntimeError(f"idotullepes: {leiras}")


def _lathato_elem(gyoker, nev: str):
    """A Repeater elemei csak a látható fában vannak, a QObject-fában nem."""
    if gyoker.objectName() == nev:
        return gyoker
    for gyerek in gyoker.childItems():
        talalat = _lathato_elem(gyerek, nev)
        if talalat is not None:
            return talalat
    return None


def _kek_kozepe(kep) -> tuple[int, int]:
    """A kék keret befoglalójának közepe (lefelé kerekítve)."""
    xs: list[int] = []
    ys: list[int] = []
    for y in range(kep.height()):
        for x in range(kep.width()):
            szin = kep.pixelColor(x, y)
            if (szin.red(), szin.green(), szin.blue()) == KEK:
                xs.append(x)
                ys.append(y)
    if not xs:
        raise RuntimeError("nincs kek keret a kepen")
    return (min(xs) + max(xs)) // 2, (min(ys) + max(ys)) // 2


def _ment(kep, kozep: tuple[int, int], szel: int, mag: int, ut: Path) -> str:
    x, y = kozep[0] - szel // 2, kozep[1] - mag // 2
    if x < 0 or y < 0 or x + szel > kep.width() or y + mag > kep.height():
        raise RuntimeError(f"a kivagas kivul esik: ({x},{y},{szel}x{mag})")
    if not kep.copy(x, y, szel, mag).save(str(ut)):
        raise RuntimeError(f"nem mentheto: {ut.name}")
    return f"{ut.name}={x},{y},{szel}x{mag}"


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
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
        _var(
            qt_app,
            lambda: _lathato_elem(ablak.contentItem(), "textRotationHandle_0") is not None,
            "a forgatofogantyu megjelenese",
        )
        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        kozep = _kek_kozepe(kep)
        sorok = [_ment(kep, kozep, 340, 180, kimenet / "kijelolt-0.png")]

        # Üresre törölt szöveg: a kijelölés 16 képpontos, a fogantyú marad.
        edit.setTextDraft("")
        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        sorok.append(_ment(kep, kozep, 340, 180, kimenet / "ures-0.png"))
        ures = _lathato_elem(ablak.contentItem(), "textRotationHandle_0")
        hely = ures.mapToScene(QPointF(12.0, 12.0))
        sorok.append(f"ures_fogantyu={hely.x() - kozep[0]},{hely.y() - kozep[1]}")
        edit.setTextDraft("Forgatás")
        QTest.mouseMove(ablak, QPoint(520, 14))
        racs._var_allando_kepre(qt_app, ablak)

        fogantyu = _lathato_elem(ablak.contentItem(), "textRotationHandle_0")
        pont = fogantyu.mapToScene(QPointF(12.0, 12.0))
        sugar = math.hypot(pont.x() - kozep[0], pont.y() - kozep[1])
        bal = Qt.MouseButton.LeftButton
        nincs = Qt.KeyboardModifier.NoModifier
        QTest.mousePress(ablak, bal, nincs, pont.toPoint())
        # Egyetlen mozdulat a végpontra, ahogy a PicasaPy saját próbája: a
        # felirat újraépítése után a fogantyú nem kap több mozgást.
        cel = QPoint(kozep[0], round(kozep[1] + sugar))
        QTest.mouseMove(ablak, cel, 100)
        QTest.mouseRelease(ablak, bal, nincs, cel)
        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        forgatas = edit.property("textOverlayItems")[0]["rotation"]
        if abs(forgatas - math.pi / 2) > 0.02:
            raise RuntimeError(f"a forgatas nem 90 fok: {forgatas}")
        # A forgatás a közepet helyben hagyja; a forgatott keret élsimított,
        # ezért a kivágás a 0 fokos keret közepéhez igazodik.
        sorok.append(_ment(kep, kozep, 180, 340, kimenet / "kijelolt-90.png"))
        sorok.append(f"kozep={kozep[0]},{kozep[1]}")
        (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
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
