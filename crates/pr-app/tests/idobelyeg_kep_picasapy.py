#!/usr/bin/env python3
"""A #912 PicasaPy-offscreen referenciái: AdjustTimestampDialog képei, geometriája és kimeneti fájljai.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        python3 -B crates/pr-app/tests/idobelyeg_kep_picasapy.py \\
        --picasapy ~/.local/share/picarust-merce/picasapy \\
        --munka .tmp/picasapy-idobelyeg \\
        --kimenet crates/pr-app/referencia/picasapy-idobelyeg
"""

from __future__ import annotations

import argparse
import os
import shutil
import sqlite3
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True


def _pump(app, db: int = 20) -> None:
    for _ in range(db):
        app.processEvents()
        time.sleep(0.01)


def _eval(obj, expr: str):
    from PySide6.QtQml import QQmlExpression, qmlContext

    kif = QQmlExpression(qmlContext(obj), obj, expr)
    ertek = kif.evaluate()
    if kif.hasError():
        raise RuntimeError(kif.error().toString())
    return ertek[0] if isinstance(ertek, tuple) else ertek


def _iptc_minta(felirat: str, kulcsszavak: tuple[str, ...]) -> bytes:
    mezok = [b"\x1c\x01\x5a\x00\x03\x1b%G"]
    adat = felirat.encode("utf-8")
    mezok.append(b"\x1c\x02\x78" + len(adat).to_bytes(2, "big") + adat)
    for k in kulcsszavak:
        b = k.encode("utf-8")
        mezok.append(b"\x1c\x02\x19" + len(b).to_bytes(2, "big") + b)
    iptc = b"".join(mezok)
    eroforras = (
        b"8BIM\x04\x04\x00\x00"
        + len(iptc).to_bytes(4, "big")
        + iptc
        + (b"\x00" if len(iptc) % 2 else b"")
    )
    torzs = b"Photoshop 3.0\x00" + eroforras
    return b"\xff\xed" + (len(torzs) + 2).to_bytes(2, "big") + torzs


def _xmp_minta(iso: str) -> bytes:
    test = (
        '<?xpacket begin="\ufeff" id="W5M0MpCehiHzreSzNTczkc9d"?>\n'
        '<x:xmpmeta xmlns:x="adobe:ns:meta/">\n'
        ' <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">\n'
        '  <rdf:Description rdf:about=""\n'
        '    xmlns:exif="http://ns.adobe.com/exif/1.0/"\n'
        '    xmlns:dc="http://purl.org/dc/elements/1.1/"\n'
        f'    exif:DateTimeOriginal="{iso}">\n'
        "   <dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">Megmarado leiras</rdf:li></rdf:Alt></dc:description>\n"
        "  </rdf:Description>\n"
        " </rdf:RDF>\n"
        '</x:xmpmeta>\n<?xpacket end="w"?>'
    ).encode("utf-8")
    torzs = b"http://ns.adobe.com/xap/1.0/\x00" + test
    return b"\xff\xe1" + (len(torzs) + 2).to_bytes(2, "big") + torzs


def _bemenet_jpeg_keszit(
    forras: Path, cel: Path, exif_ido: str, xmp_iptc: bool, mtime_ns: int
) -> None:
    import piexif
    from picasapy.app.timestamp_controller import _jpeg_segments

    shutil.copy2(forras, cel)
    exif_szotar = piexif.load(str(cel))
    exif_szotar["Exif"][piexif.ExifIFD.DateTimeOriginal] = exif_ido.encode("ascii")
    piexif.insert(piexif.dump(exif_szotar), str(cel))
    if xmp_iptc:
        szegmensek, farok = _jpeg_segments(cel.read_bytes())
        szegmensek = [
            (m, s)
            for (m, s) in szegmensek
            if not (m == 0xE1 and s[4:].startswith(b"http://ns.adobe.com/xap/1.0/\x00"))
            and m != 0xED
        ]
        szegmensek.append((0xE1, _xmp_minta("2022-05-10T14:30:00+02:00")))
        szegmensek.append((0xED, _iptc_minta("Tengerpart", ("nyar", "naplemente"))))
        cel.write_bytes(b"\xff\xd8" + b"".join(s for _, s in szegmensek) + farok)
    os.utime(cel, ns=(mtime_ns, mtime_ns))


def kornyezet(picasapy: Path, munka: Path) -> None:
    """Offscreen, elszigetelt HOME, budapesti időzóna, a mért PicasaPy a sys.path elején."""
    sys.path.insert(0, str(picasapy / "src"))
    for k, v in (
        ("QT_QPA_PLATFORM", "offscreen"),
        ("QT_QUICK_BACKEND", "software"),
        ("QML_DISABLE_DISK_CACHE", "1"),
        ("QT_QPA_PLATFORMTHEME", ""),
        ("TZ", "Europe/Budapest"),
    ):
        os.environ[k] = v
    time.tzset()

    for k, nev in (
        ("HOME", "home"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
        ("XDG_CONFIG_HOME", "xdg_config"),
    ):
        ut = munka / nev
        ut.mkdir(parents=True, exist_ok=True)
        os.environ[k] = str(ut)


def alkalmazas_indit(munka: Path, keptar: Path, mappa: Path):
    """A teljes PicasaPy a valódi indulási lépésekkel; visszaadja (qt_app, ablak, state)."""
    beallitas = munka / "xdg_config" / "picasapy"
    beallitas.mkdir(parents=True, exist_ok=True)
    (beallitas / "WatchedFolders.txt").write_text(f"{keptar}\n", encoding="utf-8")

    from picasapy.app import application as app_mod
    from picasapy.app.application_services import _indulasi_idovonal
    from picasapy.app.application_startup_state import _startup_step_read_arguments
    from picasapy.app.quick_view import parse_launch_arguments
    from picasapy.index import open_index
    from picasapy.index.sync import sync_tree
    from PySide6.QtCore import QLocale, QMetaObject, QObject, QPoint, QSettings, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtTest import QTest

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    QLocale.setDefault(QLocale("hu_HU"))
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication(["picasapy", str(keptar)])
    qt_app.setApplicationName("PicasaPy")
    qt_app.setOrganizationName("PicasaPy")
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("hu translator failed")

    settings = QSettings("PicasaPy", "PicasaPy")
    for kulcs, ertek in (
        ("general/language", "hu"),
        ("general/language_asked", True),
        ("view/paneSort", "name"),
        ("view/folderTreeView", False),
        ("view/thumbCaption", "none"),
    ):
        settings.setValue(kulcs, ertek)
    settings.sync()

    elso = _startup_step_read_arguments(["picasapy", str(keptar)], None)
    timeline, argv = _indulasi_idovonal(elso.argv)
    state = app_mod._startup_step_prepare_state(
        elso, argv, timeline, parse_launch_arguments(argv), argv
    )
    state.app = qt_app
    state.early_error_log = munka / "early.log"
    app_mod._startup_step_prepare_storage(
        state, bootstrap_storage=lambda: app_mod._bootstrap_storage()
    )
    state.startup_status.finish()
    state.roots = (str(keptar),)
    app_mod._startup_step_prepare_index_and_main_controller(state)
    app_mod._startup_step_create_edit_and_file_controllers(state)
    app_mod._startup_step_create_library_controllers(state)
    app_mod._startup_step_create_qml_engine(state)
    app_mod._startup_step_register_qml_context(state)
    if app_mod._startup_step_load_qml(state) is not None:
        raise RuntimeError("Main.qml failed")

    ablak = state.engine.rootObjects()[0]
    ablak.resize(1000, 680)
    ablak.show()

    with open_index(state.data_dir / "index.db") as conn:
        sync_tree(conn, keptar)

    kesz = [False]
    state.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
    state.controller.start()
    hatar = time.monotonic() + 20.0
    while not kesz[0] and time.monotonic() < hatar:
        _pump(qt_app, 1)
    _pump(qt_app, 40)

    state.controller.selectFolder(str(mappa))
    _pump(qt_app, 30)

    return qt_app, ablak, state


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()

    repo = Path(__file__).resolve().parents[3]
    picasapy = args.picasapy.resolve()
    munka = args.munka.resolve()
    kimenet = args.kimenet.resolve()

    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    kimenet.mkdir(parents=True, exist_ok=True)

    kornyezet(picasapy, munka)

    keptar = munka / "keptar"
    mappa = keptar / "album"
    mappa.mkdir(parents=True)

    from PIL import Image

    src1 = repo / "crates/pr-app/referencia/picasapy-nezo-627/minta.jpg"
    src2 = repo / "crates/pr-app/referencia/picasapy-diavetites-638/minta.jpg"
    j1 = mappa / "a_elso.jpg"
    j2 = mappa / "b_masodik.jpg"
    p1 = mappa / "c_png.png"

    _bemenet_jpeg_keszit(src1, j1, "2022:05:10 14:30:00", True, 1700000000_000_000_000)
    _bemenet_jpeg_keszit(src2, j2, "2022:06:01 08:15:00", False, 1700010000_000_000_000)
    Image.new("RGB", (320, 240), (30, 110, 200)).save(p1, "PNG")
    os.utime(p1, ns=(1700020000_000_000_000, 1700020000_000_000_000))

    shutil.copy2(j1, kimenet / "bemenet_1.jpg")
    shutil.copy2(j2, kimenet / "bemenet_2.jpg")
    shutil.copy2(p1, kimenet / "bemenet_3.png")

    from PySide6.QtCore import QMetaObject, QObject, QPoint, Qt
    from PySide6.QtTest import QTest

    qt_app, ablak, state = alkalmazas_indit(munka, keptar, mappa)

    meres: list[str] = []
    geo: list[str] = []

    # 1) Nyitás két kijelölt képre
    ablak.setProperty("selectedIndexes", [0, 1])
    ablak.setProperty("selectedIndex", 0)
    _pump(qt_app, 10)
    adjust_item = ablak.findChild(QObject, "menuToolsAdjustTimestamp")
    adjust_item.triggered.emit()
    _pump(qt_app, 40)

    dlg = ablak.findChild(QObject, "adjustTimestampDialog")
    for _ in range(40):
        _pump(qt_app, 1)
        if dlg.property("thumbnailLoaded"):
            break

    def record_item(label: str, item) -> None:
        if item is None:
            geo.append(f"{label} MISSING")
            return
        pt = _eval(item, "mapToItem(null, 0, 0)")
        geo.append(
            f"{label} {pt.x():.1f} {pt.y():.1f} {item.property('width'):.1f} {item.property('height'):.1f}"
        )

    for label, prop in (("dlg_bg", "background"), ("dlg_ci", "contentItem"), ("dlg_hd", "header"), ("dlg_ft", "footer")):
        record_item(label, dlg.property(prop))
    for name in (
        "adjustTimestampThumbnail",
        "adjustTimestampCurrentDate",
        "adjustTimestampCurrentDateField",
        "adjustTimestampCurrentTimeField",
        "adjustTimestampNewDate",
        "adjustTimestampTime",
        "adjustTimestampRelative",
        "adjustTimestampAbsolute",
        "adjustTimestampAccept",
        "adjustTimestampCancel",
    ):
        record_item(name, ablak.findChild(QObject, name))

    QTest.mouseMove(ablak, QPoint(5, 675))
    _pump(qt_app, 10)
    ablak.grabWindow().save(str(kimenet / "dialog_2rows.png"))
    meres.append(f"dialog_2rows_title={dlg.property('title')}")

    # 2) Naptár nyitása
    new_date_btn = ablak.findChild(QObject, "adjustTimestampNewDate")
    pt = _eval(new_date_btn, "mapToItem(null, width/2, height/2)")
    QTest.mouseClick(
        ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(pt.x()), int(pt.y()))
    )
    _pump(qt_app, 20)
    cal = ablak.findChild(QObject, "adjustTimestampCalendar")
    record_item("calendar", cal.property("contentItem").property("parent"))
    record_item("adjustTimestampPreviousMonth", ablak.findChild(QObject, "adjustTimestampPreviousMonth"))
    record_item("adjustTimestampNextMonth", ablak.findChild(QObject, "adjustTimestampNextMonth"))
    record_item("adjustTimestampMonthGrid", ablak.findChild(QObject, "adjustTimestampMonthGrid"))
    ablak.grabWindow().save(str(kimenet / "dialog_calendar.png"))

    QMetaObject.invokeMethod(cal, "close")
    _pump(qt_app, 10)
    QMetaObject.invokeMethod(dlg, "close")
    _pump(qt_app, 20)

    # 3) Nyitás egy kijelölt képre
    ablak.setProperty("selectedIndexes", [0])
    ablak.setProperty("selectedIndex", 0)
    _pump(qt_app, 10)
    adjust_item.triggered.emit()
    _pump(qt_app, 40)
    for _ in range(40):
        _pump(qt_app, 1)
        if dlg.property("thumbnailLoaded"):
            break
    ablak.grabWindow().save(str(kimenet / "dialog_1row.png"))
    meres.append(f"dialog_1row_title={dlg.property('title')}")

    # 4) Haladásjelző képének felvétele (közvetlen open)
    QMetaObject.invokeMethod(dlg, "close")
    _pump(qt_app, 10)
    prog = ablak.findChild(QObject, "adjustTimestampProgress")
    QMetaObject.invokeMethod(prog, "open")
    _pump(qt_app, 20)
    record_item("prog_bg", prog.property("background"))
    record_item("prog_hd", prog.property("header"))
    record_item("prog_text", ablak.findChild(QObject, "adjustTimestampProgressText"))
    ablak.grabWindow().save(str(kimenet / "dialog_progress.png"))
    QMetaObject.invokeMethod(prog, "close")
    _pump(qt_app, 10)

    # 5) Valódi átírás PicaPy-val (első két JPEG + PNG abszolút/relatív)
    kesz_ir = [False]
    state.controller.timestampAdjustmentFinished.connect(lambda: kesz_ir.__setitem__(0, True))
    ok = state.controller.adjustPhotoDates(
        [0, 1, 2],
        "2022-05-10 14:30:00",
        "2023-07-15 09:45:30",
        True,
    )
    assert ok
    hatar = time.monotonic() + 20.0
    while not kesz_ir[0] and time.monotonic() < hatar:
        _pump(qt_app, 1)
    _pump(qt_app, 20)

    shutil.copy2(j1, kimenet / "kimenet_1.jpg")
    shutil.copy2(j2, kimenet / "kimenet_2.jpg")
    shutil.copy2(p1, kimenet / "kimenet_3.png")

    with sqlite3.connect(state.data_dir / "index.db") as conn:
        for row in conn.execute(
            "SELECT name, taken_at, taken_at_override FROM photos ORDER BY name"
        ):
            meres.append(f"db {row[0]} taken_at={row[1]} override={row[2]}")

    meres.append(f"j1_mtime_unchanged={j1.stat().st_mtime_ns == 1700000000_000_000_000}")
    meres.append(f"j2_mtime_unchanged={j2.stat().st_mtime_ns == 1700010000_000_000_000}")
    meres.append(f"p1_bytes_unchanged={p1.read_bytes() == (kimenet / 'bemenet_3.png').read_bytes()}")

    (kimenet / "geometria.txt").write_text("\n".join(geo) + "\n", encoding="utf-8")
    (kimenet / "meres.txt").write_text("\n".join(meres) + "\n", encoding="utf-8")
    print("\n".join(geo))
    print("\n".join(meres))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
