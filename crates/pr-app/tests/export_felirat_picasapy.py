"""A mentett felirat az exportált képen: a PicaRust összevetésének mércéje (#814).

A mérce a PicasaPy saját szövegrajzolója (`render/text_overlay.py`, `apply_text_overlay`), ugyanabban a
képkockában, amelyben a PicasaPy szerkesztője mutatja: a `filters=` lánc és a vágás után, a `rotate=`
forgatás előtt. A kisebb (legfeljebb 2560 képpontos) képeken a teljes felbontású kép a vászon, a
nagyobbakon a szerkesztő 2560-as előnézete (`_decode_source`), 8 képpontos körvonallal. Az eredeti
Picasa exportja a feliratot ráírja (`docs/specs/picasa-email-kuldes.md`); a PicasaPy `export_photos`
útja nem, ezért itt a rajzolót hívjuk közvetlenül.

Futtatás (a PicasaPy forrásával):
  QT_QPA_PLATFORM=offscreen "$HOME/Documents/PicasaPy/.venv/bin/python" -B \
      crates/pr-app/tests/export_felirat_picasapy.py \
      --picasapy "$HOME/.local/share/picarust-merce/picasapy" \
      --kimenet crates/pr-app/referencia/picasapy-export-felirat
"""

from __future__ import annotations

import argparse
import os
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True

#: a felirat fehér, a körvonal fekete, piros vagy a kitöltés sárga (ARGB)
FEHER, FEKETE, PIROS, SARGA = 0xFFFFFFFF, 0xFF000000, 0xFFC81E1E, 0xFFFFDC28
#: a nagy képek kétszínű háttere (a PicaRust-próba ugyanezt állítja elő)
NAGY_MERET = (4200, 3000)
NAGY_SZINEK = ((40, 80, 90), (90, 60, 110))
#: az EXIF-ben ezt keresi a próba: az újrakódolt kimenetben is meg kell lennie
EXIF_GYARTO = "PicaRustProba"
VAGAS = ("filters=crop64=1,19991999e666e666;", "crop=rect64(19991999e666e666)")


@dataclass(frozen=True)
class Eset:
    nev: str
    meret_pt: float = 48.0
    x: float = 0.1
    y: float = 0.2
    kitolto: int = FEHER
    korvonal: int = FEKETE
    vastagsag: float = 1.0
    felkover: bool = False
    dolt: bool = False
    alahuzott: bool = False
    igazitas: int = 0
    elotte: tuple[str, ...] = ()
    forgatas: int = 0
    max_meret: int | None = None
    aktiv: int = 1
    tartalom: str | None = "Nyári emlék"
    betu: str = "Liberation Sans"

    @property
    def nagy(self) -> bool:
        return self.nev.startswith("nagy")


ESETEK = (
    Eset("sima.jpg"),
    Eset("kikapcsolt.jpg", aktiv=0),
    Eset("nincs-szoveg.jpg", tartalom=None),
    Eset("forgatott.jpg", kitolto=SARGA, felkover=True, elotte=("rotate=rotate(1)",), forgatas=1),
    Eset("vagott.jpg", x=0.5, y=0.3, korvonal=PIROS, dolt=True, igazitas=1, elotte=VAGAS),
    Eset("atmeretezett.jpg", alahuzott=True, max_meret=320),
    Eset("nagy.png", meret_pt=12.0, korvonal=PIROS),
    # A hely mindkét vásznon (2048x1463-as vágott előnézet, 3360x2400-as vágott export) egész
    # képpontra esik (0,5625 és 0,7), a 18 pontos betű is alig kerekedik: így a mérés a körvonalat
    # és az elhelyezést méri, nem az előnézet egész képpontra kerekítését.
    Eset("nagy-vagott.png", meret_pt=18.0, x=0.5625, y=0.7, korvonal=PIROS, elotte=VAGAS),
)


def alapertelmezett_picasapy() -> Path:
    kornyezeti = os.environ.get("PICASAPY_ROOT")
    if kornyezeti:
        return Path(kornyezeti)
    return Path.home() / ".local/share/picarust-merce/picasapy"


def forraskep(cel: Path) -> None:
    """Mintás, 640x480-as kép EXIF-fel: a felirat rajta bármely színben látható eltérést ad."""
    kep = Image.new("RGB", (640, 480))
    for y in range(0, 480, 20):
        for x in range(0, 640, 20):
            szin = ((x // 20 * 7) % 200, (y // 20 * 11) % 200, 90)
            kep.paste(szin, (x, y, x + 20, y + 20))
    exif = Image.Exif()
    exif[0x010F] = EXIF_GYARTO
    kep.save(cel, "JPEG", quality=92, exif=exif)


def nagy_forraskep(cel: Path) -> None:
    szel, mag = NAGY_MERET
    tomb = np.empty((mag, szel, 3), dtype=np.uint8)
    tomb[:, : szel // 2] = NAGY_SZINEK[0]
    tomb[:, szel // 2 :] = NAGY_SZINEK[1]
    Image.fromarray(tomb).save(cel)


def feliratsor(e: Eset) -> str:
    """Egy blokk a `text=` sor mért alakjában."""
    betu = e.betu
    geometria = f"{e.x:.6f},{e.y:.6f},{e.meret_pt / 360.0:.6f},0.000000"
    jelzok = 49152 | (0x8 if e.dolt else 0) | (0x1 if e.alahuzott else 0)
    mod = 2 if e.vastagsag > 0 else 0
    stilus = (
        f"v1,{e.kitolto},{e.korvonal},128.000000,1.000000,{e.vastagsag:.6f},1.000000,"
        f"{700 if e.felkover else 400},{(e.igazitas << 8) | mod},{jelzok}"
    )
    hossz = len(e.tartalom.encode("utf-8"))
    blokkhossz = (
        len(str(hossz)) + 1 + hossz + 1 + len(betu) + 1 + len(geometria) + 1 + len(stilus) + 1
    )
    return f"text=1;{blokkhossz};{hossz};{e.tartalom};{betu};{geometria};{stilus};;"


def ini_szoveg() -> str:
    sorok = []
    for e in ESETEK:
        sorok.append(f"[{e.nev}]")
        sorok.extend(e.elotte)
        if e.tartalom is not None:
            sorok.append(feliratsor(e))
        sorok.append(f"textactive={e.aktiv}")
    return "\n".join(sorok) + "\n"


def felirat_rajzolva(rgb: np.ndarray, e: Eset) -> np.ndarray:
    """A PicasaPy előnézeti útja: a mentett blokk stílusa, a rajzoló a teljes tömbre."""
    from picasapy.app.edit_controller_text_mixin import _argb_to_rgb
    from picasapy.app.edit_preview_redeye import _outline_px
    from picasapy.ini.text_overlay import alignment_name, parse_text
    from picasapy.render.text_overlay import apply_text_overlay

    blokk = parse_text(feliratsor(e).removeprefix("text=")).blocks[0]
    stilus = blokk.style
    return apply_text_overlay(
        rgb,
        blokk.content,
        blokk.geometry.x,
        blokk.geometry.y,
        color=_argb_to_rgb(stilus.fill_argb),
        outline_color=_argb_to_rgb(stilus.outline_argb),
        outline_thickness=_outline_px(stilus.unknown_a),
        opacity=1.0,
        rotation=blokk.geometry.rotation,
        font_family=blokk.font,
        font_size_pt=blokk.geometry.size * 360.0,
        bold=stilus.weight >= 700,
        italic=stilus.italic,
        underline=stilus.underline,
        align=alignment_name(stilus.alignment),
    )


def merce_kep(forras: Path, e: Eset) -> np.ndarray:
    """A lánc és a vágás után, a forgatás előtt rajzolt felirat (RGB)."""
    from picasapy.app.edit_preview_source import _decode_source
    from picasapy.export.export_pixels import render_photo_pixels
    from picasapy.ini.filters import parse_filters
    from picasapy.render import apply_filters

    szuro = next((s.removeprefix("filters=") for s in e.elotte if s.startswith("filters=")), None)
    ops = parse_filters(szuro) if szuro else ()
    if e.nagy:
        rgb = _decode_source(forras)
        if ops:
            rgb, _kihagyott = apply_filters(rgb, ops)
    else:
        rgb = render_photo_pixels(forras, ops)[:, :, ::-1].copy()
    rgb = felirat_rajzolva(np.ascontiguousarray(rgb), e)
    if e.forgatas:
        rgb = np.rot90(rgb, k=-e.forgatas)
    if e.max_meret:
        from picasapy.lazy_cv2 import cv2

        mag, szel = rgb.shape[:2]
        arany = e.max_meret / max(szel, mag)
        rgb = cv2.resize(
            np.ascontiguousarray(rgb),
            (round(szel * arany), round(mag * arany)),
            interpolation=cv2.INTER_AREA,
        )
    return np.ascontiguousarray(rgb)


def meres(picasapy: Path, kimenet: Path) -> None:
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtGui import QFontInfo, QGuiApplication

    qt = QGuiApplication.instance() or QGuiApplication([])
    from picasapy.render.text_fonts import qt_font_for

    betu = qt_font_for("Liberation Sans", 48)
    if betu is None or QFontInfo(betu).family() != "Liberation Sans":
        raise RuntimeError("a Liberation Sans betű nem elérhető, a mérés nem érvényes")

    kimenet.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="pr-export-felirat-") as tmp:
        munka = Path(tmp)
        forras = munka / "forras.jpg"
        forraskep(forras)
        nagy = munka / "nagy.png"
        nagy_forraskep(nagy)
        for e in ESETEK:
            if e.aktiv == 0 or e.tartalom is None:
                continue
            kep = merce_kep(nagy if e.nagy else forras, e)
            Image.fromarray(kep).save(kimenet / f"ref-{Path(e.nev).stem}.png", optimize=True)
            print(f"{e.nev}: {kep.shape[1]}x{kep.shape[0]}")
        (kimenet / "forras.jpg").write_bytes(forras.read_bytes())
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
