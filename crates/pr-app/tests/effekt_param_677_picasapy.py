"""A #677 csúszka-előnézetének PicasaPy-kivágása 1x és 2x méretarányban."""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.dont_write_bytecode = True


def meres(picasapy: Path, munka: Path, kimenet: Path, scale_factor: int) -> None:
    os.environ["QT_SCALE_FACTOR"] = str(scale_factor)
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import effektfulek_kep_picasapy as fulek
    import racs_kep_picasapy as racs
    import talca_csuszka_picasapy as talca

    from PIL import Image

    kimenet.mkdir(parents=True, exist_ok=True)
    minta = kimenet / "minta.jpg"
    alapminta = Path(__file__).resolve().parents[1] / "referencia" / "picasapy-effekt-param" / "minta.jpg"
    with Image.open(alapminta) as kep:
        nagy = kep.resize((2560, 1920), Image.Resampling.NEAREST)
        nagy.save(minta, "JPEG", quality=95, subsampling=0)

    eredeti_keptar_keszit = racs.keptar_keszit

    def keptar_keszit(gyoker: Path, forras: Path, *args) -> list:
        eredmeny = eredeti_keptar_keszit(gyoker, forras, *args)
        cel = gyoker / fulek.ELSO_KEP
        cel.write_bytes(minta.read_bytes())
        os.utime(cel, (racs.ALAP_IDO, racs.ALAP_IDO))
        return eredmeny

    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QObject, QPointF

    try:
        fulek._varj(qt_app, lambda: state.controller.photos.rowCount() > 0, 90.0)
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        ablak.openPhotoViewer(0)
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

        ertek = 80.0 if scale_factor == 1 else 90.0
        kezdeti_feladat = state.edit_controller._preview_job
        panel.updateParamValue(0, ertek)
        fulek._varj(
            qt_app,
            lambda: state.edit_controller._preview_job > kezdeti_feladat
            and not state.edit_controller._preview_worker_active
            and state.edit_controller._preview_pending is None,
            60.0,
        )
        kep = racs._var_allando_kepre(qt_app, ablak)
        viewer_image = ablak.findChild(QObject, "viewerImage")
        if viewer_image is None:
            raise RuntimeError("a néző képeleme nem található")
        hely = viewer_image.mapToScene(QPointF(0, 0))
        arany = float(scale_factor)
        doboz_szel = float(viewer_image.property("width"))
        doboz_mag = float(viewer_image.property("height"))
        forras_szel = float(viewer_image.property("implicitWidth"))
        forras_mag = float(viewer_image.property("implicitHeight"))
        illesztes = min(doboz_szel / forras_szel, doboz_mag / forras_mag)
        x = round((hely.x() + (doboz_szel - forras_szel * illesztes) / 2) * arany)
        y = round((hely.y() + (doboz_mag - forras_mag * illesztes) / 2) * arany)
        szel = round(forras_szel * illesztes * arany)
        mag = round(forras_mag * illesztes * arany)
        kivagas = kep.copy(x, y, szel, mag)
        cimke = f"holga-{scale_factor}x.png"
        if not kivagas.save(str(kimenet / cimke)):
            raise RuntimeError(f"a {cimke} képkivágás nem menthető")
        (kimenet / f"geometria-{scale_factor}x.txt").write_text(
            f"{scale_factor}x dpr={arany:g} ablak={kep.width()}x{kep.height()} "
            f"viewerImage={x},{y},{szel}x{mag}\n",
            encoding="utf-8",
        )
        print(f"picasapy #677: {scale_factor}x viewerImage={szel}x{mag}")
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
        default=Path(os.environ.get("PICASAPY_ROOT") or Path.home() / ".local" / "share" / "picarust-merce" / "picasapy"),
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    parser.add_argument("--scale-factor", required=True, type=int, choices=(1, 2))
    args = parser.parse_args()
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QT_QUICK_BACKEND", "software")
    meres(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
        args.scale_factor,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
