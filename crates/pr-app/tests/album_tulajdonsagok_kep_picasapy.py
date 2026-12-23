"""A PicasaPy Album tulajdonságai ablakának offscreen referenciaképe (#602).

Az ablakot a valódi Ctrl+N nyitja (Fájl > Új album); a dátummező szövege rögzített, hogy a kép
ne függjön a futtatás napjától. A `geometria.txt` első sora a párbeszéd helye az ablakban.

Használat a PicaRust gyökeréből:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \
        crates/pr-app/tests/album_tulajdonsagok_kep_picasapy.py \
        --picasapy "$HOME/Documents/PicasaPy" --munka .tmp/picasapy-album-tulajdonsagok
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

import athelyezes_kep_picasapy as ath

#: A kép rögzített dátuma, a mező magyar alakjában.
DATUM_MEZO = "2026. 12. 22."


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-album-tulajdonsagok",
    )
    args = parser.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, state, ablak, _keptar = ath._indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )
    # a rácsmérő lépése: ha az indulás végére a rács még üres, újratöltjük
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
        ath._var(qt_app, 20)

    from PySide6.QtCore import QObject, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    def kifejezes(targy: QObject, forras: str):
        kifejezes = QQmlExpression(qmlContext(targy), targy, forras)
        ertek = kifejezes.evaluate()
        if kifejezes.hasError():
            raise RuntimeError(kifejezes.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    QTest.keyClick(ablak, Qt.Key.Key_N, Qt.KeyboardModifier.ControlModifier)
    ath._var(qt_app, 30)
    d = ablak.findChild(QObject, "toolbarNewAlbumPropertiesDialog")
    if d is None or not d.property("visible"):
        raise RuntimeError("az Album tulajdonságai ablak nem nyílt meg a Ctrl+N-re")
    datum = d.findChild(QObject, "folderPropertiesDateField")
    if datum is None:
        raise RuntimeError("hiányzó Album tulajdonságai elem: album-datum")
    datum.setProperty("text", DATUM_MEZO)
    # a villogó szövegkurzor a kép készítésének pillanatától függne: a kijelölés marad
    nev_mezo = d.findChild(QObject, "folderPropertiesNameField")
    if nev_mezo is None:
        raise RuntimeError("hiányzó Album tulajdonságai elem: album-nev")
    nev_mezo.setProperty("cursorVisible", False)
    ath._var(qt_app, 10)

    nev = "folderPropertiesNameField"
    elemek = [
        ("album-parbeszed", d),
        ("album-nev", d.findChild(QObject, nev)),
        ("album-datum", d.findChild(QObject, "folderPropertiesDateField")),
        ("album-automatikus-datum", d.findChild(QObject, "folderPropertiesAutomaticDate")),
        ("album-zene-jelolo", d.findChild(QObject, "folderPropertiesUseMusic")),
        ("album-hely", d.findChild(QObject, "folderPropertiesLocation")),
        ("album-leiras", d.findChild(QObject, "folderPropertiesDescription")),
        ("album-ok", d.findChild(QObject, "folderPropertiesOkButton")),
        ("album-megse", d.findChild(QObject, "folderPropertiesCancelButton")),
    ]
    sorok = []
    for nev, elem in elemek:
        if elem is None:
            raise RuntimeError(f"hiányzó Album tulajdonságai elem: {nev}")
        # a párbeszéd `Popup`, nem `Item`: a helyét a tartalmát tartó elem adja
        hely = "contentItem.parent.mapToItem" if elem is d else "mapToItem"
        x = kifejezes(elem, f"{hely}(null, 0, 0).x")
        y = kifejezes(elem, f"{hely}(null, 0, 0).y")
        sz = elem.property("width")
        mag = elem.property("height")
        sorok.append(f"{nev} {x:.0f} {y:.0f} {sz:.0f} {mag:.0f}")

    kep = ablak.grabWindow()
    cel = args.kimenet / "album-tulajdonsagok.png"
    if not kep.save(str(cel)):
        raise RuntimeError(f"nem menthető a kép: {cel}")
    (args.kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok), flush=True)
    print(cel, flush=True)
    os._exit(0)


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    main()
