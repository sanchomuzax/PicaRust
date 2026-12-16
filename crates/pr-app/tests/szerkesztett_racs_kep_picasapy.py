"""A #549 szerkesztett rács-bélyegképek PicasaPy-oldali offscreen referenciája.

A próbaképtárat (öt kép: szerkesztetlen, vágott, szépia, döntött és vágott, sérült lánc) a
kimeneti mappába írja, majd a futó PicasaPy főablakáról (`1000x680`, magyar felület) menti:
- `picasapy-racs.png`: a teljes ablak;
- `geometria.txt`: képenként a bélyegkép kirajzolt téglalapja (`nev=x,y,szélesség,magasság`);
- `keptar/` és `ini.txt`: ugyanezt a képtárat és `.picasa.ini`-t használja a Rust-próba.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/szerkesztett_racs_kep_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/szerkesztett_munka \
        --kimenet crates/pr-app/referencia/picasapy-szerkesztett-racs
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

# (fájlnév, a négy negyed színe)
KEPEK = (
    ("a-eredeti.jpg", ((200, 60, 50), (60, 150, 80), (50, 90, 180), (220, 180, 40))),
    ("b-vagott.jpg", ((40, 150, 170), (190, 90, 160), (230, 130, 40), (90, 90, 100))),
    ("c-szepia.jpg", ((30, 110, 190), (210, 70, 90), (120, 180, 50), (240, 210, 120))),
    ("d-dontott.jpg", ((150, 60, 130), (60, 170, 150), (200, 160, 60), (70, 100, 200))),
    ("e-serult.jpg", ((90, 160, 60), (170, 80, 60), (60, 60, 150), (180, 170, 90))),
)
INI = (
    "[b-vagott.jpg]\r\n"
    "filters=crop64=1,40004000c000ffff;\r\n"
    "crop=rect64(40004000c000ffff)\r\n"
    "[c-szepia.jpg]\r\n"
    "filters=sepia=1;\r\n"
    "[d-dontott.jpg]\r\n"
    "filters=tilt=1,0.500000,0.000000;crop64=1,20002000e000e000;\r\n"
    "crop=rect64(20002000e000e000)\r\n"
    "[e-serult.jpg]\r\n"
    # csonka lánc (nincs benne egyenlőségjel): mindkét program a nyers képet mutatja
    "filters=sepia\r\n"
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

    # a közös indító a mintaképtár helyett ezt az öt képet készíti el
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
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-szerkesztett-racs",
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())


if __name__ == "__main__":
    main()
