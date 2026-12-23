"""A #552 egyéni képarányok PicasaPy-oldali offscreen képmérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül, megnyitja az első fotót a nézőben, a Vágás
eszközben felvesz két egyéni képarányt, és menti:
- `picasapy-szerkeszto-vagas-egyeni-lista.png`: a képarány-lista kinyitva, két egyéni tétellel;
- `picasapy-szerkeszto-vagas-egyeni-lista-888x{631,636,641}.png`: ugyanaz a lista a rövid ablakmagasságokon, a hisztogramdobozzal együtt;
- `picasapy-szerkeszto-vagas-egyeni-kijelolve.png`: az első egyéni arány kiválasztva (a kuka él);
- `picasapy-szerkeszto-vagas-egyeni-hozzaad.png`: a Méretarány hozzáadása párbeszéd kitöltve;
- `picasapy-szerkeszto-vagas-egyeni-torles.png`: a törlés megerősítése;
- `geometria-vagas-egyeni.txt`: a főbb felületi elemek jelenetbeli geometriája.

Használat:

    python3 crates/pr-app/tests/vagas_egyeni_arany_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy \
        --munka .tmp/picasapy-vagas-egyeni \
        --kimenet crates/pr-app/referencia/picasapy-szerkeszto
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
import szerkeszto_kep_picasapy as szerk  # noqa: E402
import szerkeszto_vagas_kiegyenesites_picasapy as vagas  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

#: A teljes lista (13 beépített, a cím, két egyéni sor és a hozzáadó sor) csak magasabb ablakban fér ki
#: a Hisztogram panel fölé; a PicaRust mérőtesztje ugyanekkora ablakban rajzol.
ABLAK_MAGAS = 880

#: A két mintaarány: (szélesség, magasság, név). A név ékezetes és két szóból áll.
EGYENI_ARANYOK = ((4.0, 6.0, "Kisméretű nyomat"), (2.5, 1.25, "Panoráma"))


def _kattint_pont(ablak, x: int, y: int) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    QTest.mouseClick(
        ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(x, y)
    )


def _popup_geometria(ablak, nev: str) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QObject

    popup = ablak.findChild(QObject, nev)
    if popup is None:
        raise RuntimeError(f"nincs ilyen felugró ablak: {nev}")
    return (
        round(popup.property("x")),
        round(popup.property("y")),
        round(popup.property("width")),
        round(popup.property("height")),
    )


def _gepel(qt_app, ablak, szoveg: str) -> None:
    from PySide6.QtTest import QTest

    for betu in szoveg:
        QTest.keyClick(ablak, betu)
        qt_app.processEvents()


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject

    try:
        for szelesseg, magassag, nev in EGYENI_ARANYOK:
            state.controller.addCustomAspectRatio(szelesseg, magassag, nev)
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        ablak.resize(racs.SZELES, ABLAK_MAGAS)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.openPhotoViewer(0)

        hatarido = time.monotonic() + 10.0
        viewer = None
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            viewer = ablak.findChild(QObject, "photoViewer")
            if viewer is not None and ablak.findChild(QObject, "viewerEditorPanel") is not None:
                break
            time.sleep(0.05)
        if viewer is None:
            raise RuntimeError("a photoViewer nem toltodott be")

        hatarido = time.monotonic() + 10.0
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            if int(viewer.property("currentIndex")) == 0 and bool(state.edit_controller._photo_id):
                break
            time.sleep(0.05)
        if not state.edit_controller._photo_id:
            viewer.beginEditCurrent()
            qt_app.processEvents()
        racs._var_allando_kepre(qt_app, ablak)

        geometria_sorok: list[str] = []

        def rogzit(nev: str, geometria: tuple[int, int, int, int]) -> None:
            sor = f"{nev} {geometria[0]} {geometria[1]} {geometria[2]} {geometria[3]}"
            geometria_sorok.append(sor)
            print(sor)

        vagas._kattint_elem(qt_app, ablak, "editToolCrop")
        racs._var_allando_kepre(qt_app, ablak)

        # 1. a lista kinyitva, a két egyéni tétellel
        vagas._kattint_elem(qt_app, ablak, "cropAspectCombo")
        lista = racs._var_allando_kepre(qt_app, ablak)
        lista.save(str(kimenet / "picasapy-szerkeszto-vagas-egyeni-lista.png"))
        magas_ablak_szel = round(ablak.width())
        magas_ablak_mag = round(ablak.height())
        for rovid_mag in (631, 636, 641):
            ablak.setProperty("minimumWidth", 888)
            ablak.resize(888, rovid_mag)
            rovid_lista = racs._var_allando_kepre(qt_app, ablak)
            rovid_lista.save(
                str(kimenet / f"picasapy-szerkeszto-vagas-egyeni-lista-888x{rovid_mag}.png")
            )
        ablak.setProperty("minimumWidth", magas_ablak_szel)
        ablak.resize(magas_ablak_szel, magas_ablak_mag)
        racs._var_allando_kepre(qt_app, ablak)
        for nev in ("cropAspectList", "cropAspectColumn", "cropAspectAddRow", "cropAspectCustomHeading"):
            rogzit(nev, szerk._elem_geometria(ablak, nev))

        # 2. az első egyéni tétel kiválasztása: a 13 beépített, a cím és az első egyéni sor után
        ox, oy, oszel, _ = szerk._elem_geometria(ablak, "cropAspectColumn")
        elso_egyeni_y = oy + 13 * 20 + 20 + 10
        _kattint_pont(ablak, ox + oszel // 2, elso_egyeni_y)
        kijelolve = racs._var_allando_kepre(qt_app, ablak)
        kijelolve.save(str(kimenet / "picasapy-szerkeszto-vagas-egyeni-kijelolve.png"))
        rogzit("cropAspectCombo", szerk._elem_geometria(ablak, "cropAspectCombo"))
        rogzit("cropDeleteCustom", szerk._elem_geometria(ablak, "cropDeleteCustom"))

        # 3. a kuka: a törlés megerősítése
        vagas._kattint_elem(qt_app, ablak, "cropDeleteCustom")
        torles = racs._var_allando_kepre(qt_app, ablak)
        torles.save(str(kimenet / "picasapy-szerkeszto-vagas-egyeni-torles.png"))
        rogzit("deleteCustomAspectConfirmDialog", _popup_geometria(ablak, "deleteCustomAspectConfirmDialog"))
        for nev in (
            "deleteCustomAspectConfirmMessageLabel",
            "deleteCustomAspectConfirmRememberCheck",
            "deleteCustomAspectConfirmYesButton",
            "deleteCustomAspectConfirmNoButton",
            "deleteCustomAspectConfirmCancelButton",
        ):
            rogzit(nev, szerk._elem_geometria(ablak, nev))
        vagas._kattint_elem(qt_app, ablak, "deleteCustomAspectConfirmCancelButton")
        racs._var_allando_kepre(qt_app, ablak)

        # 4. a hozzáadó párbeszéd kitöltve
        vagas._kattint_elem(qt_app, ablak, "cropAspectCombo")
        racs._var_allando_kepre(qt_app, ablak)
        vagas._kattint_elem(qt_app, ablak, "cropAspectAddRow")
        racs._var_allando_kepre(qt_app, ablak)
        _gepel(qt_app, ablak, "16")
        vagas._kattint_elem(qt_app, ablak, "customAspectHeightField")
        _gepel(qt_app, ablak, "9")
        vagas._kattint_elem(qt_app, ablak, "customAspectNameField")
        _gepel(qt_app, ablak, "Szeles")
        hozzaad = racs._var_allando_kepre(qt_app, ablak)
        hozzaad.save(str(kimenet / "picasapy-szerkeszto-vagas-egyeni-hozzaad.png"))
        rogzit("addCustomAspectRatioDialog", _popup_geometria(ablak, "addCustomAspectRatioDialog"))
        for nev in (
            "customAspectDimensionsLabel",
            "customAspectWidthField",
            "customAspectHeightField",
            "customAspectNameLabel",
            "customAspectNameField",
            "customAspectExampleLabel",
            "customAspectExampleText",
        ):
            rogzit(nev, szerk._elem_geometria(ablak, nev))

        (kimenet / "geometria-vagas-egyeni.txt").write_text(
            "\n".join(geometria_sorok) + "\n", encoding="utf-8"
        )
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
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-szerkeszto",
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
