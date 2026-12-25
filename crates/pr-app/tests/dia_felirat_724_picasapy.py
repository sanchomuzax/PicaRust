"""A dián látszó mentett felirat mércéje (#724): vágott és forgatott kép, illetve Open Sans.

A mérce a PicasaPy saját rajzolója az `export_felirat_picasapy.py` útján: a `filters=` lánc és a vágás
után, a `rotate=` forgatás előtt rajzolt felirat. Az Open Sans a program `ui/fonts` mappájából jön, a
PicasaPy is ezt a fájlt kapja (`QFontDatabase.addApplicationFont`).

Futtatás (a PicasaPy forrásával):
  QT_QPA_PLATFORM=offscreen "$HOME/Documents/PicasaPy/.venv/bin/python" -B \
      crates/pr-app/tests/dia_felirat_724_picasapy.py \
      --picasapy "$HOME/.local/share/picarust-merce/picasapy" \
      --kimenet crates/pr-app/referencia/picasapy-dia-felirat-724
"""

from __future__ import annotations

import argparse
import sys
import tempfile
from pathlib import Path

from PIL import Image

sys.dont_write_bytecode = True

from export_felirat_picasapy import (  # noqa: E402
    SARGA,
    Eset,
    alapertelmezett_picasapy,
    feliratsor,
    forraskep,
    merce_kep,
)

#: nem középre eső vágás (0,25-0,95 x 0,2-0,9): a vágás előtti vagy a forgatás utáni rajzolás
#: máshova teszi a feliratot
VAGAS = ("filters=crop64=1,40003333f333e666;", "crop=rect64(40003333f333e666)")
#: piros kitöltés nulla alfabájttal: a PicasaPy az alfabájtot nem veszi figyelembe (`_argb_to_rgb`)
PIROS_KITOLTES = 0x00FF0000

ESETEK = (
    Eset(
        "vagott-forgatott.png",
        kitolto=SARGA,
        elotte=(*VAGAS, "rotate=rotate(1)"),
        forgatas=1,
    ),
    Eset(
        "open-sans.png",
        x=0.1,
        y=0.3,
        kitolto=PIROS_KITOLTES,
        vastagsag=0.0,
        betu="Open Sans",
        tartalom="Árvíztűrő WAV",
    ),
)


def ini_szoveg() -> str:
    sorok = []
    for e in ESETEK:
        sorok.append(f"[{e.nev}]")
        sorok.extend(e.elotte)
        sorok.append(feliratsor(e))
        sorok.append("textactive=1")
    return "\n".join(sorok) + "\n"


def meres(picasapy: Path, kimenet: Path) -> None:
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtGui import QFontDatabase, QFontInfo, QGuiApplication

    qt = QGuiApplication.instance() or QGuiApplication([])
    from picasapy.render.text_fonts import qt_font_for

    open_sans = Path(__file__).resolve().parents[1] / "ui/fonts/OpenSans-Regular.ttf"
    if QFontDatabase.addApplicationFont(str(open_sans)) < 0:
        raise RuntimeError("az Open Sans nem tölthető be, a mérés nem érvényes")
    for nev in ("Liberation Sans", "Open Sans"):
        betu = qt_font_for(nev, 48)
        if betu is None or QFontInfo(betu).family() != nev:
            raise RuntimeError(f"a(z) {nev} betű nem elérhető, a mérés nem érvényes")

    kimenet.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="pr-dia-felirat-") as tmp:
        munka = Path(tmp)
        forraskep(munka / "forras.jpg")
        forras = munka / "forras.png"
        Image.open(munka / "forras.jpg").convert("RGB").save(forras, optimize=True)
        for e in ESETEK:
            kep = merce_kep(forras, e)
            Image.fromarray(kep).save(kimenet / f"ref-{e.nev}", optimize=True)
            print(f"{e.nev}: {kep.shape[1]}x{kep.shape[0]}")
        (kimenet / "forras.png").write_bytes(forras.read_bytes())
        (kimenet / "ini.txt").write_text(ini_szoveg(), encoding="utf-8")
    del qt


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=alapertelmezett_picasapy())
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
