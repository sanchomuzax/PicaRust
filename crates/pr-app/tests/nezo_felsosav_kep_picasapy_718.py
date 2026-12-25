"""A #718 néző felső sávjának PicasaPy-oldali képmérője: rámutatás és lenyomás.

A magyar, Open Sans felületet tényleges rács-dupla kattintással nyitja meg,
majd 1000x680-as ablakban kivágja a Lejátszás gomb nyugalmi, rámutatott és
lenyomott rajzát, valamint a letiltott AB és AA gomb nyugalmi és rámutatott
rajzát. Minden kivágás valódi egéreseménnyel készül.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import nezo_felsosav_kep_picasapy_609 as nezo609  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

SZELES = 1000
MAGAS = 680


def _allando_kep(alkalmazas, ablak):
    return racs._var_allando_kepre(alkalmazas, ablak)


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, allapot, alkalmazas, ablak = talca._alkalmazas_felepit(picasapy, munka)
    try:
        nezo609._nyit_racs_dupla_kattintassal(
            alkalmazas, ablak, allapot.controller, allapot
        )
        ablak.resize(SZELES, MAGAS)
        nezo609._varj_feltetelre(
            alkalmazas,
            lambda: ablak.width() == SZELES and ablak.height() == MAGAS,
            "az 1000 képpontos mérőablak",
        )
        lejatszas = nezo609._elem(ablak, "viewerPlayButton")
        ketfele = {
            "ab": nezo609._elem(ablak, "viewerLayoutAb"),
            "aa": nezo609._elem(ablak, "viewerLayoutAa"),
        }
        if lejatszas is None or any(elem is None for elem in ketfele.values()):
            raise RuntimeError("A mérendő gomb nem található")
        bal = Qt.MouseButton.LeftButton
        nincs = Qt.KeyboardModifier.NoModifier
        felre = QPoint(10, 300)

        QTest.mouseMove(ablak, felre)
        nezo609._ment_kivagas(
            _allando_kep(alkalmazas, ablak),
            lejatszas,
            kimenet / "picasapy-nezo-lejatszas-nyugalom.png",
        )
        # az offscreen platform nem jelez rámutatás-effektust; asztalon a gomb jelzi
        lejatszas.setProperty("hoverEnabled", True)
        kozep = nezo609._kozeppont(lejatszas)
        QTest.mouseMove(ablak, kozep)
        nezo609._varj_feltetelre(
            alkalmazas,
            lambda: lejatszas.property("hovered") is True,
            "a Lejátszás gomb rámutatása",
        )
        nezo609._ment_kivagas(
            _allando_kep(alkalmazas, ablak),
            lejatszas,
            kimenet / "picasapy-nezo-lejatszas-ramutatas.png",
        )
        QTest.mousePress(ablak, bal, nincs, kozep)
        nezo609._ment_kivagas(
            _allando_kep(alkalmazas, ablak),
            lejatszas,
            kimenet / "picasapy-nezo-lejatszas-lenyomas.png",
        )
        # a gombon kívül felengedve a diavetítés nem indul el
        QTest.mouseMove(ablak, felre)
        QTest.mouseRelease(ablak, bal, nincs, felre)

        for nev, elem in ketfele.items():
            elem.setEnabled(False)
        QTest.mouseMove(ablak, felre)
        kep = _allando_kep(alkalmazas, ablak)
        for nev, elem in ketfele.items():
            nezo609._ment_kivagas(
                kep, elem, kimenet / f"picasapy-nezo-nezet-{nev}-letiltva.png"
            )
        for nev, elem in ketfele.items():
            QTest.mouseMove(ablak, nezo609._kozeppont(elem))
            nezo609._ment_kivagas(
                _allando_kep(alkalmazas, ablak),
                elem,
                kimenet / f"picasapy-nezo-nezet-{nev}-letiltva-ramutatas.png",
            )
            QTest.mouseMove(ablak, felre)

        sorok = []
        for nev, elem in {"lejatszas": lejatszas, **ketfele}.items():
            x, y, szel, magas = nezo609._geometria(elem)
            sorok.append(f"{nev} {x:.1f} {y:.1f} {szel:.1f} {magas:.1f}")
        (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    finally:
        allapot.controller.shutdown()
        allapot.screen_capture_controller.shutdown()
        allapot.edit_controller.cancelPendingPreview()
        allapot.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(allapot, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", Path.home() / "Documents" / "PicasaPy")),
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    kepeket_keszit(
        args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve()
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
