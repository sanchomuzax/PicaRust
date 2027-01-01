"""A Ctrl+Alt felugró előnézet PicasaPy-képei (#1015).

Magyar főablak 1400x900-ban (`Open Sans`), a rácsmérő szintetikus képtárán: az első fotó
helyén 800x500-as, a második helyén 1600x900-as kockamintával. A képet a kijelölés és a
valódi Ctrl, majd Alt lenyomás hozza elő. Kimenet: `1400/picasapy-elonezet-kicsi.png` (1:1),
`1400/picasapy-elonezet-nagy.png` (1200x675-re kicsinyítve), és a `geometria.txt` a felugró
ablak helyével a főablakban.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/racs_elonezet_kep_picasapy_1015.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-racs-elonezet-1015
"""

from __future__ import annotations

import argparse
import os
import shutil
import signal
import sys
from pathlib import Path

signal.alarm(300)
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import athelyezes_kep_picasapy as ath  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402

SZELES, MAGAS = 1400, 900
# (a rácsbeli sor, a fájlnév vége, a kép mérete, a várt megjelenített méret)
ESETEK = (
    (0, "kicsi", (800, 500), (800, 500)),
    (1, "nagy", (1600, 900), (1200, 675)),
)


def minta(x: int, y: int) -> tuple[int, int, int]:
    """Nem ismétlődő kockaminta: egy képpontos elcsúszás is a határ fölé viszi az eltérést."""
    ox, oy = x // 29, y // 23
    return (ox * 37 + oy * 91) % 256, (ox * 101 + oy * 53) % 256, (ox * 67 + oy * 29) % 256


def _mintakeptar(gyoker: Path, picasapy: Path, *args, **kwargs):
    from PIL import Image

    eredmeny = _eredeti(gyoker, picasapy, *args, **kwargs)
    for sor, _nev, (szel, mag), _vart in ESETEK:
        kep = Image.new("RGB", (szel, mag))
        kep.putdata([minta(x, y) for y in range(mag) for x in range(szel)])
        kep.save(gyoker / eredmeny[sor][0], quality=98, subsampling=0)
    return eredmeny


_eredeti = racs.keptar_keszit


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    racs.keptar_keszit = _mintakeptar
    qt_app, state, ablak, keptar = ath._indit(picasapy, munka)
    ablak.resize(SZELES, MAGAS)
    state.controller.selectFolder(str(keptar / "2024-nyar"))
    ath._var(qt_app, 100)

    from PySide6.QtCore import QObject, Qt
    from PySide6.QtTest import QTest

    ki = kimenet / str(SZELES)
    ki.mkdir(parents=True, exist_ok=True)
    geometria: list[str] = []
    for sor, nev, _meret, (szel, mag) in ESETEK:
        ablak.setProperty("selectedIndexes", [sor])
        ablak.setProperty("selectedIndex", sor)
        ath._var(qt_app, 20)
        QTest.keyPress(ablak, Qt.Key.Key_Control)
        QTest.keyPress(ablak, Qt.Key.Key_Alt, Qt.KeyboardModifier.ControlModifier)
        ath._var(qt_app, 60)
        felugro = ablak.findChild(QObject, "ctrlAltHoverPreviewWindow")
        if felugro is None or not felugro.isVisible():
            raise RuntimeError(f"{nev}: a felugró ablak nem jelent meg")
        if (felugro.width(), felugro.height()) != (szel + 24, mag + 24):
            raise RuntimeError(f"{nev}: a felugró ablak mérete {felugro.width()}x{felugro.height()}")
        felugro.grabWindow().save(str(ki / f"picasapy-elonezet-{nev}.png"))
        geometria.append(
            f"{nev} felugro {felugro.x() - ablak.x()},{felugro.y() - ablak.y()},"
            f"{felugro.width()}x{felugro.height()}"
        )
        QTest.keyRelease(ablak, Qt.Key.Key_Alt, Qt.KeyboardModifier.ControlModifier)
        QTest.keyRelease(ablak, Qt.Key.Key_Control)
        ath._var(qt_app, 20)
    (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    print("\n".join(geometria), flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-racs-elonezet-1015",
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
