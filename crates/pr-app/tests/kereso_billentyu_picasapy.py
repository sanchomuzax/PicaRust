"""A #1001 kereső-, fiók- és teljesképernyő-billentyűinek PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (magyar felülettel, 1000x680) a
`keresesi_opciok_picasapy.py` mintaképtárával, valódi billentyűeseményekkel (`QTest`) üti le a
Ctrl+F, F3, Esc, Ctrl+0 és F11 billentyűt, a mért állapotot a `meres.txt`-be írja, és menti a
Ctrl+F utáni (fókuszált üres mező, nyitott beállítások) képernyőképet.

Használat:

    PICASAPY_ROOT=/ut/a/picasapy QT_QPA_PLATFORM=offscreen python3 \
        crates/pr-app/tests/kereso_billentyu_picasapy.py \
        --munka .tmp/billentyu_munka --kimenet crates/pr-app/referencia/picasapy-kereso-billentyu
"""

from __future__ import annotations

import argparse
import json
import os
import signal
import sys
import time
from pathlib import Path

signal.alarm(300)

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import keresesi_opciok_picasapy as opciok  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

SZELES, MAGAS = 1000, 680


def _alkalmazas_ablakmeretu_kepernyon(munka: Path):
    """Az offscreen képernyő ablakméretű, különben a teljes képernyős kép 800x800 lenne.

    A közös felépítő a már létező `QGuiApplication`-t használja. A leíró a `munka` mellé kerül,
    mert a felépítő a `munka` mappát törli.
    """
    from PySide6.QtGui import QGuiApplication

    beallitas = munka.parent / f"{munka.name}-kepernyo.json"
    beallitas.parent.mkdir(parents=True, exist_ok=True)
    kepernyo = {
        "name": "merce",
        "x": 0,
        "y": 0,
        "width": SZELES,
        "height": MAGAS,
        "logicalDpi": 96,
        "logicalBaseDpi": 96,
        "dpr": 1,
    }
    beallitas.write_text(json.dumps({"screens": [kepernyo]}), encoding="utf-8")
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    return QGuiApplication(["picasapy", "-platform", f"offscreen:configfile={beallitas}"])


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    (kimenet / str(SZELES)).mkdir(parents=True, exist_ok=True)
    # a hivatkozás tartja életben az alkalmazást
    qt_alkalmazas = _alkalmazas_ablakmeretu_kepernyon(munka)  # noqa: F841
    racs.keptar_keszit = opciok._keptar
    _app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QMetaObject, QObject, QPoint, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtTest import QTest

    # a kurzor nem villog, a kép állandó
    QGuiApplication.styleHints().setCursorFlashTime(0)
    vezerlo = state.controller
    ablak.resize(SZELES, MAGAS)
    sorok: list[str] = []

    def porget(mp: float = 0.6) -> None:
        opciok._porget(qt_app, mp)

    def elem(nev: str):
        return ablak.findChild(QObject, nev)

    def javaslat_latszik() -> bool:
        doboz = elem("searchSuggestions")
        return bool(doboz and doboz.property("visible"))

    def zard_a_beallitasokat() -> None:
        # a nyitott legördülő alatt a Qt az ablak gyorsbillentyűit nem küldi el
        QMetaObject.invokeMethod(elem("searchOptionsPopup"), "close")
        porget()

    def racsra_fokusz() -> None:
        # a rácsra kattintás nem veszi el a mező fókuszát, ezért a rács kapja közvetlenül
        QMetaObject.invokeMethod(elem("photoGrid"), "forceActiveFocus")
        porget()

    def allapot(cimke: str) -> None:
        mezo = elem("searchField")
        popup = elem("searchOptionsPopup")
        fokusz = ablak.activeFocusItem()
        sor = (
            f"{cimke}: popup={bool(popup.property('visible'))} "
            f"mezo_fokusz={mezo.property('activeFocus')} "
            f"fokusz={fokusz.objectName() if fokusz else None!r} "
            f"szoveg={mezo.property('text')!r} kijelolt={mezo.property('selectedText')!r} "
            f"kereses={vezerlo.searchActive} javaslat={javaslat_latszik()} "
            f"fiok={ablak.property('activeDrawerTab')!r} "
            f"lathatosag={int(ablak.visibility().value)}"
        )
        sorok.append(sor)
        print(sor, flush=True)

    def leut(billentyu, modosito=Qt.KeyboardModifier.NoModifier) -> None:
        QTest.keyClick(ablak, billentyu, modosito)
        porget()

    def kattint(pont) -> None:
        QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
        porget()

    ctrl = Qt.KeyboardModifier.ControlModifier
    ablak.requestActivate()
    porget(2.0)
    kattint(QPoint(500, 400))
    allapot("indulas")

    leut(Qt.Key.Key_F, ctrl)
    allapot("Ctrl+F inaktiv keresesnel")
    QTest.mouseMove(ablak, QPoint(5, 400))
    porget(0.9)
    racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / str(SZELES) / "picasapy-ctrl-f.png"))
    leut(Qt.Key.Key_F, ctrl)
    allapot("masodik Ctrl+F ures mezobol")
    leut(Qt.Key.Key_F3)
    allapot("F3 a mezobol")
    leut(Qt.Key.Key_Escape)
    allapot("Esc ures mezobol nyitott beallitasoknal")
    for jel in "tenger":
        QTest.keyClick(ablak, jel)
    porget(1.0)
    allapot("tenger beirva")
    leut(Qt.Key.Key_F, ctrl)
    allapot("Ctrl+F a mezobol, nyitott beallitasoknal")
    zard_a_beallitasokat()
    leut(Qt.Key.Key_F3)
    allapot("F3 a mezobol aktiv keresesnel, zart beallitasoknal")
    leut(Qt.Key.Key_F, ctrl)
    allapot("Ctrl+F a mezobol aktiv keresesnel, zart beallitasoknal")

    # keresés kilépése a rácsról
    for jel in "tenger":
        QTest.keyClick(ablak, jel)
    porget(1.0)
    zard_a_beallitasokat()
    racsra_fokusz()
    allapot("aktiv kereses, a fokusz a racson")
    leut(Qt.Key.Key_F3)
    allapot("F3 a racsrol aktiv keresesnel")
    zard_a_beallitasokat()
    racsra_fokusz()
    leut(Qt.Key.Key_F3)
    allapot("F3 a racsrol inaktiv keresesnel")
    zard_a_beallitasokat()
    racsra_fokusz()

    # jobb fiók
    leut(Qt.Key.Key_0, ctrl)
    allapot("elso Ctrl+0")
    leut(Qt.Key.Key_0, ctrl)
    allapot("masodik Ctrl+0")
    leut(Qt.Key.Key_Return, Qt.KeyboardModifier.AltModifier)
    allapot("Alt+Enter")
    leut(Qt.Key.Key_0, ctrl)
    allapot("Ctrl+0 a Tulajdonsagok mellett")
    leut(Qt.Key.Key_0, ctrl)
    allapot("Ctrl+0 ujra")
    leut(Qt.Key.Key_0, ctrl)

    # teljes képernyő nagyra nyitott ablakból
    ablak.showMaximized()
    porget(1.0)
    allapot("nagyra nyitott ablak")
    leut(Qt.Key.Key_F11)
    allapot("F11")
    leut(Qt.Key.Key_F11)
    allapot("F11 vissza")
    for nev in ("viewerFullscreenShortcut", "refreshCurrentFolderShortcut",
                "toggleRightDrawerShortcut", "searchShortcut", "searchF3Shortcut"):
        rovid = elem(nev)
        sorok.append(f"{nev} enabled={rovid.property('enabled') if rovid else 'nincs'}")
        print(sorok[-1], flush=True)

    # nyitott beállítások mellett a rácsról leütött Ctrl+F és F3, inaktív és aktív keresésnél
    ablak.showNormal()
    ablak.resize(SZELES, MAGAS)
    porget(1.0)
    nincs = Qt.KeyboardModifier.NoModifier

    def tiszta_kereso() -> None:
        zard_a_beallitasokat()
        QMetaObject.invokeMethod(elem("searchField"), "forceActiveFocus")
        porget()
        leut(Qt.Key.Key_Escape)
        zard_a_beallitasokat()
        racsra_fokusz()

    for aktiv, billentyu, modosito, nev in (
        (False, Qt.Key.Key_F, ctrl, "Ctrl+F"),
        (False, Qt.Key.Key_F3, nincs, "F3"),
        (True, Qt.Key.Key_F, ctrl, "Ctrl+F"),
        (True, Qt.Key.Key_F3, nincs, "F3"),
    ):
        tiszta_kereso()
        leut(Qt.Key.Key_F3)
        if aktiv:
            for jel in "tenger":
                QTest.keyClick(ablak, jel)
            porget(1.0)
        racsra_fokusz()
        fajta = "aktiv" if aktiv else "inaktiv"
        allapot(f"{fajta} kereses, nyitott beallitasok, fokusz a racson")
        leut(billentyu, modosito)
        allapot(f"{nev} a racsrol nyitott beallitasoknal, {fajta}")

    # a könyvtárnézet képe teljes képernyőben (a menüsor rejtve)
    tiszta_kereso()
    leut(Qt.Key.Key_F11)
    porget(1.0)
    allapot("konyvtari F11")
    menusav = ablak.property("menuBar")
    sorok.append(f"menusav lathato={menusav.property('visible')} meret={ablak.width()}x{ablak.height()}")
    print(sorok[-1], flush=True)
    QTest.mouseMove(ablak, QPoint(5, 400))
    porget(0.9)
    racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / str(SZELES) / "picasapy-f11.png"))

    (kimenet / "meres.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", default=os.environ.get("PICASAPY_ROOT"), required=False)
    parser.add_argument("--munka", required=True)
    parser.add_argument("--kimenet", required=True)
    args = parser.parse_args()
    if not args.picasapy:
        print("Állítsd be a PICASAPY_ROOT változót vagy add meg a --picasapy kapcsolót.",
              file=sys.stderr)
        return 2
    meres(Path(args.picasapy), Path(args.munka).resolve(), Path(args.kimenet).resolve())
    return 0


if __name__ == "__main__":
    kod = main()
    sys.stdout.flush()
    # a PicasaPy leállítása beragadhat, ezért a folyamat itt ér véget
    os._exit(kod)
