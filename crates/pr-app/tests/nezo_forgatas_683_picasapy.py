"""A #683 forgatott kép PicasaPy-oldali, offscreen képei: a `picasapy-nezo-627/minta.jpg`
valódi fotó a nézőben, 1000x680-as ablakban, a `.picasa.ini` `rotate=` (és `flipped=`) sorával.

Állapotonként külön folyamat fut, mert a PicasaPy az ini-t az index építésekor olvassa. A
`vagas-forgatas1` állapot mentett vágással nyitja meg a Vágás eszközt. A PicaRust-teszt
ugyanezeket az állapotokat rajzolja ki, és a képeket képpontra veti össze."""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import nezo_enter_584_picasapy as kozos  # noqa: E402

VAGAS = "rect64(40004000c0008000)"
ALLAPOTOK = {
    "forgatas1": "rotate=rotate(1)\r\n",
    "forgatas2": "rotate=rotate(2)\r\n",
    "forgatas3-tukrozott": "rotate=rotate(3)\r\nflipped=flipped(1)\r\n",
    "vagas-forgatas1": f"rotate=rotate(1)\r\nfilters=crop64=1,{VAGAS[7:-1]};\r\ncrop={VAGAS}\r\n",
}
REFERENCIA = Path(__file__).resolve().parents[1] / "referencia"


def kepet_keszit(picasapy: Path, munka: Path, kimenet: Path, allapot: str) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(picasapy / "tests"))
    import support.jpeg_factory as gyar

    eredeti = gyar.make_jpeg

    def csere(ut, *args, **kwargs):
        if Path(ut).name == "a.jpg":
            shutil.copy2(REFERENCIA / "picasapy-nezo-627" / "minta.jpg", ut)
            Path(ut).with_name(".picasa.ini").write_bytes(
                f"[a.jpg]\r\n{ALLAPOTOK[allapot]}".encode("utf-8"))
            return None
        return eredeti(ut, *args, **kwargs)

    gyar.make_jpeg = csere
    qt_app, probapad, ablak, _c, _lib, _e = kozos._build_qml_app(picasapy, munka)
    try:
        _viewer, panel = kozos._nezo_nyitas_valodi_enter(qt_app, ablak, 0)
        kep = kozos._elem(ablak, "viewerImage")
        # a mentett vágással a nézőben a vágott, kisebb előnézet látszik
        legalabb = 100 if allapot.startswith("vagas-") else 600
        kozos._varj(qt_app, "a nagy kep betoltodik", lambda: kep.property("progress") == 1.0
                    and kep.property("implicitWidth") >= legalabb, 30.0)
        if allapot.startswith("vagas-"):
            kozos._kattint(ablak, qt_app, "editToolCrop")
            kozos._varj(qt_app, "a Crop eszkoz nyilik",
                        lambda: panel.property("cropActive") is True)
            kozos._varj(qt_app, "a mentett vagas latszik",
                        lambda: kozos._elem(ablak, "cropOverlay").property("hasSelection") is True)
        kozos._kepmentes(qt_app, ablak, kimenet / f"picasapy-nezo-683-{allapot}.png")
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
    parser.add_argument("--kimenet", type=Path, default=REFERENCIA / "picasapy-nezo-683")
    parser.add_argument("--allapot", choices=sorted(ALLAPOTOK))
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    if args.allapot:
        kepet_keszit(picasapy, args.munka.resolve(), args.kimenet.resolve(), args.allapot)
        return 0
    for allapot in ALLAPOTOK:
        parancs = [sys.executable, "-B", __file__, "--picasapy", str(picasapy),
                   "--munka", str(args.munka / allapot), "--kimenet", str(args.kimenet),
                   "--allapot", allapot]
        subprocess.run(parancs, check=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
