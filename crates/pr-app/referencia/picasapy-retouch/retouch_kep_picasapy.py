"""A #596 Retusálás panel PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (`1000x680`, magyar
felülettel), megnyitja az első fotót a szerkesztőben, a Retusálás eszközt
nyitja meg, és menti:

- `picasapy-retouch-panel.png`: a frissen megnyitott panel képe, ugyanazzal
  a 720x500-as mintával (szürke alap, fekete négyzet a közepén), amelyet a
  Rust-próba is használ;
- `picasapy-retouch-javitott.png`: az Alkalmaz gomb valódi kattintása után
  a javított kép, a fekete négyzet helyén szürke képpontokkal;
- `geometria.txt`: a panel vezérlőinek jelenetbeli helye és mérete, a
  Finomítás felirat láthatósága cél kijelölése előtt és után;
- `viselkedes.txt`: az eszköz mért viselkedése lépésenként (megnyitás,
  cél kijelölése, élő előnézet, véglegesítés, Alaphelyzet, a folt
  visszavonása, Alkalmaz a javított képpontokkal és a kiírt ini-sorral,
  Mégse függő kijelölésnél és másodszor), a függő foltok számával, a
  visszavonhatósággal és az eszköz nyitott állapotával.

Használat:

    QT_QPA_PLATFORM=offscreen ~/workspace/picarust/PicasaPy/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-retouch/retouch_kep_picasapy.py \
        --picasapy ~/workspace/picarust/PicasaPy \
        --munka .tmp/picasapy-retouch \
        --kimenet crates/pr-app/referencia/picasapy-retouch
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
# A közös mérősegédek a védett tests mappában élnek; ez a szkript a
# referencia mellett áll, onnan csak olvassa őket.
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))
import effektfulek_kep_picasapy as effekt  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

# A vizsgált vezérlők objektumnevei a PicasaPy QML-jében.
ELEMEK = (
    "retouchColumn",
    "retouchTitle",
    "retouchGuideText",
    "retouchBrushSizeSlider",
    "retouchRefiningLabel",
    "retouchResetButton",
    "retouchUndoPatchButton",
    "retouchRedoPatchButton",
    "retouchApplyButton",
    "retouchCancelButton",
)


def _megvar(qt_app, masodperc: float = 0.8) -> None:
    """A háttérben futó előnézetek lefutnak, majd a kép állandósul."""
    vege = time.monotonic() + masodperc
    while time.monotonic() < vege:
        qt_app.processEvents()
        time.sleep(0.02)


def _minta_keszit(ut: Path) -> None:
    """A Rust-próbával azonos minta: 720x500 szürke, fekete négyzettel."""
    from PySide6.QtGui import QColor, QImage

    kep = QImage(720, 500, QImage.Format.Format_RGB32)
    kep.fill(QColor(180, 180, 180))
    for y in range(240, 261):
        for x in range(350, 371):
            kep.setPixelColor(x, y, QColor(0, 0, 0))
    if not kep.save(str(ut)):
        raise RuntimeError(f"a minta nem menthető: {ut}")


def _allapot(edit, kulcs: str, panel=None) -> str:
    sor = [
        kulcs,
        f"fuggofolt={int(bool(edit.retouchPatchPending))}",
        f"foltok={edit.retouchPendingCount}",
        f"visszavonhato={int(bool(edit.canUndoPatch))}",
        f"ujranezheto={int(bool(edit.canRedoPatch))}",
        f"lanc={edit.effectChain}",
    ]
    if panel is not None:
        sor.append(f"aktiv={int(bool(panel.property('retouchActive')))}")
    return "\t".join(sor)


def _kattint(qt_app, ablak, nev: str) -> None:
    """Valódi egérkattintás a megnevezett vezérlő közepére."""
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    elem = effekt._elem(ablak, nev)
    if elem is None:
        raise RuntimeError(f"nincs ilyen elem: {nev}")
    x, y, szel, mag = effekt._geometria(elem)
    QTest.mouseClick(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(x + szel // 2, y + mag // 2),
    )
    _megvar(qt_app)


def _keppont(kep, x: int, y: int) -> str:
    szin = kep.pixelColor(x, y)
    return f"{szin.red()},{szin.green()},{szin.blue()}"


def _fekete_kozep(kep) -> tuple[int, int]:
    """A minta fekete négyzetének közepe a panelképen (a képtől jobbra)."""
    pontok = [
        (x, y)
        for y in range(kep.height())
        for x in range(280, kep.width())
        if kep.pixelColor(x, y).red() < 20
        and kep.pixelColor(x, y).green() < 20
        and kep.pixelColor(x, y).blue() < 20
    ]
    if not pontok:
        raise RuntimeError("a fekete négyzet nem látszik a panelképen")
    return (
        (min(p[0] for p in pontok) + max(p[0] for p in pontok)) // 2,
        (min(p[1] for p in pontok) + max(p[1] for p in pontok)) // 2,
    )


def _ini_sor(munka: Path) -> str:
    """Az Alkalmaz után kiírt .picasa.ini szakasz- és filters-sora."""
    ini = munka / "keptar" / "2024-nyar" / ".picasa.ini"
    szakasz = ""
    for sor in ini.read_text(encoding="utf-8", errors="replace").splitlines():
        if sor.startswith("["):
            szakasz = sor.strip()
        elif sor.startswith("filters="):
            return f"{szakasz}\t{sor.strip()}"
    raise RuntimeError(f"nincs filters-sor az iniben: {ini}")


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    minta = kimenet / "minta.png"
    _minta_keszit(minta)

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
        panel.setProperty("activeTab", 0)
        # a megnyitott nézegetőben az első átméretezés érvényesül csak
        ablak.resize(racs.SZELES, 900)
        racs._var_allando_kepre(qt_app, ablak)
        ablak.resize(racs.SZELES, racs.MAGAS)
        racs._var_allando_kepre(qt_app, ablak)

        # a Retusálás eszköz megnyitása, ahogy a csempe kattintása teszi
        panel.setProperty("retouchActive", True)
        edit.enterRetouchTool()
        _megvar(qt_app, 1.5)
        kep = racs._var_allando_kepre(qt_app, ablak)
        kep.save(str(kimenet / "picasapy-retouch-panel.png"))
        kozep_x, kozep_y = _fekete_kozep(kep)
        kozep_elotte = _keppont(kep, kozep_x, kozep_y)

        geometria = []
        for nev in ELEMEK:
            elem = effekt._elem(ablak, nev)
            if elem is None:
                raise RuntimeError(f"nincs ilyen elem: {nev}")
            x, y, szel, mag = effekt._geometria(elem)
            geometria.append(
                f"{nev} {x} {y} {szel} {mag} lathato={int(bool(elem.property('visible')))}"
            )

        sorok = [_allapot(edit, "megnyitas")]
        # cél kijelölése: a Finomítás felirat megjelenik
        edit.beginRetouchPatch(0.5, 0.5)
        _megvar(qt_app)
        sorok.append(_allapot(edit, "cel-kijelolese"))
        cimke = effekt._elem(ablak, "retouchRefiningLabel")
        x, y, szel, mag = effekt._geometria(cimke)
        geometria.append(
            f"retouchRefiningLabel-cel-utan {x} {y} {szel} {mag} "
            f"lathato={int(bool(cimke.property('visible')))}"
        )
        # egérmozgatás: a csereterület élő előnézete, folt még nem végleges
        edit.previewRetouchSource(0.361111, 0.5)
        _megvar(qt_app)
        sorok.append(_allapot(edit, "elo-elonezet"))
        # második kattintás véglegesít, ini még nem változik
        edit.commitRetouchPatch(0.361111, 0.5)
        _megvar(qt_app)
        sorok.append(_allapot(edit, "veglegesites"))
        # Alaphelyzet törli a piszkozatot, a Folt visszavonása visszahozza
        edit.resetPatches()
        _megvar(qt_app)
        sorok.append(_allapot(edit, "alaphelyzet"))
        edit.undoPatch()
        _megvar(qt_app)
        sorok.append(_allapot(edit, "folt-visszavonasa"))
        # Alkalmaz valódi gombkattintással: a bejegyzés a láncba és az
        # inibe kerül, az eszköz bezárul, a kép javítva látszik. A javított
        # képpontokat és a kiírt ini-sort is rögzítjük, nem csak a láncot.
        _kattint(qt_app, ablak, "retouchApplyButton")
        sorok.append(_allapot(edit, "alkalmaz", panel))
        javitott = racs._var_allando_kepre(qt_app, ablak)
        javitott.save(str(kimenet / "picasapy-retouch-javitott.png"))
        sorok.append(
            "\t".join(
                [
                    "javitott-keppontok",
                    f"kozep=({kozep_x},{kozep_y})",
                    f"kozep-elotte={kozep_elotte}",
                    f"kozep-utan={_keppont(javitott, kozep_x, kozep_y)}",
                    f"forras={_keppont(javitott, kozep_x - 90, kozep_y)}",
                    f"tavoli={_keppont(javitott, kozep_x + 250, kozep_y)}",
                ]
            )
        )
        sorok.append(f"ini-sor\t{_ini_sor(munka)}")
        # újranyitáskor a piszkozat a mentett folttal indul
        panel.setProperty("retouchActive", True)
        edit.enterRetouchTool()
        _megvar(qt_app)
        sorok.append(_allapot(edit, "ujranyitas-mentett-folttal"))
        edit.resetPatches()
        _megvar(qt_app)
        sorok.append(_allapot(edit, "alaphelyzet-mentett-foltra"))
        edit.undoPatch()
        _megvar(qt_app)
        sorok.append(_allapot(edit, "mentett-folt-visszahozva"))

        # Mégse függő kijelölésnél valódi gombkattintással: csak a
        # kijelölés vész el, az eszköz nyitva marad, a mentett folt a
        # piszkozatban marad; a második Mégse zárja be az eszközt.
        edit.beginRetouchPatch(0.5, 0.5)
        edit.previewRetouchSource(0.361111, 0.5)
        _megvar(qt_app)
        sorok.append(_allapot(edit, "megse-elott-fuggo-kijeloles", panel))
        _kattint(qt_app, ablak, "retouchCancelButton")
        sorok.append(_allapot(edit, "megse-fuggo-kijelolesnel", panel))
        _kattint(qt_app, ablak, "retouchCancelButton")
        sorok.append(_allapot(edit, "megse-masodszor", panel))

        (kimenet / "viselkedes.txt").write_text(
            "\n".join(sorok) + "\n", encoding="utf-8"
        )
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
        default=Path(__file__).resolve().parent,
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
