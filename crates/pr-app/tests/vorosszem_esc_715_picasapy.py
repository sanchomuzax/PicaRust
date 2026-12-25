#!/usr/bin/env python3
"""A #715 mérése: mit zár be az első Esc nyitott Vörösszemnél a futó PicasaPy-ban.

Offscreen, valódi billentyű- és egéreseményekkel (QTest). Minden esetben új
nézőt nyit, a Vörösszem gombra kattint, majd egyetlen Esc-et küld, és feljegyzi,
hogy a néző vagy az eszköz záródott-e be. Az esetek:

  betoltott     a kép betöltése befejeződött;
  kijelolessel  betöltött képen kézzel húzott, még nem alkalmazott kijelöléssel;
  lapozaskor    a jobbra nyíl után azonnal (a kép a gyorstárból már Ready lehet);
  olvashatatlan az eszköz nyitva marad egy hibás fájlra lapozva (szintén lehet Ready);
  video         videóra lapozva (ha a lejátszó itt nem tölthető be, kimarad).

Futtatás (a repó gyökeréből):

  QT_QPA_PLATFORM=offscreen <venv>/bin/python -B \\
      crates/pr-app/tests/vorosszem_esc_715_picasapy.py \\
      --picasapy <PicasaPy-forrás> --munka .meres/esc715 \\
      --kimenet crates/pr-app/referencia/picasapy-vorosszem-esc-715
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True

SZELES, MAGAS = 1000, 680
FOTOK = ("a.jpg", "b.jpg", "c.jpg", "d.mp4")


def varj(app, leiras: str, feltetel, ido: float = 30.0) -> None:
    hatarido = time.monotonic() + ido
    while time.monotonic() < hatarido:
        app.processEvents()
        if feltetel():
            return
        time.sleep(0.01)
    raise RuntimeError(f"időtúllépés: {leiras}")


def porgess(app, ido: float) -> None:
    hatarido = time.monotonic() + ido
    while time.monotonic() < hatarido:
        app.processEvents()
        time.sleep(0.01)


def keptar_keszit(keptar: Path) -> None:
    """Három nagy (lassan dekódolódó) kép és egy valódi, egy másodperces videó."""
    from PIL import Image

    keptar.mkdir(parents=True)
    for index, nev in enumerate(FOTOK[:3]):
        kep = Image.effect_noise((5000, 3500), 40 + index * 10).convert("RGB")
        kep.save(keptar / nev, "JPEG", quality=92)
    video_keszit(keptar / FOTOK[3])
    for index, nev in enumerate(FOTOK):
        ido = 1_700_000_000 + index * 3600
        os.utime(keptar / nev, (ido, ido))


def video_keszit(cel: Path) -> None:
    """Valódi, lejátszható videó ffmpeg-gel (a gépen elérhető)."""
    subprocess.run(
        [
            "ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i",
            "testsrc=size=320x240:rate=10:duration=1", "-pix_fmt", "yuv420p",
            "-c:v", "mpeg4", str(cel),
        ],
        check=True,
        timeout=60,
    )


def program_indul(picasapy: Path, munka: Path):
    """A PicasaPy főablaka a saját indulási lépéseivel, elszigetelt HOME-mal."""
    for kulcs, konyvtar in (
        ("HOME", "home"),
        ("XDG_CONFIG_HOME", "xdg_config"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
    ):
        os.environ[kulcs] = str(munka / konyvtar)
        Path(os.environ[kulcs]).mkdir(parents=True, exist_ok=True)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    sys.path.insert(0, str(picasapy / "src"))

    keptar = munka / "keptar"
    keptar_keszit(keptar)
    beallitas_mappa = munka / "xdg_config" / "picasapy"
    beallitas_mappa.mkdir(parents=True, exist_ok=True)
    (beallitas_mappa / "WatchedFolders.txt").write_text(f"{keptar}\n", encoding="utf-8")

    from PySide6.QtCore import QSettings, Qt
    from PySide6.QtGui import QGuiApplication
    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")
    beallitas = QSettings("PicasaPy", "PicasaPy")
    beallitas.setValue("general/language", "hu")
    beallitas.setValue("general/language_asked", True)
    beallitas.setValue("view/paneSort", "name")
    beallitas.setValue("view/folderTreeView", False)
    beallitas.sync()

    argv = ["picasapy", str(keptar)]
    elso = _startup_step_read_arguments(argv, None)
    idovonal, argv = _indulasi_idovonal(elso.argv)
    inditas = parse_launch_arguments(argv)
    allapot = app_mod._startup_step_prepare_state(elso, argv, idovonal, inditas, argv)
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
    ablak.resize(SZELES, MAGAS)
    ablak.show()
    with open_index(allapot.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)
    kesz = [False]
    allapot.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    allapot.controller.start()
    varj(qt_app, "szinkron", lambda: kesz[0])
    porgess(qt_app, 0.5)
    if allapot.controller.photos.rowCount() == 0:
        allapot.controller._reload()
        porgess(qt_app, 0.5)
    varj(
        qt_app,
        "a képek megjelennek",
        lambda: allapot.controller.photos.rowCount() >= 3,
    )
    return qt_app, ablak, allapot, keptar


def elem(ablak, nev: str):
    from PySide6.QtCore import QObject
    from PySide6.QtQuick import QQuickItem
    from shiboken6 import getCppPointer

    sor = [ablak, ablak.contentItem()]
    latottak = set()
    while sor:
        jelolt = sor.pop(0)
        if not isinstance(jelolt, QObject):
            continue
        kulcs = getCppPointer(jelolt)[0]
        if kulcs in latottak:
            continue
        latottak.add(kulcs)
        if jelolt.objectName() == nev:
            return jelolt
        sor.extend(jelolt.children())
        if isinstance(jelolt, QQuickItem):
            sor.extend(jelolt.childItems())
    return None


def kattint(ablak, app, nev: str) -> None:
    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtTest import QTest

    cel = elem(ablak, nev)
    if cel is None or not cel.isVisible() or cel.width() <= 0:
        raise RuntimeError(f"nem látható elem: {nev}")
    pont = cel.mapToScene(QPointF(cel.width() / 2, cel.height() / 2)).toPoint()
    # a sima mouseClick offscreen elveszhet, ezért mozgatás, lenyomás és felengedés külön
    QTest.mouseMove(ablak, pont)
    porgess(app, 0.3)
    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    porgess(app, 0.1)
    QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    porgess(app, 0.3)


def huz(ablak, app, honnan: tuple[int, int], hova: tuple[int, int]) -> None:
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    eleje, vege = QPoint(*honnan), QPoint(*hova)
    QTest.mouseMove(ablak, eleje)
    porgess(app, 0.2)
    QTest.mousePress(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, eleje)
    for i in range(1, 9):
        x = round(honnan[0] + (hova[0] - honnan[0]) * i / 8)
        y = round(honnan[1] + (hova[1] - honnan[1]) * i / 8)
        QTest.mouseMove(ablak, QPoint(x, y))
        porgess(app, 0.03)
    QTest.mouseRelease(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, vege)
    porgess(app, 0.5)


def nezo_nyitas(app, ablak, index: int):
    """Valódi Enterrel nyitja a nézőt a megadott sorszámú képen."""
    from PySide6.QtCore import QMetaObject, Qt
    from PySide6.QtTest import QTest

    ablak.setProperty("selectedIndexes", [index])
    ablak.setProperty("selectedIndex", index)
    racs = elem(ablak, "photoGrid")
    varj(app, "photoGrid látható", lambda: racs.isVisible())
    QMetaObject.invokeMethod(racs, "forceActiveFocus")
    app.processEvents()
    QTest.keyClick(ablak, Qt.Key.Key_Return)
    varj(
        app,
        "a néző nyílik",
        lambda: ablak.property("viewerOpen") is True and elem(ablak, "photoViewer") is not None,
    )
    nezo = elem(ablak, "photoViewer")
    varj(app, "a kért kép", lambda: nezo.property("currentIndex") == index)
    return nezo


def kep_allapot(ablak) -> str:
    """A néző képének betöltöttsége: a PicasaPy saját Image-állapota."""
    from PySide6.QtQml import QQmlExpression, qmlContext

    kep = elem(ablak, "viewerImage")
    if kep is None:
        return "ismeretlen"
    kifejezes = QQmlExpression(qmlContext(kep), kep, "Number(status)")
    ertek = kifejezes.evaluate()[0]
    if kifejezes.hasError():
        raise RuntimeError(kifejezes.error().toString())
    return {0: "Null", 1: "Ready", 2: "Loading", 3: "Error"}.get(int(ertek), str(ertek))


def vorosszem_nyit(app, ablak, nezo) -> None:
    panel = elem(ablak, "viewerEditorPanel")
    varj(app, "a szerkesztőpanel kész", lambda: panel is not None and panel.isVisible())
    porgess(app, 0.5)
    # a néző nyitása utáni első kattintás offscreen olykor elvész: legfeljebb háromszor
    for _ in range(3):
        kattint(ablak, app, "editToolRedeye")
        porgess(app, 1.0)
        if panel.property("redeyeActive") is True:
            return
    raise RuntimeError("a Vörösszem eszköz nem nyílt meg kattintásra")


def hibas_fajl_ablak_bezarasa(app, ablak) -> None:
    """A PicasaPy hibás fájlokra felugró kérdése a fókuszt elveszi: "Ne rejtse el"."""
    gomb = elem(ablak, "brokenPhotoNoButton")
    if gomb is not None and gomb.isVisible():
        kattint(ablak, app, "brokenPhotoNoButton")
        porgess(app, 1.0)


def bezar(app, ablak) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    for _ in range(3):
        if ablak.property("viewerOpen") is False:
            return
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        porgess(app, 0.5)
    if ablak.property("viewerOpen") is not False:
        kattint(ablak, app, "viewerBackButton")
        porgess(app, 0.5)


def esc_es_jegyzes(app, ablak, nev: str, kep: str) -> str:
    """Egy valódi Esc, majd a következmény."""
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    panel = elem(ablak, "viewerEditorPanel")
    nezo = elem(ablak, "photoViewer")
    sorszam = nezo.property("currentIndex") if nezo is not None else -1
    reteg = elem(ablak, "redeyeOverlay")
    reteg_latszik = reteg is not None and reteg.isVisible() and reteg.width() > 0
    panel_latszik = panel.isVisible()
    fokusz_elem = ablak.activeFocusItem()
    fokusz = (fokusz_elem.objectName() or type(fokusz_elem).__name__) if fokusz_elem else "-"
    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    porgess(app, 1.0)
    nezo_nyitva = ablak.property("viewerOpen") is True
    eszkoz_nyitva = panel.property("redeyeActive") is True
    return (
        f"eset={nev} kep_allapot={kep} fotok_sorszam={sorszam} fokusz={fokusz} "
        f"panel_latszik={int(panel_latszik)} reteg_latszik={int(reteg_latszik)} "
        f"elso_esc_utan: nezo_nyitva={int(nezo_nyitva)} vorosszem_aktiv={int(eszkoz_nyitva)}"
    )


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    app, ablak, allapot, keptar = program_indul(picasapy, munka)
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    sorok: list[str] = []

    # 1. betöltött kép
    nezo = nezo_nyitas(app, ablak, 0)
    porgess(app, 3.0)
    vorosszem_nyit(app, ablak, nezo)
    porgess(app, 3.0)
    sorok.append(esc_es_jegyzes(app, ablak, "betoltott", kep_allapot(ablak)))
    bezar(app, ablak)
    porgess(app, 1.0)

    # 1/b. kézzel húzott, nem alkalmazott kijelöléssel
    nezo = nezo_nyitas(app, ablak, 0)
    porgess(app, 2.0)
    vorosszem_nyit(app, ablak, nezo)
    porgess(app, 2.0)
    huz(ablak, app, (520, 200), (620, 300))
    porgess(app, 1.0)
    vezerlo = allapot.edit_controller
    db = vezerlo.redeyeRegionCount
    sorok.append(esc_es_jegyzes(app, ablak, "kijelolessel", kep_allapot(ablak)) + f" regiok_elotte={db}")
    ini = keptar / ".picasa.ini"
    mentve = ini.exists() and "redeye=" in ini.read_text(encoding="utf-8", errors="replace")
    sorok.append(f"eset=kijelolessel_ini redeye_bejegyzes={int(mentve)}")
    bezar(app, ablak)
    porgess(app, 1.0)

    # 2. lapozás után azonnal (betöltés közben)
    nezo = nezo_nyitas(app, ablak, 0)
    porgess(app, 2.0)
    vorosszem_nyit(app, ablak, nezo)
    porgess(app, 2.0)
    QTest.keyClick(ablak, Qt.Key.Key_Right)
    # nincs eseményfeldolgozás: az Esc a kép betöltése előtt érkezik
    sorok.append(esc_es_jegyzes(app, ablak, "lapozaskor", kep_allapot(ablak)))
    bezar(app, ablak)
    porgess(app, 3.0)

    # 3. olvashatatlan kép (a lapozás előtt elrontva)
    nezo = nezo_nyitas(app, ablak, 0)
    porgess(app, 2.0)
    vorosszem_nyit(app, ablak, nezo)
    porgess(app, 1.0)
    (keptar / "b.jpg").write_bytes(b"nem dekodolhato kep")
    QTest.keyClick(ablak, Qt.Key.Key_Right)
    porgess(app, 3.0)
    hibas_fajl_ablak_bezarasa(app, ablak)
    sorok.append(esc_es_jegyzes(app, ablak, "olvashatatlan", kep_allapot(ablak)))
    bezar(app, ablak)
    porgess(app, 2.0)

    # 4. videó
    sorszam_video = allapot.controller.photos.rowCount() - 1
    nezo = nezo_nyitas(app, ablak, 2)
    porgess(app, 3.0)
    vorosszem_nyit(app, ablak, nezo)
    porgess(app, 1.0)
    QTest.keyClick(ablak, Qt.Key.Key_Right)
    porgess(app, 3.0)
    if nezo.property("currentIndex") == sorszam_video and nezo.property("isCurrentVideo"):
        sorok.append(esc_es_jegyzes(app, ablak, "video", "video"))
    else:
        sorok.append(
            "eset=video kihagyva: a videó itt nem nyílt meg "
            f"(sorszam={nezo.property('currentIndex')}, video={nezo.property('isCurrentVideo')})"
        )

    szoveg = "\n".join(sorok) + "\n"
    (kimenet / "meres.txt").write_text(szoveg, encoding="utf-8")
    print(szoveg, end="")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    meres(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    raise SystemExit(main())
