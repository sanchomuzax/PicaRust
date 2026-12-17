"""A #550 paraméterpanelenek PicasaPy-oldali, offscreen referenciái."""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import effektfulek_kep_picasapy as fulek  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    minta = kimenet / "minta.jpg"
    fulek.minta_keszit(minta)
    eredeti_keptar_keszit = racs.keptar_keszit

    def keptar_keszit(gyoker: Path, forras: Path, *args) -> list:
        eredmeny = eredeti_keptar_keszit(gyoker, forras, *args)
        cel = gyoker / fulek.ELSO_KEP
        cel.write_bytes(minta.read_bytes())
        os.utime(cel, (racs.ALAP_IDO, racs.ALAP_IDO))
        return eredmeny

    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QObject

    try:
        fulek._varj(qt_app, lambda: state.controller.photos.rowCount() > 0, 90.0)
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.openPhotoViewer(0)
        racs._var_allando_kepre(qt_app, ablak)
        viewer = ablak.findChild(QObject, "photoViewer")
        if not state.edit_controller._photo_id:
            viewer.beginEditCurrent()
            qt_app.processEvents()
        if not state.edit_controller._photo_id:
            modell = viewer.property("photosModel")
            state.edit_controller.beginEdit(modell.idAt(0), modell.filePathAt(0))
        fulek._varj(qt_app, lambda: bool(state.edit_controller._photo_id))
        panel = ablak.findChild(QObject, "viewerEditorPanel")

        panel.setProperty("activeTab", 3)
        qt_app.processEvents()
        holga = fulek._elem(ablak, "effectHolga")
        if holga is None:
            raise RuntimeError("a Holga-szerű effektcsempe nem található")
        panel.openParamPanel("holga", str(holga.property("label") or ""))
        fulek._varj(qt_app, lambda: bool(panel.property("paramPanelActive")))
        racs._var_allando_kepre(qt_app, ablak).save(
            str(kimenet / "holga.png")
        )

        panel.closeParamPanel()
        state.edit_controller.discardEffectPreview()
        panel.setProperty("activeTab", 2)
        qt_app.processEvents()
        radblur = fulek._elem(ablak, "effectRadblur")
        if radblur is None:
            raise RuntimeError("a Lágy fókusz effektcsempe nem található")
        panel.openParamPanel("radblur", str(radblur.property("label") or ""))
        fulek._varj(qt_app, lambda: bool(panel.property("paramPanelActive")))
        racs._var_allando_kepre(qt_app, ablak).save(
            str(kimenet / "radblur.png")
        )
    finally:
        racs.keptar_keszit = eredeti_keptar_keszit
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
        / "picasapy-effekt-param",
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
