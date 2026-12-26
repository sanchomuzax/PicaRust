#!/usr/bin/env python3
"""A #912 viselkedésmérése a futó PicasaPy-n: XMP-alakok, óraátállás, hibás fájlok, billentyűk.

Használat (a repó gyökeréből):

    python3 -B crates/pr-app/tests/idobelyeg_viselkedes_picasapy.py \\
        --picasapy ~/.local/share/picarust-merce/picasapy \\
        --munka .tmp/picasapy-idobelyeg-viselkedes \\
        --kimenet crates/pr-app/referencia/picasapy-idobelyeg

A PicasaPy venv Pythonjával kell futtatni. Az eredmény `viselkedes.txt` és az `xmp_*` párok;
a Rust próbák ezekhez mérnek. Írni csak a `--munka` alatti másolatokat írja.
"""

from __future__ import annotations

import argparse
import os
import shutil
import sqlite3
import stat
import sys
import time
from datetime import datetime
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

from idobelyeg_kep_picasapy import (  # noqa: E402
    _bemenet_jpeg_keszit,
    _eval,
    _pump,
    alkalmazas_indit,
    kornyezet,
)

_RDF = 'xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"'
_EXIF = 'xmlns:exif="http://ns.adobe.com/exif/1.0/"'
_DC = 'xmlns:dc="http://purl.org/dc/elements/1.1/"'
_REGI = "2022-05-10T14:30:00+02:00"
_UJ = "2023-07-15T09:45:30+02:00"
_LEIRAS = (
    '<dc:description><rdf:Alt><rdf:li xml:lang="x-default">Megmarado leiras</rdf:li>'
    "</rdf:Alt></dc:description>"
)


def _csomag(torzs: str) -> bytes:
    return (
        '<?xpacket begin="\ufeff" id="W5M0MpCehiHzreSzNTczkc9d"?>\n'
        + torzs
        + '\n<?xpacket end="w"?>'
    ).encode("utf-8")


def _xmp_alakok() -> dict[str, bytes]:
    meta = '<x:xmpmeta xmlns:x="adobe:ns:meta/">'
    return {
        "nevter_nelkul": _csomag(
            f'{meta}<rdf:RDF {_RDF}><rdf:Description rdf:about="" {_DC}>{_LEIRAS}'
            "</rdf:Description></rdf:RDF></x:xmpmeta>"
        ),
        "gyoker_nelkul": _csomag(
            f'<rdf:RDF {_RDF}><rdf:Description rdf:about="" {_EXIF} '
            f'exif:DateTimeOriginal="{_REGI}"/></rdf:RDF>'
        ),
        "mas_elotag": _csomag(
            f'<y:xmpmeta xmlns:y="adobe:ns:meta/"><rdf:RDF {_RDF}>'
            f'<rdf:Description rdf:about="" {_EXIF} exif:DateTimeOriginal="{_REGI}"/>'
            "</rdf:RDF></y:xmpmeta>"
        ),
        "leiras_nelkul": _csomag(f"{meta}<rdf:RDF {_RDF}></rdf:RDF></x:xmpmeta>"),
        "rdf_nelkul": _csomag('<x:xmpmeta xmlns:x="adobe:ns:meta/"></x:xmpmeta>'),
        "onzaro_elem": _csomag(
            f'{meta}<rdf:RDF {_RDF}><rdf:Description rdf:about="" {_EXIF}>'
            "<exif:DateTimeOriginal/></rdf:Description></rdf:RDF></x:xmpmeta>"
        ),
    }


def _xmp_meres(kimenet: Path, sorok: list[str]) -> None:
    from picasapy.metadata import timestamp_metadata as tm

    for nev, csomag in _xmp_alakok().items():
        szegmens = tm._app1(tm._XMP_ID, csomag)
        uj = tm._updated_xmp_segment(szegmens, _UJ)
        ki = uj[4 + len(tm._XMP_ID) :]
        (kimenet / f"xmp_{nev}_be.xml").write_bytes(csomag)
        (kimenet / f"xmp_{nev}_ki.xml").write_bytes(ki)
        sorok.append(f"xmp {nev} valtozott={ki != csomag}")


def _orak_meres(sorok: list[str]) -> None:
    from picasapy.metadata import timestamp_metadata as tm

    for cel in (
        datetime(2023, 10, 29, 2, 30, 0),
        datetime(2023, 3, 26, 2, 30, 0),
        datetime(2023, 1, 15, 2, 30, 0),
    ):
        szegmensek = tm.update_timestamp_app_metadata([], cel)
        adat = b"".join(s for _, s in szegmensek)
        xmp = adat.split(b'exif:DateTimeOriginal="')[1].split(b'"')[0].decode()
        datum = adat.split(b"\x1c\x02\x37\x00\x08")[1][:8].decode()
        ido = adat.split(b"\x1c\x02\x3c\x00\x0b")[1][:11].decode()
        sorok.append(f"ora {cel.isoformat()} xmp={xmp} iptc={datum} {ido}")


def _serult_fajlok(mappa: Path, forras: Path) -> dict[str, bytes]:
    """a_ep: ép; b_irasvedett: 0444; c_serult: csonka szegmens; d_szemet: hulladék a fejlécben."""
    minta = mappa / "a_ep.jpg"
    _bemenet_jpeg_keszit(forras, minta, "2022:05:10 14:30:00", False, 1700000000_000_000_000)
    adat = minta.read_bytes()
    elso_hossz = int.from_bytes(adat[4:6], "big")
    hatar = 4 + elso_hossz
    fajlok = {
        "b_irasvedett.jpg": adat,
        "c_serult.jpg": adat[: hatar + 12],
        "d_szemet.jpg": adat[:hatar] + b"\x00\x01szemet" + adat[hatar:],
    }
    for nev, tartalom in fajlok.items():
        (mappa / nev).write_bytes(tartalom)
        os.utime(mappa / nev, ns=(1700000000_000_000_000, 1700000000_000_000_000))
    os.chmod(mappa / "b_irasvedett.jpg", 0o444)
    return {"a_ep.jpg": adat, **fajlok}


def _fajl_meres(qt_app, state, mappa: Path, eredeti: dict[str, bytes], sorok: list[str]) -> None:
    kesz: list[int] = []
    hibak: list[str] = []
    state.controller.timestampAdjustmentFinished.connect(lambda: kesz.append(1))
    state.controller.photoOpFailed.connect(hibak.append)
    nevek = [p.name for p in state.controller._photos.photos]
    sorok.append(f"racs_sorai={','.join(nevek)}")
    assert state.controller.adjustPhotoDates(
        list(range(len(nevek))), "2022-05-10 14:30:00", "2023-07-15 09:45:30", False
    )
    hatar = time.monotonic() + 20.0
    while not kesz and time.monotonic() < hatar:
        _pump(qt_app, 1)
    _pump(qt_app, 20)
    with sqlite3.connect(state.data_dir / "index.db") as conn:
        db = {
            r[0]: (r[1], r[2])
            for r in conn.execute("SELECT name, taken_at, taken_at_override FROM photos")
        }
    for nev, elotte in eredeti.items():
        ut = mappa / nev
        ut_stat = ut.stat()
        taken, override = db.get(nev, ("nincs", "nincs"))
        sorok.append(
            f"fajl {nev} bajtra_azonos={ut.read_bytes() == elotte} "
            f"mod={stat.S_IMODE(ut_stat.st_mode):o} "
            f"mtime_maradt={ut_stat.st_mtime_ns == 1700000000_000_000_000} "
            f"taken_at={taken} override={override}"
        )
    sorok.append(f"hibajelzes_db={len(hibak)}")


def _fokusz(ablak) -> str:
    elem = ablak.activeFocusItem()
    while elem is not None:
        nev = elem.objectName()
        if nev:
            return nev
        elem = elem.parentItem()
    return "nincs"


def _billentyu_meres(qt_app, ablak, state, mappa: Path, sorok: list[str]) -> None:
    from PySide6.QtCore import QMetaObject, QObject, QPoint, Qt
    from PySide6.QtTest import QTest

    irasok: list[int] = []
    state.controller.timestampAdjustmentFinished.connect(lambda: irasok.append(1))
    pont = ablak.findChild(QObject, "menuToolsAdjustTimestamp")
    # a párbeszéd az első nyitáskor jön létre (lusta betöltés)
    pont.triggered.emit()
    _pump(qt_app, 40)
    dlg = ablak.findChild(QObject, "adjustTimestampDialog")
    if dlg is None:
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        _pump(qt_app, 5)
        pont.triggered.emit()
        _pump(qt_app, 40)
        dlg = ablak.findChild(QObject, "adjustTimestampDialog")

    def nyit() -> None:
        naptar = ablak.findChild(QObject, "adjustTimestampCalendar")
        if naptar.property("visible"):
            QMetaObject.invokeMethod(naptar, "close")
            _pump(qt_app, 20)
        if dlg.property("visible"):
            QMetaObject.invokeMethod(dlg, "close")
            _pump(qt_app, 20)
        ablak.setProperty("selectedIndexes", [0])
        ablak.setProperty("selectedIndex", 0)
        _pump(qt_app, 5)
        pont.triggered.emit()
        _pump(qt_app, 40)

    def gomb(key, modositok=Qt.KeyboardModifier.NoModifier) -> None:
        QTest.keyClick(ablak, key, modositok)
        _pump(qt_app, 10)

    def allapot(mit: str) -> None:
        _pump(qt_app, 30)
        cal = ablak.findChild(QObject, "adjustTimestampCalendar")
        sorok.append(
            f"{mit}: nyitva={dlg.property('visible')} naptar={cal.property('visible')} "
            f"irasok={len(irasok)} fokusz={_fokusz(ablak)}"
        )

    def kattint(item) -> None:
        p = _eval(item, "mapToItem(null, width/2, height/2)")
        QTest.mouseClick(
            ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(int(p.x()), int(p.y())),
        )
        _pump(qt_app, 30)

    def pontra(x: int, y: int) -> None:
        QTest.mouseClick(
            ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(x, y)
        )
        _pump(qt_app, 30)

    nyit()
    allapot("kezdo")
    for i in range(1, 9):
        gomb(Qt.Key.Key_Tab)
        sorok.append(f"tab{i}={_fokusz(ablak)}")
    nyit()
    for i in range(1, 9):
        gomb(Qt.Key.Key_Backtab, Qt.KeyboardModifier.ShiftModifier)
        sorok.append(f"shift_tab{i}={_fokusz(ablak)}")

    nyit()
    gomb(Qt.Key.Key_Escape)
    allapot("esc")
    nyit()
    gomb(Qt.Key.Key_Return)
    allapot("enter_kezdo")
    for celpont in ("adjustTimestampCancel", "adjustTimestampAccept", "adjustTimestampNewDate",
                    "adjustTimestampTime", "adjustTimestampRelative", "adjustTimestampAbsolute"):
        for billentyu, nev in ((Qt.Key.Key_Return, "enter"), (Qt.Key.Key_Space, "szokoz")):
            nyit()
            for _ in range(10):
                if _fokusz(ablak) == celpont:
                    break
                gomb(Qt.Key.Key_Tab)
            if _fokusz(ablak) != celpont:
                sorok.append(f"{nev}@{celpont}: nem_fokuszalhato")
                continue
            gomb(billentyu)
            allapot(f"{nev}@{celpont}")

    nyit()
    pontra(5, 675)
    allapot("kivulre_kattintas")

    uj_datum = ablak.findChild(QObject, "adjustTimestampNewDate")
    nyit()
    kattint(uj_datum)
    allapot("naptar_nyitva")
    gomb(Qt.Key.Key_Escape)
    allapot("naptar_esc")
    nyit()
    kattint(uj_datum)
    pontra(5, 675)
    allapot("naptar_kivulre")
    nyit()
    kattint(uj_datum)
    pontra(760, 215)
    allapot("naptar_parbeszeden_belul_kivulre")

    ido = ablak.findChild(QObject, "adjustTimestampTime")
    # nyitott naptárnál a más vezérlőre kattintás: bezárja-e, és megkapja-e a vezérlő
    nyit()
    kattint(uj_datum)
    kattint(uj_datum)
    allapot("naptar_datumgomb_ujra")
    for nev, dx in (("leptetes_fel", 117), ("rel_radio", 20), ("abs_radio", 20)):
        nyit()
        kattint(uj_datum)
        if nev == "leptetes_fel":
            p = _eval(ido, f"mapToItem(null, {dx}, 6)")
        else:
            cel = "adjustTimestampAbsolute" if nev == "abs_radio" else "adjustTimestampRelative"
            p = _eval(ablak.findChild(QObject, cel), "mapToItem(null, 200, height/2)")
        elotte = ido.property("value")
        pontra(int(p.x()), int(p.y()))
        cal = ablak.findChild(QObject, "adjustTimestampCalendar")
        sorok.append(
            f"naptar_{nev}: naptar={cal.property('visible')} nyitva={dlg.property('visible')} "
            f"ido_valtozott={ido.property('value') != elotte} "
            f"abszolut={ablak.findChild(QObject, 'adjustTimestampAbsolute').property('checked')}"
        )

    nyit()
    for irany, nev in ((Qt.Key.Key_Up, "fel"), (Qt.Key.Key_Down, "le")):
        kattint(ido)
        gomb(irany)
        sorok.append(f"nyil_{nev} ertek={ido.property('value')}")

    def gepel(szoveg: str) -> str:
        kattint(ido)
        mezo = ido.property("contentItem")
        QMetaObject.invokeMethod(mezo, "selectAll")
        for betu in szoveg:
            QTest.keyClick(ablak, betu)
        _pump(qt_app, 10)
        return mezo.property("text")

    for szoveg, vege in (("12:3", "tab"), ("11:22:33", "tab"), ("12:3", "enter")):
        nyit()
        gepel(szoveg)
        gomb(Qt.Key.Key_Tab if vege == "tab" else Qt.Key.Key_Return)
        sorok.append(
            f"mezo_elhagyas '{szoveg}' {vege}: mezo='{ido.property('contentItem').property('text')}' "
            f"ertek={ido.property('value')} nyitva={dlg.property('visible')}"
        )

    for szoveg, vege in (("12:3", "ok"), ("25:99:99", "ok"), ("11:22:33", "enter")):
        nyit()
        elotte = len(irasok)
        gepelve = gepel(szoveg)
        if vege == "enter":
            gomb(Qt.Key.Key_Return)
        else:
            kattint(ablak.findChild(QObject, "adjustTimestampAccept"))
        _pump(qt_app, 60)
        with sqlite3.connect(state.data_dir / "index.db") as conn:
            sor = conn.execute(
                "SELECT taken_at, taken_at_override FROM photos WHERE name='a_ep.jpg'"
            ).fetchone()
        sorok.append(
            f"idoszoveg '{szoveg}' {vege}: mezo='{gepelve}' nyitva={dlg.property('visible')} "
            f"uj_irasok={len(irasok) - elotte} taken_at={sor[0]} override={sor[1]}"
        )

    _mezo_meres(qt_app, ablak, ido, nyit, gomb, kattint, sorok)


# A mező szerkesztési esetei: (név, kurzor vagy (tól, ig) kijelölés, billentyűk).
_SZERKESZTESEK = (
    ("del_elejen", 0, ("Delete",)),
    ("bs_vegen", 8, ("Backspace",)),
    ("bs_vegen_ketszer", 8, ("Backspace", "Backspace")),
    ("bs_kozepen", 5, ("Backspace",)),
    ("del_kozepen", 3, ("Delete",)),
    ("bs_vegen_majd_9", 8, ("Backspace", "9")),
    ("bs_vegen_majd_betu", 8, ("Backspace", "a")),
    ("kozepre_beszuras", 1, ("1",)),
    ("vegere_beszuras", 8, ("1",)),
    ("perc_kijelolve_4", (3, 5), ("4",)),
    ("egy_jegy_kijelolve_5", (4, 5), ("5",)),
    ("egy_jegy_kijelolve_7", (3, 4), ("7",)),
    ("farok_kijelolve_4", (3, 8), ("4",)),
    ("mind_torolve", (0, 8), ("Delete",)),
    ("mind_torolve_majd_9", (0, 8), ("Delete", "9")),
    ("mind_torolve_majd_2", (0, 8), ("Delete", "2")),
    ("mind_kiirva_kilenc_jellel", (0, 8), tuple("11:22:339")),
    ("mind_kiirva_hibas", (0, 8), tuple("25:99:99")),
    ("kettospont_nelkul", (0, 8), tuple("112233")),
)


def _mezo_meres(qt_app, ablak, ido, nyit, gomb, kattint, sorok: list[str]) -> None:
    from PySide6.QtCore import QObject, QPoint, Qt
    from PySide6.QtTest import QTest

    mezo = ido.property("contentItem")

    def allapot_sor() -> str:
        return (
            f"szoveg='{mezo.property('text')}' kurzor={mezo.property('cursorPosition')} "
            f"kijelolt='{mezo.property('selectedText')}'"
        )

    def alaphelyzet() -> None:
        nyit()
        _eval(ido, "value = 52200")  # 14:30:00
        kattint(ido)
        _pump(qt_app, 10)

    for nev, hely, billentyuk in _SZERKESZTESEK:
        alaphelyzet()
        if isinstance(hely, tuple):
            _eval(mezo, f"select({hely[0]}, {hely[1]})")
        else:
            _eval(mezo, f"cursorPosition = {hely}")
        for jel in billentyuk:
            if jel == "Delete":
                gomb(Qt.Key.Key_Delete)
            elif jel == "Backspace":
                gomb(Qt.Key.Key_Backspace)
            else:
                QTest.keyClick(ablak, jel)
                _pump(qt_app, 5)
        sorok.append(f"szerkesztes {nev}: {allapot_sor()}")

    # egérrel: kattintás a mező két szélére és a szöveg közepére, majd húzás
    def pont(x: int):
        p = _eval(ido, f"mapToItem(null, {x}, height/2)")
        return QPoint(int(p.x()), int(p.y()))

    gombok = (Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier)
    for x in (4, 54, 104):
        alaphelyzet()
        QTest.qWait(600)  # ne legyen dupla kattintás
        QTest.mouseClick(ablak, *gombok, pont(x))
        _pump(qt_app, 10)
        sorok.append(f"eger kattintas x={x}: {allapot_sor()}")
    alaphelyzet()
    QTest.qWait(600)
    QTest.mousePress(ablak, *gombok, pont(4))
    QTest.mouseMove(ablak, pont(54))
    QTest.mouseMove(ablak, pont(104))
    QTest.mouseRelease(ablak, *gombok, pont(104))
    _pump(qt_app, 10)
    sorok.append(f"eger huzas 4..104: {allapot_sor()}")

    # billentyűvel érkező fókusz
    nyit()
    _eval(ido, "value = 52200")
    for _ in range(3):
        gomb(Qt.Key.Key_Tab)
    sorok.append(f"tab fokusz az idomezon: {allapot_sor()}")

    # a nyíl nyomva tartása
    nyit()
    _eval(ido, "value = 52200")
    fel = _eval(ido, "mapToItem(null, 117, 6)")
    fel_pont = QPoint(int(fel.x()), int(fel.y()))
    QTest.mousePress(ablak, *gombok, fel_pont)
    for _ in range(100):
        qt_app.processEvents()
        QTest.qWait(15)
    QTest.mouseRelease(ablak, *gombok, fel_pont)
    _pump(qt_app, 10)
    lepes = (ido.property("value") - 52200) // 60
    sorok.append(f"nyil nyomva 1,5 mp: tobb_lepes={lepes > 1}")

    # a nyitott naptár bejárása Tabbal, majd szóköz a fókuszban lévő elemen
    nyit()
    datumgomb = ablak.findChild(QObject, "adjustTimestampNewDate")
    datum_elotte = datumgomb.property("text")
    kattint(datumgomb)
    bejart = []
    for _ in range(5):
        gomb(Qt.Key.Key_Tab)
        elem = ablak.activeFocusItem()
        nev = elem.objectName() or elem.metaObject().className().split("_QMLTYPE")[0]
        felirat = elem.property("text") or elem.property("day")
        bejart.append(f"{nev}:{felirat}")
    sorok.append(f"naptar tab: {' | '.join(bejart)}")
    gomb(Qt.Key.Key_Space)
    naptar = ablak.findChild(QObject, "adjustTimestampCalendar")
    sorok.append(
        f"naptar szokoz: naptar={naptar.property('visible')} "
        f"datum_valtozott={datumgomb.property('text') != datum_elotte}"
    )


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

    kornyezet(picasapy, munka)

    keptar = munka / "keptar"
    mappa = keptar / "album"
    mappa.mkdir(parents=True)
    forras = repo / "crates/pr-app/referencia/picasapy-nezo-627/minta.jpg"
    eredeti = _serult_fajlok(mappa, forras)

    sorok: list[str] = []
    _xmp_meres(kimenet, sorok)
    _orak_meres(sorok)
    qt_app, ablak, state = alkalmazas_indit(munka, keptar, mappa)
    _fajl_meres(qt_app, state, mappa, eredeti, sorok)
    _billentyu_meres(qt_app, ablak, state, mappa, sorok)

    (kimenet / "viselkedes.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
