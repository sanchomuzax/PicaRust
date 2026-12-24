"""A #751 Szöveg eszköz részleteinek PicasaPy offscreen referenciái.

Egy 608x456-os egyszínű képen (a nézőben 1:1-ben jelenik meg, így a felirat
nem nagyítva kerül a képre) a PicasaPy saját vezérlőjével felvesz egy kis
kijelölt "a" feliratot, mellé egy körvonalas, egy aláhúzott és egy kétsoros
feliratot, majd menti:
- `blokkok.png`: a festett kép a nyitott Szöveg eszközzel (a három nem
  kijelölt felirat a PicasaPy rajzolójától);
- `minta.ini`: a PicasaPy által kiírt `.picasa.ini` (a Rust-próba ezt olvassa);
- `szinkerek.png`: a kitöltőszín spektrum-előugrója;
- `betulista.png`: a betűtípus legördülő négy rögzített családdal;
- `megerosito.png`: a felirat átvételének megerősítő ablaka;
- `geometria.txt`: a kivágások jelenetbeli helye és mérete.

Használat:

    QT_QPA_PLATFORM=offscreen <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/szoveg_reszletek_picasapy.py \
        --munka .meres/szoveg-reszletek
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

CSALADOK = ["Arial", "Liberation Sans", "DejaVu Sans", "Open Sans"]
#: (tartalom, x, y, méret, aláhúzott, körvonal-vastagság)
BLOKKOK = [
    ("a", 0.02, 0.02, 12, False, 0.0),
    ("Körvonal", 0.1, 0.2, 48, False, 0.5),
    ("Aláhúzás", 0.1, 0.45, 48, True, 0.0),
    ("Első sor\nMásodik sor", 0.1, 0.65, 30, False, 0.0),
]


def _keptar(gyoker: Path, picasapy: Path, kepek: tuple = ()):
    from PIL import Image

    album = gyoker / "album"
    album.mkdir(parents=True, exist_ok=True)
    Image.new("RGB", (608, 456), (40, 80, 120)).save(album / "kep-0.png", "PNG")
    (album / ".picasa.ini").write_text(
        "[kep-0.png]\ncaption=Alairas\n", encoding="utf-8"
    )
    return []


def _elem_teglalapja(elem) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        round(float(sarok.x())),
        round(float(sarok.y())),
        round(float(elem.property("width"))),
        round(float(elem.property("height"))),
    )


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    racs.keptar_keszit = _keptar
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject, QPoint, Qt
    from PySide6.QtTest import QTest

    sorok: list[str] = []

    def kattint(nev: str) -> None:
        x, y, szel, mag = panel_mero._geometria(ablak, nev)
        QTest.mouseClick(
            ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(x + szel // 2, y + mag // 2),
        )

    def kepkivagas(nev: str, teglalap: tuple[int, int, int, int]) -> None:
        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        x, y, szel, mag = teglalap
        if not kep.copy(x, y, szel, mag).save(str(kimenet / f"{nev}.png")):
            raise RuntimeError(f"nem mentheto: {nev}.png")
        sorok.append(f"{nev} {x} {y} {szel} {mag}")

    def var(feltetel, leiras: str) -> None:
        panel_mero._var(qt_app, feltetel, leiras)

    def elem(nev: str):
        return ablak.findChild(QObject, nev)

    try:
        kimenet.mkdir(parents=True, exist_ok=True)
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.openPhotoViewer(0)
        var(lambda: elem("viewerEditorPanel") is not None, "a nezo betoltese")
        viewer = elem("photoViewer")
        hatarido = time.monotonic() + 10.0
        while time.monotonic() < hatarido and not state.edit_controller._photo_id:
            qt_app.processEvents()
            time.sleep(0.05)
        if not state.edit_controller._photo_id:
            viewer.beginEditCurrent()
        var(lambda: bool(state.edit_controller._photo_id), "a szerkeszto inditasa")
        kattint("editToolText")
        panel = elem("viewerEditorPanel")
        var(lambda: bool(panel.property("textActive")), "a Szoveg panel megnyilasa")

        edit = state.edit_controller
        for tartalom, x, y, meret, alahuzott, korvonal in BLOKKOK:
            edit.previewNewTextPlacement(x, y)
            edit.setTextFontFamily("Open Sans")
            edit.setTextFontSize(meret)
            edit.setTextUnderline(alahuzott)
            edit.setTextOutlineColor("#ff0000")
            edit.setTextOutlineThickness(korvonal)
            edit.setTextDraft(tartalom)
            edit.applyText()
            racs._var_allando_kepre(qt_app, ablak)
        edit.selectTextOverlay(0)
        var(lambda: edit.textSelectedIndex == 0, "a kis felirat kijelolese")

        ini = Path(os.environ["HOME"]).parent / "keptar" / "album" / ".picasa.ini"
        (kimenet / "minta.ini").write_text(
            ini.read_text(encoding="utf-8"), encoding="utf-8"
        )
        kep_elem = elem("textPhotoOverlay")
        kepkivagas("blokkok", _elem_teglalapja(kep_elem))

        # színkerék: a kitöltőszín-rács spektrum gombja
        kattint("textFillColorSwatchesSpectrumButton")
        valaszto = elem("textFillColorSwatchesPicker")
        var(lambda: bool(valaszto.property("visible")), "a szinvalaszto nyilasa")
        kepkivagas("szinkerek", _elem_teglalapja(valaszto.property("background")))
        valaszto.close()
        var(lambda: not bool(valaszto.property("visible")), "a szinvalaszto zarasa")

        # betűlista: rögzített négy család, hogy a géptől ne függjön
        doboz = elem("textFontFamilyBox")
        doboz.setProperty("model", CSALADOK)
        doboz.setProperty("currentIndex", CSALADOK.index("Open Sans"))
        kattint("textFontFamilyBox")
        # a `popup` tulajdonság PySide-ból nem kérhető le, a gyerekek közt van
        lista = next(
            gyerek
            for gyerek in doboz.findChildren(QObject)
            if "Popup" in gyerek.metaObject().className()
        )
        var(lambda: bool(lista.property("opened")), "a betulista nyilasa")
        kepkivagas("betulista", _elem_teglalapja(lista.property("background")))
        lista.close()
        var(lambda: not bool(lista.property("visible")), "a betulista zarasa")

        # megerősítő ablak: nem üres piszkozatnál a felirat átvétele kérdez
        kattint("textCopyCaptionButton")
        var(lambda: elem("copyCaptionConfirmDialog") is not None, "a kerdes")
        kerdes = elem("copyCaptionConfirmDialog")
        var(lambda: bool(kerdes.property("opened")), "a kerdes nyilasa")
        kepkivagas("megerosito", _elem_teglalapja(kerdes.property("background")))
        kerdes.close()

        (kimenet / "geometria.txt").write_text(
            "\n".join(sorok) + "\n", encoding="utf-8"
        )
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
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-szoveg-reszletek",
    )
    args = parser.parse_args()
    meres(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
