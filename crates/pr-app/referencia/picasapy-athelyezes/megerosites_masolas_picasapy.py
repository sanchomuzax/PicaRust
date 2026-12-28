"""A #988 PicasaPy-offscreen referenciái: a Beillesztés ablakai másolásnál.

A többi áthelyezési referenciát nem írja felül; csak a `megerosites-masolas.png` (megerősítő) és a
`halad-masolas.png` (folyamatjelző) készül el.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-athelyezes/megerosites_masolas_picasapy.py \
        --munka .tmp/picasapy-megerosites-masolas
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))

import athelyezes_kep_picasapy as alap  # noqa: E402

CEL_UT = "/kepek/Nyaralas"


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

    parbeszedek = kifejezes(ablak, "fileOpsDialogs.ensure()")
    alap._var(qt_app, 10)
    kep = str(keptar / "2024-nyar" / "kep-0.jpg").replace('"', "")

    def felvesz(nev: str, nyitas: str, fajlnev: str) -> None:
        d = parbeszedek.findChild(QObject, nev)
        if d is None:
            raise RuntimeError(f"nincs ilyen elem: {nev}")
        kifejezes(d, nyitas)
        alap._var(qt_app, 30)
        x = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).x")
        y = kifejezes(d, "contentItem.parent.mapToItem(null, 0, 0).y")
        sz, m = d.property("width"), d.property("height")
        print(f"{fajlnev} {x:.0f} {y:.0f} {sz:.0f} {m:.0f}", flush=True)
        if not ablak.grabWindow().save(str(args.kimenet / f"{fajlnev}.png")):
            raise RuntimeError(f"nem menthető: {fajlnev}")
        kifejezes(d, "close()")
        alap._var(qt_app, 20)

    felvesz("pasteConfirmDialog", f'openFor(["{kep}"], "{CEL_UT}", "copy")', "megerosites-masolas")
    felvesz("batchProgressDialog", f'report("copy", "{alap.CEL_URL}", 1, 3, 0)', "halad-masolas")
    os._exit(0)


if __name__ == "__main__":
    main()
