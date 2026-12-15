#!/usr/bin/env python3
"""A PicasaPy Társítás-hibaablakának és a választó módosítós billentyűinek offscreen mérése (#519).

A futó QML-alkalmazásban valódi QTest.keyClick eseményeket küld. A hibaablak a valódi úton nyílik:
a választó Megnyitás gombját a billentyűzettel nyomja, a programindítás pedig OSError-ral bukik,
így a ``fileOpsController.operationFailed`` a ``fileOpsErrorDialog``-ot nyitja. Programot nem
indít.

Egy futás egy esetet mér (``--eset "<mód>|<kezdet>|<billentyű>"``), mert a leütés bezárhatja az
ablakot. A ``--mind`` az összes esetet külön folyamatban futtatja, és a ``meres.txt``-be írja a
táblát (soronként: mód, kezdet, billentyű, állapot előtte, állapot utána; tabulátorral).

Használat (a PicasaPy venv Pythonjával)::

    PICASAPY_ROOT=... PYTEST_HELY=... QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        python megnyitas_ezzel_hibaablak_billentyu_picasapy.py --mind --munka .tmp/519-meres \\
        --kimenet crates/pr-app/referencia/megnyitas-ezzel-hibaablak-billentyu
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import time
from pathlib import Path

SZELES, MAGAS = 1000, 680
PROGRAMOK = [
    ("gimp.desktop", "GNU Image Manipulation Program", "gimp %U"),
    ("eog.desktop", "Image Viewer", "eog --new-instance %F"),
]
HIBA_KEZDETEK = ("nyitás után", "Tab után")
HIBA_BILLENTYUK = (
    "Tab",
    "Shift+Tab",
    "Szóköz",
    "Enter",
    "Számbillentyűzet Enter",
    "Esc",
)
VALASZTO_KEZDETEK = ("gyökér", "Mégse", "Megnyitás")
VALASZTO_BILLENTYUK = ("Ctrl+Tab", "Ctrl+Szóköz", "Shift+Szóköz", "Ctrl+Enter")
FEJLEC = (
    "# PicasaPy Társítás-hibaablak és módosítós billentyűk, offscreen, QTest.keyClick (#519)\n"
    "# oszlopok: mód, kezdet, billentyű, állapot előtte, állapot utána (tabulátorral)\n"
)


def esetek() -> list[tuple[str, str, str]]:
    hiba = [("hiba", k, b) for k in HIBA_KEZDETEK for b in HIBA_BILLENTYUK]
    valaszto = [("valaszto", k, b) for k in VALASZTO_KEZDETEK for b in VALASZTO_BILLENTYUK]
    return hiba + valaszto


def billentyut_nyom(ablak, alkalmazas, nev: str) -> None:
    """A teljes PicasaPy főablakra valódi QTest billentyűeseményt küld."""
    from PySide6.QtCore import Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtTest import QTest

    nincs, shift = Qt.KeyboardModifier.NoModifier, Qt.KeyboardModifier.ShiftModifier
    ctrl, szam = Qt.KeyboardModifier.ControlModifier, Qt.KeyboardModifier.KeypadModifier
    billentyuk = {
        "Enter": (Qt.Key.Key_Return, nincs),
        "Számbillentyűzet Enter": (Qt.Key.Key_Enter, szam),
        "Szóköz": (Qt.Key.Key_Space, nincs),
        "Tab": (Qt.Key.Key_Tab, nincs),
        "Shift+Tab": (Qt.Key.Key_Tab, shift),
        "Esc": (Qt.Key.Key_Escape, nincs),
        "Ctrl+Tab": (Qt.Key.Key_Tab, ctrl),
        "Ctrl+Szóköz": (Qt.Key.Key_Space, ctrl),
        "Shift+Szóköz": (Qt.Key.Key_Space, shift),
        "Ctrl+Enter": (Qt.Key.Key_Return, ctrl),
    }
    kod, modositok = billentyuk[nev]
    cel = QGuiApplication.focusWindow() or ablak
    QTest.keyClick(cel, kod, modositok)
    var(alkalmazas, 0.3)


def var(alkalmazas, masodperc: float) -> None:
    hatarido = time.monotonic() + masodperc
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        time.sleep(0.02)


def osztaly(elem) -> str:
    """A QML-típus neve a generált utótag nélkül."""
    nev = elem.metaObject().className()
    return re.sub(r"_QML(TYPE)?_\d+$", "", nev)


def leiras(elem) -> str:
    if elem is None:
        return "nincs aktív elem"
    szoveg = elem.property("text")
    nev = elem.objectName() or osztaly(elem)
    return f"{nev}[{szoveg}]" if szoveg else nev


def ok_gomb(ablak, kep):
    from PySide6.QtQuick import QQuickItem

    dialog = kep.keresd(ablak, "fileOpsErrorDialog")
    if dialog is None:
        return None
    for elem in kep.bejar(ablak):
        if (
            isinstance(elem, QQuickItem)
            and elem.property("text") == "OK"
            and elem.property("visualFocus") is not None
        ):
            return elem
    return None


def fokusz_neve(ablak, alkalmazas) -> str:
    from PySide6.QtGui import QGuiApplication

    qt_ablak = QGuiApplication.focusWindow() or ablak
    return leiras(qt_ablak.activeFocusItem())


def allapot(ablak, alkalmazas, kep, szamlalok) -> str:
    valaszto = kep.keresd(ablak, "openWithDialog")
    hiba = kep.keresd(ablak, "fileOpsErrorDialog")
    ok = ok_gomb(ablak, kep)
    reszek = [
        f"fókusz={fokusz_neve(ablak, alkalmazas)}",
        f"hibaablak_nyitva={bool(hiba is not None and hiba.property('opened'))}",
        f"valaszto_nyitva={bool(valaszto is not None and valaszto.property('opened'))}",
        f"ok_activeFocus={bool(ok is not None and ok.property('activeFocus'))}",
        f"ok_visualFocus={bool(ok is not None and ok.property('visualFocus'))}",
        f"hiba_accepted={szamlalok['hiba_accepted']}",
        f"hiba_rejected={szamlalok['hiba_rejected']}",
        f"valaszto_accepted={szamlalok['accepted']}",
        f"valaszto_rejected={szamlalok['rejected']}",
        f"indítási_kísérlet={len(szamlalok['inditasok'])}",
    ]
    return "; ".join(reszek)


def eset_merese(mod: str, kezdet: str, billentyu: str, munka: Path) -> str:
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
    munka.mkdir(parents=True, exist_ok=True)

    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlEngine, QQmlExpression

    import megnyitas_ezzel_kep_picasapy as kep
    import picasapy.app.application as app_module
    import picasapy.fileops.open_with as open_with
    from app.qml_functional.conftest import _build_qml_app, make_jpeg
    from picasapy.fileops.open_with import OpenWithApp

    app_module.allitsd_be_a_stilust()
    alkalmazas = QGuiApplication.instance() or QGuiApplication(["519-meres"])
    app_module._install_ui_font(alkalmazas)
    from picasapy.app.application_services import _install_translator

    if _install_translator(alkalmazas, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")

    szamlalok = {
        "accepted": 0,
        "rejected": 0,
        "hiba_accepted": 0,
        "hiba_rejected": 0,
        "inditasok": [],
    }
    programok = [OpenWithApp(*program) for program in PROGRAMOK]
    open_with.apps_for_file = lambda _ut: list(programok)

    def indit(program, ut):
        szamlalok["inditasok"].append((program.app_id, str(ut)))
        if mod == "hiba":
            raise OSError("mérés: a program nem indítható")

    open_with.launch_app = indit

    epito = _build_qml_app(
        alkalmazas,
        munka,
        kepeket_keszit=lambda gyujtemeny: make_jpeg(gyujtemeny / "meres.jpg", size=(160, 120)),
        belyegkep_meret=32,
        valodi_belyegkep=False,
    )
    ablak, vezerlo, _motor = next(epito)
    try:
        vezerlo.setUITransitionsEnabled(False)
        ablak.resize(SZELES, MAGAS)
        ablak.show()
        kep.varj(alkalmazas, lambda: ablak.isExposed(), "a főablak megjelenése")
        kep.varj(alkalmazas, lambda: ablak.activeFocusItem() is not None, "a főablak fókusza")
        kifejezes = QQmlExpression(
            QQmlEngine.contextForObject(ablak),
            ablak,
            "openWithDialog.ensure().openFor(controller.photos.filePathAt(0))",
        )
        kifejezes.evaluate()
        if kifejezes.hasError():
            raise RuntimeError(f"a választó nem nyitható: {kifejezes.error().toString()}")
        valaszto = kep.keresd(ablak, "openWithDialog")
        kep.varj(alkalmazas, lambda: valaszto.property("opened"), "a választó megnyílása")
        valaszto.accepted.connect(lambda: szamlalok.__setitem__("accepted", szamlalok["accepted"] + 1))
        valaszto.rejected.connect(lambda: szamlalok.__setitem__("rejected", szamlalok["rejected"] + 1))
        var(alkalmazas, 0.3)

        if mod == "hiba":
            # a valódi út: Tab, Tab (Megnyitás), Szóköz; a program indítása OSError-ral bukik
            for nev in ("Tab", "Tab", "Szóköz"):
                billentyut_nyom(ablak, alkalmazas, nev)
            hiba = kep.varj(
                alkalmazas, lambda: kep.keresd(ablak, "fileOpsErrorDialog"), "a hibaablak"
            )
            kep.varj(alkalmazas, lambda: hiba.property("opened"), "a hibaablak megnyílása")
            hiba.accepted.connect(lambda: szamlalok.__setitem__("hiba_accepted", szamlalok["hiba_accepted"] + 1))
            hiba.rejected.connect(lambda: szamlalok.__setitem__("hiba_rejected", szamlalok["hiba_rejected"] + 1))
            var(alkalmazas, 0.3)
            if kezdet == "Tab után":
                billentyut_nyom(ablak, alkalmazas, "Tab")
        else:
            tabok = {"gyökér": 0, "Mégse": 1, "Megnyitás": 2}[kezdet]
            for _ in range(tabok):
                billentyut_nyom(ablak, alkalmazas, "Tab")

        elotte = allapot(ablak, alkalmazas, kep, szamlalok)
        billentyut_nyom(ablak, alkalmazas, billentyu)
        utana = allapot(ablak, alkalmazas, kep, szamlalok)
        return f"{mod}\t{kezdet}\t{billentyu}\t{elotte}\t{utana}"
    finally:
        epito.close()


def mind(munka: Path, kimenet: Path) -> None:
    sorok = []
    for mod, kezdet, billentyu in esetek():
        kulso = subprocess.run(
            [
                sys.executable,
                str(Path(__file__).resolve()),
                "--eset",
                f"{mod}|{kezdet}|{billentyu}",
                "--munka",
                str(munka / f"{mod}-{len(sorok)}"),
            ],
            capture_output=True,
            text=True,
            timeout=180,
            check=False,
        )
        talalt = [s for s in kulso.stdout.splitlines() if s.startswith("MERES\t")]
        if kulso.returncode != 0 or len(talalt) != 1:
            raise RuntimeError(
                f"a(z) {mod}|{kezdet}|{billentyu} mérése nem sikerült:\n{kulso.stdout}\n{kulso.stderr}"
            )
        sorok.append(talalt[0].removeprefix("MERES\t"))
        print(sorok[-1], flush=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    (kimenet / "meres.txt").write_text(FEJLEC + "\n".join(sorok) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path)
    parser.add_argument("--mind", action="store_true", help="az összes esetet méri")
    parser.add_argument("--eset", help='egy eset: "<mód>|<kezdet>|<billentyű>"')
    args = parser.parse_args()
    if args.mind:
        if args.kimenet is None:
            parser.error("a --mind-hez kell a --kimenet")
        mind(args.munka.resolve(), args.kimenet.resolve())
    elif args.eset:
        mod, kezdet, billentyu = args.eset.split("|")
        print("MERES\t" + eset_merese(mod, kezdet, billentyu, args.munka.resolve()), flush=True)
    else:
        parser.error("kell a --mind vagy az --eset")


if __name__ == "__main__":
    main()
