"""A #751 képre írt szövegének PicasaPy-oldali offscreen referenciaképe és mérése.

Egy 720x500-as egyszínű PNG-t ír egy `.picasa.ini`-vel, a futó PicasaPy-ban
megnyitja a nézőt, a Szöveg csempére kattint, és menti:
- `picasapy-szovegkep.png`: a teljes ablak (1000x680) a szerkesztett felirattal
  (a kijelölés kék kerete és a vastag szövegdoboz-keret látszik);
- `geometria.txt`: a festett kép, a beviteli mező és a keret jelenetbeli helye.
A `--eset textactive0` a kikapcsolt feliratos (`textactive=0`) viselkedést méri:
piszkozat, kijelölés, listázott blokkok, majd Alkalmaz után az ini tartalma.

Használat:

    QT_QPA_PLATFORM=offscreen <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/szovegkep_picasapy.py --munka .tmp/szovegkep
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
import szovegpanel_kep_picasapy as panel_mero  # noqa: E402


def _blokk(tartalom: str, x: float, y: float) -> str:
    """Egy blokk a `text=` sor mért alakjában (a `pr-render::sorosit` párja)."""
    betu = "Liberation Sans"
    geometria = f"{x:.6f},{y:.6f},{48.0 / 360.0:.6f},0.000000"
    stilus = (
        "v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,0,49152"
    )
    hossz = len(tartalom.encode("utf-8"))
    blokkhossz = (
        len(str(hossz)) + 1 + hossz + 1 + len(betu) + 1
        + len(geometria) + 1 + len(stilus) + 1
    )
    return f"{blokkhossz};{hossz};{tartalom};{betu};{geometria};{stilus};;"


def _blokk_sorai(eset: str) -> str:
    blokkok = [_blokk("Felirat", 0.3, 0.3)]
    aktiv = 1
    if eset == "textactive0":
        blokkok.append(_blokk("Masodik", 0.3, 0.7))
        aktiv = 0
    return f"[kep-0.png]\ntext={len(blokkok)};{''.join(blokkok)}\ntextactive={aktiv}\n"


def _keptar(eset: str):
    def keszit(gyoker: Path, picasapy: Path, kepek: tuple = ()):
        from PIL import Image

        album = gyoker / "album"
        album.mkdir(parents=True, exist_ok=True)
        Image.new("RGB", (720, 500), (40, 80, 120)).save(album / "kep-0.png", "PNG")
        (album / ".picasa.ini").write_text(_blokk_sorai(eset), encoding="utf-8")
        return []

    return keszit


def meres(picasapy: Path, munka: Path, kimenet: Path, eset: str) -> None:
    racs.keptar_keszit = _keptar(eset)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject, QPoint, Qt
    from PySide6.QtTest import QTest

    def kattint(nev: str) -> None:
        x, y, szel, mag = panel_mero._geometria(ablak, nev)
        QTest.mouseClick(
            ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(x + szel // 2, y + mag // 2),
        )

    try:
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        ablak.openPhotoViewer(0)
        panel_mero._var(
            qt_app,
            lambda: ablak.findChild(QObject, "viewerEditorPanel") is not None,
            "a nezo betoltese",
        )
        viewer = ablak.findChild(QObject, "photoViewer")
        hatarido = time.monotonic() + 10.0
        while time.monotonic() < hatarido and not state.edit_controller._photo_id:
            qt_app.processEvents()
            time.sleep(0.05)
        if not state.edit_controller._photo_id:
            viewer.beginEditCurrent()
        panel_mero._var(
            qt_app, lambda: bool(state.edit_controller._photo_id), "a szerkeszto inditasa"
        )
        kattint("editToolText")
        panel = ablak.findChild(QObject, "viewerEditorPanel")
        panel_mero._var(
            qt_app, lambda: bool(panel.property("textActive")), "a Szoveg panel megnyilasa"
        )
        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        vezerlo = state.edit_controller
        sorok = [
            f"piszkozat={vezerlo.textDraft!r}",
            f"kijelolt={vezerlo.textSelectedIndex}",
            f"hely={dict(vezerlo.textEditPlacement)}",
            f"listazott_blokkok={len(vezerlo.textOverlayItems)}",
        ]
        # a kék kijelölő keret bal éle: itt látszik, ha van kijelölt elem
        sorok.append(f"kijelolo_keppont={kep.pixelColor(509, 260).name()}")
        for nev in ("textPhotoOverlay", "textContentField", "textBoxFrame",
                    "textOverlaySelector_0"):
            elem = ablak.findChild(QObject, nev)
            if elem is None:
                sorok.append(f"{nev} nincs")
                continue
            x, y, szel, mag = panel_mero._geometria(ablak, nev)
            lathato = bool(elem.property("visible"))
            sorok.append(f"{nev} {x} {y} {szel} {mag} lathato={lathato}")
        kimenet.mkdir(parents=True, exist_ok=True)
        if eset == "textactive0":
            ablak.resize(racs.SZELES, 920)
            racs._var_allando_kepre(qt_app, ablak)
            kattint("textApplyButton")
            ini = Path(os.environ["HOME"]).parent / "keptar" / "album" / ".picasa.ini"
            panel_mero._var(
                qt_app,
                lambda: "textactive=1" in ini.read_text(encoding="utf-8"),
                "az Alkalmaz ini-irasa",
            )
            sorok.append("alkalmaz_utan_ini:")
            sorok.extend(ini.read_text(encoding="utf-8").splitlines())
            racs._var_allando_kepre(qt_app, ablak)
            sorok.append(f"alkalmaz_utan_listazott={vezerlo.hasTextOverlay}")
        else:
            if not kep.save(str(kimenet / "picasapy-szovegkep.png")):
                raise RuntimeError("nem mentheto: picasapy-szovegkep.png")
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
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ["PICASAPY_ROOT"])
        if os.environ.get("PICASAPY_ROOT")
        else Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--eset", choices=("kep", "textactive0"), default="kep")
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-szovegkep",
    )
    args = parser.parse_args()
    meres(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
        args.eset,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
