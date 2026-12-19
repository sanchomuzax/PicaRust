"""A #551 Finomhangolás fülének PicasaPy-oldali mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (`1000x680`, magyar felülettel,
Open Sans betűvel), megnyitja az első fotót a szerkesztőben, a 2. (Finomhangolás)
fülre vált, és menti:

- `picasapy-finomhangolas-alap.png`: a fül alapállapota (a csúszkák nullán);
- `picasapy-finomhangolas-huzott.png`: négy csúszka húzás után (Derítőfény 0,5,
  Kiemelések 0,24, Árnyékok 0,12, Színhőmérséklet 0,4) és a pipettával a kép
  közepéből vett alapszín;
- `minta.jpg`: a közös mintafotó (a Rust-próba ugyanezt a fájlt olvassa);
- `geometria.txt`: a vezérlők jelenetbeli helye és mérete;
- `lanc.tsv`: a valódi vezérlő láncai és visszavonás/újra feliratai lépésenként
  (húzás, újabb húzás, Visszavonás, Újra, fülváltás utáni húzás, pipetta, szín-pálca);
  az elvárt láncszöveget a Rust-próbák innen veszik.

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python -B \
        crates/pr-app/tests/finomhangolas_kep_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/picasapy-finomhangolas \
        --kimenet crates/pr-app/referencia/picasapy-finomhangolas
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import effektfulek_kep_picasapy as effekt  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

# A húzott állapot csúszkaértékei: Derítőfény, Kiemelések, Árnyékok, Színhőmérséklet.
HUZOTT = (0.5, 0.24, 0.12, 0.4)

# A vizsgált vezérlők objektumnevei a PicasaPy QML-jében.
ELEMEK = (
    "finetuneColumn",
    "finetuneFillSlider",
    "finetuneHighlightsSlider",
    "finetuneShadowsSlider",
    "finetuneTempSlider",
    "finetuneLightingWand",
    "finetuneNeutralSwatch",
    "finetuneNeutralPicker",
    "finetuneColorWand",
    "editorGlobalUndoRow",
)


def _megvar(qt_app, masodperc: float = 0.8) -> None:
    """A háttérben futó előnézetek lefutnak, majd a kép állandósul."""
    vege = time.monotonic() + masodperc
    while time.monotonic() < vege:
        qt_app.processEvents()
        time.sleep(0.02)


def _sor(edit, kulcs: str) -> str:
    return "\t".join(
        [kulcs, str(edit.effectChain), str(edit.undoLabel), str(edit.redoLabel)]
    )


def _csuszkak_beallit(qt_app, panel, ablak, ertekek) -> None:
    """A négy csúszka fogantyúja a megadott értéken, előnézet nélkül."""
    nevek = (
        "finetuneFillSlider",
        "finetuneHighlightsSlider",
        "finetuneShadowsSlider",
        "finetuneTempSlider",
    )
    panel.setProperty("suppressFinetune", True)
    for nev, ertek in zip(nevek, ertekek):
        effekt._elem(ablak, nev).setProperty("value", float(ertek))
    panel.setProperty("suppressFinetune", False)
    qt_app.processEvents()


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    minta = kimenet / "minta.jpg"
    effekt.minta_keszit(minta)

    eredeti_keptar = racs.keptar_keszit

    def keptar_keszit(gyoker: Path, forras: Path, *args) -> list:
        eredmeny = eredeti_keptar(gyoker, forras, *args)
        cel = gyoker / effekt.ELSO_KEP
        cel.write_bytes(minta.read_bytes())
        os.utime(cel, (racs.ALAP_IDO, racs.ALAP_IDO))
        return eredmeny

    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject

    edit = state.edit_controller
    try:
        effekt._varj(qt_app, lambda: state.controller.photos.rowCount() > 0, 90.0)
        ablak.resize(racs.SZELES, racs.MAGAS)
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.openPhotoViewer(0)
        racs._var_allando_kepre(qt_app, ablak)
        viewer = ablak.findChild(QObject, "photoViewer")
        if not edit._photo_id:
            viewer.beginEditCurrent()
            qt_app.processEvents()
        if not edit._photo_id:
            modell = viewer.property("photosModel")
            edit.beginEdit(modell.idAt(0), modell.filePathAt(0))
        effekt._varj(qt_app, lambda: bool(edit._photo_id))
        panel = ablak.findChild(QObject, "viewerEditorPanel")
        panel.setProperty("activeTab", 1)
        _megvar(qt_app)
        # a megnyitott nézegetőben az első átméretezés érvényesül csak: előbb nagyobb, aztán
        # a kívánt méret (ugyanígy jár az effektfülek mérője), hogy a kép 1000x680 legyen
        ablak.resize(racs.SZELES, 900)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.resize(racs.SZELES, racs.MAGAS)
        racs._var_allando_kepre(qt_app, ablak)

        # alapállapot
        alap = racs._var_allando_kepre(qt_app, ablak)
        alap.save(str(kimenet / "picasapy-finomhangolas-alap.png"))
        geometria = []
        for nev in ELEMEK:
            elem = effekt._elem(ablak, nev)
            if elem is None:
                raise RuntimeError(f"nincs ilyen elem: {nev}")
            x, y, szel, mag = effekt._geometria(elem)
            geometria.append(f"{nev} {x} {y} {szel} {mag}")

        sorok = [_sor(edit, "alap")]

        # 1. a Derítőfény húzása: új réteg és egy Visszavonás-lépés
        edit.previewFinetune(0.504505, 0.0, 0.0, 0.0)
        edit.setFinetune(0.504505, 0.0, 0.0, 0.0)
        sorok.append(_sor(edit, "derites-huzas"))
        # 2. újabb csúszkák ugyanabban a látogatásban: ugyanaz a réteg, nincs új lépés
        edit.setFinetune(*HUZOTT)
        sorok.append(_sor(edit, "tobb-csuszka"))
        # 3. Visszavonás és Újra: az egész látogatás egy lépés
        edit.undo()
        sorok.append(_sor(edit, "visszavonas"))
        edit.redo()
        sorok.append(_sor(edit, "ujra"))
        # 4. fülváltás lezárja a látogatást: a következő húzás új réteg
        edit.closeFinetuneVisit()
        edit.setFinetune(0.3, 0.0, 0.0, 0.0)
        sorok.append(_sor(edit, "fulvaltas-utan"))
        edit.undo()
        edit.undo()
        sorok.append(_sor(edit, "ket-visszavonas"))
        edit.redo()
        edit.redo()
        edit.closeFinetuneVisit()
        # 5. csupa nulla látogatás nyom nélkül eltűnik
        edit.setFinetune(0.0, 0.2, 0.0, 0.0)
        sorok.append(_sor(edit, "uj-latogatas"))
        edit.setFinetune(0.0, 0.0, 0.0, 0.0)
        sorok.append(_sor(edit, "csupa-nulla"))
        edit.closeFinetuneVisit()
        # a további lépések tiszta lappal
        while edit.canUndo:
            edit.undo()
        edit.closeFinetuneVisit()
        sorok.append(_sor(edit, "tiszta"))

        # 6. a pipetta: a kép közepének területátlaga
        ok = edit.pickNeutralColor(0.5, 0.5)
        sorok.append(_sor(edit, f"pipetta-kozep-{int(ok)}"))
        edit.undo()
        edit.closeFinetuneVisit()
        ok = edit.pickNeutralColor(0.31, 0.77)
        sorok.append(_sor(edit, f"pipetta-masik-{int(ok)}"))
        edit.undo()
        edit.closeFinetuneVisit()
        # 7. a szín-pálca
        ok = edit.applyColorWand()
        sorok.append(_sor(edit, f"szin-palca-{int(ok)}"))
        edit.undo()
        edit.closeFinetuneVisit()
        sorok.append(_sor(edit, "tiszta-ujra"))
        # 8. a fény-pálca (egygombos javítás): ismételt kattintás nem csinál semmit, és a
        # következő csúszkahúzás új réteg a javítás mögött
        edit.toggleTool("autolight")
        sorok.append(_sor(edit, "feny-palca-1"))
        edit.toggleTool("autolight")
        sorok.append(_sor(edit, "feny-palca-ismet"))
        edit.setFinetune(0.5, 0.0, 0.0, 0.0)
        sorok.append(_sor(edit, "feny-palca-es-huzas"))
        edit.undo()
        edit.undo()
        edit.closeFinetuneVisit()
        sorok.append(_sor(edit, "tiszta-feny-palca"))

        # a húzott állapot képe: a négy csúszka, majd a pipetta a kép közepén
        edit.setFinetune(*HUZOTT)
        edit.pickNeutralColor(0.5, 0.5)
        panel.setProperty("neutralColor", edit.neutralColor)
        _csuszkak_beallit(qt_app, panel, ablak, HUZOTT)
        _megvar(qt_app, 1.5)
        sorok.append(_sor(edit, "huzott"))
        huzott = racs._var_allando_kepre(qt_app, ablak)
        huzott.save(str(kimenet / "picasapy-finomhangolas-huzott.png"))
        geometria.append(f"neutralColor {edit.neutralColor}")

        (kimenet / "lanc.tsv").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        (kimenet / "geometria.txt").write_text(
            "\n".join(geometria) + "\n", encoding="utf-8"
        )
        print("\n".join(sorok))
        print("\n".join(geometria))
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ["PICASAPY_ROOT"])
        if os.environ.get("PICASAPY_ROOT")
        else Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-finomhangolas",
    )
    args = parser.parse_args()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
