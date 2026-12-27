#!/usr/bin/env python3
"""A #912 maradék pontjainak mérése a futó PicasaPy-n: naptár billentyűi, a léptetőnyíl
nyomva tartása, elutasított beillesztés, kijelölés nélküli megnyitás.

Használat (a repó gyökeréből):

    "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/idobelyeg_maradek_picasapy.py \\
        --picasapy ~/.local/share/picarust-merce/picasapy \\
        --munka .tmp/picasapy-idobelyeg-maradek \\
        --kimenet crates/pr-app/referencia/picasapy-idobelyeg

Az eredmény `maradek.txt`; a Rust próbák ezekhez mérnek. Írni csak a `--munka` alá ír, és a
kimeneti fájlt.
"""

from __future__ import annotations

import argparse
import logging
import shutil
import sys
import time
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

# A beillesztés esetei: (név, kurzor vagy (horgony, kurzor), vágólap).
_BEILLESZTESEK = (
    ("betu_kurzor2", 2, "abc"),
    ("betu_kurzor0", 0, "abc"),
    ("jegy_vegen", 8, "99"),
    ("betu_kijeloles35", (3, 5), "x"),
    ("jegy_kijeloles35_hibas", (3, 5), "99"),
    ("betu_kijeloles_vissza", (5, 3), "x"),
    ("ervenyes_kijeloles35", (3, 5), "45"),
    ("betu_mind", (0, 8), "xx:yy"),
    ("ervenyes_mind", (0, 8), "11:22:33"),
)

_NYIL_TARTASOK = (0.15, 0.25, 0.35, 0.45, 0.55, 1.55)


class _Ablak:
    """A futó PicasaPy ablaka és a párbeszéd."""

    def __init__(self, qt_app, ablak, state):
        from PySide6.QtCore import QObject

        self.qt_app = qt_app
        self.ablak = ablak
        self.state = state
        self.pont = ablak.findChild(QObject, "menuToolsAdjustTimestamp")
        self._valaszt([0])
        self.pont.triggered.emit()
        _pump(qt_app, 40)
        self.dlg = ablak.findChild(QObject, "adjustTimestampDialog")
        self.ido = ablak.findChild(QObject, "adjustTimestampTime")
        self.mezo = self.ido.property("contentItem")

    def _valaszt(self, sorok):
        self.ablak.setProperty("selectedIndexes", sorok)
        self.ablak.setProperty("selectedIndex", sorok[0] if sorok else -1)
        _pump(self.qt_app, 5)

    def elem(self, nev):
        from PySide6.QtCore import QObject

        return self.ablak.findChild(QObject, nev)

    def zar(self):
        from PySide6.QtCore import QMetaObject

        naptar = self.elem("adjustTimestampCalendar")
        if naptar and naptar.property("visible"):
            QMetaObject.invokeMethod(naptar, "close")
            _pump(self.qt_app, 20)
        if self.dlg.property("visible"):
            QMetaObject.invokeMethod(self.dlg, "close")
            _pump(self.qt_app, 20)

    def nyit(self, sorok=(0,)):
        self.zar()
        self._valaszt(list(sorok))
        self.pont.triggered.emit()
        _pump(self.qt_app, 40)

    def gomb(self, billentyu, modositok=None):
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        QTest.keyClick(
            self.ablak, billentyu, modositok or Qt.KeyboardModifier.NoModifier
        )
        _pump(self.qt_app, 10)

    def kozep(self, elem, x="width/2", y="height/2"):
        from PySide6.QtCore import QPoint

        p = _eval(elem, f"mapToItem(null, {x}, {y})")
        return QPoint(int(p.x()), int(p.y()))

    def kattint(self, elem):
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        QTest.mouseClick(
            self.ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            self.kozep(elem),
        )
        _pump(self.qt_app, 30)

    def fokusz(self):
        elem = self.ablak.activeFocusItem()
        return elem.objectName() or elem.metaObject().className().split("_QMLTYPE")[0]

    def honap(self):
        return (
            f"{self.dlg.property('calendarYear')}-{self.dlg.property('calendarMonth') + 1}"
        )


def _naptar_meres(a: _Ablak, sorok: list[str]) -> None:
    from PySide6.QtCore import Qt

    vissza = (Qt.Key.Key_Backtab, Qt.KeyboardModifier.ShiftModifier)
    elore = (Qt.Key.Key_Tab, Qt.KeyboardModifier.NoModifier)
    datum = a.elem("adjustTimestampNewDate")

    def nyit_naptar():
        a.nyit()
        a.kattint(datum)

    def allapot(mit):
        naptar = a.elem("adjustTimestampCalendar")
        sorok.append(
            f"{mit}: honap={a.honap()} nyitva={naptar.property('visible')} "
            f"datum={datum.property('text')} fokusz={a.fokusz()}"
        )

    # az első nyitás a friss naptár: még egyik gomb sem kapott fókuszt
    nyit_naptar()
    a.gomb(Qt.Key.Key_Space)
    allapot("naptar friss_szokoz")
    a.gomb(*vissza)
    allapot("naptar friss_shift_tab")
    for billentyu in (elore, elore, vissza):
        a.gomb(*billentyu)
        sorok.append(f"naptar lepes: fokusz={a.fokusz()}")
    # a további nyitásokban a naptár az utoljára fókuszált gombot tartja meg
    nyit_naptar()
    allapot("naptar ujranyitva")
    for nev, lepesek in (("szokoz_elozo", 0), ("szokoz_kovetkezo", 1)):
        nyit_naptar()
        for _ in range(2):
            if a.fokusz().endswith("PreviousMonth") == (lepesek == 0):
                break
            a.gomb(*elore)
        a.gomb(Qt.Key.Key_Space)
        allapot(f"naptar {nev}")
    nyit_naptar()
    a.gomb(*elore)
    a.gomb(Qt.Key.Key_Escape)
    allapot("naptar gombrol_esc")


def _nyil_meres(a: _Ablak, sorok: list[str]) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    gombok = (Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier)
    for tartas in _NYIL_TARTASOK:
        a.nyit()
        _eval(a.ido, "value = 52200")
        pont = a.kozep(a.ido, "117", "6")
        kezdet = time.monotonic()
        QTest.mousePress(a.ablak, *gombok, pont)
        while time.monotonic() - kezdet < tartas:
            a.qt_app.processEvents()
            QTest.qWait(3)
        QTest.mouseRelease(a.ablak, *gombok, pont)
        _pump(a.qt_app, 30)
        sorok.append(f"nyil tartva {tartas}: lepes={(a.ido.property('value') - 52200) // 60}")


def _nyil_lehuzas_meres(a: _Ablak, sorok: list[str]) -> None:
    """A lenyomva tartott nyíl, amelyről az egér lement (és esetleg visszajött)."""
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    gombok = (Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier)
    kint = QPoint(5, 675)

    def var(kezdet, mp):
        while time.monotonic() - kezdet < mp:
            a.qt_app.processEvents()
            QTest.qWait(3)

    # (név, lemenet ideje, visszajövet ideje vagy None); a felengedés 1,55 mp-nél
    for nev, le, vissza in (
        ("lehuzva", 0.45, None),
        ("visszahuzva", 0.45, 0.65),
        ("koran_visszahuzva", 0.10, 0.20),
    ):
        a.nyit()
        _eval(a.ido, "value = 52200")
        nyil = a.kozep(a.ido, "117", "6")
        kezdet = time.monotonic()
        QTest.mousePress(a.ablak, *gombok, nyil)
        var(kezdet, le)
        QTest.mouseMove(a.ablak, kint)
        if vissza is not None:
            var(kezdet, vissza)
            QTest.mouseMove(a.ablak, nyil)
        var(kezdet, 1.55)
        QTest.mouseRelease(a.ablak, *gombok, kint if vissza is None else nyil)
        _pump(a.qt_app, 30)
        lepes = (a.ido.property("value") - 52200) // 60
        sorok.append(f"nyil {nev} tartva 1.55: lepes={lepes}")


def _szokoz_tartas_meres(a: _Ablak, sorok: list[str]) -> None:
    """A nyomva tartott szóköz ismétlődő eseményekkel a dátumgombon és a lapozógombon."""
    from PySide6.QtCore import QCoreApplication, QEvent, Qt
    from PySide6.QtGui import QKeyEvent

    def kuld(tipus, ismetlo):
        esemeny = QKeyEvent(
            tipus, Qt.Key.Key_Space, Qt.KeyboardModifier.NoModifier, " ", ismetlo
        )
        QCoreApplication.sendEvent(a.ablak, esemeny)
        _pump(a.qt_app, 10)

    def honap_nyitva():
        naptar = a.elem("adjustTimestampCalendar")
        nyitva = bool(naptar and naptar.property("visible"))
        return f"honap={a.honap() if nyitva else '-'} nyitva={nyitva}"

    def tart(mit, parokban):
        kuld(QEvent.Type.KeyPress, False)
        lenyomva = honap_nyitva()
        for _ in range(8):
            if parokban:
                kuld(QEvent.Type.KeyRelease, True)
            kuld(QEvent.Type.KeyPress, True)
        ismetelve = honap_nyitva()
        kuld(QEvent.Type.KeyRelease, False)
        _pump(a.qt_app, 30)
        sorok.append(
            f"szokoz tartva {mit}: lenyomva[{lenyomva}] ismetelve[{ismetelve}] "
            f"felengedve[{honap_nyitva()}]"
        )

    elore = Qt.Key.Key_Tab
    # Windowson az ismétlés csak lenyomás, X11-en és Waylanden felengedés és lenyomás párja
    for mod, parokban in (("csak_lenyomas", False), ("parokban", True)):
        a.nyit()
        for _ in range(6):
            if a.fokusz() == "adjustTimestampNewDate":
                break
            a.gomb(elore)
        tart(f"datumgomb {mod}", parokban)
        a.nyit()
        a.kattint(a.elem("adjustTimestampNewDate"))
        for _ in range(2):
            if a.fokusz().endswith("NextMonth"):
                break
            a.gomb(elore)
        tart(f"kovetkezo {mod}", parokban)


def _beillesztes_meres(a: _Ablak, sorok: list[str]) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtGui import QGuiApplication

    for nev, hely, vagolap in _BEILLESZTESEK:
        a.nyit()
        _eval(a.ido, "value = 52200")
        a.kattint(a.ido)
        if isinstance(hely, tuple):
            _eval(a.mezo, f"select({hely[0]}, {hely[1]})")
        else:
            _eval(a.mezo, f"cursorPosition = {hely}")
        QGuiApplication.clipboard().setText(vagolap)
        a.gomb(Qt.Key.Key_V, Qt.KeyboardModifier.ControlModifier)
        sorok.append(
            f"beillesztes {nev}: szoveg='{a.mezo.property('text')}' "
            f"kurzor={a.mezo.property('cursorPosition')} "
            f"kijelolt='{a.mezo.property('selectedText')}'"
        )


def _kijeloletlen_meres(a: _Ablak, mappa: Path, masik: Path, sorok: list[str]) -> None:
    from PySide6.QtCore import QMetaObject

    vezerlo = a.state.controller

    def nyitas(mit):
        a.zar()
        a._valaszt([])
        a.pont.triggered.emit()
        _pump(a.qt_app, 40)
        nyitva = a.dlg.property("visible")
        sorok.append(
            f"megnyitas {mit}: nyitva={nyitva} cim={a.dlg.property('title') if nyitva else '-'} "
            f"nezet={vezerlo.viewModeName} idorend={a.ablak.property('timelineOpen')}"
        )

    nyitas("ket_mappa_elso")
    vezerlo.selectFolder(str(masik))
    _pump(a.qt_app, 30)
    nyitas("ket_mappa_masik")
    vezerlo.selectFolder(str(mappa))
    _pump(a.qt_app, 30)
    a.zar()
    QMetaObject.invokeMethod(a.ablak, "toggleTimeline")
    _pump(a.qt_app, 60)
    nyitas("idorend")
    a.zar()
    QMetaObject.invokeMethod(a.ablak, "closeTimeline")
    _pump(a.qt_app, 60)
    # a szűrő és a keresés az eseménysor következő köre előtt is érvényben van
    vezerlo.search("a_elso")
    nyitas("kereses_azonnal")
    vezerlo.search("")
    _pump(a.qt_app, 30)
    vezerlo.showStarred()
    nyitas("csillag_szuro")
    vezerlo.clearFilter()
    _pump(a.qt_app, 30)


_NAPTAR_HONAPOK = ((2022, 5), (2022, 2), (2024, 2), (2021, 2), (2023, 1))


def _naptar_napok(a: _Ablak, sorok: list[str]) -> None:
    """A naptárrács 42 napszáma hónaponként; a mínusz a hónapon kívüli napot jelöli."""
    a.nyit()
    a.kattint(a.elem("adjustTimestampNewDate"))
    racs = a.elem("adjustTimestampMonthGrid")
    for ev, honap in _NAPTAR_HONAPOK:
        a.dlg.setProperty("calendarYear", ev)
        a.dlg.setProperty("calendarMonth", honap - 1)
        _pump(a.qt_app, 20)
        napok = sorted(
            (
                elem
                for elem in racs.childItems()
                if elem.objectName().startswith("adjustTimestampCalendarDay_")
            ),
            key=lambda elem: elem.objectName(),
        )
        szamok = ",".join(
            f"{'' if elem.property('enabled') else '-'}{elem.property('text')}"
            for elem in napok
        )
        sorok.append(f"naptar napok {ev}-{honap}: {szamok}")


def _lapozott_naptar_kepe(a: _Ablak, kimenet: Path, sorok: list[str]) -> None:
    """Billentyűvel lapozott naptár: a fókuszkeret az Előző hónap gombon."""
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest

    a.nyit(sorok=(0, 1))
    a.kattint(a.elem("adjustTimestampNewDate"))
    for _ in range(4):
        a.gomb(Qt.Key.Key_Tab)
        if a.fokusz().endswith("PreviousMonth"):
            break
    a.gomb(Qt.Key.Key_Space)
    QTest.mouseMove(a.ablak, QPoint(5, 675))
    _pump(a.qt_app, 60)
    sorok.append(f"naptar lapozott_kep: honap={a.honap()} fokusz={a.fokusz()}")
    a.ablak.grabWindow().save(str(kimenet / "dialog_calendar_lapozva.png"))


def _iras_mintak(kimenet: Path, munka: Path) -> None:
    """EXIF nélküli és big-endian JPEG a PicasaPy írójával, és XMP a gyökéren kívüli bájttal."""
    import struct
    from datetime import datetime

    from picasapy.app.timestamp_controller import _write_exif_datetime_original
    from picasapy.metadata import timestamp_metadata as tm
    from PIL import Image

    cel = datetime(2023, 7, 15, 9, 45, 30)
    kep = Image.new("RGB", (48, 32), (200, 120, 40))
    for x in range(24):
        for y in range(16):
            kep.putpixel((x, y), (30, 90, 180))

    nelkul = munka / "exif_nelkul.jpg"
    kep.save(nelkul, "JPEG", quality=92)

    # kézzel épített MM TIFF: IFD0 (Make, ExifIFD) és Exif IFD (DateTimeOriginal)
    datum = b"2020:01:02 03:04:05\0"
    tiff = b"MM\0*" + struct.pack(">I", 8)
    tiff += struct.pack(">H", 2)
    tiff += struct.pack(">HHII", 0x010F, 2, 6, 38)
    tiff += struct.pack(">HHII", 0x8769, 4, 1, 44)
    tiff += struct.pack(">I", 0)
    tiff += b"Mince\0"
    tiff += struct.pack(">H", 1)
    tiff += struct.pack(">HHII", 0x9003, 2, len(datum), 62)
    tiff += struct.pack(">I", 0)
    tiff += datum
    alap = munka / "big_endian_alap.jpg"
    kep.save(alap, "JPEG", quality=92)
    adat = alap.read_bytes()
    exif = b"Exif\0\0" + tiff
    app1 = b"\xff\xe1" + struct.pack(">H", len(exif) + 2) + exif
    app0_vege = 4 + struct.unpack(">H", adat[4:6])[0]
    nagy = munka / "big_endian.jpg"
    nagy.write_bytes(adat[:app0_vege] + app1 + adat[app0_vege:])

    for nev, forras in (("exif_nelkul", nelkul), ("big_endian", nagy)):
        (kimenet / f"{nev}_be.jpg").write_bytes(forras.read_bytes())
        _write_exif_datetime_original(forras, cel)
        (kimenet / f"{nev}_ki.jpg").write_bytes(forras.read_bytes())

    gyoker = (
        b'<x:xmpmeta xmlns:x="adobe:ns:meta/">'
        b'<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
        b'<rdf:Description rdf:about="" xmlns:exif="http://ns.adobe.com/exif/1.0/" '
        b'exif:DateTimeOriginal="2000-01-01T00:00:00"/></rdf:RDF></x:xmpmeta>'
    )
    csomag = b"\xfe" + gyoker + b'\xff <?xpacket end="w"?>'
    ki = tm._updated_xmp_segment(
        tm._app1(tm._XMP_ID, csomag), "2023-07-15T09:45:30+02:00"
    )
    (kimenet / "xmp_kivuli_bajt_be.xml").write_bytes(csomag)
    (kimenet / "xmp_kivuli_bajt_ki.xml").write_bytes(ki[4 + len(tm._XMP_ID) :])


def _index_hiba_meres(a: _Ablak, mappa: Path, munka: Path, sorok: list[str]) -> None:
    """Nem nyitható index: mit kap a felület, mi kerül a naplóba, és íródik-e fájl."""
    vezerlo = a.state.controller
    uzenetek: list[str] = []
    naplo: list[str] = []
    befejezve: list[int] = []

    class _Fogo(logging.Handler):
        def emit(self, record):
            if record.exc_info:
                naplo.append(str(record.exc_info[1]))

    fogo = _Fogo(logging.DEBUG)
    logging.getLogger().addHandler(fogo)
    vezerlo.photoOpFailed.connect(uzenetek.append)
    vezerlo.timestampAdjustmentFinished.connect(lambda: befejezve.append(1))
    eredeti = vezerlo._db_path
    mappa_index = munka / "mappa_index.db"
    mappa_index.mkdir()
    szemet = munka / "szemet_index.db"
    szemet.write_bytes(b"ez nem adatbazis " * 400)
    kepek = sorted(mappa.glob("*.jpg"))
    try:
        for nev, ut in (("mappa", mappa_index), ("szemet", szemet)):
            a.zar()
            uzenetek.clear()
            naplo.clear()
            befejezve.clear()
            elotte = [kep.read_bytes() for kep in kepek]
            vezerlo._db_path = ut
            vezerlo.adjustPhotoDates(
                [0, 1], "2022-05-10 14:30:00", "2023-07-15 09:45:30", True
            )
            for _ in range(30):
                _pump(a.qt_app, 5)
            irt = sum(kep.read_bytes() != e for kep, e in zip(kepek, elotte))
            sorok.append(
                f"index {nev} kepek={len(kepek)}: feluleti_uzenet={uzenetek} "
                f"naplo='{naplo[0] if naplo else '-'}' irt_fajl={irt} "
                f"befejezve={len(befejezve)}"
            )
    finally:
        vezerlo._db_path = eredeti
        logging.getLogger().removeHandler(fogo)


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
    masik = keptar / "masik"
    mappa.mkdir(parents=True)
    masik.mkdir(parents=True)
    forras = repo / "crates/pr-app/referencia/picasapy-nezo-627/minta.jpg"
    ido = 1700000000_000_000_000
    for cel in (mappa / "a_elso.jpg", mappa / "b_masodik.jpg", masik / "z_masik.jpg"):
        _bemenet_jpeg_keszit(forras, cel, "2022:05:10 14:30:00", False, ido)

    a = _Ablak(*alkalmazas_indit(munka, keptar, mappa))
    sorok: list[str] = []
    _naptar_meres(a, sorok)
    _nyil_meres(a, sorok)
    _nyil_lehuzas_meres(a, sorok)
    _szokoz_tartas_meres(a, sorok)
    _beillesztes_meres(a, sorok)
    _naptar_napok(a, sorok)
    _lapozott_naptar_kepe(a, kimenet, sorok)
    _iras_mintak(kimenet, munka)
    _kijeloletlen_meres(a, mappa, masik, sorok)
    _index_hiba_meres(a, mappa, munka, sorok)

    (kimenet / "maradek.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
