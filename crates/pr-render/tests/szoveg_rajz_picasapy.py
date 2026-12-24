"""A képre írt felirat (`text=`) PicasaPy szerinti rajza, a #724 mércéje.

A PicasaPy szövegrajzolóját (`render/text_overlay.py`, `apply_text_overlay`) futtatja a Qt betűútján,
Liberation Sans betűvel. Minden eset egy PNG a `szoveg_rajz` mappában, az adatai az `esetek.tsv` soraiban:
név, tartalom, x, y, méret (a 8..96-os lista értéke), forgatás (radián), kitöltő szín, körvonalszín,
körvonal képpontban, van-e kitöltés, félkövér, dőlt, aláhúzott, igazítás, átlátszóság.

Használat (a PicasaPy virtuális környezetével):

    QT_QPA_PLATFORM=offscreen "$HOME/Documents/PicasaPy/.venv/bin/python" \
      crates/pr-render/tests/szoveg_rajz_picasapy.py --picasapy "$HOME/.local/share/picarust-merce/picasapy"
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path

sys.dont_write_bytecode = True

SZEL, MAG = 600, 400
ALAP = {
    "tartalom": "Nyári emlék", "x": 0.1, "y": 0.1, "meret": 48.0, "forgatas": 0.0,
    "kitolto": (255, 255, 255), "korvonal": (0, 0, 0), "vastagsag": 0, "kitoltve": True,
    "felkover": False, "dolt": False, "alahuzott": False, "igazitas": "left", "atlatszosag": 1.0,
}
ESETEK = {
    "bal": {},
    "kozep": {"igazitas": "center", "x": 0.5, "y": 0.4},
    "jobb": {"igazitas": "right", "x": 0.95, "y": 0.6},
    "nagy": {"meret": 96.0},
    "kicsi": {"meret": 12.0, "kitolto": (255, 220, 40)},
    "alahuzott": {"alahuzott": True},
    "felkover": {"felkover": True},
    "dolt": {"dolt": True},
    "felkover-dolt": {"felkover": True, "dolt": True},
    "korvonal": {"korvonal": (200, 30, 30), "vastagsag": 8},
    "csak-korvonal": {"korvonal": (255, 0, 0), "vastagsag": 4, "kitoltve": False},
    # Középen áll: a PicasaPy fektetve rajzol és utána forgat, a kép szélén levágná a szöveg elejét.
    "fuggoleges": {"forgatas": math.pi / 2, "x": 0.5},
    "ferde": {"forgatas": 0.3, "y": 0.3},
    "felig-atlatszo": {"atlatszosag": 0.5},
    "kilogo": {"x": 0.7, "y": 0.8},
}


def hatter():
    import numpy as np

    kep = np.empty((MAG, SZEL, 3), dtype=np.uint8)
    kep[:, : SZEL // 2] = (40, 80, 90)
    kep[:, SZEL // 2 :] = (90, 60, 110)
    return kep


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--picasapy", required=True, type=Path)
    kapcsolok = ertelmezo.parse_args()
    sys.path.insert(0, str(kapcsolok.picasapy.expanduser().resolve() / "src"))

    from PIL import Image
    from PySide6.QtGui import QFontInfo, QGuiApplication

    _qt = QGuiApplication([])
    from picasapy.render.text_fonts import qt_font_for
    from picasapy.render.text_overlay import apply_text_overlay

    betu = qt_font_for("Liberation Sans", 48, bold=False, italic=False, underline=False)
    if betu is None or QFontInfo(betu).family() != "Liberation Sans":
        raise RuntimeError("a Liberation Sans betű nem elérhető, a mérés nem érvényes")
    ki = Path(__file__).resolve().parent / "szoveg_rajz"
    ki.mkdir(exist_ok=True)
    sorok = ["nev\t" + "\t".join(ALAP)]
    Image.fromarray(hatter()).save(ki / "hatter.png")
    for nev, elteres in ESETEK.items():
        e = {**ALAP, **elteres}
        kep = apply_text_overlay(
            hatter(), e["tartalom"], e["x"], e["y"],
            color=e["kitolto"], outline_color=e["korvonal"], outline_thickness=e["vastagsag"],
            fill_enabled=e["kitoltve"], opacity=e["atlatszosag"], rotation=e["forgatas"],
            font_family="Liberation Sans", font_size_pt=e["meret"], bold=e["felkover"],
            italic=e["dolt"], underline=e["alahuzott"], align=e["igazitas"],
        )
        Image.fromarray(kep).save(ki / f"{nev}.png")
        sorok.append("\t".join([nev, *(
            ",".join(map(str, v)) if isinstance(v, tuple) else str(int(v)) if isinstance(v, bool) else str(v)
            for v in e.values()
        )]))
    (ki / "esetek.tsv").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
