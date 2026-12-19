"""A #389 képrács és bélyegfelirat-módok PicasaPy-oldali offscreen képkészítője.

Közös próbaképtárat készít, felépíti rajta a futó PicasaPy főablakát kijelző
nélkül (`1000x680`, magyar felülettel, `paneSort=name`, lapos mappanézet), és az
öt bélyegfelirat-módban (`none`, `filename`, `caption`, `tags`, `resolution`)
menti a képernyőképeket és a rács kivágásait.

Használat:

    PYTHONPATH=/ut/a/picasapy/src python3 crates/pr-app/tests/racs_kep_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/picasapy-racs

A közös képtár Rust-mintájának előállításához:

    PYTHONPATH=/ut/a/picasapy/src python3 crates/pr-app/tests/racs_kep_picasapy.py \
        --picasapy /ut/a/picasapy --rust-minta > crates/pr-app/tests/data/racs_keptar_mintak.rs
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import sys
import tempfile
import time
from pathlib import Path

SZELES, MAGAS = 1000, 680
MENUSOR_MAGAS = 29
RACS_X, RACS_Y, RACS_SZEL, RACS_MAG = 230, 51, 770, 565
RACS_TELJES_MAG = 605
ALAP_IDO = 1_700_000_000
MODOK = ("none", "filename", "caption", "tags", "resolution")

# (mappa, fajlnev, meret, szin, felirat, cimkek, exif_tajolas, mtime_eltolas)
KEPEK = (
    ("2024-nyar", "kep-0.jpg", (320, 240), (70, 110, 160), "Topart", ("csalad", "nyar"), 1, 0),
    ("2024-nyar", "kep-1.jpg", (320, 240), (170, 60, 50), "Naplemente", ("nyar",), 1, 60),
    ("2024-nyar", "kep-2.jpg", (240, 320), (60, 140, 90), "Erdo", ("termeszet", "fa"), 1, 120),
    ("2024-nyar", "kep-3.jpg", (320, 240), (190, 150, 40), "Virag", ("kert",), 6, 180),
    ("2024-nyar", "kep-4.jpg", (320, 240), (120, 90, 150), "Hegyek", ("tura", "2024"), 1, 240),
    ("2025-tel", "tel-0.jpg", (320, 240), (40, 150, 170), "Hoeses", ("tel",), 1, 1_000_000),
    ("2025-tel", "tel-1.jpg", (240, 320), (200, 100, 50), "Sieles", ("sport", "tel"), 1, 1_000_060),
)

# Az olvasatlan oldalsáv-méréshez használt kétmappás próbaképtár.
OLVASATLAN_KEPEK = (
    ("megse-mappa", "kep-0.jpg", (320, 240), (70, 110, 160), "Topart", ("csalad", "nyar"), 1, 0),
    ("masik-mappa", "kep-1.jpg", (320, 240), (40, 150, 170), "Hoeses", ("tel",), 1, 1_000_000),
)

# Ezek a mérési esetek nem kerülnek a képernyőképek képtárába. A rácsadatot
# külön, a képernyőképek után olvassuk ki a futó PicasaPy-modellből.
MERESI_KEPEK = (
    ("iptc_utf8.jpg", "Tópart"),
    ("ini_cp1250.jpg", "Tópart, ősz"),
    ("ini_latin1.jpg", "Tópart, ñar"),
)


def _picasapy_src(picasapy: Path) -> Path:
    src = picasapy / "src"
    if (src / "picasapy").is_dir():
        return src
    if (picasapy / "picasapy").is_dir():
        return picasapy
    raise FileNotFoundError(f"Nem talalhato a picasapy csomag itt: {picasapy}")


def keptar_keszit(
    gyoker: Path, picasapy: Path, kepek: tuple = KEPEK
) -> list[tuple[str, bytes, int]]:
    """Elokesziti a kozos mintakeptarat, es visszaadja a fajlok tartalmat."""
    src = str(_picasapy_src(picasapy))
    if src not in sys.path:
        sys.path.insert(0, src)
    from picasapy.metadata.iptc_writer import write_iptc_caption, write_iptc_keywords
    from PIL import Image

    eredmeny: list[tuple[str, bytes, int]] = []
    for mappa, nev, meret, szin, felirat, cimkek, tajolas, eltolas in kepek:
        cel_mappa = gyoker / mappa
        cel_mappa.mkdir(parents=True, exist_ok=True)
        ut = cel_mappa / nev
        exif = Image.Exif()
        exif[0x0112] = tajolas
        Image.new("RGB", meret, szin).save(ut, "JPEG", quality=92, exif=exif)
        write_iptc_caption(ut, felirat)
        write_iptc_keywords(ut, cimkek)
        ido = ALAP_IDO + eltolas
        os.utime(ut, (ido, ido))
        eredmeny.append((f"{mappa}/{nev}", ut.read_bytes(), ido))
    return eredmeny


def meresi_kepek_keszit(gyoker: Path, picasapy: Path) -> None:
    """Előkészíti az ékezetes IPTC- és ini-mérési eseteket."""
    src = str(_picasapy_src(picasapy))
    if src not in sys.path:
        sys.path.insert(0, src)
    from picasapy.metadata.iptc_writer import write_iptc_caption, write_iptc_keywords
    from PIL import Image

    for nev, _felirat in MERESI_KEPEK:
        Image.new("RGB", (320, 240), (80, 120, 160)).save(gyoker / nev, "JPEG", quality=90)
    if not write_iptc_caption(gyoker / MERESI_KEPEK[0][0], MERESI_KEPEK[0][1]):
        raise RuntimeError("az ékezetes IPTC-felirat nem írható a mérési JPEG-be")
    write_iptc_keywords(gyoker / MERESI_KEPEK[0][0], ("család", "nyár"))

    # A PicasaPy a CP1250 bájtokat a régi fájlok Latin-1 tartalék dekódolásával
    # jeleníti meg; a Rust mérésnek a tényleges modellelt eredményt kell követnie.
    cp1250_szakasz = (
        f"[{MERESI_KEPEK[1][0]}]\ncaption={MERESI_KEPEK[1][1]}\n".encode("cp1250")
    )
    latin1_szakasz = (
        f"[{MERESI_KEPEK[2][0]}]\ncaption={MERESI_KEPEK[2][1]}\n".encode("latin-1")
    )
    (gyoker / ".picasa.ini").write_bytes(cp1250_szakasz + latin1_szakasz)


def rust_minta_kiir(picasapy: Path) -> str:
    """A kozos keptar Rust-tombkent, hogy a Colabon ugyanazok a fajlok szulessenek."""
    with tempfile.TemporaryDirectory(prefix="racs-minta-") as tmp:
        elemek = keptar_keszit(Path(tmp), picasapy)
    sorok = [
        "// A racs_kep_picasapy.py altal generalt kozos mintakeptar (#389).",
        "pub struct MintaKep {",
        "    pub ut: &'static str,",
        "    pub mtime: u64,",
        "    pub hexa: &'static str,",
        "}",
        "",
        "pub const RACS_MINTA_KEPEK: &[MintaKep] = &[",
    ]
    for rel_ut, bajtok, ido in elemek:
        hexa = bajtok.hex()
        sorok.append(
            f'    MintaKep {{ ut: "{rel_ut}", mtime: {ido}, hexa: "{hexa}" }},'
        )
    sorok.append("];")
    return "\n".join(sorok) + "\n"


_ELTARTOTT: list = []


def _rejtett_fejlec_es_beallitas_kepei(qt_app, ablak, kimenet: Path) -> None:
    """A Rejtett mappák fejlécéről jobb kattintással nyitott menü és az első jelszóbeállítás képe."""
    from PySide6.QtCore import QMetaObject, QObject, QPoint, QPointF, Qt
    from PySide6.QtQuick import QQuickItem
    from PySide6.QtTest import QTest
    from shiboken6 import getCppPointer

    def keres_nev_szerint(gyoker, nev: str):
        sor = [gyoker]
        if hasattr(gyoker, "contentItem") and gyoker.contentItem() is not None:
            sor.append(gyoker.contentItem())
        lattak = set()
        while sor:
            elem = sor.pop(0)
            if not isinstance(elem, QObject):
                continue
            kulcs = getCppPointer(elem)[0]
            if kulcs in lattak:
                continue
            lattak.add(kulcs)
            if elem.objectName() == nev:
                return elem
            sor.extend(elem.children())
            if isinstance(elem, QQuickItem):
                sor.extend(elem.childItems())
        return None

    def varj_feltetelre(feltetel, hiba: str):
        hatarido = time.monotonic() + 10.0
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            ertek = feltetel()
            if ertek:
                return ertek
            time.sleep(0.02)
        raise RuntimeError(hiba)

    fejlec = varj_feltetelre(
        lambda: keres_nev_szerint(ablak, "hiddenCollectionHeader"),
        "a hiddenCollectionHeader nem található",
    )
    fejlec_sarok = fejlec.mapToScene(QPointF(0, 0))
    kattintas_hely = QPoint(
        round(fejlec_sarok.x()) + 60,
        round(fejlec_sarok.y()) + round(float(fejlec.property("height")) / 2),
    )
    QTest.mouseClick(
        ablak, Qt.MouseButton.RightButton, Qt.KeyboardModifier.NoModifier, kattintas_hely
    )
    menu = varj_feltetelre(
        lambda: next(
            (
                elem
                for elem in [keres_nev_szerint(ablak, "collectionContextMenu")]
                if elem is not None and elem.property("opened")
            ),
            None,
        ),
        "a collectionContextMenu nem nyílt meg",
    )
    panel = menu.property("background")
    panel_ablak = panel.window()
    _ELTARTOTT.extend([panel_ablak, menu, panel])
    menu_kep = _var_allando_kepre(qt_app, panel_ablak)
    panel_sarok = panel.mapToScene(QPointF(0, 0))
    px, py = int(panel_sarok.x()), int(panel_sarok.y())
    pw, ph = int(panel.property("width")), int(panel.property("height"))
    menu_kep.copy(px, py, pw, ph).save(str(kimenet / "picasapy-rejtett-helyimenu.png"))

    jelszo_tetel = varj_feltetelre(
        lambda: keres_nev_szerint(menu, "collectionMenuPassword"),
        "a collectionMenuPassword nem található",
    )
    tetel_global = jelszo_tetel.mapToGlobal(
        QPointF(
            float(jelszo_tetel.property("width")) / 2,
            float(jelszo_tetel.property("height")) / 2,
        )
    )
    tetel_helyi = panel_ablak.mapFromGlobal(tetel_global.toPoint())
    QTest.mouseMove(panel_ablak, tetel_helyi)
    qt_app.processEvents()
    QTest.mouseClick(
        panel_ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, tetel_helyi
    )
    parbeszed = varj_feltetelre(
        lambda: next(
            (
                elem
                for elem in [keres_nev_szerint(ablak, "collectionPasswordDialog")]
                if elem is not None and elem.property("opened")
            ),
            None,
        ),
        "a collectionPasswordDialog nem nyílt meg a helyi menüből",
    )
    beallitas_kep = _var_allando_kepre(qt_app, ablak)
    beallitas_kep.save(str(kimenet / "picasapy-jelszo-beallitas.png"))
    dx = round(float(parbeszed.property("x")))
    dy = round(float(parbeszed.property("y")))
    dw = round(float(parbeszed.property("width")))
    dh = round(float(parbeszed.property("height")))
    print(f"picasapy rejtett helyimenu: {pw}x{ph}, jelszo-beallitas: ({dx},{dy},{dw}x{dh})")
    QMetaObject.invokeMethod(parbeszed, "close", Qt.ConnectionType.DirectConnection)
    varj_feltetelre(
        lambda: not parbeszed.property("opened"), "a collectionPasswordDialog nem zárult be"
    )


def _var_allando_kepre(alkalmazas, ablak):
    hatarido = time.monotonic() + 20.0
    elozo, egyezes = None, 0
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        time.sleep(0.05)
        kep = ablak.grabWindow()
        egyezes = egyezes + 1 if elozo is not None and kep == elozo else 0
        elozo = kep
        if egyezes >= 6:
            return kep
    return ablak.grabWindow()


def _allapotsor_kivagas(ablak, kep, cel: Path) -> str:
    from PySide6.QtCore import QObject, QPointF

    sav = ablak.findChild(QObject, "trayInfoBar")
    if sav is None:
        raise RuntimeError("a trayInfoBar nem talalhato")
    sarok = sav.mapToScene(QPointF(0, 0))
    x, y = round(sarok.x()), round(sarok.y())
    szeles = min(round(sav.property("width")), kep.width() - x)
    magas = round(sav.property("height"))
    print(
        f"picasapy allapotsor: hely=({x},{y}), lathato={szeles}x{magas}, "
        f"elem={round(sav.property('width'))}x{magas}"
    )
    felirat = ablak.findChild(QObject, "trayInfoText")
    nyers_szoveg = str(felirat.property("nyersSzoveg")) if felirat is not None else ""
    if not nyers_szoveg.strip():
        raise RuntimeError(f"ures a PicasaPy allapotsorszovege: {cel.stem}")
    cel.with_suffix(".txt").write_text(nyers_szoveg, encoding="utf-8")
    print(f"picasapy allapotsor szoveg ({cel.stem}): {nyers_szoveg}")
    if not kep.copy(x, y, szeles, magas).save(str(cel)):
        raise RuntimeError(f"az allapotsor kep nem mentheto: {cel}")
    return nyers_szoveg


def _rust_szoveg(szoveg: str) -> str:
    """Rust-karakterlánc a mért cellaszövegek táblájához."""
    return (
        '"'
        + szoveg.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")
        + '"'
    )


def _cellafelirat_meres(photos) -> list[tuple[str, str, str, str]]:
    """A PicasaPy modelljének tényleges rács-szerepeit adja vissza."""
    meres = []
    for sor in range(photos.rowCount()):
        adat = photos.itemAt(sor)
        meres.append(
            (
                str(adat["name"]),
                str(adat["caption"]),
                str(adat["keywords"]),
                str(adat["resolution"]),
            )
        )
    if len(meres) != len(KEPEK) + len(MERESI_KEPEK):
        raise RuntimeError(
            f"a PicasaPy modell {len(meres)} képet adott, "
            f"várt: {len(KEPEK) + len(MERESI_KEPEK)}"
        )
    return meres


def _merest_kiir(
    meres: list[tuple[str, str, str, str]],
    kimenet: Path,
    rusztabla: Path | None,
    iptc_minta: bytes,
) -> None:
    """A mért cellafeliratokat és a megmért IPTC-mintafájlt írja ki."""
    json_ut = kimenet / "cellafeliratok.json"
    json_ut.write_text(
        json.dumps(
            [
                {"fajlnev": nev, "felirat": felirat, "cimkek": cimkek, "felbontas": felbontas}
                for nev, felirat, cimkek, felbontas in meres
            ],
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    if rusztabla is not None:
        rusztabla.parent.mkdir(parents=True, exist_ok=True)
        sorok = [
            "// A PicasaPy futtatásával mért cellafeliratok (#389, #398).",
            "pub const RACS_PICASAPY_FELIRATOK: &[(&str, &str, &str, &str)] = &[",
        ]
        sorok.extend(
            "    ("
            + ", ".join(_rust_szoveg(ertek) for ertek in sor)
            + "),"
            for sor in meres
        )
        sorok.append("];")
        sorok.append("")
        sorok.append("// A megmért IPTC UTF-8 mintafájl bájtjai: a Rust-próba ugyanezt olvassa.")
        sorok.append(
            f'pub const RACS_PICASAPY_IPTC_UTF8_MINTA_HEXA: &str = "{iptc_minta.hex()}";'
        )
        rusztabla.write_text("\n".join(sorok) + "\n", encoding="utf-8")


def kepeket_keszit(
    picasapy: Path,
    munka: Path,
    kimenet: Path,
    felirat_minta: Path | None = None,
    splitter_measure: bool = False,
    olvasatlan_mappa: bool = False,
    menusor_measure: bool = False,
    menusor_kijelolt: bool = False,
    gyoker_mappa_nevek: tuple[str, ...] | None = None,
    rejtett: bool = False,
    tovabbi_ini: dict[str, str] | None = None,
) -> None:
    src = str(_picasapy_src(picasapy))
    if src not in sys.path:
        sys.path.insert(0, src)
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)

    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    os.environ["HOME"] = str(munka / "home")
    os.environ["XDG_DATA_HOME"] = str(munka / "xdg_data")
    os.environ["XDG_CACHE_HOME"] = str(munka / "xdg_cache")
    os.environ["XDG_CONFIG_HOME"] = str(munka / "xdg_config")
    for kulcs in ("HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_CONFIG_HOME"):
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)

    keptar = munka / "keptar"
    kepek = OLVASATLAN_KEPEK if olvasatlan_mappa else KEPEK
    keptar_keszit(keptar, picasapy, kepek)
    if rejtett:
        (keptar / "2024-nyar" / ".picasa.ini").write_text(
            "[kep-0.jpg]\nhidden=yes\n", encoding="utf-8"
        )
        (keptar / "2025-tel" / ".picasa.ini").write_text(
            "[Picasa]\nP2category=Hidden Folders\n", encoding="utf-8"
        )
    for mappa_nev, ini_szoveg in (tovabbi_ini or {}).items():
        with (keptar / mappa_nev / ".picasa.ini").open("a", encoding="utf-8") as ini:
            ini.write(ini_szoveg)
    (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
    figyelt_mappak = (
        [keptar / nev for nev in gyoker_mappa_nevek]
        if gyoker_mappa_nevek is not None
        else [keptar]
    )
    for mappa in figyelt_mappak:
        if not mappa.is_dir():
            raise FileNotFoundError(f"A figyelt PicasaPy-mappa nem letezik: {mappa}")
    (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
        "".join(f"{mappa}\n" for mappa in figyelt_mappak), encoding="utf-8"
    )

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree
    from PySide6.QtCore import QObject, QPoint, QPointF, QSettings, Qt, QUrl
    from PySide6.QtGui import QColor, QGuiApplication
    from PySide6.QtQml import QQmlComponent

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar forditas nem toltheto be")

    settings = QSettings("PicasaPy", "PicasaPy")
    settings.setValue("general/language", "hu")
    settings.setValue("general/language_asked", True)
    settings.setValue("view/paneSort", "name")
    settings.setValue("view/folderTreeView", False)
    settings.setValue("view/thumbCaption", "none")
    if rejtett:
        settings.setValue("view/showHidden", True)
    settings.sync()

    argv = ["picasapy", str(keptar)]
    elso = _startup_step_read_arguments(argv, None)
    timeline, argv = _indulasi_idovonal(elso.argv)
    launch_arguments = parse_launch_arguments(argv)
    state = app_mod._startup_step_prepare_state(
        elso, argv, timeline, launch_arguments, argv
    )
    state.app = qt_app
    state.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(
        state, bootstrap_storage=lambda: app_mod._bootstrap_storage()
    )
    state.startup_status.finish()
    state.roots = tuple(str(mappa) for mappa in figyelt_mappak)
    app_mod._startup_step_prepare_index_and_main_controller(state)
    app_mod._startup_step_create_edit_and_file_controllers(state)
    app_mod._startup_step_create_library_controllers(state)
    app_mod._startup_step_create_qml_engine(state)
    app_mod._startup_step_register_qml_context(state)
    if app_mod._startup_step_load_qml(state) is not None:
        raise RuntimeError("a Main.qml betoltese sikertelen")

    ablak = state.engine.rootObjects()[0]
    ablak.resize(SZELES, MAGAS)
    ablak.show()

    with open_index(state.data_dir / "index.db") as conn:
        for mappa in figyelt_mappak:
            sync_tree(conn, mappa)
        if olvasatlan_mappa:
            conn.execute(
                "UPDATE folders SET unread = 1 WHERE path = ?",
                (str(keptar / "megse-mappa"),),
            )
            conn.commit()

    sync_kesz = [False]
    state.controller.syncFinished.connect(lambda: sync_kesz.__setitem__(0, True))
    state.controller.start()

    hatarido = time.monotonic() + 20.0
    while not sync_kesz[0] and time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.02)
    for _ in range(20):
        qt_app.processEvents()
        time.sleep(0.02)
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
        for _ in range(20):
            qt_app.processEvents()
            time.sleep(0.02)
    if olvasatlan_mappa:
        state.controller.selectFolder(str(keptar / "masik-mappa"))

    try:
        grid = ablak.findChild(QObject, "photoGrid")
        menubar = ablak.property("menuBar")
        menu_mag = int(menubar.property("height")) if menubar else MENUSOR_MAGAS
        if grid is None:
            raise RuntimeError("a photoGrid nem talalhato")
        grid_sarok = grid.mapToScene(QPointF(0, 0))
        gx, gy = int(grid_sarok.x()), int(grid_sarok.y())
        gw, gh = int(grid.property("width")), int(grid.property("height"))
        print(
            f"picasapy geometria: ablak={SZELES}x{MAGAS}, menubar_h={menu_mag}, "
            f"photoGrid=({gx},{gy},{gw}x{gh}), fotok={state.controller.photos.rowCount()}"
        )

        modok = ("resolution",) if rejtett else (("none",) if olvasatlan_mappa else MODOK)
        for mod in modok:
            state.controller.setThumbCaptionMode(mod)
            kep = _var_allando_kepre(qt_app, ablak)
            nev = "picasapy-rejtett-racs.png" if rejtett else f"picasapy-{mod}.png"
            kep.save(str(kimenet / nev))
            if rejtett:
                _rejtett_fejlec_es_beallitas_kepei(qt_app, ablak, kimenet)
                if not state.controller.setHiddenPassword("titok", False):
                    raise RuntimeError("a rejtett mappa jelszava nem állítható be")
                zaro_hatarido = time.monotonic() + 20.0
                while state.controller.photos.rowCount() != 4 and time.monotonic() < zaro_hatarido:
                    qt_app.processEvents()
                    time.sleep(0.02)
                if state.controller.photos.rowCount() != 4:
                    raise RuntimeError("a zárolt rejtett nézet nem frissült négy látható képre")
                from PySide6.QtQml import QQmlExpression, qmlContext

                kifejezes = QQmlExpression(
                    qmlContext(ablak),
                    ablak,
                    "collectionPasswordDialog.ensure().openForHiddenCollection()",
                )
                kifejezes.evaluate()
                if kifejezes.hasError():
                    raise RuntimeError(kifejezes.error().toString())
                kapu = _var_allando_kepre(qt_app, ablak)
                kapu.save(str(kimenet / "picasapy-jelszo-kapu.png"))
                break
            kep.copy(0, menu_mag, SZELES, MAGAS - menu_mag).save(
                str(kimenet / f"picasapy-{mod}-menualatt.png")
            )
            kep.copy(RACS_X, RACS_Y, RACS_SZEL, RACS_MAG).save(
                str(kimenet / f"picasapy-{mod}-racs.png")
            )
            kep.copy(RACS_X, RACS_Y, RACS_SZEL, RACS_TELJES_MAG).save(
                str(kimenet / f"picasapy-{mod}-racsteljes.png")
            )
            kep.copy(gx, gy, gw, gh).save(
                str(kimenet / f"picasapy-{mod}-racsbelso.png")
            )

        if menusor_measure:
            from PySide6.QtQml import QQmlExpression, qmlContext
            from PySide6.QtTest import QTest

            def invoke(obj, expression: str) -> None:
                eredmeny = QQmlExpression(qmlContext(obj), obj, expression)
                eredmeny.evaluate()
                if eredmeny.hasError():
                    raise RuntimeError(eredmeny.error().toString())

            menuk = [
                elem
                for elem in ablak.findChildren(QObject)
                if elem.property("title") is not None
            ]
            fajl_menu = next(
                (
                    elem
                    for elem in menuk
                    if str(elem.property("title")).replace("&", "") in ("Fájl", "File")
                ),
                None,
            )
            if fajl_menu is None:
                raise RuntimeError("a menuFile nem talalhato")
            invoke(fajl_menu, "open()")
            fajl_kep = _var_allando_kepre(qt_app, ablak)
            fajl_kep.save(str(kimenet / "picasapy-fajl-fomenu.png"))
            invoke(fajl_menu, "close()")

            if menusor_kijelolt:
                # ugyanaz a menü kijelölt képpel (#527): a Keresés a lemezen ekkor él
                ablak.setProperty("selectedIndexes", [0])
                ablak.setProperty("selectedIndex", 0)
                _var_allando_kepre(qt_app, ablak)
                invoke(fajl_menu, "open()")
                _var_allando_kepre(qt_app, ablak).save(
                    str(kimenet / "picasapy-fajl-fomenu-kijelolt.png")
                )
                invoke(fajl_menu, "close()")
                ablak.setProperty("selectedIndexes", [])
                ablak.setProperty("selectedIndex", -1)

            eszkoz_menu = next(
                (
                    elem
                    for elem in menuk
                    if str(elem.property("title")).replace("&", "") in ("Eszközök", "Tools")
                ),
                None,
            )
            if eszkoz_menu is None:
                raise RuntimeError("a menuTools nem talalhato")
            kiserleti_menu = next(
                (
                    elem
                    for elem in ablak.findChildren(QObject)
                    if elem.objectName() == "menuToolsExperimental"
                ),
                None,
            )
            kereses_menu = next(
                (
                    elem
                    for elem in menuk
                    if elem.property("title") in ("Search for...", "Keresés...")
                ),
                None,
            )
            piros_tetel = next(
                (
                    elem
                    for elem in ablak.findChildren(QObject)
                    if elem.objectName() == "menuToolsSearchRed"
                ),
                None,
            )
            if any(elem is None for elem in (eszkoz_menu, kiserleti_menu, kereses_menu, piros_tetel)):
                raise RuntimeError("az Eszkozok/Kiserleti/Kereses menu nem talalhato")
            def sorra_kattint(menu, szuro: str) -> None:
                """A menü azon tételére kattint valódi egéresemény(ek)kel, amelyre a szűrő igaz."""
                kifejezes = QQmlExpression(
                    qmlContext(menu),
                    menu,
                    "(function(){for(var i=0;i<count;i++){var it=itemAt(i);"
                    f"if({szuro}){{var p=it.mapToGlobal(Qt.point(it.width/2,it.height/2));"
                    "return [p.x,p.y]}}return null})()",
                )
                eredmeny = kifejezes.evaluate()
                if kifejezes.hasError():
                    raise RuntimeError(kifejezes.error().toString())
                eredmeny = eredmeny[0] if isinstance(eredmeny, tuple) else eredmeny
                pont = eredmeny.toVariant() if hasattr(eredmeny, "toVariant") else eredmeny
                if pont is None:
                    raise RuntimeError(f"a menütétel nem található: {szuro}")
                helyi = ablak.mapFromGlobal(QPoint(round(float(pont[0])), round(float(pont[1]))))
                QTest.mouseMove(ablak, helyi)
                _var_allando_kepre(qt_app, ablak)
                QTest.mouseClick(
                    ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, helyi
                )
                _var_allando_kepre(qt_app, ablak)

            # A programozott open() nem állít currentIndex-et. A felhasználó a nyitó sorra kattint:
            # így az almenü első sora kiemelt (currentIndex=0), és ez az egér elvitele után is marad.
            invoke(eszkoz_menu, "open()")
            sorra_kattint(
                eszkoz_menu,
                "it.subMenu && it.subMenu.objectName === 'menuToolsExperimental'",
            )
            sorra_kattint(
                kiserleti_menu,
                "it.subMenu && (it.subMenu.title === 'Keresés...'"
                " || it.subMenu.title === 'Search for...')",
            )
            QTest.mouseMove(ablak, QPoint(SZELES - 10, 660))
            keres_kep = _var_allando_kepre(qt_app, ablak)
            keres_kep.save(str(kimenet / "picasapy-kereses-almenu.png"))
            invoke(kereses_menu, "close()")
            invoke(kiserleti_menu, "close()")
            invoke(eszkoz_menu, "close()")

        if (
            gyoker_mappa_nevek is None
            and not splitter_measure
            and not olvasatlan_mappa
            and not rejtett
        ):
            state.controller.setThumbCaptionMode("none")
            ablak.setProperty("selectedIndexes", [0])
            ablak.setProperty("selectedIndex", 0)
            racs_kep = _var_allando_kepre(qt_app, ablak)
            _allapotsor_kivagas(ablak, racs_kep, kimenet / "picasapy-allapotsor-racs.png")
            ablak.setProperty("viewerOpen", True)
            hatarido = time.monotonic() + 5.0
            viewer = None
            while time.monotonic() < hatarido:
                qt_app.processEvents()
                viewer = ablak.findChild(QObject, "photoViewer")
                if viewer is not None:
                    break
                time.sleep(0.05)
            if viewer is None:
                raise RuntimeError("a photoViewer nem toltodott be")
            viewer.setProperty("currentIndex", 0)
            nezo_kep = _var_allando_kepre(qt_app, ablak)
            nezo_szoveg = _allapotsor_kivagas(
                ablak, nezo_kep, kimenet / "picasapy-allapotsor-nezo.png"
            )
            if not re.fullmatch(
                r"2024-nyar > kep-0\.jpg\s+.+?\s+\(7 / 1\)(?:\s+.+)?", nezo_szoveg
            ):
                raise RuntimeError(f"a PicasaPy nézőszöveg alakja nem mért képadatsor: {nezo_szoveg!r}")

            from PySide6.QtTest import QTest

            QTest.keyClick(ablak, Qt.Key.Key_Right)
            if int(viewer.property("currentIndex")) != 1:
                raise RuntimeError("a valódi jobbra billentyűesemény nem lapozott a nézőben")
            nezo_lapozott_kep = _var_allando_kepre(qt_app, ablak)
            _allapotsor_kivagas(
                ablak,
                nezo_lapozott_kep,
                kimenet / "picasapy-allapotsor-nezo-lapozott.png",
            )

        if gyoker_mappa_nevek is None and not olvasatlan_mappa and not rejtett:
            meresi_kepek_keszit(keptar, picasapy)
            with open_index(state.data_dir / "index.db") as conn:
                sync_tree(conn, keptar)
            state.controller._reload()
            meres_hatarido = time.monotonic() + 20.0
            while (
                state.controller.photos.rowCount() < len(KEPEK) + len(MERESI_KEPEK)
                and time.monotonic() < meres_hatarido
            ):
                qt_app.processEvents()
                time.sleep(0.02)
            _merest_kiir(
                _cellafelirat_meres(state.controller.photos),
                kimenet,
                felirat_minta,
                (keptar / MERESI_KEPEK[0][0]).read_bytes(),
            )

        if splitter_measure:
            from PySide6.QtTest import QTest

            fogantyu = ablak.findChild(QObject, "folderPaneHandle")
            hasab = ablak.findChild(QObject, "folderPane")
            if fogantyu is None or hasab is None:
                raise RuntimeError("a splitter vagy a folderPane nem talalhato")
            sarok = fogantyu.mapToScene(QPointF(0, 0))
            x, y = round(sarok.x()), round(sarok.y())
            szel = round(float(fogantyu.property("width")))
            magas = round(float(fogantyu.property("height")))
            fogasi_x = x + 3
            fogasi_y = y + magas // 2
            print(
                f"splitter geometria: x={x}, y={y}, szelesseg={szel}, magassag={magas}, "
                f"folderPaneWidth={hasab.property('width')}"
            )
            print(
                f"splitter fogasmeres: fogas=({fogasi_x},{fogasi_y}), cel=(420,{fogasi_y})"
            )
            (kimenet / "picasapy-splitter-geometria.txt").write_text(
                f"x={x}\ny={y}\nszelesseg={szel}\nmagassag={magas}\n",
                encoding="utf-8",
            )

            def splitter_kep(nev: str) -> None:
                kep = _var_allando_kepre(qt_app, ablak)
                kep.save(str(kimenet / f"picasapy-splitter-{nev}.png"))
                kep.copy(x, y, szel, magas).save(
                    str(kimenet / f"picasapy-splitter-{nev}-crop.png")
                )

            QTest.mouseMove(ablak, QPoint(10, MAGAS - 10))
            qt_app.processEvents()
            splitter_kep("idle")

            QTest.mouseMove(ablak, QPoint(x + szel // 2, fogasi_y))
            QTest.mousePress(ablak, Qt.MouseButton.LeftButton, pos=QPoint(fogasi_x, fogasi_y))
            qt_app.processEvents()
            splitter_kep("pressed")
            QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, pos=QPoint(fogasi_x, fogasi_y))
            qt_app.processEvents()

            # Az offscreen QML SplitView.hovered alapértéke hamis, ezért az
            # eredeti Qt.darker QML-kifejezést külön kiértékeljük, majd annak
            # színét a futó PicasaPy-fogantyún mérjük le.
            szin_meres = QQmlComponent(state.engine)
            szin_meres.setData(
                b'import QtQuick; QtObject { property color hoverColor: Qt.darker("#cdcdcd", 1.15) }',
                QUrl(),
            )
            szin_objektum = szin_meres.create()
            if szin_objektum is None:
                raise RuntimeError("a Qt.darker splitter-szin nem merheto: " + str(szin_meres.errors()))
            hover_szin = QColor(szin_objektum.property("hoverColor"))
            fogantyu.setProperty("color", hover_szin)
            qt_app.processEvents()
            splitter_kep("hover")
            print(f"picasapy splitter szin: nyugalmi=#cdcdcd hover={hover_szin.name()} nyomott=#989898")

            QTest.mousePress(ablak, Qt.MouseButton.LeftButton, pos=QPoint(fogasi_x, fogasi_y))
            QTest.mouseMove(ablak, QPoint(420, fogasi_y))
            qt_app.processEvents()
            print(f"splitter fogasmeres eredmeny: folderPaneWidth={hasab.property('width')}")
            QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, pos=QPoint(420, fogasi_y))
            qt_app.processEvents()
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", ".")),
        help="a PicasaPy forras vagy gyoker utvonala",
    )
    parser.add_argument("--rust-minta", action="store_true", help="Rust-mintatabla kiirasa")
    parser.add_argument("--ki-fajl", type=Path, help="kimeneti fajl a Rust-mintatablanak")
    parser.add_argument("--munka", type=Path, help="ideiglenes munkamappa")
    parser.add_argument("--kimenet", type=Path, help="kimeneti kepmappa")
    parser.add_argument(
        "--felirat-minta",
        type=Path,
        help="a PicasaPy által mért cellafeliratok Rust-teszttáblája",
    )
    parser.add_argument(
        "--splitter-measure",
        action="store_true",
        help="a splitter nyugalmi, hover, pressed kepet es az eltolt fogashuzast meri",
    )
    parser.add_argument(
        "--olvasatlan-mappa",
        action="store_true",
        help="olvasatlan mappa oldalsáv-referenciájának képe",
    )
    parser.add_argument(
        "--menusor-measure",
        action="store_true",
        help="a Fajl fomenu es a Kereses almenut is kepkent meri",
    )
    parser.add_argument(
        "--rejtett",
        action="store_true",
        help="a #461 rejtett kép- és jelszókapu-referenciáit készíti",
    )
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    if args.kimenet is None:
        if args.splitter_measure:
            keszlet = "picasapy-elvalaszto"
        elif args.menusor_measure:
            keszlet = "picasapy-menu460"
        elif args.rejtett:
            keszlet = "picasapy-rejtett"
        else:
            keszlet = "picasapy-racs"
        args.kimenet = Path(__file__).resolve().parents[1] / "referencia" / keszlet
    if args.rust_minta:
        szoveg = rust_minta_kiir(picasapy)
        if args.ki_fajl is not None:
            args.ki_fajl.parent.mkdir(parents=True, exist_ok=True)
            args.ki_fajl.write_text(szoveg, encoding="utf-8")
        else:
            sys.stdout.write(szoveg)
        return 0
    if args.munka is None or args.kimenet is None:
        parser.error("--munka es --kimenet szukseges, ha nincs --rust-minta")
    os.environ["TZ"] = "UTC"
    if hasattr(time, "tzset"):
        time.tzset()
    kepeket_keszit(
        picasapy,
        args.munka.resolve(),
        args.kimenet.resolve(),
        args.felirat_minta.resolve() if args.felirat_minta is not None else None,
        splitter_measure=args.splitter_measure,
        olvasatlan_mappa=args.olvasatlan_mappa,
        menusor_measure=args.menusor_measure,
        rejtett=args.rejtett,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
