"""A #691 alacsony ablakos Finomhangolás és hisztogramdoboz PicasaPy offscreen mérője.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
      "$HOME/Documents/PicasaPy/.venv/bin/python" \
      crates/pr-app/tests/hisztogram_alacsony_picasapy.py \
      --picasapy "$HOME/.local/share/picarust-merce/picasapy" \
      --munka .tmp/hisztogram-alacsony-munka \
      --kimenet crates/pr-app/referencia/picasapy-hisztogram-alacsony
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import hisztogram_picasapy as hp
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

ABLAKMAGASSAGOK = (429, 500)


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    geometria_ut = kimenet / "geometria.txt"
    geometria_ut.write_text("", encoding="utf-8")

    racs.keptar_keszit = hp.keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    try:
        ablak.resize(1000, 680)
        hp.varj(qt_app, lambda: round(ablak.height()) == 680, "ablakmagasság 680")
        hp.varj(qt_app, lambda: round(ablak.width()) == 1000, "ablakszélesség 1000")
        hp.varj(qt_app, lambda: state.controller.photos.rowCount() > 0, "képek betöltése")
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)

        cel = hp.qml_vizualis_elem(ablak.contentItem(), "thumbMouseArea", 0)
        if cel is None:
            raise RuntimeError("a rács thumbMouseArea eleme nem található")
        sarok = cel.mapToScene(QPointF(0, 0))
        pont = QPoint(
            round(float(sarok.x()) + float(cel.property("width")) / 2),
            round(float(sarok.y()) + float(cel.property("height")) / 2),
        )
        QTest.mouseDClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)

        hp.varj(
            qt_app,
            lambda: ablak.findChild(QObject, "photoViewer") is not None,
            "képnéző megnyitása",
        )
        hp.varj(
            qt_app,
            lambda: bool(state.edit_controller._photo_id),
            "szerkesztett előnézet",
        )
        panel = hp.qml_vizualis_elem(ablak.contentItem(), "viewerEditorPanel")
        doboz = hp.qml_vizualis_elem(ablak.contentItem(), "viewerHistogramBox")
        if panel is None or doboz is None:
            raise RuntimeError("a szerkesztőpanel vagy a hisztogramdoboz nem található")
        panel.setProperty("activeTab", 1)

        for magassag in ABLAKMAGASSAGOK:
            ablak.resize(1000, magassag)
            hp.varj(qt_app, lambda m=magassag: round(ablak.height()) == m, f"magasság {magassag}")
            kep = racs._var_allando_kepre(qt_app, ablak)
            cel_kep = kimenet / f"picasapy-hisztogram-{magassag}-finom.png"
            if not kep.save(str(cel_kep)):
                raise RuntimeError(f"a kép nem menthető: {cel_kep}")
            sarok = doboz.mapToScene(QPointF(0, 0))
            with geometria_ut.open("a", encoding="utf-8") as fajl:
                fajl.write(
                    f"{magassag} {round(sarok.x())} {round(sarok.y())} "
                    f"{round(doboz.property('width'))} {round(doboz.property('height'))}\n"
                )

        # A Retusálás kerete: alacsony ablakban üresen, magas ablakban kijelölt célpontnál.
        panel.setProperty("activeTab", 0)
        panel.setProperty("retouchActive", True)
        for magassag, celpont in ((429, False), (500, False), (680, True)):
            panel.setProperty("retouchPatchPending", celpont)
            ablak.resize(1000, magassag)
            hp.varj(qt_app, lambda m=magassag: round(ablak.height()) == m, f"magasság {magassag}")
            kep = racs._var_allando_kepre(qt_app, ablak)
            cel_kep = kimenet / f"picasapy-retusalas-{magassag}-{'celpont' if celpont else 'ures'}.png"
            if not kep.save(str(cel_kep)):
                raise RuntimeError(f"a kép nem menthető: {cel_kep}")
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path.home() / "Documents" / "PicasaPy")
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-hisztogram-alacsony",
    )
    args = parser.parse_args()
    kepeket_keszit(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
