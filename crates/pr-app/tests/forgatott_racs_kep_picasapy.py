"""A #559 forgatott, tükrözött és sarokjeles rács-bélyegképek PicasaPy-oldali offscreen referenciája.

A próbaképtárat (nyolc kép: négy forgatás 0/90/180/270, két tükrözés H/V, forgatás+vágás,
forgatás+tükrözés+szépia) a kimeneti mappába írja, majd a futó PicasaPy főablakáról (`1000x680`,
magyar felület) menti:
- `picasapy-racs.png`: a teljes ablak;
- `geometria.txt`: képenként a bélyegkép kirajzolt téglalapja (`nev=x,y,szélesség,magasság`);
- `keptar/` és `ini.txt`: ugyanezt a képtárat és `.picasa.ini`-t használja a Rust-próba.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/forgatott_racs_kep_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/forgatott_munka \
        --kimenet crates/pr-app/referencia/picasapy-forgatott-racs
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

# (fájlnév, a négy negyed színe)
KEPEK = (
    ("a-forg0.jpg", ((200, 60, 50), (60, 150, 80), (50, 90, 180), (220, 180, 40))),
    ("b-forg90.jpg", ((40, 150, 170), (190, 90, 160), (230, 130, 40), (90, 90, 100))),
    ("c-forg180.jpg", ((30, 110, 190), (210, 70, 90), (120, 180, 50), (240, 210, 120))),
    ("d-forg270.jpg", ((150, 60, 130), (60, 170, 150), (200, 160, 60), (70, 100, 200))),
    ("e-tukor-vizszintes.jpg", ((90, 160, 60), (170, 80, 60), (60, 60, 150), (180, 170, 90))),
    ("f-tukor-fuggoleges.jpg", ((210, 120, 60), (60, 130, 180), (140, 70, 150), (90, 190, 120))),
    ("g-forg90-vagott.jpg", ((180, 50, 90), (50, 160, 120), (80, 90, 200), (230, 190, 60))),
    ("h-forg180-tukor-szerk.jpg", ((60, 140, 190), (200, 80, 110), (160, 190, 60), (100, 80, 140))),
)
INI = (
    "[a-forg0.jpg]\r\n"
    "rotate=rotate(0)\r\n"
    "[b-forg90.jpg]\r\n"
    "rotate=rotate(1)\r\n"
    "[c-forg180.jpg]\r\n"
    "rotate=rotate(2)\r\n"
    "[d-forg270.jpg]\r\n"
    "rotate=rotate(3)\r\n"
    "[e-tukor-vizszintes.jpg]\r\n"
    "flipped=flipped(1)\r\n"
    "[f-tukor-fuggoleges.jpg]\r\n"
    "flipped=flipped(2)\r\n"
    "[g-forg90-vagott.jpg]\r\n"
    "rotate=rotate(1)\r\n"
    "filters=crop64=1,00000000ffff8000;\r\n"
    "crop=rect64(00000000ffff8000)\r\n"
    "[h-forg180-tukor-szerk.jpg]\r\n"
    "rotate=rotate(2)\r\n"
    "flipped=flipped(1)\r\n"
    "filters=sepia=1;\r\n"
)


def _kepet_rajzol(ut: Path, szinek) -> None:
    from PIL import Image, ImageDraw

    kep = Image.new("RGB", (640, 480), szinek[0])
    rajz = ImageDraw.Draw(kep)
    rajz.rectangle((320, 0, 639, 239), fill=szinek[1])
    rajz.rectangle((0, 240, 319, 479), fill=szinek[2])
    rajz.rectangle((320, 240, 639, 479), fill=szinek[3])
    rajz.line((0, 0, 639, 479), fill=(245, 245, 245), width=18)
    rajz.ellipse((230, 260, 410, 440), fill=(25, 25, 25))
    kep.save(ut, "JPEG", quality=92)


def keptar_keszit(gyoker: Path, forras: Path) -> None:
    """A verziózott képtárat a munkamappába másolja, állandó módosítási idővel és ini-vel."""
    gyoker.mkdir(parents=True, exist_ok=True)
    for nev, _szinek in KEPEK:
        shutil.copyfile(forras / "keptar" / nev, gyoker / nev)
        os.utime(gyoker / nev, (racs.ALAP_IDO, racs.ALAP_IDO))
    (gyoker / ".picasa.ini").write_bytes((forras / "ini.txt").read_bytes())


def _elemek(gyoker):
    yield gyoker
    for gyerek in gyoker.childItems():
        yield from _elemek(gyerek)


def _belyegkepek(ablak) -> list[tuple[int, int, int, int]]:
    """A rács bélyegképeinek kirajzolt téglalapjai, sor és oszlop szerint rendezve."""
    from PySide6.QtCore import QPointF

    teglalapok = []
    for elem in _elemek(ablak.contentItem()):
        if elem.objectName() != "thumbImage" or not elem.isVisible():
            continue
        szeles, magas = elem.property("paintedWidth"), elem.property("paintedHeight")
        sarok = elem.mapToScene(
            QPointF((elem.width() - szeles) / 2, (elem.height() - magas) / 2)
        )
        if sarok.x() >= racs.RACS_X:
            teglalapok.append((round(sarok.x()), round(sarok.y()), round(szeles), round(magas)))
    return sorted(teglalapok, key=lambda t: (t[1] + t[3] // 2) // 100 * 10_000 + t[0])


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    (kimenet / "keptar").mkdir(parents=True, exist_ok=True)
    for nev, szinek in KEPEK:
        _kepet_rajzol(kimenet / "keptar" / nev, szinek)
    (kimenet / "ini.txt").write_bytes(INI.encode("utf-8"))

    racs.keptar_keszit = lambda gyoker, _picasapy: keptar_keszit(gyoker, kimenet)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    try:
        if state.controller.photos.rowCount() == 0:
            state.controller._reload()
        kep = racs._var_allando_kepre(qt_app, ablak)
        teglalapok = _belyegkepek(ablak)
        if len(teglalapok) != len(KEPEK):
            raise RuntimeError(f"{len(teglalapok)} bélyegkép látszik, várt: {len(KEPEK)}")
        if not kep.save(str(kimenet / "picasapy-racs.png")):
            raise RuntimeError("a képernyőkép nem menthető")
        sorok = [
            f"{nev}={x},{y},{szeles},{magas}"
            for (nev, _szinek), (x, y, szeles, magas) in zip(KEPEK, teglalapok)
        ]
        (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-forgatott-racs",
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())


if __name__ == "__main__":
    main()
