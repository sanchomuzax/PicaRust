"""A #965 nézőjének PicasaPy-képkockái 0, 100 és 400 százalékon."""

from __future__ import annotations

import argparse
import importlib.util
import os
import shutil
import sys
import time
from pathlib import Path
from types import ModuleType

sys.dont_write_bytecode = True
REPO = Path(__file__).resolve().parents[1]
MAGASSAGOK = (675, 680, 685)
ALLAPOTOK = (("illesztett", 0.0), ("tenyleges", 0.5), ("400", 1.0))


def _conftest(picasapy: Path, checkout: Path):
    src = picasapy / "src" if (picasapy / "src" / "picasapy").is_dir() else picasapy
    tesztek = checkout / "tests"
    app_tesztek = tesztek / "app"
    sys.path[:0] = [str(src), str(checkout), str(tesztek), str(app_tesztek)]

    # A PicasaPy helyi venvjében nincs pytest; csak a fixture-függvények
    # importdekorátora kell az alkalmazásépítő újrahasználatához.
    try:
        import pytest  # type: ignore[import-not-found] # noqa: F401
    except ImportError:
        pytest_stub = ModuleType("pytest")

        def fixture(*args, **kwargs):
            if args and callable(args[0]):
                return args[0]
            return lambda fn: fn

        pytest_stub.fixture = fixture
        sys.modules["pytest"] = pytest_stub
    ut = app_tesztek / "conftest.py"
    specifikacio = importlib.util.spec_from_file_location("picasapy_meres_conftest", ut)
    if specifikacio is None or specifikacio.loader is None:
        raise RuntimeError(f"a PicasaPy tesztkörnyezet nem tölthető be: {ut}")
    modul = importlib.util.module_from_spec(specifikacio)
    specifikacio.loader.exec_module(modul)
    return modul


def _varj(app, leiras: str, feltetel) -> None:
    hatarido = time.monotonic() + 3.0
    while time.monotonic() < hatarido:
        app.processEvents()
        if feltetel():
            return
        time.sleep(0.01)
    raise RuntimeError(f"idő alatt nem jelent meg: {leiras}")


def _kepkockak(
    picasapy: Path, checkout: Path, munka: Path, kimenet: Path, reszletes: bool
) -> None:
    os.environ["PICASAPY_ROOT"] = str(picasapy)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    for kulcs in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
        mappa = munka / kulcs.lower()
        mappa.mkdir(parents=True, exist_ok=True)
        os.environ[kulcs] = str(mappa)

    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtCore import QObject

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy-965-meres"])
    conftest = _conftest(picasapy, checkout)
    fixture_munka = munka / "fixture"
    fixture_munka.mkdir(parents=True, exist_ok=True)
    minta = (
        REPO / "referencia" / "picasapy-nezo-nagyitas-965" / "minta-reszletes.jpg"
        if reszletes
        else None
    )
    alkalmazas = conftest._build_qml_app(qt_app, fixture_munka)
    window, _controller, _library, _engine = next(alkalmazas)
    if minta is not None:
        shutil.copyfile(minta, fixture_munka / "kepek" / "a.jpg")
    geometria = []
    try:
        from picasapy.app import application as app_module

        if app_module._install_translator(qt_app, "hu") is None:
            raise RuntimeError("a PicasaPy magyar fordítása nem tölthető be")
        gyoker = window.findChild(QObject, "photoViewer")
        kep = window.findChild(QObject, "viewerImage")
        if gyoker is None or kep is None:
            raise RuntimeError("a PicasaPy képnézője nem található")
        for magassag in MAGASSAGOK:
            window.resize(1000, magassag)
            _varj(
                qt_app,
                f"az ablak {magassag} képpontos magassága",
                lambda: window.width() == 1000 and window.height() == magassag,
            )
            window.setProperty("viewerOpen", True)
            gyoker.setProperty("currentIndex", 0)
            gyoker.setProperty("zoomValue", 0.0)
            _varj(
                qt_app,
                "a kép és a néző geometriája",
                lambda: kep.property("paintedWidth") > 0
                and kep.mapToScene(QPointF(0, 0)).x() > 0
                and kep.mapToScene(QPointF(0, 0)).y() > 0,
            )

            kep_pont = kep.mapToScene(QPointF(0, 0))
            kep_terulet = (
                round(kep_pont.x()),
                round(kep_pont.y()) + 1,
                round(kep.width()),
                round(kep.height()) - 1,
            )
            illesztes = window.findChild(QObject, "zoomFitButton")
            tenyleges = window.findChild(QObject, "zoomActualButton")
            csuszka = window.findChild(QObject, "zoomSlider")
            if illesztes is None or tenyleges is None or csuszka is None:
                raise RuntimeError("a tálca nagyításvezérlői nem találhatók")
            gomb_pont = illesztes.mapToScene(QPointF(0, 0))
            csuszka_pont = csuszka.mapToScene(QPointF(0, 0))
            vezerlo_terulet = (
                round(gomb_pont.x()),
                round(gomb_pont.y()),
                round(csuszka_pont.x() + csuszka.width() - gomb_pont.x()),
                round(csuszka.height()),
            )
            geometria.append(
                f"ablak={magassag}; kep={kep_terulet}; illesztes={illesztes.width()}x{illesztes.height()}; "
                f"tenyleges={tenyleges.x()},{tenyleges.y()},{tenyleges.width()}x{tenyleges.height()}; "
                f"csuszka={csuszka_pont.x():.0f},{csuszka_pont.y():.0f},{csuszka.width():.0f}x{csuszka.height():.0f}"
            )
            for allapot, ertek in ALLAPOTOK:
                gyoker.setProperty("zoomValue", ertek)
                _varj(qt_app, f"{allapot} zoom", lambda: gyoker.property("zoomValue") == ertek)
                kepkocka = window.grabWindow()
                for suffix, terulet in (("kep", kep_terulet), ("vezerlok", vezerlo_terulet)):
                    x, y, szel, mag = terulet
                    elo = "reszletes-" if reszletes else ""
                    kepkocka.copy(x, y, szel, mag).save(
                        str(kimenet / f"{magassag}-{elo}{allapot}-{suffix}.png")
                    )
        geometria_nev = "geometria-reszletes.txt" if reszletes else "geometria.txt"
        (kimenet / geometria_nev).write_text(
            "\n".join(geometria) + "\n", encoding="utf-8"
        )
    finally:
        try:
            next(alkalmazas)
        except StopIteration:
            pass


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument(
        "--checkout", type=Path, default=Path.home() / "Documents" / "PicasaPy"
    )
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, default=REPO / "referencia" / "picasapy-nezo-nagyitas-965")
    parser.add_argument("--reszletes", action="store_true", help="mintázatos képpel készít képkockákat")
    args = parser.parse_args()
    if not args.picasapy.is_dir():
        raise SystemExit(f"PicasaPy-forrás nem található: {args.picasapy}")
    if not (args.checkout / "tests" / "app" / "conftest.py").is_file():
        raise SystemExit(f"PicasaPy tesztkörnyezet nem található: {args.checkout}")
    if args.munka.exists():
        shutil.rmtree(args.munka)
    args.munka.mkdir(parents=True)
    args.kimenet.mkdir(parents=True, exist_ok=True)
    _kepkockak(args.picasapy, args.checkout, args.munka, args.kimenet, args.reszletes)


if __name__ == "__main__":
    main()
