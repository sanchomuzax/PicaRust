"""A #1000 PicasaPy-offscreen referenciája: a „Mappa felosztása itt” párbeszéde.

Csak a `felosztas-ablak.png` készül el, a többi áthelyezési referencia nem változik. Az ablak a
`folderPropertiesDialog`, ahogy a `FolderPane.qml` `openSplitFolderHere` függvénye nyitja.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-athelyezes/felosztas_ablak_picasapy.py \
        --munka .tmp/picasapy-felosztas
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))

import athelyezes_kep_picasapy as alap  # noqa: E402


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path, default=Path(__file__).resolve().parent)
    args = parser.parse_args()
    qt_app, _state, ablak, keptar = alap._indit(
        args.picasapy.expanduser().resolve(), args.munka.resolve()
    )

    from PySide6.QtCore import QObject
    from PySide6.QtQml import QQmlExpression, qmlContext

    def kifejezes(targy, szoveg: str):
        e = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = e.evaluate()
        if e.hasError():
            raise RuntimeError(e.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    panel = next(
        (t for t in ablak.findChildren(QObject) if t.metaObject().indexOfMethod(
            "openSplitFolderHere(QVariant,QVariant)") >= 0),
        None,
    )
    if panel is None:
        raise RuntimeError("nincs mappapanel")
    kep = str(keptar / "2024-nyar" / "kep-0.jpg")
    kifejezes(panel, f'openSplitFolderHere(["{kep}"], "2024-07-15")')
    alap._var(qt_app, 30)
    parbeszed = ablak.findChild(QObject, "folderPropertiesDialog")
    if parbeszed is None or not parbeszed.property("opened"):
        raise RuntimeError("a felosztás ablaka nem nyílt meg")
    hatter = "background.mapToItem(null, 0, 0)"
    x, y = kifejezes(parbeszed, f"{hatter}.x"), kifejezes(parbeszed, f"{hatter}.y")
    sz, m = kifejezes(parbeszed, "background.width"), kifejezes(parbeszed, "background.height")
    print(f"felosztas-ablak {x:.0f} {y:.0f} {sz:.0f} {m:.0f}", flush=True)
    if not ablak.grabWindow().save(str(args.kimenet / "felosztas-ablak.png")):
        raise RuntimeError("nem menthető: felosztas-ablak")
    os._exit(0)


if __name__ == "__main__":
    main()
