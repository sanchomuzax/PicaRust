"""A #609 néző felső sávjának PicasaPy-oldali képmérője.

A magyar, Open Sans felületet tényleges rács-dupla kattintással nyitja meg,
majd 800, 1000 és 1280 képpontos ablaknál menti a néző teljes képét, és
kiírja a felső sáv, a filmszalag és a navigációs elemek mért geometriáját.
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
import talca_csuszka_picasapy as talca  # noqa: E402

ABLAK_SZELESSEGEK = (800, 1000, 1280)
ABLAK_MAGASSAG = 680
NAVIGACIOS_ELEMEK = (
    "viewerPlayButton",
    "viewerPrevButton",
    "viewerFilmstrip",
    "viewerNextButton",
    "viewerLayoutGroup",
)


def _varj_feltetelre(alkalmazas, feltetel, leiras: str, ido: float = 15.0) -> None:
    hatarido = time.monotonic() + ido
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        if feltetel():
            return
        time.sleep(0.02)
    raise RuntimeError(f"Időtúllépés: {leiras}")


def _bejart(gyoker):
    from PySide6.QtCore import QObject
    from PySide6.QtQuick import QQuickItem
    from shiboken6 import getCppPointer

    sor = [gyoker]
    lattak = set()
    while sor:
        elem = sor.pop(0)
        if not isinstance(elem, QObject):
            continue
        try:
            azon = getCppPointer(elem)[0]
        except RuntimeError:
            continue
        if azon in lattak:
            continue
        lattak.add(azon)
        yield elem
        sor.extend(elem.children())
        if isinstance(elem, QQuickItem):
            sor.extend(elem.childItems())


def _elem(ablak, nev: str):
    return next((elem for elem in _bejart(ablak) if elem.objectName() == nev), None)


def _geometria(elem) -> tuple[float, float, float, float]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        float(sarok.x()),
        float(sarok.y()),
        float(elem.property("width")),
        float(elem.property("height")),
    )


def _ment_kivagas(kep, elem, cel: Path) -> None:
    x, y, szel, magas = _geometria(elem)
    kivagas = kep.copy(round(x), round(y), round(szel), round(magas))
    if not kivagas.save(str(cel), "PNG"):
        raise RuntimeError(f"A képrészlet nem menthető: {cel}")


def _kepnezo_kattintas(alkalmazas, ablak, elem) -> None:
    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtTest import QTest

    x, y, szel, magas = _geometria(elem)
    QTest.mouseClick(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPointF(x + szel / 2, y + magas / 2).toPoint(),
    )
    alkalmazas.processEvents()


def _nyit_racs_dupla_kattintassal(alkalmazas, ablak, vezerlo, allapot) -> None:
    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtTest import QTest

    if vezerlo.photos.rowCount() == 0:
        vezerlo._reload()
        _varj_feltetelre(
            alkalmazas,
            lambda: vezerlo.photos.rowCount() > 0,
            "a szintetikus képtár beolvasása",
        )
    cel = next(
        (
            elem
            for elem in _bejart(ablak)
            if elem.objectName() == "thumbMouseArea"
            and elem.parent() is not None
            and int(elem.parent().property("index")) == 0
        ),
        None,
    )
    if cel is None:
        raise RuntimeError("Az első rácsbélyegkép egérterülete nem található")
    x, y, szel, magas = _geometria(cel)
    pont = QPointF(x + szel / 2, y + magas / 2).toPoint()
    QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    alkalmazas.processEvents()
    QTest.mouseDClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    _varj_feltetelre(
        alkalmazas,
        lambda: ablak.property("viewerOpen") is True,
        "a néző megnyitása dupla kattintásra",
    )
    nezo = _elem(ablak, "photoViewer")
    _varj_feltetelre(
        alkalmazas,
        lambda: nezo is not None
        and int(nezo.property("currentIndex")) == 0
        and bool(allapot.edit_controller._photo_id),
        "az első kép és a szerkesztő betöltése",
    )


def _kozeppont(elem):
    from PySide6.QtCore import QPointF

    x, y, szel, magas = _geometria(elem)
    return QPointF(x + szel / 2, y + magas / 2).toPoint()


def _nyil_allapotok(alkalmazas, ablak, nezo, elozo, kovetkezo, kimenet: Path) -> None:
    """A két lapozónyíl nyugalmi, rámutatott és lenyomott rajza a harmadik képnél."""
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    _kepnezo_kattintas(alkalmazas, ablak, kovetkezo)
    _varj_feltetelre(
        alkalmazas,
        lambda: int(nezo.property("currentIndex")) == 2,
        "a harmadik kép a nyílállapotok méréséhez",
    )
    felre = QPoint(10, 300)
    nyilak = (("bal", elozo), ("jobb", kovetkezo))
    QTest.mouseMove(ablak, felre)
    kep = racs._var_allando_kepre(alkalmazas, ablak)
    for nev, elem in nyilak:
        _ment_kivagas(kep, elem, kimenet / f"picasapy-nezo-nyil-{nev}-nyugalom.png")
    for nev, elem in nyilak:
        QTest.mouseMove(ablak, _kozeppont(elem))
        kep = racs._var_allando_kepre(alkalmazas, ablak)
        _ment_kivagas(kep, elem, kimenet / f"picasapy-nezo-nyil-{nev}-ramutatas.png")
        QTest.mouseMove(ablak, felre)
    # lenyomáskor a nyíl azonnal lapoz, 300 ms után ismétel: a kép rögtön készül
    for nev, elem in reversed(nyilak):
        pont = _kozeppont(elem)
        gomb, modosito = Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier
        QTest.mouseMove(ablak, pont)
        QTest.mousePress(ablak, gomb, modosito, pont)
        alkalmazas.processEvents()
        kep = ablak.grabWindow()
        QTest.mouseRelease(ablak, gomb, modosito, pont)
        alkalmazas.processEvents()
        _ment_kivagas(kep, elem, kimenet / f"picasapy-nezo-nyil-{nev}-lenyomas.png")
        QTest.mouseMove(ablak, felre)


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    app_mod, allapot, alkalmazas, ablak = talca._alkalmazas_felepit(picasapy, munka)
    try:
        _nyit_racs_dupla_kattintassal(alkalmazas, ablak, allapot.controller, allapot)
        ablak.resize(1000, ABLAK_MAGASSAG)
        _varj_feltetelre(
            alkalmazas,
            lambda: ablak.width() == 1000 and ablak.height() == ABLAK_MAGASSAG,
            "a 1000 képpontos mérőablak",
        )
        layout_ab = _elem(ablak, "viewerLayoutAb")
        layout_aa = _elem(ablak, "viewerLayoutAa")
        if layout_ab is None or layout_aa is None:
            raise RuntimeError("A kétképes nézet gombja nem található")
        layout_ab.setEnabled(False)
        layout_aa.setEnabled(False)
        kep = racs._var_allando_kepre(alkalmazas, ablak)
        _ment_kivagas(kep, layout_ab, kimenet / "picasapy-nezo-nezet-ab-letiltva.png")
        _ment_kivagas(kep, layout_aa, kimenet / "picasapy-nezo-nezet-aa-letiltva.png")
        layout_ab.setEnabled(True)
        layout_aa.setEnabled(True)

        sorok = ["megnyitas racsbol dupla kattintassal", "fotok=7"]
        for szelesseg in ABLAK_SZELESSEGEK:
            ablak.resize(szelesseg, ABLAK_MAGASSAG)
            _varj_feltetelre(
                alkalmazas,
                lambda: ablak.width() == szelesseg
                and ablak.height() == ABLAK_MAGASSAG,
                f"az ablak átméretezése {szelesseg}x{ABLAK_MAGASSAG} méretre",
            )
            kep = racs._var_allando_kepre(alkalmazas, ablak)
            fajl = kimenet / f"picasapy-{szelesseg}.png"
            if not kep.save(str(fajl), "PNG"):
                raise RuntimeError(f"A képernyőkép nem menthető: {fajl}")

            mertek = {}
            for nev in ("viewerTopBar", "viewerBackButton", *NAVIGACIOS_ELEMEK):
                elem = _elem(ablak, nev)
                if elem is None or elem.property("visible") is False:
                    raise RuntimeError(f"Hiányzó vagy rejtett nézőelem: {nev}")
                mertek[nev] = _geometria(elem)
                x, y, szel, magas = mertek[nev]
                sorok.append(
                    f"{szelesseg} {nev} {x:.1f} {y:.1f} {szel:.1f} {magas:.1f}"
                )
            x0 = min(mertek[nev][0] for nev in NAVIGACIOS_ELEMEK)
            y0 = min(mertek[nev][1] for nev in NAVIGACIOS_ELEMEK)
            x1 = max(mertek[nev][0] + mertek[nev][2] for nev in NAVIGACIOS_ELEMEK)
            y1 = max(mertek[nev][1] + mertek[nev][3] for nev in NAVIGACIOS_ELEMEK)
            sorok.append(f"{szelesseg} navigacios-csoport {x0:.1f} {y0:.1f} {x1-x0:.1f} {y1-y0:.1f}")
            print(f"picasapy néző: {szelesseg}x{ABLAK_MAGASSAG}")

        # Az első állapot teljes képei a kezdő képről készülnek. Az engedélyezett
        # előző nyíl külön referencia, amit csak ezek után, valódi kattintással mérünk.
        ablak.resize(1000, ABLAK_MAGASSAG)
        _varj_feltetelre(
            alkalmazas,
            lambda: ablak.width() == 1000 and ablak.height() == ABLAK_MAGASSAG,
            "a 1000 képpontos mérőablak visszaállítása",
        )
        elozo = _elem(ablak, "viewerPrevButton")
        kovetkezo = _elem(ablak, "viewerNextButton")
        _kepnezo_kattintas(alkalmazas, ablak, kovetkezo)
        nezo = _elem(ablak, "photoViewer")
        _varj_feltetelre(
            alkalmazas,
            lambda: nezo is not None and int(nezo.property("currentIndex")) == 1,
            "a második kép megnyitása az engedélyezett előző nyíl méréséhez",
        )
        kep = racs._var_allando_kepre(alkalmazas, ablak)
        _ment_kivagas(kep, elozo, kimenet / "picasapy-nezo-elozo-engedelyezett.png")
        _nyil_allapotok(alkalmazas, ablak, nezo, elozo, kovetkezo, kimenet)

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
    parser.add_argument(
        "--kimenet",
        required=True,
        type=Path,
        help="a három képernyőkép és a mért geometria célmappája",
    )
    args = parser.parse_args()
    kepeket_keszit(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
