#!/usr/bin/env python3
"""A #410 képernyőkép-összevetés PicasaPy-oldala: az első indítás párbeszéde.

Felépíti a futó PicasaPy főablakát kijelző nélkül, magyar felülettel, megnyitja az
``initialScanDialog`` elemet a kért állapotban, és menti a teljes ablakot. A hatókör-lista
rögzített (`HATOKOR`), hogy a PicaRust képe ugyanazt a szöveget mutassa.

Állapotok: ``tiszta`` (tiszta telepítés), ``szeles`` (ugyanaz, a második választással),
``migracio`` (korábbi telepítés).

Használat (a PicasaPy venv Pythonjával)::

    PICASAPY_ROOT=... PYTEST_HELY=... python elso_inditas_kep_picasapy.py MUNKA KIMENET

A KIMENET mappába a három PNG mellé a PicasaPy két Open Sans fájlja is átkerül; a repóba csak a
PNG-k valók, mert a PicaRust-teszt a programba ágyazott betűvel rajzol. A teszt a ``crates/pr-app/referencia/picasapy-elso-inditas/`` mappából olvas.

A konzolon a párbeszéd és elemei helye is megjelenik. Az építő a PicasaPy tesztkészletéből
jön, ezért ``pytest`` kell hozzá (`PYTEST_HELY`: a keresési út végére kerülő mappák).
"""

from __future__ import annotations

import os
import shutil
import sys
import time
from pathlib import Path

SZELES, MAGAS = 1000, 680
ALLAPOTOK = ("tiszta", "szeles", "migracio")
BETUK = ("OpenSans-Regular.ttf", "OpenSans-Bold.ttf")
#: A PicaRust-teszt `SZUK_HATOKOR` és `SZELES_HATOKOR` állandójával azonos.
HATOKOR = {
    "narrow": ["/proba/Documents", "/proba/Pictures", "/proba/Desktop"],
    "wide": ["/proba"],
}
ELEMEK = (
    "initialScanQuestionText",
    "initialScanNarrow",
    "initialScanNarrowDetail",
    "initialScanWide",
    "initialScanWideDetail",
    "initialScanScopeText",
    "initialScanReassuranceText",
    "initialScanContinue",
)


def var_allando_kepre(alkalmazas, ablak):
    """Addig várja a rajzot, amíg tíz egymást követő ablakkép azonos."""
    hatarido = time.monotonic() + 30
    elozo, egyezes = None, 0
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        time.sleep(0.1)
        kep = ablak.grabWindow()
        egyezes = egyezes + 1 if elozo is not None and kep == elozo else 0
        elozo = kep
        if egyezes >= 10:
            return kep
    raise RuntimeError("a PicasaPy ablaka nem állt be a határidőig")


def teglalap(elem) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return round(sarok.x()), round(sarok.y()), round(elem.width()), round(elem.height())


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
    for nev in BETUK:
        shutil.copyfile(gyoker / "src/picasapy/app/assets/fonts" / nev, kimenet / nev)

    from PySide6.QtCore import QMetaObject, QObject, Qt, Slot
    from PySide6.QtGui import QGuiApplication

    import picasapy.app.application as app_module
    from app.qml_functional.conftest import _build_qml_app

    app_module.allitsd_be_a_stilust()
    alkalmazas = QGuiApplication.instance() or QGuiApplication(["elso-inditas-kep"])
    app_module._install_ui_font(alkalmazas)
    from picasapy.app.application_services import _install_translator

    if _install_translator(alkalmazas, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")

    epito = _build_qml_app(alkalmazas, munka)
    ablak, vezerlo, _motor = next(epito)
    try:
        vezerlo.setUITransitionsEnabled(False)
        # a hatókör-lista a rögzített próbaérték, nem a futtató gép mappái
        type(vezerlo).initialScanFolders = Slot(str, result="QVariant")(
            lambda _self, valasztas: HATOKOR.get(valasztas, [])
        )
        ablak.resize(SZELES, MAGAS)
        ablak.show()
        var_allando_kepre(alkalmazas, ablak)
        parbeszed = ablak.findChild(QObject, "initialScanDialog")
        for allapot in ALLAPOTOK:
            parbeszed.setProperty("migrationStep", allapot == "migracio")
            parbeszed.setProperty("updateChosen", False)
            # a hatókör-szöveg kötése csak a választás változására értékelődik újra
            valasztas = "wide" if allapot == "szeles" else "narrow"
            parbeszed.setProperty("choice", "")
            parbeszed.setProperty("choice", valasztas)
            QMetaObject.invokeMethod(parbeszed, "open", Qt.ConnectionType.DirectConnection)
            kep = var_allando_kepre(alkalmazas, ablak)
            kep.save(str(kimenet / f"picasapy-{allapot}.png"))
            keret = parbeszed.property("background")
            print(f"{allapot}: ablak {kep.width()}x{kep.height()} keret {teglalap(keret)}")
            for nev in ELEMEK:
                elem = ablak.findChild(QObject, nev)
                if elem is None:
                    print(f"  {nev}: nincs")
                    continue
                print(
                    f"  {nev}: {teglalap(elem)} latszik={elem.isVisible()}"
                    f" szoveg={elem.property('text')!r}"
                )
            fejlec = parbeszed.property("header")
            if fejlec is not None:
                print(f"  fejlec: {teglalap(fejlec)}")
            QMetaObject.invokeMethod(parbeszed, "close", Qt.ConnectionType.DirectConnection)
            var_allando_kepre(alkalmazas, ablak)
    finally:
        epito.close()


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
