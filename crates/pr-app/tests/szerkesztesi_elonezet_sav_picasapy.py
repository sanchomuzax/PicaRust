"""A #658 állapotsor-jelzésének PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (`1000x680`, magyar felülettel, Open Sans
betűvel), megnyitja az első fotót a nézőben, és két dolgot mér:

1. Mely szerkesztői háttérmunka jelentkezik be a közös munkanyilvántartásba, vagyis melyik alatt
   ír ki az állapotsor munkanevet. Valódi kattintással indít egy effektet (Automatikus szín), majd
   megnyitja a Vörösszem eszközt, és közben feljegyzi a `_start_background` hívások nevét és
   `busy` kapcsolóját, valamint a nyilvántartás `begin` hívásainak feliratát. Az eredmény a
   `meres.txt` fájlba kerül; a futás közben induló többi háttérmunka (szinkron, arckeresés) is
   szerepel benne.
2. Az állapotsor képe és szövege, amíg a `picasapy-editpreview` munka a nyilvántartásban van a
   megjelenési küszöbnél tovább: `picasapy-szerkesztesi-elonezet-sav.png` és `.txt`. A munkát
   ugyanaz a hívás jelenti be, mint a `_start_background`: `begin(munka_neve(név))`.

Használat (a PicasaPy venv Pythonjával, a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/szerkesztesi_elonezet_sav_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/picasapy-szerkesztesi-elonezet \
        --kimenet crates/pr-app/referencia/picasapy-szerkesztesi-elonezet
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import szerkeszto_kep_picasapy as szerkeszto  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

ELONEZET_SZAL = "picasapy-editpreview"


def _var(qt_app, feltetel, hiba: str, hatarido_mp: float = 10.0) -> None:
    hatarido = time.monotonic() + hatarido_mp
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if feltetel():
            return
        time.sleep(0.02)
    raise RuntimeError(hiba)


def _kattint(ablak, nev: str) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    x, y, szel, mag = szerkeszto._elem_geometria(ablak, nev)
    QTest.mouseClick(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(x + szel // 2, y + mag // 2),
    )


def mer(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from picasapy.app import worker_thread
    from picasapy.app.busy_activity import munka_neve
    from picasapy.app.busy_registry import get_app_busy_registry
    from PySide6.QtCore import QObject

    nyilvantartas = get_app_busy_registry()
    inditasok: list[tuple[str, bool]] = []
    bejelentkezesek: list[str] = []

    eredeti_inditas = worker_thread.BackgroundWorkerMixin._start_background
    eredeti_begin = nyilvantartas.begin

    def figyelt_inditas(self, target, *args, **kwargs):
        inditasok.append((str(kwargs.get("name")), bool(kwargs.get("busy", True))))
        return eredeti_inditas(self, target, *args, **kwargs)

    def figyelt_begin(label: str = "") -> int:
        bejelentkezesek.append(label)
        return eredeti_begin(label)

    try:
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.openPhotoViewer(0)
        _var(
            qt_app,
            lambda: ablak.findChild(QObject, "photoViewer") is not None
            and ablak.findChild(QObject, "viewerEditorPanel") is not None,
            "a néző nem nyílt meg",
        )
        viewer = ablak.findChild(QObject, "photoViewer")
        try:
            _var(
                qt_app,
                lambda: int(viewer.property("currentIndex")) == 0
                and bool(state.edit_controller._photo_id),
                "a szerkesztő nem indult el magától",
            )
        except RuntimeError:
            # a meglévő szerkesztőmérő (`szerkeszto_kep_picasapy.py`) is így indítja
            viewer.beginEditCurrent()
            _var(
                qt_app,
                lambda: bool(state.edit_controller._photo_id),
                "a szerkesztő nem nyílt meg",
            )
        racs._var_allando_kepre(qt_app, ablak)
        state.controller.setStatusActivityEnabled(True)

        # innentől figyelünk: a megnyitás munkái (bélyegképek, mappák) nem ide tartoznak
        worker_thread.BackgroundWorkerMixin._start_background = figyelt_inditas
        nyilvantartas.begin = figyelt_begin

        _kattint(ablak, "editToolAutocolor")
        _var(
            qt_app,
            lambda: any(nev == ELONEZET_SZAL for nev, _ in inditasok),
            "az effekt nem indított előnézet-számolást",
        )
        racs._var_allando_kepre(qt_app, ablak)

        _kattint(ablak, "editToolRedeye")
        _var(
            qt_app,
            lambda: any(nev == "picasapy-redeye-auto" for nev, _ in inditasok),
            "a Vörösszem eszköz nem indított háttérmunkát",
        )
        racs._var_allando_kepre(qt_app, ablak)

        elonezet_felirat = munka_neve(ELONEZET_SZAL)
        sorok = []
        for nev, busy in inditasok:
            felirat = munka_neve(nev)
            jelez = busy and felirat in bejelentkezesek
            sorok.append(
                f"szal={nev} busy={busy} tabla_felirat={felirat!r} "
                f"allapotsor_jelez={'igen' if jelez else 'nem'}"
            )
        sorok.append(f"begin_feliratok={bejelentkezesek!r}")
        sorok.append(f"elonezet_felirat={elonezet_felirat!r}")
        (kimenet / "meres.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))

        # a sáv képe: az előnézet munkája a küszöbnél tovább van a nyilvántartásban
        nyilvantartas.begin = eredeti_begin
        jegy = nyilvantartas.begin(elonezet_felirat)
        try:
            _var(
                qt_app,
                lambda: str(state.controller.statusActivityText) == elonezet_felirat,
                "az állapotsor nem írta ki az előnézet munkanevét",
            )
            kep = racs._var_allando_kepre(qt_app, ablak)
            racs._allapotsor_kivagas(
                ablak, kep, kimenet / "picasapy-szerkesztesi-elonezet-sav.png"
            )
        finally:
            nyilvantartas.end(jegy)
    finally:
        worker_thread.BackgroundWorkerMixin._start_background = eredeti_inditas
        nyilvantartas.begin = eredeti_begin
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
        / "picasapy-szerkesztesi-elonezet",
    )
    args = parser.parse_args()
    mer(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
