"""A #815 néző-feliratának PicasaPy offscreen referenciái.

A minta egyszínű kép. A mérete állapotonként olyan, hogy a felirat képpontra
összevethető legyen: 1:1-ben rajzolt, illetve a `nagy` képnél pontosan negyedelt. Állapotonként külön folyamat fut, mert a PicasaPy az ini-t az
index építésekor olvassa. Az állapotok:

- `korvonal`: elforgatott, körvonalas, félkövér és dőlt feliratok álló képen;
- `forgatas2`, `forgatas1`: ugyanez `rotate=` sorral forgatott képen;
- `nagy`: 3200x2280-as kép; a körvonal a PicasaPy 2560-as előnézetéhez mért;
- `szerkeszto`: a Szöveg eszközben a forgatott képre kattintás mentett helye (mérés);
- `atlatszo`: a PicasaPy `apply_text_overlay` kimenete félig átlátszó, körvonalas
  feliratra (a kész réteg egyszeri keverése).

A PicaRust-teszt az állapotok `.ini` fájlját használja, így a bemenet azonos.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

SZEL, MAG = 684, 456
HATTER = (40, 80, 120)


def _argb(r: int, g: int, b: int) -> int:
    return 0xFF000000 | (r << 16) | (g << 8) | b


def _blokk(
    tartalom: str,
    betu: str,
    x: float,
    y: float,
    meret_pt: float,
    forgatas: float,
    kitolto: int,
    korvonal: int,
    vastagsag: float,
    suly: int,
    elrendezes: int,
    jelzok: int,
) -> str:
    """Egy `text=` blokk a PicasaPy formátumában."""
    geometria = f"{x:.6f},{y:.6f},{meret_pt / 360.0:.6f},{forgatas:.6f}"
    stilus = (
        f"v1,{kitolto},{korvonal},128.000000,1.000000,{vastagsag:.6f},1.000000,"
        f"{suly},{elrendezes},{jelzok}"
    )
    hossz = len(tartalom.encode("utf-8"))
    blokk_hossz = len(str(hossz)) + 1 + hossz + 1 + len(betu) + 1 + len(geometria) + 1
    blokk_hossz += len(stilus) + 1
    return f"{blokk_hossz};{hossz};{tartalom};{betu};{geometria};{stilus};;"


def _text_sor(*blokkok: str) -> str:
    return f"{len(blokkok)};{''.join(blokkok)}"


FEHER, FEKETE = _argb(255, 255, 255), _argb(0, 0, 0)
SARGA, PIROS = _argb(255, 220, 0), _argb(255, 40, 40)

def _feliratok(*helyek: tuple[float, float, float, float]) -> str:
    """A három felirat; a `helyek` elemei: (x, y, betűméret pontban, körvonal)."""
    (ax, ay, am, av), (bx, by, bm, bv), (cx, cy, cm, cv) = helyek
    return _text_sor(
        _blokk("Körvonalas", "Open Sans", ax, ay, am, 0.5, SARGA, FEKETE, av, 400, 2, 49152),
        _blokk("Vastag", "Liberation Sans", bx, by, bm, 0.0, FEHER, PIROS, bv, 700, 2, 49152),
        _blokk("Dőlt szöveg", "Liberation Sans", cx, cy, cm, 0.0, FEHER, FEKETE, cv, 400, 0, 49160),
    )


#: a forgatott, körvonalas, félkövér és dőlt feliratok
FELIRATOK = _feliratok((0.08, 0.12, 36.0, 0.5), (0.55, 0.20, 30.0, 0.375), (0.30, 0.68, 30.0, 0.0))
#: a 3200x2280-as kép PicasaPy-előnézete 2560x1824, a néző 640x456-on mutatja: pontosan
#: 1/4, a helyek, a méretek és a körvonal mindkét képen egész képpontra esnek
NAGY_FELIRATOK = _feliratok(
    (51 / 640, 55 / 456, 45 / 456 * 360, 0.5),
    (352 / 640, 91 / 456, 30.0, 0.5),
    (192 / 640, 310 / 456, 30.0, 0.0),
)
#: a 456x304-es kép elforgatva 304x456: a néző 1:1-ben rajzolja
MERETEK = {"forgatas1": (456, 304), "nagy": (3200, 2280)}

ALLAPOTOK = {
    "korvonal": "",
    "forgatas2": "rotate=rotate(2)\r\n",
    "forgatas1": "rotate=rotate(1)\r\n",
    "nagy": "",
}


def _ini(allapot: str) -> str:
    sor = NAGY_FELIRATOK if allapot == "nagy" else FELIRATOK
    return f"[a.png]\r\n{ALLAPOTOK[allapot]}text={sor}\r\ntextactive=1\r\n"


def _minta_kepek(ini: str, meret: tuple[int, int]):
    """A közös `keptar_keszit` helyett egyetlen egyszínű kép és az ini."""

    def keszit(gyoker: Path, _picasapy: Path, kepek: tuple = ()) -> list:
        from PIL import Image

        gyoker.mkdir(parents=True, exist_ok=True)
        Image.new("RGB", meret, HATTER).save(gyoker / "a.png")
        (gyoker / ".picasa.ini").write_bytes(ini.encode("utf-8"))
        return []

    return keszit


def _var(qt_app, feltetel, leiras: str, hatarido_s: float = 15.0) -> None:
    hatarido = time.monotonic() + hatarido_s
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if feltetel():
            return
        time.sleep(0.05)
    raise RuntimeError(f"idotullepes: {leiras}")


def _nezot_nyit(picasapy: Path, munka: Path, ini: str, meret: tuple[int, int] = (SZEL, MAG)):
    racs.keptar_keszit = _minta_kepek(ini, meret)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QObject

    ablak.setProperty("selectedIndexes", [0])
    ablak.setProperty("selectedIndex", 0)
    racs._var_allando_kepre(qt_app, ablak)
    ablak.openPhotoViewer(0)
    _var(qt_app, lambda: ablak.findChild(QObject, "viewerEditorPanel") is not None, "nezo")
    viewer = ablak.findChild(QObject, "photoViewer")
    hatarido = time.monotonic() + 5.0
    while time.monotonic() < hatarido and not state.edit_controller._photo_id:
        qt_app.processEvents()
        time.sleep(0.05)
    if not state.edit_controller._photo_id:
        viewer.beginEditCurrent()
    _var(qt_app, lambda: bool(state.edit_controller._photo_id), "az aktiv foto")
    edit = state.edit_controller
    _var(qt_app, lambda: edit.property("previewReady"), "elonezet")
    edit.waitForBackgroundWorkers(10.0)
    return app_mod, state, qt_app, ablak


def _bezar(app_mod, state) -> None:
    state.controller.shutdown()
    state.screen_capture_controller.shutdown()
    state.edit_controller.cancelPendingPreview()
    state.edit_controller.waitForBackgroundWorkers(2.0)
    app_mod._shutdown_application_qml(state, 0)


def nezo_kep(picasapy: Path, munka: Path, kimenet: Path, allapot: str) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    meret = MERETEK.get(allapot, (SZEL, MAG))
    app_mod, state, qt_app, ablak = _nezot_nyit(picasapy, munka, _ini(allapot), meret)
    try:
        from PySide6.QtCore import QPoint
        from PySide6.QtTest import QTest

        QTest.mouseMove(ablak, QPoint(520, 14))
        kep = racs._var_allando_kepre(qt_app, ablak)
        kep.save(str(kimenet / f"{allapot}.png"))
        (kimenet / f"{allapot}.ini").write_bytes(_ini(allapot).encode("utf-8"))
    finally:
        _bezar(app_mod, state)


def szerkeszto_meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    """A forgatott képre kattintás mentett helye a PicasaPy szerkesztőjében."""
    kimenet.mkdir(parents=True, exist_ok=True)
    ini = "[a.png]\r\nrotate=rotate(1)\r\n"
    app_mod, state, qt_app, ablak = _nezot_nyit(picasapy, munka, ini)
    try:
        from PySide6.QtCore import QObject, QPoint, Qt
        from PySide6.QtTest import QTest

        panel = ablak.findChild(QObject, "viewerEditorPanel")
        panel.setProperty("textActive", True)
        edit = state.edit_controller
        edit.enterTextTool()
        racs._var_allando_kepre(qt_app, ablak)
        sorok = []
        # a látott (álló) kép a 488..792 x 89..545 területen van
        pont = QPoint(564, 203)
        QTest.mouseClick(
            ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont
        )
        racs._var_allando_kepre(qt_app, ablak)
        sorok.append(f"kattintas={pont.x()},{pont.y()}")
        sorok.append(f"fuggo_hely={edit._text_pending_pos}")
        edit.setTextDraft("Abc")
        edit.setTextFontSize(48)
        racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / "szerkeszto-beiras.png"))
        edit.applyText()
        edit.waitForBackgroundWorkers(10.0)
        _var(qt_app, lambda: "text=" in (munka / "keptar" / ".picasa.ini").read_text(
            encoding="utf-8", errors="replace"), "a felirat mentese")
        mentett = (munka / "keptar" / ".picasa.ini").read_text(encoding="utf-8", errors="replace")
        sorok.extend(sor for sor in mentett.splitlines() if sor.startswith(("text=", "rotate=")))
        (kimenet / "szerkeszto-meres.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    finally:
        _bezar(app_mod, state)


def atlatszo_kep(picasapy: Path, kimenet: Path) -> None:
    sys.path.insert(0, str(racs._picasapy_src(picasapy)))
    import numpy as np
    from PIL import Image
    from PySide6.QtGui import QGuiApplication

    from picasapy.render.text_overlay import apply_text_overlay

    _app = QGuiApplication.instance() or QGuiApplication(["picasapy"])
    kimenet.mkdir(parents=True, exist_ok=True)
    alap = np.full((MAG, SZEL, 3), HATTER, dtype=np.uint8)
    eredmeny = apply_text_overlay(
        alap, "Átlátszó", 0.20, 0.30, font_size_pt=72.0, color=(255, 255, 255),
        outline_color=(255, 0, 0), outline_thickness=6, opacity=0.5,
        font_family="Liberation Sans",
    )
    Image.fromarray(eredmeny).save(kimenet / "atlatszo.png")
    blokk = _blokk("Átlátszó", "Liberation Sans", 0.20, 0.30, 72.0, 0.0, FEHER, PIROS_TISZTA,
                   0.75, 400, 2, 49152)
    ini = f"[a.png]\r\ntext={_text_sor(blokk)}\r\ntextactive=1\r\n"
    (kimenet / "atlatszo.ini").write_bytes(ini.encode("utf-8"))


PIROS_TISZTA = _argb(255, 0, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    parser.add_argument("--allapot", choices=sorted([*ALLAPOTOK, "szerkeszto", "atlatszo"]))
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka, kimenet = args.munka.resolve(), args.kimenet.resolve()
    if args.allapot == "szerkeszto":
        szerkeszto_meres(picasapy, munka, kimenet)
    elif args.allapot == "atlatszo":
        atlatszo_kep(picasapy, kimenet)
    elif args.allapot:
        nezo_kep(picasapy, munka, kimenet, args.allapot)
    else:
        for allapot in [*ALLAPOTOK, "szerkeszto", "atlatszo"]:
            subprocess.run(
                [sys.executable, "-B", __file__, "--picasapy", str(picasapy),
                 "--munka", str(munka / allapot), "--kimenet", str(kimenet),
                 "--allapot", allapot],
                check=True,
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
