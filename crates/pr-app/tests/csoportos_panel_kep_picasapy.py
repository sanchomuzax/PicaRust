"""A #944 Csoportos szerkesztés folyamatpaneljének PicasaPy-mércéje.

A futtatott PicasaPy főablakán (1000x680, magyar felület) a kötegvezérlő
állapotát állítjuk be, és a valódi `BatchEditProgressPanel` képét mentjük:
`panel-rovid.png` (mappa "mappa", 1 / 2), `panel-hosszu.png` (hosszú
mappanév, 0 / 3) és `geometria.txt` (a panel és elemei helye, ablakkoordinátában).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/csoportos_panel_kep_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/picasapy-csoportos
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path

import athelyezes_kep_picasapy as ath

REPO = Path(__file__).resolve().parents[1]
HOSSZU = "Nyaralas-2024-Balaton-es-Tihany-kirandulas-valogatott-kepek"
ALLAPOTOK = (("panel-rovid", "mappa", 1, 2), ("panel-hosszu", HOSSZU, 0, 3))


def _bejar(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from _bejar(gyerek)


def meres(picasapy: Path, kimenet: Path, munka: Path) -> None:
    qt_app, state, ablak, _keptar = ath._indit(picasapy, munka)

    from PySide6.QtCore import QPointF

    vezerlo = state.controller
    vezerlo._ensure_batch_edit()
    panel = next(
        e for e in _bejar(ablak.contentItem()) if e.objectName() == "batchEditProgressPanel"
    )
    kimenet.mkdir(parents=True, exist_ok=True)
    sorok: list[str] = []

    def hely(elem) -> tuple[float, float, float, float]:
        pont = elem.mapToScene(QPointF(0, 0))
        return pont.x(), pont.y(), elem.width(), elem.height()

    for nev, mappa, kesz, osszes in ALLAPOTOK:
        vezerlo._batch_edit_active = True
        vezerlo._batch_edit_folder = str(munka / mappa)
        vezerlo._batch_edit_done = kesz
        vezerlo._batch_edit_total = osszes
        vezerlo.batchEditChanged.emit()
        ath._var(qt_app, 40)
        x, y, szel, mag = hely(panel)
        # a halvány külső keret a panel körüli 1 képponton ül, a kivágás azzal együtt
        kivagas = (int(x) - 1, int(y) - 1, int(szel) + 2, int(mag) + 2)
        if not ablak.grabWindow().copy(*kivagas).save(str(kimenet / f"{nev}.png")):
            raise RuntimeError(f"nem menthető: {nev}")
        sorok.append(f"{nev} {x:.2f} {y:.2f} {szel:.2f} {mag:.2f}")
        for elem in _bejar(panel):
            cimke = elem.objectName() or elem.property("text")
            if not cimke:
                continue
            ex, ey, esz, em = hely(elem)
            sorok.append(f"  {cimke} {ex - x:.2f} {ey - y:.2f} {esz:.2f} {em:.2f}")
    (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    ablak.setProperty("visible", False)
    ath._var(qt_app, 5)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet", type=Path, default=REPO / "referencia" / "picasapy-csoportos"
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.kimenet.resolve(), args.munka.resolve())


if __name__ == "__main__":
    main()
