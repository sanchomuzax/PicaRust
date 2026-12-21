"""A #584 Enter-állapotok PicasaPy-oldali, offscreen képkészítője."""

from __future__ import annotations

import argparse
import importlib.util
import os
import shutil
import sys
import time
import types
from pathlib import Path

sys.dont_write_bytecode = True

SZELESSEG, MAGASSAG = 1000, 680


def _varj(app, leiras: str, feltetel, ido: float = 10.0) -> None:
    hatarido = time.monotonic() + ido
    while time.monotonic() < hatarido:
        app.processEvents()
        if feltetel():
            return
        time.sleep(0.01)
    raise RuntimeError(f"ido alatt nem allt elo: {leiras}")


def _build_qml_app(picasapy: Path, munka: Path):
    src = picasapy / "src"
    tesztek = picasapy / "tests"
    if str(src) not in sys.path:
        sys.path.insert(0, str(src))
    if str(tesztek) not in sys.path:
        sys.path.insert(0, str(tesztek))

    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    for kulcs, konyvtar in (
        ("HOME", "home"),
        ("XDG_CONFIG_HOME", "xdg_config"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
    ):
        os.environ[kulcs] = str(munka / konyvtar)
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)

    from PySide6.QtCore import QSettings, Qt
    from PySide6.QtGui import QGuiApplication
    import picasapy.app.application as app_mod

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy"])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar forditas nem toltheto be")
    beallitas = QSettings("PicasaPy", "PicasaPy")
    beallitas.setValue("general/language", "hu")
    beallitas.setValue("general/language_asked", True)
    beallitas.sync()

    pytest_stub = types.ModuleType("pytest")

    def fixture(*args, **kwargs):
        if args and callable(args[0]):
            return args[0]
        return lambda function: function

    pytest_stub.fixture = fixture
    pytest_stub.fail = lambda message: (_ for _ in ()).throw(RuntimeError(message))
    sys.modules.setdefault("pytest", pytest_stub)
    conftest_ut = tesztek / "app" / "conftest.py"
    spec = importlib.util.spec_from_file_location("picasapy_app_conftest_584", conftest_ut)
    if spec is None or spec.loader is None:
        raise RuntimeError("a PicasaPy app conftest nem toltheto be")
    conftest = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = conftest
    spec.loader.exec_module(conftest)
    probapad = conftest._build_qml_app(qt_app, munka)
    ablak, controller, lib, engine = next(probapad)
    ablak.resize(SZELESSEG, MAGASSAG)
    ablak.show()
    _varj(qt_app, "a foprogram ablaka megjelenik", lambda: ablak.isVisible())
    return qt_app, probapad, ablak, controller, lib, engine


def _elem(ablak, nev: str):
    from PySide6.QtCore import QObject

    elem = ablak.findChild(QObject, nev)
    if elem is None:
        raise RuntimeError(f"hianyzik a QML elem: {nev}")
    return elem


def _kattint(ablak, app, nev: str) -> None:
    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtTest import QTest

    elem = _elem(ablak, nev)
    if not elem.isVisible() or elem.width() <= 0 or elem.height() <= 0:
        raise RuntimeError(f"nem lathato vagy ures a QML elem: {nev}")
    pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2)).toPoint()
    QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    app.processEvents()


def _huz(ablak, app, x1: int, y1: int, x2: int, y2: int) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(x1, y1))
    app.processEvents()
    for i in range(1, 9):
        pont = QPoint(round(x1 + (x2 - x1) * i / 8), round(y1 + (y2 - y1) * i / 8))
        QTest.mouseMove(ablak, pont)
        app.processEvents()
        time.sleep(0.015)
    QTest.mouseRelease(
        ablak,
        Qt.MouseButton.LeftButton,
        Qt.KeyboardModifier.NoModifier,
        QPoint(x2, y2),
    )
    app.processEvents()


def _nezo_nyitas_valodi_enter(app, ablak, index: int):
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest
    from support.qml_focus import fokuszt_ad

    ablak.setProperty("selectedIndexes", [index])
    ablak.setProperty("selectedIndex", index)
    grid = _elem(ablak, "photoGrid")
    _varj(app, "a photoGrid lathato", lambda: grid.isVisible())
    fokuszt_ad(grid, app)
    QTest.keyClick(ablak, Qt.Key.Key_Return)
    viewer = _elem(ablak, "photoViewer")
    panel = _elem(ablak, "viewerEditorPanel")
    _varj(
        app,
        "a nezo valodi Enterrel nyilik",
        lambda: ablak.property("viewerOpen") is True
        and viewer.property("currentIndex") == index,
    )
    return viewer, panel


def _kepmentes(app, ablak, fajl: Path) -> None:
    from PySide6.QtGui import QImage

    elozo = None
    egyezes = 0
    hatarido = time.monotonic() + 20.0
    while time.monotonic() < hatarido:
        app.processEvents()
        time.sleep(0.05)
        kep = ablak.grabWindow()
        egyezes = egyezes + 1 if elozo is not None and kep == elozo else 0
        elozo = kep
        if egyezes >= 6:
            break
    if kep.size().width() != SZELESSEG or kep.size().height() != MAGASSAG:
        raise RuntimeError(f"a kepernyokep merete nem {SZELESSEG}x{MAGASSAG}")
    if not kep.save(str(fajl), "PNG"):
        raise RuntimeError(f"a kepernyokep nem mentheto: {fajl}")
    if not isinstance(kep, QImage):
        raise RuntimeError("a kepernyokep nem QImage")


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True, exist_ok=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, probapad, ablak, _controller, lib, _engine = _build_qml_app(picasapy, munka)
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    try:
        for index, nev in enumerate(("a.jpg", "b.jpg")):
            shutil.copy2(lib / nev, kimenet / f"minta-{index}.jpg")

        viewer, panel = _nezo_nyitas_valodi_enter(qt_app, ablak, 0)
        _kattint(ablak, qt_app, "editToolCrop")
        _varj(qt_app, "a Crop eszkoz nyilik", lambda: panel.property("cropActive") is True)
        overlay = _elem(ablak, "cropOverlay")
        from PySide6.QtCore import QPointF

        hely = overlay.mapToScene(QPointF(0, 0))
        x, y = round(float(hely.x())), round(float(hely.y()))
        szel = round(float(overlay.property("width")))
        mag = round(float(overlay.property("height")))
        _huz(
            ablak,
            qt_app,
            x + round(szel * 0.2),
            y + round(mag * 0.2),
            x + round(szel * 0.7),
            y + round(mag * 0.7),
        )
        _varj(qt_app, "a crop kijeloles letrejon", lambda: overlay.property("hasSelection") is True)
        QTest.keyClick(ablak, Qt.Key.Key_Return)
        _varj(
            qt_app,
            "a Crop Enter elfogadja a kijelolest es lapoz",
            lambda: ablak.property("viewerOpen") is True
            and viewer.property("currentIndex") == 1
            and panel.property("cropActive") is True,
        )
        _kepmentes(qt_app, ablak, kimenet / "picasapy-enter-584-crop-enter.png")

        for _ in range(2):
            if ablak.property("viewerOpen") is False:
                break
            QTest.keyClick(ablak, Qt.Key.Key_Escape)
            _varj(
                qt_app,
                "Escape feldolgozasa",
                lambda: ablak.property("viewerOpen") is False
                or panel.property("cropActive") is False,
            )
        if ablak.property("viewerOpen") is not False:
            raise RuntimeError("a nezo nem zarult be a Crop utan")

        viewer, panel = _nezo_nyitas_valodi_enter(qt_app, ablak, 0)
        _kattint(ablak, qt_app, "editToolTilt")
        _varj(qt_app, "a Straighten eszkoz nyilik", lambda: panel.property("tiltActive") is True)
        QTest.keyClick(ablak, Qt.Key.Key_Return)
        _varj(
            qt_app,
            "a Straighten Enter a kovetkezo fotora lapoz es bezarja az eszkozt",
            lambda: ablak.property("viewerOpen") is True
            and viewer.property("currentIndex") == 1
            and panel.property("tiltActive") is False,
        )
        _kepmentes(qt_app, ablak, kimenet / "picasapy-enter-584-tilt-enter.png")
    finally:
        try:
            next(probapad)
        except StopIteration:
            pass


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ["PICASAPY_ROOT"])
        if os.environ.get("PICASAPY_ROOT")
        else Path.home() / "Documents" / "PicasaPy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "referencia"
        / "picasapy-enter-584",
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
