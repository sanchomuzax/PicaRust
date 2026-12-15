#!/usr/bin/env python3
"""A PicasaPy OpenWithDialog offscreen billentyűmérése (#491).

A futó QML-alkalmazásban valódi QTest.keyClick eseményeket küld. A választható
programokat és azok indítását helyettesíti, így nem indít külső folyamatot.
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

SZELES, MAGAS = 1000, 680
PROGRAMOK = [
    ("gimp.desktop", "GNU Image Manipulation Program", "gimp %U"),
    ("eog.desktop", "Image Viewer", "eog --new-instance %F"),
]
FOKUSZ_ELEMEK = (
    "openWithAppList",
    "openWithAppItem",
    "openWithCancelButton",
    "openWithOpenButton",
)


def varj(alkalmazas, feltetel, leiras: str, masodperc: float = 20):
    """Határidős ciklusban vár egy tényleges QML-állapotra."""
    hatarido = time.monotonic() + masodperc
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        eredmeny = feltetel()
        if eredmeny:
            return eredmeny
        time.sleep(0.02)
    raise RuntimeError(f"időtúllépés: {leiras}")


def keresd(ablak, nev: str):
    from PySide6.QtCore import QObject
    from PySide6.QtQuick import QQuickItem
    from shiboken6 import getCppPointer

    sor = [ablak, ablak.contentItem()]
    latottak = set()
    while sor:
        elem = sor.pop(0)
        if not isinstance(elem, QObject):
            continue
        kulcs = getCppPointer(elem)[0]
        if kulcs in latottak:
            continue
        latottak.add(kulcs)
        if elem.objectName() == nev:
            return elem
        sor.extend(elem.children())
        if isinstance(elem, QQuickItem):
            sor.extend(elem.childItems())
    return None


def fokusz(ablak, alkalmazas) -> str:
    """A vezérlők aktív fókuszjelzéseit és a Qt fókuszelemét írja le."""
    aktiv = []
    for nev in FOKUSZ_ELEMEK:
        elem = keresd(ablak, nev)
        if elem is not None and elem.property("activeFocus"):
            aktiv.append(nev)
    if aktiv:
        return ",".join(aktiv)
    qt_ablak = alkalmazas.focusWindow()
    if qt_ablak is None:
        gomb = keresd(ablak, "openWithCancelButton")
        qt_ablak = gomb.window() if gomb is not None else ablak
    elem = qt_ablak.activeFocusItem()
    if elem is not None:
        return elem.objectName() or type(elem).__name__
    return "nincs aktív elem"


def billentyut_nyom(ablak, nev: str) -> None:
    """A teljes PicasaPy főablakra valódi QTest billentyűeseményt küld."""
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    billentyuk = {
        "Fel": (Qt.Key.Key_Up, Qt.KeyboardModifier.NoModifier),
        "Le": (Qt.Key.Key_Down, Qt.KeyboardModifier.NoModifier),
        "Enter": (Qt.Key.Key_Return, Qt.KeyboardModifier.NoModifier),
        "Szóköz": (Qt.Key.Key_Space, Qt.KeyboardModifier.NoModifier),
        "Tab": (Qt.Key.Key_Tab, Qt.KeyboardModifier.NoModifier),
        "Shift+Tab": (Qt.Key.Key_Tab, Qt.KeyboardModifier.ShiftModifier),
        "Esc": (Qt.Key.Key_Escape, Qt.KeyboardModifier.NoModifier),
    }
    kod, modositok = billentyuk[nev]
    from PySide6.QtGui import QGuiApplication

    cel = QGuiApplication.focusWindow()
    if cel is None:
        gomb = keresd(ablak, "openWithCancelButton")
        cel = gomb.window() if gomb is not None else ablak
    QTest.keyClick(cel, kod, modositok)


def gombkep(alkalmazas, gomb, ut: Path) -> None:
    """A fókuszban álló PicasaButton QML-alakját képpé kéri le."""
    eredmeny = gomb.grabToImage()
    kepek = []
    if not eredmeny.image().isNull():
        kepek.append(eredmeny.image())
    else:
        eredmeny.ready.connect(lambda: kepek.append(eredmeny.image()))
        varj(alkalmazas, lambda: bool(kepek), "a fókuszált gomb kirajzolása")
    if not kepek[0].save(str(ut)):
        raise RuntimeError("nem sikerült a fókuszált gomb képet menteni")


def allapot(ablak, alkalmazas, valaszto, elfogadva, elutasitva, inditasok) -> str:
    gomb = keresd(ablak, "openWithOpenButton")
    return (
        f"fókusz={fokusz(ablak, alkalmazas)}; kijelölt={valaszto.property('selectedIndex')}; "
        f"nyitva={bool(valaszto.property('opened'))}; "
        f"Dialog.activeFocus={bool(valaszto.property('activeFocus'))}; megnyitas_engedelyezve="
        f"{bool(gomb and gomb.isEnabled())}; accepted={len(elfogadva)}; "
        f"rejected={len(elutasitva)}; indítás={len(inditasok)}"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    parser.add_argument("--ures", action="store_true", help="üres programlistát mér")
    parser.add_argument(
        "--menunyitas",
        action="store_true",
        help="a kép helyi menüjéből nyissa a választót összehasonlító méréshez",
    )
    parser.add_argument(
        "--akcio",
        choices=(
            "nincs",
            "esc",
            "shift-start",
            "megse-szokoz",
            "megse-enter",
            "megnyitas-szokoz",
            "megnyitas-enter",
        ),
        default="nincs",
        help="egy fókuszált vezérlő aktiválása külön mérési futásban",
    )
    args = parser.parse_args()
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QT_QUICK_BACKEND", "software")
    os.environ.setdefault("QML_DISABLE_DISK_CACHE", "1")
    gyoker = Path(os.environ["PICASAPY_ROOT"]).resolve()
    sys.path[:0] = [
        str(gyoker / "src"),
        str(gyoker / "tests" / "app" / "qml_functional"),
    ]
    sys.path.append(str(gyoker / "tests"))
    sys.path.extend(filter(None, os.environ.get("PYTEST_HELY", "").split(os.pathsep)))
    args.munka.mkdir(parents=True, exist_ok=True)
    args.kimenet.mkdir(parents=True, exist_ok=True)

    from PySide6.QtGui import QGuiApplication

    import picasapy.app.application as app_module
    import picasapy.fileops.open_with as open_with
    from app.qml_functional.conftest import _build_qml_app, make_jpeg
    from megnyitas_ezzel_kep_picasapy import valaszto_nyit, var_allando_kepre
    from picasapy.fileops.open_with import OpenWithApp

    app_module.allitsd_be_a_stilust()
    alkalmazas = QGuiApplication.instance() or QGuiApplication(["491-billentyu-meres"])
    app_module._install_ui_font(alkalmazas)
    from picasapy.app.application_services import _install_translator

    if _install_translator(alkalmazas, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")

    elerheto_programok = [OpenWithApp(*program) for program in PROGRAMOK]
    aktiv_programok = [] if args.ures else elerheto_programok
    inditasok = []
    open_with.apps_for_file = lambda _ut: list(aktiv_programok)
    open_with.launch_app = lambda program, ut: inditasok.append((program.app_id, str(ut)))

    def keptar(gyujtemeny: Path) -> None:
        make_jpeg(gyujtemeny / "meres.jpg", size=(160, 120))

    epito = _build_qml_app(
        alkalmazas,
        args.munka,
        kepeket_keszit=keptar,
        belyegkep_meret=32,
        valodi_belyegkep=False,
    )
    ablak, vezerlo, _motor = next(epito)
    elfogadva, elutasitva = [], []
    try:
        vezerlo.setUITransitionsEnabled(False)
        ablak.resize(SZELES, MAGAS)
        ablak.show()
        varj(alkalmazas, lambda: ablak.isExposed(), "a főablak megjelenése")
        varj(alkalmazas, lambda: ablak.activeFocusItem() is not None, "a főablak fókusza")
        if args.menunyitas:
            valaszto_nyit(alkalmazas, ablak)
        else:
            from PySide6.QtQml import QQmlEngine, QQmlExpression

            kifejezes = QQmlExpression(
                QQmlEngine.contextForObject(ablak),
                ablak,
                "openWithDialog.ensure().openFor(controller.photos.filePathAt(0))",
            )
            kifejezes.evaluate()
            if kifejezes.hasError():
                raise RuntimeError(
                    f"a választó közvetlen megnyitása sikertelen: {kifejezes.error().toString()}"
                )
        valaszto = keresd(ablak, "openWithDialog")
        if valaszto is None:
            raise RuntimeError("a választó QML-eleme nem található")
        varj(alkalmazas, lambda: valaszto.property("opened"), "a választó megnyílása")
        valaszto.accepted.connect(lambda: elfogadva.append(True))
        valaszto.rejected.connect(lambda: elutasitva.append(True))
        if args.menunyitas:
            var_allando_kepre(alkalmazas, ablak)
        else:
            alkalmazas.processEvents()

        nev = "üres lista" if args.ures else "programlista"

        def meres(szakasz: str, lepes: str) -> None:
            print(
                f"{szakasz}\t{lepes}\t"
                f"{allapot(ablak, alkalmazas, valaszto, elfogadva, elutasitva, inditasok)}",
                flush=True,
            )

        print("mód\tlépés\tmért állapot", flush=True)
        meres(nev, "nyitás után")

        if args.akcio == "esc":
            billentyut_nyom(ablak, "Esc")
            meres("Esc", "az esemény után")
        elif args.akcio == "shift-start":
            billentyut_nyom(ablak, "Shift+Tab")
            meres("Shift+Tab nyitás után", "az esemény után")
            billentyut_nyom(ablak, "Tab")
            meres("Shift+Tab nyitás után", "utána Tab")
        else:
            for nev in ("Fel", "Le", "Enter"):
                billentyut_nyom(ablak, nev)
                meres("nyíl/Enter", nev)
            tabszam = 4 if args.ures else 6
            for sorszam in range(1, tabszam + 1):
                billentyut_nyom(ablak, "Tab")
                if sorszam == 1:
                    gomb_fokusz = keresd(ablak, "openWithCancelButton")
                    kep_ut = args.kimenet / "picasapy-megse-fokusz.png"
                    gombkep(alkalmazas, gomb_fokusz, kep_ut)
                    if gomb_fokusz is not None:
                        kozep = gomb_fokusz.mapToScene(gomb_fokusz.boundingRect().center())
                        print(f"KÉPHELY\tMégse gomb\t{kozep.x():.1f},{kozep.y():.1f}", flush=True)
                    print(f"KÉP\t{kep_ut}\t{gomb_fokusz.width()}x{gomb_fokusz.height()}", flush=True)
                meres("Tab bejárás" if not args.ures else "üres lista Tab", f"Tab {sorszam}")
            for sorszam in range(1, tabszam + 1):
                billentyut_nyom(ablak, "Shift+Tab")
                meres(
                    "Shift+Tab bejárás" if not args.ures else "üres lista Shift+Tab",
                    f"Shift+Tab {sorszam}",
                )

            if args.akcio != "nincs":
                gomb_nev, billentyu = {
                    "megse-szokoz": ("openWithCancelButton", "Szóköz"),
                    "megse-enter": ("openWithCancelButton", "Enter"),
                    "megnyitas-szokoz": ("openWithOpenButton", "Szóköz"),
                    "megnyitas-enter": ("openWithOpenButton", "Enter"),
                }[args.akcio]
                for sorszam in range(8):
                    elem = keresd(ablak, gomb_nev)
                    if elem is not None and elem.property("activeFocus"):
                        break
                    billentyut_nyom(ablak, "Tab")
                    meres("fókuszkeresés", f"Tab {sorszam + 1}")
                meres(args.akcio, "aktiválás előtt")
                billentyut_nyom(ablak, billentyu)
                meres(args.akcio, "aktiválás után")
    finally:
        epito.close()


if __name__ == "__main__":
    main()
