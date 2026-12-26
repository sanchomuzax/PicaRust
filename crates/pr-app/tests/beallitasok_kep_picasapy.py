"""A #874 Beállítások párbeszéd PicasaPy-oldali offscreen mérő- és referenciakép-készítője.

A PicasaPy `OptionsDialog.qml` ablakát (680x460) magyar felülettel és Open Sans betűvel
rajzolja ki az Általános fülön, azonos kezdeti állapottal, valamint kiírja minden elem pontos
geometriáját (`geometria.txt`).
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

import athelyezes_kep_picasapy as ath


def _bejar(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from _bejar(gyerek)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-beallitasok",
    )
    args = parser.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, state, ablak, _keptar = ath._indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )

    from PySide6.QtCore import QObject, QPointF
    from PySide6.QtQml import QQmlExpression, qmlContext

    def kifejezes(targy: QObject, forras: str):
        expr = QQmlExpression(qmlContext(targy), targy, forras)
        ertek = expr.evaluate()
        if expr.hasError():
            raise RuntimeError(expr.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    # Rögzített értékek, hogy a nyelv és célmappa ne függjön a futtatógép útvonalától
    state.import_source_controller.setDefaultDestination("/tmp")
    state.controller.setLanguage("hu")
    ath._var(qt_app, 10)

    # Megnyitás a MainWindow-ból (Tools -> Options)
    kifejezes(ablak, "optionsDialog.open()")
    ath._var(qt_app, 30)

    dlg = None
    for w in qt_app.topLevelWindows():
        if w.objectName() == "optionsDialog":
            dlg = w
            break
    if dlg is None or not dlg.property("visible"):
        raise RuntimeError("az OptionsDialog nem nyílt meg")

    # Várjuk meg, míg a TabBar elrendezése lefut
    ath._var(qt_app, 20)

    nevek = [
        "optionsTabBar",
        "optionsTabGeneral",
        "optionsTabEmail",
        "optionsTabFileTypes",
        "optionsTabSlideshow",
        "optionsTabPrinting",
        "optionsTabNetwork",
        "optionsTabWebAlbums",
        "optionsTabNameTags",
        "optionsTabGooglePhotos",
        "optionsTabScrollLeftButton",
        "optionsTabScrollRightButton",
        "optionsTabStack",
        "optionsGeneralUiHeading",
        "optionsUiTransitionsCheck",
        "optionsShowTooltipsCheck",
        "optionsSingleClickExitCheck",
        "optionsGeneralFilesHeading",
        "optionsAutoExcludeCheck",
        "optionsClearCacheFilesCheck",
        "optionsSkipDeleteConfirmCheck",
        "optionsSkipRemoveConfirmCheck",
        "optionsGeneralFilesDivider",
        "optionsUpdateModeCombo",
        "optionsAutomaticUpdatesCheck",
        "optionsAutomaticUpdatesDescription",
        "optionsLanguageCombo",
        "optionsImportDestinationLabel",
        "optionsImportDestField",
        "optionsImportDestBrowseButton",
        "optionsOkButton",
        "optionsCancelButton",
    ]
    talalt = {}
    root_item = dlg.contentItem()
    for elem in _bejar(root_item):
        nev = elem.objectName()
        if nev in nevek and nev not in talalt:
            talalt[nev] = elem

    sorok = [f"optionsDialog 0 0 {dlg.width()} {dlg.height()}"]
    for nev in nevek:
        elem = talalt.get(nev)
        if elem is None:
            sorok.append(f"{nev} HIANYZIK")
            continue
        pont = elem.mapToScene(QPointF(0, 0))
        vis = bool(elem.isVisible())
        en = bool(elem.isEnabled())
        sorok.append(
            f"{nev} {pont.x():.0f} {pont.y():.0f} {elem.width():.0f} {elem.height():.0f} vis={int(vis)} en={int(en)}"
        )

    kep = dlg.grabWindow()
    cel = args.kimenet / "options-general.png"
    if not kep.save(str(cel)):
        raise RuntimeError(f"nem menthető a kép: {cel}")
    (args.kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")

    # Nyitott nyelvválasztó rögzítése (options-language.png)
    nyelv_combo = talalt.get("optionsLanguageCombo")
    if nyelv_combo is None:
        raise RuntimeError("hiányzik az optionsLanguageCombo")
    kifejezes(nyelv_combo, "popup.open()")
    ath._var(qt_app, 30)
    kep_nyelv = dlg.grabWindow()
    cel_nyelv = args.kimenet / "options-language.png"
    if not kep_nyelv.save(str(cel_nyelv)):
        raise RuntimeError(f"nem menthető a kép: {cel_nyelv}")
    kifejezes(nyelv_combo, "popup.close()")
    ath._var(qt_app, 10)

    # Túlcsorduló fülsor mérése 480x360-on
    dlg.resize(480, 360)
    ath._var(qt_app, 30)
    tul_sorok = []
    for nev in (
        "optionsTabBar",
        "optionsTabScrollLeftButton",
        "optionsTabScrollRightButton",
        "optionsOkButton",
        "optionsCancelButton",
    ):
        elem = talalt.get(nev)
        if elem is None:
            continue
        pont = elem.mapToScene(QPointF(0, 0))
        vis = bool(elem.isVisible())
        en = bool(elem.isEnabled())
        tul_sorok.append(
            f"{nev} {pont.x():.0f} {pont.y():.0f} {elem.width():.0f} {elem.height():.0f} vis={int(vis)} en={int(en)}"
        )
    kep_tul = dlg.grabWindow()
    cel_tul = args.kimenet / "options-overflow.png"
    if not kep_tul.save(str(cel_tul)):
        raise RuntimeError(f"nem menthető a kép: {cel_tul}")
    (args.kimenet / "geometria-tulcsordulas.txt").write_text("\n".join(tul_sorok) + "\n", encoding="utf-8")

    # Fókuszban lévő célmező az eredeti méreten, utolsónak, hogy a többi képet ne érintse
    dlg.resize(680, 460)
    ath._var(qt_app, 30)
    mezo = talalt.get("optionsImportDestField")
    if mezo is None:
        raise RuntimeError("hiányzik az optionsImportDestField")
    kifejezes(mezo, "forceActiveFocus()")
    ath._var(qt_app, 30)
    if not dlg.grabWindow().save(str(args.kimenet / "options-focus.png")):
        raise RuntimeError("nem menthető a fókuszos kép")

    print("\n".join(sorok), flush=True)
    print("--- 480x360 ---", flush=True)
    print("\n".join(tul_sorok), flush=True)
    print(cel, flush=True)
    os._exit(0)


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    main()
