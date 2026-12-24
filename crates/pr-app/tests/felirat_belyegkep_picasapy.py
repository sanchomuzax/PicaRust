"""A #813 feliratos rács-bélyegképek PicasaPy-oldali offscreen referenciája.

Három 640x480-as próbaképet ír (sima, forgatott, vágott), mindegyikre `text=` feliratot tesz,
és a futó PicasaPy főablakáról (`1000x680`, magyar felület) menti:
- `picasapy-racs.png`: a teljes ablak;
- `geometria.txt`: képenként a bélyegkép kirajzolt téglalapja (`nev=x,y,szélesség,magasság`);
- `keptar/` és `ini.txt`: ugyanezt a képtárat és `.picasa.ini`-t használja a Rust-próba.

A mérés eredménye (2026-12-24): a PicasaPy rácsa a feliratot nem rajzolja a bélyegképre; a
szkript ezt a felirat nélküli képtáron készült második képpel ellenőrzi, és eltérésnél hibázik.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/felirat_belyegkep_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/felirat_munka \
        --kimenet crates/pr-app/referencia/picasapy-felirat-belyegkep
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forgatott_racs_kep_picasapy as forgatott
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

# (fájlnév, a négy negyed színe, az ini szerkesztéssorai)
KEPEK = (
    ("a-sima.jpg", ((200, 60, 50), (60, 150, 80), (50, 90, 180), (220, 180, 40)), ""),
    (
        "b-forgatott.jpg",
        ((40, 150, 170), (190, 90, 160), (230, 130, 40), (90, 90, 100)),
        "rotate=rotate(1)\r\n",
    ),
    (
        "c-vagott.jpg",
        ((30, 110, 190), (210, 70, 90), (120, 180, 50), (240, 210, 120)),
        "filters=crop64=1,00000000ffff8000;\r\ncrop=rect64(00000000ffff8000)\r\n",
    ),
)


def _felirat_ertek(picasapy: Path) -> str:
    """Nagy, fehér, fekete körvonalas felirat, a PicasaPy saját írójával sorosítva."""
    sys.path.insert(0, str(racs._picasapy_src(picasapy)))
    from picasapy.ini.text_overlay import (
        TextBlock,
        TextGeometry,
        TextOverlay,
        TextStyle,
        serialize_text,
    )

    blokk = TextBlock(
        content="FELIRAT",
        font="Arial",
        geometry=TextGeometry(x=0.1, y=0.3, size=72.0 / 360.0, rotation=0.0),
        style=TextStyle(fill_argb=0xFFFFFFFF, outline_argb=0xFF000000, weight=700),
    )
    return serialize_text(TextOverlay(blocks=(blokk,)))


def _ini(ertek: str) -> str:
    return "".join(
        f"[{nev}]\r\n{sorok}textactive=1\r\ntext={ertek}\r\n" for nev, _szinek, sorok in KEPEK
    )


def _keptar_masol(gyoker: Path, forras: Path, ini: bytes) -> None:
    """A verziózott képtárat a munkamappába másolja, állandó módosítási idővel és ini-vel."""
    gyoker.mkdir(parents=True, exist_ok=True)
    for nev, _szinek, _sorok in KEPEK:
        shutil.copyfile(forras / "keptar" / nev, gyoker / nev)
        os.utime(gyoker / nev, (racs.ALAP_IDO, racs.ALAP_IDO))
    (gyoker / ".picasa.ini").write_bytes(ini)


def _kepernyo(picasapy: Path, munka: Path, forras: Path, ini: bytes, cel: Path) -> list:
    """Egy PicasaPy-folyamat rácsképe `cel`-be; a bélyegképek téglalapjait adja vissza."""
    racs.keptar_keszit = lambda gyoker, _picasapy: _keptar_masol(gyoker, forras, ini)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    try:
        if state.controller.photos.rowCount() == 0:
            state.controller._reload()
        kep = racs._var_allando_kepre(qt_app, ablak)
        teglalapok = forgatott._belyegkepek(ablak)
        if len(teglalapok) != len(KEPEK):
            raise RuntimeError(f"{len(teglalapok)} bélyegkép látszik, várt: {len(KEPEK)}")
        if not kep.save(str(cel)):
            raise RuntimeError("a képernyőkép nem menthető")
        return teglalapok
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    (kimenet / "keptar").mkdir(parents=True, exist_ok=True)
    for nev, szinek, _sorok in KEPEK:
        forgatott._kepet_rajzol(kimenet / "keptar" / nev, szinek)
    ini = _ini(_felirat_ertek(picasapy)).encode("utf-8")
    (kimenet / "ini.txt").write_bytes(ini)

    teglalapok = _kepernyo(picasapy, munka, kimenet, ini, kimenet / "picasapy-racs.png")
    sorok = [
        f"{nev}={x},{y},{szeles},{magas}"
        for (nev, _szinek, _), (x, y, szeles, magas) in zip(KEPEK, teglalapok)
    ]
    (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))


def _felirat_nelkul_is(picasapy: Path, munka: Path, kimenet: Path) -> None:
    """Külön folyamatban újrarajzolja a rácsot felirat nélkül, és a két képet összeveti."""
    from PIL import Image, ImageChops

    nelkul = munka.parent / f"{munka.name}-nelkul.png"
    subprocess.run(
        [
            sys.executable,
            str(Path(__file__).resolve()),
            "--picasapy",
            str(picasapy),
            "--munka",
            str(munka),
            "--kimenet",
            str(kimenet),
            "--felirat-nelkul",
            str(nelkul),
        ],
        check=True,
        timeout=120,
    )
    # csak a rács területe: az oldalsáv számlálói (arckeresés) a futás időzítésétől függnek
    racsterulet = (racs.RACS_X, racs.RACS_Y, racs.SZELES, racs.RACS_Y + racs.RACS_MAG)
    with Image.open(kimenet / "picasapy-racs.png") as a, Image.open(nelkul) as b:
        hely = ImageChops.difference(
            a.convert("RGB").crop(racsterulet), b.convert("RGB").crop(racsterulet)
        ).getbbox()
    nelkul.unlink()
    if hely is not None:
        raise RuntimeError(f"a PicasaPy rácsa a felirattal más, eltérő terület: {hely}")
    print("a felirat nélküli rács képpontra azonos")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-felirat-belyegkep",
    )
    parser.add_argument("--felirat-nelkul", type=Path, help="belső: a második, felirat nélküli kép")
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka, kimenet = args.munka.resolve(), args.kimenet.resolve()
    if args.felirat_nelkul is not None:
        sorok = (kimenet / "ini.txt").read_bytes().splitlines(keepends=True)
        ini = b"".join(sor for sor in sorok if not sor.startswith(b"text"))
        _kepernyo(picasapy, munka, kimenet, ini, args.felirat_nelkul.resolve())
        return
    meres(picasapy, munka, kimenet)
    _felirat_nelkul_is(picasapy, munka, kimenet)


if __name__ == "__main__":
    main()
