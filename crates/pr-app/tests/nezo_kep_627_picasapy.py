"""A #627 nagy kép PicasaPy-oldali, offscreen képe: a `minta.jpg` valódi fotó
(1024x683, CC0, Wikimedia Commons: `Close_up_of_an_Indian_child_girl.jpg`, a repóban
`elvarasok/egyeb/arcok_6386/portre-2.jpg`) a nézőben, 1000x680-as ablakban. A
PicaRust-teszt ugyanezt a fotót rajzolja ki, és a két képet képpontra veti össze."""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import nezo_enter_584_picasapy as kozos  # noqa: E402

def kepet_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    import shutil

    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(picasapy / "tests"))
    import support.jpeg_factory as gyar

    eredeti = gyar.make_jpeg

    def csere(ut, *args, **kwargs):
        if Path(ut).name == "a.jpg":
            shutil.copy2(kimenet / "minta.jpg", ut)
            return None
        return eredeti(ut, *args, **kwargs)

    gyar.make_jpeg = csere
    qt_app, probapad, ablak, _c, _lib, _e = kozos._build_qml_app(picasapy, munka)
    try:
        viewer, _panel = kozos._nezo_nyitas_valodi_enter(qt_app, ablak, 0)
        kep = kozos._elem(ablak, "viewerImage")
        kozos._varj(qt_app, "a nagy kep betoltodik", lambda: kep.property("progress") == 1.0
                    and kep.property("implicitWidth") >= 1024, 30.0)
        kozos._kepmentes(qt_app, ablak, kimenet / "picasapy-nezo-627.png")
        from PySide6.QtCore import QPointF

        hely = kep.mapToScene(QPointF(0, 0))
        (kimenet / "geometria.txt").write_text(
            f"viewerImage {hely.x():.2f} {hely.y():.2f} {kep.width():.2f} {kep.height():.2f}\n"
            f"forras {kep.property('implicitWidth')} {kep.property('implicitHeight')}\n",
            encoding="utf-8")
    finally:
        try:
            next(probapad)
        except StopIteration:
            pass


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path,
                        default=Path(os.environ.get("PICASAPY_ROOT") or Path.home() / "Documents" / "PicasaPy"))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path,
                        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-nezo-627")
    args = parser.parse_args()
    kepet_keszit(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
