#!/usr/bin/env python3
"""A #943 mércéje a futó PicasaPy-ból: bájtra egyező ini-minták és felületi képek.

A program a futó PicasaPy teljes ablakát építi fel kijelző nélkül, és a valódi
vezérlő `copyAllEffects`, `pasteAllEffects` és `undoPasteAllEffects` útján dolgozik.

Használat (a PicasaPy venv Pythonjával, `QT_QPA_PLATFORM=offscreen`)::

    PICASAPY_ROOT=... python crates/pr-app/tests/effektus_vagolap_943_picasapy.py ini \
        --munka .tmp/943-ini --ki-fajl crates/pr-app/tests/data/effektus_vagolap_943_mintak.rs
    PICASAPY_ROOT=... python crates/pr-app/tests/effektus_vagolap_943_picasapy.py kep \
        --munka .tmp/943-kep --kimenet crates/pr-app/referencia/picasapy-effektus-masolas
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

import racs_kep_picasapy as racs

CR = "\r\n"


def _ini(*szakaszok: tuple[str, tuple[str, ...]], veg: str = CR) -> bytes:
    """A szakaszok sorai egy `.picasa.ini` bájtsorozatává, a megadott sorvéggel."""
    sorok: list[str] = []
    for nev, kulcsok in szakaszok:
        sorok.append(f"[{nev}]")
        sorok.extend(kulcsok)
    return (veg.join(sorok) + veg).encode("utf-8")


def _forras(*kulcsok: str) -> tuple[str, tuple[str, ...]]:
    return ("forras.jpg", kulcsok)


def _cel(szam: int, *kulcsok: str) -> tuple[str, tuple[str, ...]]:
    return (f"cel-{szam}.jpg", kulcsok)


VAGAS = "crop=rect64(1111111122222222)"
ESETEK: tuple[tuple[str, bytes], ...] = (
    (
        "sima-effekt",
        _ini(_forras("filters=bw=1;sepia=1;"), _cel(1, "filters=sepia=1;", "star=yes")),
    ),
    (
        "vagas",
        _ini(
            _forras("filters=crop64=1,40004000c000c000;bw=1;", "crop=rect64(40004000c000c000)"),
            _cel(1, "caption=Őrség és tükör"),
            _cel(2, "filters=bw=1;", VAGAS),
        ),
    ),
    (
        "vagas-rovid-es-nagybetus",
        _ini(
            _forras("filters=crop64=1,40004000C000C000;crop64=1,8000ffffffff;"),
            _cel(1, "filters=enhance=1;"),
            veg="\n",
        ),
    ),
    (
        "teruleti-javitas",
        _ini(
            _forras("filters=retouch=1;redeye=1,rect64(3f84a1c04bd0b0e0);enhance=1;"),
            _cel(1, "filters=sepia=1;", VAGAS),
            _cel(2, "rotate=rotate(1)"),
        ),
    ),
    (
        "ismeretlen-szuro",
        _ini(
            ("Picasa", ("name=Nyár", "ismeretlen_mappakulcs=1")),
            _forras("filters=nincsilyen=1,0.500000,xyz;bw=1;"),
            _cel(1, "filters=finetune2=1,0.100000;", "ismeretlen_kulcs=ertek"),
            _cel(2, "keywords=egy,ketto"),
        ),
    ),
    (
        "vagas-nelkul",
        _ini(
            _forras("filters=finetune2=1,0.000000,0.000000,0.000000,0.000000,0.000000;"),
            _cel(1, "filters=crop64=1,1111111122222222;", VAGAS, "star=yes"),
            _cel(2, VAGAS),
        ),
    ),
    (
        "hibas-utolso-vagas",
        _ini(
            _forras("filters=crop64=1,40004000c000c000;crop64=1,zzzz;"),
            _cel(1, "filters=bw=1;", VAGAS),
        ),
    ),
    (
        "parameter-nelkuli-vagas",
        _ini(
            _forras("filters=crop64=1,40004000c000c000;crop64=1;"),
            _cel(1, VAGAS),
        ),
    ),
    (
        "regi-colorfix",
        _ini(_forras("filters=colorfix=1,ff8040,0.500000;"), _cel(1, "filters=sepia=1;")),
    ),
    (
        "ures-lanc",
        _ini(
            _forras("star=yes"),
            _cel(1, "filters=bw=1;", VAGAS, "star=yes"),
            _cel(2, "filters=sepia=1;"),
        ),
    ),
)
CELOK = ("cel-1.jpg", "cel-2.jpg")

# Kétmappás beillesztés, az egyik mappa írásvédett. A kijelölés sorrendje `ket-a`, `ket-b`,
# a PicasaPy ebben a sorrendben ír, és az első hibánál megáll.
KETMAPPAS_INI = {
    "ket-forras": _ini(_forras("filters=bw=1;crop64=1,40004000c000c000;")),
    "ket-a": _ini(_cel(1, "filters=sepia=1;", VAGAS)),
    "ket-b": _ini(_cel(2, "filters=sepia=1;")),
}
KETMAPPAS_VEDETT = ("ket-b", "ket-a")


def inditas(picasapy: Path, munka: Path, elokeszit=None):
    """A futó PicasaPy főablaka magyar felülettel.

    Az `elokeszit` a képtár mappáját kapja még az indulás előtt: ami ekkor
    készül, azt az induláskori beolvasás veszi fel.
    """
    src = str(racs._picasapy_src(picasapy))
    if src not in sys.path:
        sys.path.insert(0, src)
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    for kulcs, nev in (
        ("HOME", "home"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
        ("XDG_CONFIG_HOME", "xdg_config"),
    ):
        os.environ[kulcs] = str(munka / nev)
        (munka / nev).mkdir(parents=True, exist_ok=True)
    keptar = munka / "keptar"
    racs.keptar_keszit(keptar, picasapy)
    if elokeszit is not None:
        elokeszit(keptar)
    (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
    (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
        f"{keptar}\n", encoding="utf-8"
    )

    from PySide6.QtCore import QSettings, Qt
    from PySide6.QtGui import QGuiApplication

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")
    beallitas = QSettings("PicasaPy", "PicasaPy")
    for nev, ertek in (
        ("general/language", "hu"),
        ("general/language_asked", True),
        ("view/paneSort", "name"),
        ("view/folderTreeView", False),
        ("view/thumbCaption", "none"),
    ):
        beallitas.setValue(nev, ertek)
    beallitas.sync()

    elso = _startup_step_read_arguments(["picasapy", str(keptar)], None)
    idovonal, argv = _indulasi_idovonal(elso.argv)
    allapot = app_mod._startup_step_prepare_state(
        elso, argv, idovonal, parse_launch_arguments(argv), argv
    )
    allapot.app = qt_app
    allapot.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(
        allapot, bootstrap_storage=lambda: app_mod._bootstrap_storage()
    )
    allapot.startup_status.finish()
    allapot.roots = (str(keptar),)
    app_mod._startup_step_prepare_index_and_main_controller(allapot)
    app_mod._startup_step_create_edit_and_file_controllers(allapot)
    app_mod._startup_step_create_library_controllers(allapot)
    app_mod._startup_step_create_qml_engine(allapot)
    app_mod._startup_step_register_qml_context(allapot)
    if app_mod._startup_step_load_qml(allapot) is not None:
        raise RuntimeError("a Main.qml betöltése sikertelen")
    ablak = allapot.engine.rootObjects()[0]
    ablak.resize(racs.SZELES, racs.MAGAS)
    ablak.show()
    return qt_app, ablak, allapot, app_mod, keptar


def leallitas(allapot, app_mod) -> None:
    allapot.controller.shutdown()
    allapot.screen_capture_controller.shutdown()
    allapot.edit_controller.cancelPendingPreview()
    allapot.edit_controller.waitForBackgroundWorkers(2.0)
    app_mod._shutdown_application_qml(allapot, 0)


def porgetes(qt_app, db: int = 20) -> None:
    for _ in range(db):
        qt_app.processEvents()
        time.sleep(0.02)


def indulas(qt_app, allapot, keptar: Path, elvart_db: int) -> None:
    """Megvárja, amíg az induláskori beolvasás minden képet a rácsba tett."""
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree

    with open_index(allapot.data_dir / "index.db") as kapcsolat:
        sync_tree(kapcsolat, keptar)
    kesz = [False]
    allapot.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    allapot.controller.start()
    hatarido = time.monotonic() + 30.0
    while not kesz[0] and time.monotonic() < hatarido:
        porgetes(qt_app, 2)
    porgetes(qt_app, 40)
    allapot.controller._reload()
    hatarido = time.monotonic() + 30.0
    while allapot.controller.photos.rowCount() < elvart_db:
        if time.monotonic() > hatarido:
            raise RuntimeError(f"a képek nem töltődtek be: {allapot.controller.photos.rowCount()}")
        porgetes(qt_app, 2)


def sorszam(allapot, mappa: Path, nev: str) -> int:
    for index, foto in enumerate(allapot.controller.photos.photos):
        if foto.folder_path == str(mappa) and foto.name == nev:
            return index
    raise RuntimeError(f"nincs ilyen kép a rácsban: {mappa.name}/{nev}")


def bajt_literal(adat: bytes) -> str:
    """Rust bájtliterál, a nem nyomtatható és nem ASCII bájtok `\\xNN` alakban."""
    jelek = {0x0A: "\\n", 0x0D: "\\r", 0x22: '\\"', 0x5C: "\\\\"}
    return 'b"' + "".join(
        jelek.get(bajt) or (chr(bajt) if 0x20 <= bajt < 0x7F else f"\\x{bajt:02x}")
        for bajt in adat
    ) + '"'


def esetek_mappai(keptar: Path) -> None:
    from PIL import Image

    for eset, ini in ESETEK:
        mappa = keptar / f"eset-{eset}"
        mappa.mkdir()
        for nev in ("forras.jpg", *CELOK):
            Image.new("RGB", (320, 240), (90, 120, 150)).save(mappa / nev, "JPEG")
        (mappa / ".picasa.ini").write_bytes(ini)
    for nev, ini in KETMAPPAS_INI.items():
        mappa = keptar / nev
        mappa.mkdir()
        kep = {"ket-forras": "forras.jpg", "ket-a": CELOK[0], "ket-b": CELOK[1]}[nev]
        Image.new("RGB", (320, 240), (90, 120, 150)).save(mappa / kep, "JPEG")
        (mappa / ".picasa.ini").write_bytes(ini)


def ketmappas_meres(qt_app, allapot, keptar: Path) -> list[tuple[str, bytes, bytes]]:
    """Védett mappánként a két ini tartalma a sikertelen beillesztés után."""
    vezerlo = allapot.controller
    eredmenyek = []
    for vedett in KETMAPPAS_VEDETT:
        for nev, ini in KETMAPPAS_INI.items():
            (keptar / nev / ".picasa.ini").write_bytes(ini)
        vezerlo.copyAllEffects([sorszam(allapot, keptar / "ket-forras", "forras.jpg")])
        porgetes(qt_app, 5)
        os.chmod(keptar / vedett, 0o555)
        try:
            vezerlo.pasteAllEffects(
                [
                    sorszam(allapot, keptar / "ket-a", CELOK[0]),
                    sorszam(allapot, keptar / "ket-b", CELOK[1]),
                ]
            )
            porgetes(qt_app, 5)
        finally:
            os.chmod(keptar / vedett, 0o755)
        eredmenyek.append(
            (
                vedett,
                (keptar / "ket-a" / ".picasa.ini").read_bytes(),
                (keptar / "ket-b" / ".picasa.ini").read_bytes(),
            )
        )
    return eredmenyek


def ini_mintak(picasapy: Path, munka: Path, ki_fajl: Path) -> None:
    qt_app, _ablak, allapot, app_mod, keptar = inditas(picasapy, munka, esetek_mappai)
    try:
        indulas(qt_app, allapot, keptar, len(racs.KEPEK) + 3 * len(ESETEK) + 3)

        eredmenyek = []
        for eset, ini in ESETEK:
            mappa = keptar / f"eset-{eset}"
            ini_ut = mappa / ".picasa.ini"
            vezerlo = allapot.controller
            vezerlo.copyAllEffects([sorszam(allapot, mappa, "forras.jpg")])
            porgetes(qt_app, 5)
            elotte = ini_ut.read_bytes()
            vezerlo.pasteAllEffects([sorszam(allapot, mappa, nev) for nev in CELOK])
            porgetes(qt_app, 5)
            beillesztve = ini_ut.read_bytes()
            vezerlo.undoPasteAllEffects()
            porgetes(qt_app, 5)
            visszavonva = ini_ut.read_bytes()
            if elotte != ini:
                raise RuntimeError(f"{eset}: a beolvasás megváltoztatta a mintát")
            if beillesztve == elotte:
                raise RuntimeError(f"{eset}: a beillesztés nem írt semmit")
            eredmenyek.append((eset, elotte, beillesztve, visszavonva))
        ketmappas = ketmappas_meres(qt_app, allapot, keptar)
    finally:
        leallitas(allapot, app_mod)

    sorok = [
        "// A futtatott PicasaPy kimenete (`tests/effektus_vagolap_943_picasapy.py ini`).",
        "// Kézzel ne szerkeszd.",
        "",
        "struct PicasaPyEset {",
        "    nev: &'static str,",
        "    elotte: &'static [u8],",
        "    beillesztve: &'static [u8],",
        "    visszavonva: &'static [u8],",
        "}",
        "",
        "const PICASAPY_ESETEK: &[PicasaPyEset] = &[",
    ]
    for eset, elotte, beillesztve, visszavonva in eredmenyek:
        sorok += [
            "    PicasaPyEset {",
            f'        nev: "{eset}",',
            f"        elotte: {bajt_literal(elotte)},",
            f"        beillesztve: {bajt_literal(beillesztve)},",
            f"        visszavonva: {bajt_literal(visszavonva)},",
            "    },",
        ]
    sorok += [
        "];",
        "",
        "/// Kétmappás beillesztés írásvédett mappával: a két ini tartalma utána.",
        "#[cfg(unix)]",
        "struct PicasaPyKetmappas {",
        "    vedett: &'static str,",
        "    ket_a: &'static [u8],",
        "    ket_b: &'static [u8],",
        "}",
        "",
        "#[cfg(unix)]",
        "const KETMAPPAS_ELOTTE: [(&str, &[u8]); 3] = [",
    ]
    for nev, ini in KETMAPPAS_INI.items():
        sorok.append(f'    ("{nev}", {bajt_literal(ini)}),')
    sorok += [
        "];",
        "",
        "#[cfg(unix)]",
        "const PICASAPY_KETMAPPAS: &[PicasaPyKetmappas] = &[",
    ]
    for vedett, ket_a, ket_b in ketmappas:
        sorok += [
            "    PicasaPyKetmappas {",
            f'        vedett: "{vedett}",',
            f"        ket_a: {bajt_literal(ket_a)},",
            f"        ket_b: {bajt_literal(ket_b)},",
            "    },",
        ]
    sorok.append("];")
    ki_fajl.parent.mkdir(parents=True, exist_ok=True)
    ki_fajl.write_text("\n".join(sorok) + "\n", encoding="utf-8")
    for eset, elotte, beillesztve, _ in eredmenyek:
        print(f"== {eset}\n{elotte!r}\n-> {beillesztve!r}")
    for vedett, ket_a, ket_b in ketmappas:
        print(f"== védett: {vedett}\n   ket-a: {ket_a!r}\n   ket-b: {ket_b!r}")


MENUSOROK = ("menuEditUndoPasteAllEffects", "menuEditCopyEffects", "menuEditPasteEffects")


def keresd(ablak, nev: str):
    """Az ablak elemfájának `nev` nevű eleme (a Qt-gyerekek és a rajzolt gyerekek is)."""
    from PySide6.QtCore import QObject
    from PySide6.QtQuick import QQuickItem
    from shiboken6 import getCppPointer

    sor = [ablak, ablak.contentItem()]
    lattak: set[int] = set()
    while sor:
        elem = sor.pop(0)
        if not isinstance(elem, QObject) or getCppPointer(elem)[0] in lattak:
            continue
        lattak.add(getCppPointer(elem)[0])
        if elem.objectName() == nev:
            return elem
        sor.extend(elem.children())
        if isinstance(elem, QQuickItem):
            sor.extend(elem.childItems())
    raise RuntimeError(f"nincs ilyen elem: {nev}")


def teglalap(elem) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return round(sarok.x()), round(sarok.y()), round(elem.width()), round(elem.height())


def qml(obj, kifejezes: str) -> None:
    from PySide6.QtQml import QQmlExpression, qmlContext

    ertek = QQmlExpression(qmlContext(obj), obj, kifejezes)
    ertek.evaluate()
    if ertek.hasError():
        raise RuntimeError(ertek.error().toString())


def menu_kepe(qt_app, ablak, cel: Path) -> dict[str, tuple[int, int, int, int]]:
    """A nyitott Szerkesztés menü képe és a három tétel téglalapja."""
    from PySide6.QtCore import QObject

    menu = next(
        elem
        for elem in ablak.findChildren(QObject)
        if str(elem.property("title")).replace("&", "") == "Szerkesztés"
    )
    qml(menu, "open()")
    kep = racs._var_allando_kepre(qt_app, ablak)
    tetelek = {}
    for nev in MENUSOROK:
        tetel = keresd(ablak, nev)
        if tetel.window() != ablak:
            raise RuntimeError("a menü külön ablakban nyílt")
        tetelek[nev] = teglalap(tetel)
    kep.save(str(cel))
    qml(menu, "close()")
    racs._var_allando_kepre(qt_app, ablak)
    return tetelek


def kijelol(qt_app, ablak, sorok: list[int]) -> None:
    ablak.setProperty("selectedIndexes", sorok)
    ablak.setProperty("selectedIndex", sorok[0] if sorok else -1)
    racs._var_allando_kepre(qt_app, ablak)


def kepek_merese(picasapy: Path, munka: Path, kimenet: Path) -> None:
    qt_app, ablak, allapot, app_mod, keptar = inditas(picasapy, munka)
    kimenet.mkdir(parents=True, exist_ok=True)
    geometria: list[str] = []
    try:
        indulas(qt_app, allapot, keptar, len(racs.KEPEK))
        vezerlo = allapot.controller

        kijelol(qt_app, ablak, [])
        for nev, teg in menu_kepe(qt_app, ablak, kimenet / "picasapy-menu-szurke.png").items():
            geometria.append(f"{nev} {' '.join(map(str, teg))}")

        vezerlo.copyAllEffects([0])
        vezerlo.pasteAllEffects([1])
        porgetes(qt_app, 10)
        kijelol(qt_app, ablak, [0])
        menu_kepe(qt_app, ablak, kimenet / "picasapy-menu-elo.png")

        kijelol(qt_app, ablak, [0, 1])
        vezerlo.copyAllEffects([0, 1])
        parbeszed = keresd(ablak, "copyAllEffectsInfoDialog")
        hatarido = time.monotonic() + 10.0
        while not parbeszed.property("opened"):
            if time.monotonic() > hatarido:
                raise RuntimeError("a tájékoztató ablak nem nyílt meg")
            porgetes(qt_app, 2)
        kep = racs._var_allando_kepre(qt_app, ablak)
        x, y, szelesseg, magassag = teglalap(parbeszed.property("background"))
        kep.copy(x, y, szelesseg, magassag).save(str(kimenet / "picasapy-info-ablak.png"))
        geometria.append(f"info-ablak {x} {y} {szelesseg} {magassag}")
    finally:
        leallitas(allapot, app_mod)
    (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    print("\n".join(geometria))


def zaras(picasapy: Path, munka: Path) -> None:
    """Mire záródik a tájékoztató ablak: valódi billentyűk és kattintások egyenként."""
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    qt_app, ablak, allapot, app_mod, keptar = inditas(picasapy, munka)
    try:
        indulas(qt_app, allapot, keptar, len(racs.KEPEK))
        kijelol(qt_app, ablak, [0, 1])
        parbeszed = keresd(ablak, "copyAllEffectsInfoDialog")
        ablak.requestActivate()
        porgetes(qt_app, 10)

        def allapotra_var(nyitva: bool) -> bool:
            hatarido = time.monotonic() + 2.0
            while parbeszed.property("opened") != nyitva and time.monotonic() < hatarido:
                porgetes(qt_app, 2)
            return parbeszed.property("opened") == nyitva

        x, y, szelesseg, magassag = 0, 0, 0, 0
        gomb = Qt.MouseButton.LeftButton
        muveletek = (
            ("Escape", lambda: QTest.keyClick(ablak, Qt.Key.Key_Escape)),
            ("Return", lambda: QTest.keyClick(ablak, Qt.Key.Key_Return)),
            ("Enter", lambda: QTest.keyClick(ablak, Qt.Key.Key_Enter)),
            ("Space", lambda: QTest.keyClick(ablak, Qt.Key.Key_Space)),
            ("lenyomás mellette", lambda: QTest.mousePress(ablak, gomb, pos=QPoint(20, 400))),
            ("felengedés mellette", lambda: QTest.mouseRelease(ablak, gomb, pos=QPoint(20, 400))),
            ("jobb gomb mellette", lambda: QTest.mouseClick(
                ablak, Qt.MouseButton.RightButton, pos=QPoint(20, 400))),
            ("kattintás a szövegre", lambda: QTest.mouseClick(
                ablak, gomb, pos=QPoint(x + szelesseg // 2, y + magassag // 2))),
        )
        for nev, muvelet in muveletek:
            if not parbeszed.property("opened"):
                allapot.controller.copyAllEffects([0, 1])
                if not allapotra_var(True):
                    raise RuntimeError("a tájékoztató ablak nem nyílt meg")
                porgetes(qt_app, 10)
            x, y, szelesseg, magassag = teglalap(parbeszed.property("background"))
            muvelet()
            print(f"ZARAS {nev}: {'bezárul' if allapotra_var(False) else 'nyitva marad'}")
            fokusz = ablak.activeFocusItem()
            print(f"  fókusz utána: {fokusz.objectName() if fokusz else None}")
    finally:
        leallitas(allapot, app_mod)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mit", choices=("ini", "kep", "zaras"))
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--ki-fajl", type=Path)
    parser.add_argument("--kimenet", type=Path)
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    if args.mit == "ini":
        if args.ki_fajl is None:
            parser.error("az ini módhoz --ki-fajl kell")
        ini_mintak(picasapy, args.munka.resolve(), args.ki_fajl.resolve())
    elif args.mit == "zaras":
        zaras(picasapy, args.munka.resolve())
    else:
        if args.kimenet is None:
            parser.error("a kep módhoz --kimenet kell")
        kepek_merese(picasapy, args.munka.resolve(), args.kimenet.resolve())


if __name__ == "__main__":
    main()
