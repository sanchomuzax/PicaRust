#!/usr/bin/env python3
"""A #516 szövegmező-menü képösszevetésének PicasaPy-oldala.

Felépíti a futó PicasaPy főablakát kijelző nélkül, valódi egér- és billentyűeseményekkel a
keresőmezőbe írja a ``almafa`` szöveget, és megnyitja a mező jobb gombos menüjét (a PicasaPy
``TextFieldContextArea.qml`` és ``TextFieldContextMenu.qml`` fájlja). Két állapotot ment:

- ``kijelolessel``: az első négy karakter (``alma``) kijelölve, a Kivágás, a Másolás és a Törlés
  elérhető;
- ``kijeloles-nelkul``: a kurzor a szöveg végén, kijelölés nélkül, ezek a tételek szürkék.

Mindkét állapotról a menü panelje külön kivágásként kerül a kimenetre
(``picasapy-<állapot>-menu.png``), mert a menü külön popup-ablak, és a főablak képén nem
látszik. A ``geometria.txt`` a panel helyét és méretét, a tételek elérhetőségét és a kijelölés
állapotát tartalmazza. A szöveget a szkript a billentyűzetről írja, mint a felhasználó: így a
Visszavonás ``canUndo`` szabálya is a valódi állapotot mutatja.

Használat (a PicasaPy venv Pythonjával, a teljes PicasaPy-checkouttal, mert az építő a
PicasaPy tesztkészletéből jön)::

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python \\
        crates/pr-app/tests/szovegmenu_kep_picasapy.py --munka .tmp/szovegmenu-munka

Ha a futtató Pythonban nincs ``pytest``, a ``PYTEST_HELY`` változó adja meg azokat a mappákat
(``os.pathsep`` elválasztóval), ahol megvan: ezek a keresési út végére kerülnek.

Alapértelmezett kimenet: ``crates/pr-app/referencia/picasapy-szovegmenu``. Programot nem indít,
``MUNKA`` üres mappa.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import megnyitas_ezzel_kep_picasapy as alap  # noqa: E402

SZELES, MAGAS = 1000, 680
SZOVEG = "almafa"
KIJELOLT_KARAKTER = 4
_ELTARTOTT: list = []
TETELEK = (
    "textMenuUndo",
    "textMenuCut",
    "textMenuCopy",
    "textMenuPaste",
    "textMenuDelete",
    "textMenuSelectAll",
    "textMenuAutoComplete",
)


def kozep(elem) -> tuple[int, int]:
    x, y, szelesseg, magassag = alap.teglalap(elem)
    return x + szelesseg // 2, y + magassag // 2


def kattint(ablak, gomb, pont) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    QTest.mouseClick(
        ablak, gomb, Qt.KeyboardModifier.NoModifier, QPoint(pont[0], pont[1])
    )


def billentyu(ablak, kulcs, modosito=None) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    QTest.keyClick(ablak, kulcs, modosito or Qt.KeyboardModifier.NoModifier)


def mezo_elokeszit(alkalmazas, ablak, mezo, kijelolessel: bool) -> None:
    """Fókusz a mezőn, a szöveg beírva, a kurzor a végén vagy az első négy karakter kijelölve."""
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    kattint(ablak, Qt.MouseButton.LeftButton, kozep(mezo))
    alkalmazas.processEvents()
    if mezo.property("text") != SZOVEG:
        mezo.setProperty("text", "")
        # A QTest.keyClicks csak QWidget-et fogad; a QQuickWindow-nak betűnként küldjük.
        for karakter in SZOVEG:
            QTest.keyClick(ablak, getattr(Qt.Key, f"Key_{karakter.upper()}"))
    billentyu(ablak, Qt.Key.Key_End)
    if kijelolessel:
        billentyu(ablak, Qt.Key.Key_Home)
        for _ in range(KIJELOLT_KARAKTER):
            billentyu(ablak, Qt.Key.Key_Right, Qt.KeyboardModifier.ShiftModifier)
    alkalmazas.processEvents()


def menu_nyit(alkalmazas, ablak, mezo):
    """Jobb kattintás a mezőn; a mező ``TextFieldContextArea``-jának menüjét adja."""
    from PySide6.QtCore import Qt

    kattint(ablak, Qt.MouseButton.RightButton, kozep(mezo))
    terulet = alap.keresd(ablak, "searchFieldContextArea")
    menu = alap.varj(
        alkalmazas, lambda: terulet.property("contextMenu"), "a szövegmező menüje"
    )
    alap.varj(alkalmazas, lambda: menu.property("opened"), "a menü megnyílása")
    return menu


def menu_zar(alkalmazas, menu) -> None:
    from PySide6.QtCore import QMetaObject, Qt

    QMetaObject.invokeMethod(menu, "close", Qt.ConnectionType.DirectConnection)
    alap.varj(alkalmazas, lambda: not menu.property("opened"), "a menü bezárása")


def allapot_ment(alkalmazas, ablak, mezo, allapot: str, kimenet: Path) -> list[str]:
    from PySide6.QtCore import QObject

    mezo_elokeszit(alkalmazas, ablak, mezo, allapot == "kijelolessel")
    kijelolt = mezo.property("selectedText")
    menu = menu_nyit(alkalmazas, ablak, mezo)
    panel = menu.property("background")
    panel_ablak = panel.window()
    # A panel.window() a főablakot adja Python-tulajdonlással; a függvény végén a
    # szemétgyűjtés törölné a C++ ablakot, ezért a hivatkozást eltartjuk.
    _ELTARTOTT.extend([panel_ablak, menu, panel])
    kep = alap.var_allando_kepre(alkalmazas, panel_ablak)
    x, y, szelesseg, magassag = alap.teglalap(panel)
    kep.copy(x, y, szelesseg, magassag).save(str(kimenet / f"picasapy-{allapot}-menu.png"))
    hely = panel_ablak.position() - ablak.position()
    sorok = [
        f"{allapot}: panel {x},{y} {szelesseg}x{magassag} a saját ablakában;"
        f" az ablak helye {hely.x()},{hely.y()}, mérete {panel_ablak.width()}x{panel_ablak.height()}",
        f"{allapot}: kijelölt szöveg {kijelolt!r}, a mező szövege {mezo.property('text')!r}",
    ]
    for nev in TETELEK:
        tetel = menu.findChild(QObject, nev)
        if tetel is None:
            sorok.append(f"{allapot}: {nev} hiányzik")
            continue
        sorok.append(
            f"{allapot}: {nev} szöveg={tetel.property('text')!r}"
            f" enabled={tetel.property('enabled')} visible={tetel.property('visible')}"
            f" y={tetel.property('y')} magasság={tetel.property('height')}"
        )
    menu_zar(alkalmazas, menu)
    return sorok


def main(munka: Path, kimenet: Path) -> None:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    gyoker = Path(os.environ["PICASAPY_ROOT"])
    sys.path[:0] = [str(gyoker / "src"), str(gyoker / "tests" / "app" / "qml_functional")]
    sys.path.append(str(gyoker / "tests"))
    sys.path.extend(filter(None, os.environ.get("PYTEST_HELY", "").split(os.pathsep)))
    munka.mkdir(parents=True, exist_ok=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    alap.xdg_fa(munka)

    from PySide6.QtGui import QGuiApplication

    import picasapy.app.application as app_module
    from app.qml_functional.conftest import _build_qml_app

    app_module.allitsd_be_a_stilust()
    alkalmazas = QGuiApplication.instance() or QGuiApplication(["szovegmenu-kep"])
    app_module._install_ui_font(alkalmazas)
    from picasapy.app.application_services import _install_translator

    if _install_translator(alkalmazas, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")
    epito = _build_qml_app(
        alkalmazas,
        munka,
        kepeket_keszit=alap.keptar_keszit("jpg"),
        belyegkep_meret=256,
        valodi_belyegkep=True,
    )
    ablak, vezerlo, _motor = next(epito)
    try:
        vezerlo.setUITransitionsEnabled(False)
        ablak.resize(SZELES, MAGAS)
        ablak.show()
        alap.var_allando_kepre(alkalmazas, ablak)
        mezo = alap.keresd(ablak, "searchField")
        if mezo is None:
            raise RuntimeError("a keresőmező nem található")
        sorok = [f"keresőmező: {alap.teglalap(mezo)} az ablakban ({SZELES}x{MAGAS})"]
        for allapot in ("kijelolessel", "kijeloles-nelkul"):
            sorok.extend(allapot_ment(alkalmazas, ablak, mezo, allapot, kimenet))
        (kimenet / "geometria.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    finally:
        epito.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-szovegmenu",
    )
    argumentumok = parser.parse_args()
    main(argumentumok.munka.resolve(), argumentumok.kimenet.resolve())
