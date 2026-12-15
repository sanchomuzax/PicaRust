#!/usr/bin/env python3
"""A #332 képernyőkép-összevetés PicasaPy-oldala.

Saját XDG-fát (három társított program JPEG-re) és képtárat készít a ``MUNKA`` mappába,
felépíti rajta a futó PicasaPy főablakát kijelző nélkül, valódi egérműveletekkel megnyitja a
kért állapotot, és menti a teljes ablakot, valamint a vizsgált panel kivágását:

- ``almenu``: a kép helyi menüje, nyitott Társítás almenüvel (két kivágás: az almenü
  ``picasapy-almenu-panel.png`` és a gyökérmenü ``picasapy-almenu-menu.png``, mert a két menü
  külön popup-ablak, és a főablak képén nem látszik);
- ``valaszto``: a Társítás... pontból nyílt választó;
- ``ures``: a választó társítás nélküli típusra;
- ``hiba``: a választó Megnyitás gombjára kattintás után, a sikertelen programindítás
  (``OSError``) hibaablaka, nyitás utáni állapotban (``picasapy-hiba.png`` és a hibaablak
  ``picasapy-hiba-panel.png`` kivágása, #519).

Használat (a PicasaPy venv Pythonjával)::

    PICASAPY_ROOT=... python megnyitas_ezzel_kep_picasapy.py almenu .tmp/megnyitas-ezzel

Alapértelmezett kimenet: ``crates/pr-app/referencia/picasapy-megnyitas-ezzel``.

Az építő a PicasaPy tesztkészletéből jön, ezért ``pytest`` kell hozzá. Ha a futtató Pythonban
nincs, a ``PYTEST_HELY`` változó adja meg azokat a mappákat (``os.pathsep`` elválasztóval),
ahol megvan: ezek a keresési út végére kerülnek. Programot nem indít, ``MUNKA`` üres mappa.
"""

from __future__ import annotations

import os
import sys
import time
from pathlib import Path

SZELES, MAGAS = 1000, 680
#: A PicaRust `--kepernyokep` kép menüjének megnyitási pontja (`KEP_MINTAHELY`).
MENU_PONT = (310, 291)
ALLAPOTOK = ("almenu", "valaszto", "ures", "hiba")

#: (hely, azonosító, név, indító sor)
PROGRAMOK = (
    ("as", "eog.desktop", "Képnézegető", "eog %U"),
    ("as", "gimp.desktop", "GIMP", "gimp-2.10 %U"),
    ("ar1", "ristretto.desktop", "Ristretto", "ristretto"),
)
TARSITASOK = (
    "[Default Applications]\nimage/jpeg=eog.desktop;\n"
    "[Added Associations]\nimage/jpeg=gimp.desktop;ristretto.desktop;\n"
)


def xdg_fa(munka: Path) -> None:
    """A próba XDG-fája; a környezet minden freedesktop-könyvtára ide mutat."""
    for hely, azonosito, nev, exec_sor in PROGRAMOK:
        mappa = munka / hely / "applications"
        mappa.mkdir(parents=True, exist_ok=True)
        (mappa / azonosito).write_text(
            f"[Desktop Entry]\nType=Application\nName={nev}\nExec={exec_sor}\n", encoding="utf-8"
        )
    (munka / "ks").mkdir(parents=True, exist_ok=True)
    (munka / "ks" / "mimeapps.list").write_text(TARSITASOK, encoding="utf-8")
    os.environ["XDG_CONFIG_HOME"] = str(munka / "ks")
    os.environ["XDG_CONFIG_DIRS"] = str(munka / "kr1")
    os.environ["XDG_DATA_HOME"] = str(munka / "as")
    os.environ["XDG_DATA_DIRS"] = str(munka / "ar1")
    os.environ["LANG"] = "hu_HU.UTF-8"


def keptar_keszit(kiterjesztes: str):
    def keszit(gyoker: Path) -> None:
        from PIL import Image

        mappa = gyoker / "nyar"
        mappa.mkdir(parents=True, exist_ok=True)
        for sorszam, szin in enumerate(((70, 110, 160), (170, 60, 50), (60, 140, 90))):
            ut = mappa / f"kep-{sorszam}.{kiterjesztes}"
            Image.new("RGB", (160, 120), szin).save(ut)
            os.utime(ut, (1_688_169_600, 1_688_169_600))

    return keszit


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


def varj(alkalmazas, feltetel, mire: str):
    hatarido = time.monotonic() + 20
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        ertek = feltetel()
        if ertek:
            return ertek
        time.sleep(0.02)
    raise RuntimeError(f"időtúllépés: {mire}")


def bejar(ablak):
    from PySide6.QtCore import QObject
    from PySide6.QtQuick import QQuickItem
    from shiboken6 import getCppPointer

    sor = [ablak, ablak.contentItem()]
    lattak = set()
    while sor:
        elem = sor.pop(0)
        if not isinstance(elem, QObject):
            continue
        kulcs = getCppPointer(elem)[0]
        if kulcs in lattak:
            continue
        lattak.add(kulcs)
        yield elem
        sor.extend(elem.children())
        if isinstance(elem, QQuickItem):
            sor.extend(elem.childItems())


def keresd(ablak, nev: str):
    return next((elem for elem in bejar(ablak) if elem.objectName() == nev), None)


def teglalap(elem) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return int(sarok.x()), int(sarok.y()), int(elem.width()), int(elem.height())


def mutass(alkalmazas, ablak, elem, kattint: bool) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    # A helyi menü külön ablak (`popupType: Popup.Window`): az egér annak szól.
    cel = elem.window() or ablak
    x, y, szelesseg, magassag = teglalap(elem)
    pont = QPoint(x + szelesseg // 2, y + magassag // 2)
    QTest.mouseMove(cel, pont)
    alkalmazas.processEvents()
    if kattint:
        QTest.mouseClick(cel, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    alkalmazas.processEvents()


def helyi_menu(alkalmazas, ablak):
    """A kép helyi menüje az első képen, a PicaRust mintapontján."""
    from PySide6.QtCore import Q_ARG, QMetaObject, Qt

    if not QMetaObject.invokeMethod(
        ablak,
        "openPhotoContextMenu",
        Qt.ConnectionType.DirectConnection,
        Q_ARG("QVariant", 0),
        Q_ARG("QVariant", ablak.contentItem()),
        Q_ARG("QVariant", MENU_PONT[0]),
        Q_ARG("QVariant", MENU_PONT[1]),
    ):
        raise RuntimeError("a helyi menü nem nyitható meg")
    menu = varj(alkalmazas, lambda: keresd(ablak, "photoContextMenu"), "helyi menü")
    varj(alkalmazas, lambda: menu.property("opened"), "a helyi menü megnyílása")
    return menu


def tetel_feliratra(alkalmazas, ablak, felirat: str):
    from PySide6.QtQuick import QQuickItem

    def talal():
        for elem in bejar(ablak):
            if (
                isinstance(elem, QQuickItem)
                and elem.property("text") == felirat
                and elem.isVisible()
                and elem.width() > 0
            ):
                return elem
        return None

    return varj(alkalmazas, talal, f"menütétel: {felirat}")


def almenu_nyit(alkalmazas, ablak):
    helyi_menu(alkalmazas, ablak)
    mutass(alkalmazas, ablak, tetel_feliratra(alkalmazas, ablak, "Társítás"), kattint=True)
    almenu = varj(alkalmazas, lambda: keresd(ablak, "contextMenuOpenWithMenu"), "almenü")
    varj(alkalmazas, lambda: almenu.property("opened"), "az almenü megnyílása")
    return almenu


def valaszto_nyit(alkalmazas, ablak):
    almenu_nyit(alkalmazas, ablak)
    tetel = tetel_feliratra(alkalmazas, ablak, "Társítás...")
    mutass(alkalmazas, ablak, tetel, kattint=True)
    parbeszed = varj(alkalmazas, lambda: keresd(ablak, "openWithDialog"), "választó")
    varj(alkalmazas, lambda: parbeszed.property("opened"), "a választó megnyílása")
    return parbeszed


def main(allapot: str, munka: Path, kimenet: Path) -> None:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    gyoker = Path(os.environ["PICASAPY_ROOT"])
    sys.path[:0] = [str(gyoker / "src"), str(gyoker / "tests" / "app" / "qml_functional")]
    sys.path.append(str(gyoker / "tests"))
    sys.path.extend(filter(None, os.environ.get("PYTEST_HELY", "").split(os.pathsep)))
    munka.mkdir(parents=True, exist_ok=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    xdg_fa(munka)

    from PySide6.QtGui import QGuiApplication

    import picasapy.app.application as app_module
    from app.qml_functional.conftest import _build_qml_app

    app_module.allitsd_be_a_stilust()
    alkalmazas = QGuiApplication.instance() or QGuiApplication(["megnyitas-kep"])
    app_module._install_ui_font(alkalmazas)
    from picasapy.app.application_services import _install_translator

    if _install_translator(alkalmazas, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")
    from picasapy.fileops import open_with

    def tilos(*_args, **_kwargs):
        raise RuntimeError("a képernyőkép nem indíthat programot")

    def hibas_inditas(*_args, **_kwargs):
        raise FileNotFoundError("a képernyőkép nem indíthat programot")

    open_with._popen = hibas_inditas if allapot == "hiba" else tilos
    kiterjesztes = "tga" if allapot == "ures" else "jpg"
    epito = _build_qml_app(
        alkalmazas,
        munka,
        kepeket_keszit=keptar_keszit(kiterjesztes),
        belyegkep_meret=256,
        valodi_belyegkep=True,
    )
    ablak, vezerlo, _motor = next(epito)
    try:
        vezerlo.setUITransitionsEnabled(False)
        ablak.resize(SZELES, MAGAS)
        ablak.show()
        var_allando_kepre(alkalmazas, ablak)
        menu_panel = None
        if allapot == "almenu":
            almenu = almenu_nyit(alkalmazas, ablak)
            panel = almenu.property("background")
            menu_panel = keresd(ablak, "photoContextMenu").property("background")
        elif allapot == "hiba":
            valaszto_nyit(alkalmazas, ablak)
            gomb = keresd(ablak, "openWithOpenButton")
            mutass(alkalmazas, ablak, gomb, kattint=True)
            # a kattintás után a választó bezárul és a hibaablak lustán épül fel: egy másodpercig
            # csak az eseményeket pörgeti, mert a keresés közbeni bejárás ezt az átmenetet elrontja
            for _ in range(20):
                alkalmazas.processEvents()
                time.sleep(0.05)
            parbeszed = varj(alkalmazas, lambda: keresd(ablak, "fileOpsErrorDialog"), "hibaablak")
            varj(alkalmazas, lambda: parbeszed.property("opened"), "a hibaablak megnyílása")
            panel = parbeszed.property("background")
        else:
            parbeszed = valaszto_nyit(alkalmazas, ablak)
            panel = parbeszed.property("background")
        kep = var_allando_kepre(alkalmazas, ablak)
        kep.save(str(kimenet / f"picasapy-{allapot}.png"))
        panel_ablak = panel.window()
        panel_kep = var_allando_kepre(alkalmazas, panel_ablak)
        x, y, szelesseg, magassag = teglalap(panel)
        panel_kep.copy(x, y, szelesseg, magassag).save(
            str(kimenet / f"picasapy-{allapot}-panel.png")
        )
        hely = panel_ablak.position() - ablak.position()
        print(
            f"{allapot}: ablak {kep.width()}x{kep.height()}, panel {x},{y} {szelesseg}x{magassag}"
            f" a saját ablakában; az ablak helye {hely.x()},{hely.y()},"
            f" mérete {panel_ablak.width()}x{panel_ablak.height()}"
        )
        if menu_panel is not None:
            # a gyökérmenü külön popup-ablak: az almenüvel együtt, a mérés két kivágásaként mentjük
            menu_ablak = menu_panel.window()
            menu_kep = var_allando_kepre(alkalmazas, menu_ablak)
            mx, my, mszelesseg, mmagassag = teglalap(menu_panel)
            menu_kep.copy(mx, my, mszelesseg, mmagassag).save(
                str(kimenet / f"picasapy-{allapot}-menu.png")
            )
            mhely = menu_ablak.position() - ablak.position()
            print(
                f"{allapot}-menu: panel {mx},{my} {mszelesseg}x{mmagassag} a saját ablakában;"
                f" az ablak helye {mhely.x()},{mhely.y()},"
                f" mérete {menu_ablak.width()}x{menu_ablak.height()}"
            )
        if allapot == "hiba":
            ok = tetel_feliratra(alkalmazas, ablak, "OK")
            print(f"  fileOpsErrorDialog háttere: {teglalap(panel)}; OK gomb: {teglalap(ok)}")
        if allapot not in ("almenu", "hiba"):
            for nev in (
                "openWithAppList",
                "openWithEmptyLabel",
                "openWithAppItem",
                "openWithCancelButton",
                "openWithOpenButton",
            ):
                elem = keresd(ablak, nev)
                if elem is not None:
                    print(f"  {nev}: {teglalap(elem)} latszik={elem.isVisible()}")
    finally:
        epito.close()


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4) or sys.argv[1] not in ALLAPOTOK:
        raise SystemExit(__doc__)
    kimenet = (
        Path(sys.argv[3]).resolve()
        if len(sys.argv) == 4
        else Path(__file__).resolve().parents[1] / "referencia" / "picasapy-megnyitas-ezzel"
    )
    main(sys.argv[1], Path(sys.argv[2]).resolve(), kimenet)
