"""A PicasaPy paraméterkatalógus futtatott referenciájának előállítása."""

from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path


def picasapy_csempek(picasapy: Path) -> set[str]:
    qml = picasapy / "src/picasapy/app/qml/PicasaPy"
    talalatok: set[str] = set()
    for nev in (
        "EditorEffectsTab1.qml",
        "EditorEffectsTab2.qml",
        "EditorEffectsTab3.qml",
        "EditorEffectsTab4.qml",
    ):
        szoveg = (qml / nev).read_text(encoding="utf-8")
        talalatok.update(re.findall(r'effectThumbSource\("([a-zA-Z0-9_]+)"\)', szoveg))
        talalatok.update(re.findall(r'(?:effectRequested|tryOpenParamPanel)\("([a-zA-Z0-9_]+)"', szoveg))
    from picasapy.ini.legacy_effects import LEGACY_EFFECTS

    talalatok.update(effect.key for effect in LEGACY_EFFECTS if effect.key != "focalpixelate")
    return talalatok


def magyar_felirat(translator, nev: str, felirat: str) -> str:
    if not felirat:
        return ""
    forras = {"Preserve Color": "Color Preservation", "Gradient": "Feather"}.get(
        felirat, felirat
    )
    disambiguation = "Legacy Lighting Fixes" if nev == "triple" and felirat == "Brightness" else None
    forditas = translator.translate("EditorParamPanel", forras, disambiguation)
    return str(forditas or forras)


def fo() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", Path.home() / "Documents/PicasaPy")),
    )
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia/picasapy-effekt-param/katalogus.tsv",
    )
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    sys.path.insert(0, str(picasapy / "src"))

    from PySide6.QtCore import QCoreApplication, QTranslator
    from picasapy.app.effect_params import (
        PARAMETERLESS_EFFECTS,
        _CATALOGUE,
        effect_params,
        has_params,
        resolve_effect_params,
    )
    from picasapy.ini.legacy_effects import LEGACY_EFFECTS
    from picasapy.render.chain import can_offer_filter_control

    alkalmazas = QCoreApplication.instance() or QCoreApplication([])
    translator = QTranslator(alkalmazas)
    qm = picasapy / "src/picasapy/app/i18n/picasapy_hu.qm"
    if not translator.load(str(qm)):
        raise RuntimeError(f"A magyar PicasaPy fordítás nem tölthető be: {qm}")
    alkalmazas.installTranslator(translator)

    csempek = picasapy_csempek(picasapy)
    regi = {effect.key for effect in LEGACY_EFFECTS}
    nevek = sorted(set(_CATALOGUE) | set(PARAMETERLESS_EFFECTS) | regi | csempek)
    args.kimenet.parent.mkdir(parents=True, exist_ok=True)
    with args.kimenet.open("w", encoding="utf-8", newline="") as fajl:
        fajl.write("# PicasaPy effect_params.resolve_effect_params, 6000x4000; QML-feliratok: picasapy_hu.qm\n")
        fajl.write("# oszlopok: kulcs, csempe, van_parametere, regi_aktiv, parameterek\n")
        fajl.write("# paraméter: kulcs|felirat|fajta|min|max|alap|lépés|szín|maxképlet|alapképlet\n")
        for nev in nevek:
            params = resolve_effect_params(nev, 6000, 4000)
            rekordok = []
            for param in params:
                mezo = (
                    param.key,
                    magyar_felirat(translator, nev, param.label),
                    param.kind,
                    str(param.minimum),
                    str(param.maximum),
                    str(param.default),
                    str(param.step),
                    param.color,
                    param.max_formula or "",
                    param.default_formula or "",
                )
                rekordok.append("|".join(mezo))
            fajl.write(
                f"{nev}\t{int(nev in csempek)}\t{int(has_params(nev))}"
                f"\t{int(nev in regi and can_offer_filter_control(nev))}\t{';'.join(rekordok)}\n"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(fo())
