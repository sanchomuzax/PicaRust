"""A Tulajdonságok panel PicasaPy-oldali sorai és panelképe (#905).

Három mintafájlt (EXIF-es JPEG, adat nélküli PNG, valódi MP4) ad a futó PicasaPy-nak,
megnyitja a jobb oldali Tulajdonságok panelt (1000x680, magyar felület, Open Sans), és
menti:

* ``minta/``: a három fájl és a ``picasa.ini`` (a PicaRust-próba ugyanezeket olvassa);
* ``sorok.txt``: ``fájl<TAB>címke<TAB>érték`` sorok, ahogy a panel MEGJELENÍTI őket,
  továbbá ``@cim`` (a panel félkövér címe) és ``@kulcsszavak`` (a gomb melletti szöveg);
* ``panel.png``: a teljes ablak képe a JPEG kijelölésével;
* ``geometria.txt``: a fiók és a panel elemeinek helye ``név x y szélesség magasság``.

A mintafájlokat csak akkor készíti el, ha hiányoznak (az újragyártás: ``--uj-minta``).
A megjelenített útvonalat a semleges ``/kepek/905-minta/`` alakra cseréli, hogy se a kép,
se a sorfájl ne tartalmazzon helyi útvonalat.

Használat a PicaRust gyökeréből:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software LANG=hu_HU.UTF-8 \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/tulajdonsag_kep_picasapy.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-tulajdonsagok
"""

from __future__ import annotations

import argparse
import datetime
import os
import shutil
import struct
import sys
import time
from io import BytesIO
from pathlib import Path

import athelyezes_kep_picasapy as ath
import racs_kep_picasapy as racs

MAPPA = "905-minta"
SEMLEGES = f"/kepek/{MAPPA}"
FAJLOK = ("01_minta.jpg", "02_ures.png", "03_klip.mp4")
#: A mintafájlok fájlideje helyi időben: a PNG-nek és a videónak ebből lesz a „Fájl dátuma".
IDO_ALAP = datetime.datetime(2024, 7, 20, 12, 0, 0)
FOTO = Path(__file__).resolve().parents[1] / "referencia" / "picasapy-nezo-627" / "minta.jpg"


def _exif_minta() -> tuple[object, bytes]:
    """A gazdag EXIF (IFD0, ExifIFD, GPS) és egy kis beágyazott bélyegkép."""
    from PIL import Image, TiffImagePlugin
    from PIL.TiffImagePlugin import IFDRational

    belyeg = BytesIO()
    Image.new("RGB", (64, 48), (20, 80, 140)).save(belyeg, "JPEG", quality=75)
    ifd0 = TiffImagePlugin.ImageFileDirectory_v2()
    ifd0[0x0103] = 6
    ifd0[0x010F] = "Canon"
    ifd0[0x0110] = "Canon EOS 80D"
    ifd0[0x0112] = 1
    ifd0[0x0132] = "2024:07:15 15:00:00"
    exif_ifd = TiffImagePlugin.ImageFileDirectory_v2()
    for kod, ertek in (
        (0x829A, IFDRational(1, 250)),
        (0x829D, IFDRational(28, 10)),
        (0x8822, 3),
        (0x8827, 400),
        (0x9003, "2024:07:15 14:30:45"),
        (0x9004, "2024:07:15 14:31:00"),
        (0x9202, IFDRational(297, 100)),
        (0x9206, IFDRational(35, 10)),
        (0x9207, 5),
        (0x9209, 16),
        (0x920A, IFDRational(50, 1)),
        (0xA001, 1),
        (0xA002, 640),
        (0xA003, 480),
        (0xA20E, IFDRational(6000000, 1000)),
        (0xA210, 2),
        (0xA403, 0),
        (0xA405, 80),
        (0xA420, "0123456789ABCDEF"),
    ):
        exif_ifd[kod] = ertek
    gps = TiffImagePlugin.ImageFileDirectory_v2()
    gps[1] = "N"
    gps[2] = (IFDRational(47, 1), IFDRational(29, 1), IFDRational(5244, 100))
    gps[3] = "E"
    gps[4] = (IFDRational(19, 1), IFDRational(2, 1), IFDRational(2472, 100))
    gps[5] = 0
    gps[6] = IFDRational(1205, 10)
    exif = Image.Exif()
    for kod, ertek in ifd0.items():
        exif[kod] = ertek
    exif[0x8769] = dict(exif_ifd)
    exif[0x8825] = dict(gps)
    return exif, belyeg.getvalue()


def _xmp_es_icc_beszur(jpeg: bytes, icc: bytes) -> bytes:
    """XMP (objektívnév) APP1 és ICC APP2 a SOI után."""
    xmp = (
        b'<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>'
        b'<x:xmpmeta xmlns:x="adobe:ns:meta/">'
        b'<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
        b'<rdf:Description rdf:about="" xmlns:aux="http://ns.adobe.com/exif/1.0/aux/">'
        b"<aux:Lens>EF50mm f/1.8 STM</aux:Lens>"
        b'</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>'
    )
    xmp_adat = b"http://ns.adobe.com/xap/1.0/\x00" + xmp
    icc_adat = b"ICC_PROFILE\x00\x01\x01" + icc
    app1 = b"\xff\xe1" + struct.pack(">H", len(xmp_adat) + 2) + xmp_adat
    app2 = b"\xff\xe2" + struct.pack(">H", len(icc_adat) + 2) + icc_adat
    return jpeg[:2] + app1 + app2 + jpeg[2:]


def minta_keszit(cel: Path, picasapy: Path) -> None:
    """A három mintafájl és a ``picasa.ini`` előállítása a referencia mappájába."""
    sys.path.insert(0, str(racs._picasapy_src(picasapy)))
    import cv2
    import numpy as np
    from picasapy.metadata.iptc_writer import write_iptc_caption, write_iptc_keywords
    from PIL import Image, ImageCms

    cel.mkdir(parents=True, exist_ok=True)
    foto = Image.open(FOTO).convert("RGB")

    exif, _belyeg = _exif_minta()
    puffer = BytesIO()
    foto.resize((640, 480), Image.Resampling.LANCZOS).save(
        puffer, "JPEG", quality=85, exif=exif
    )
    icc = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
    jpg = cel / FAJLOK[0]
    jpg.write_bytes(_xmp_es_icc_beszur(puffer.getvalue(), icc))
    write_iptc_caption(jpg, "Duna-part")
    write_iptc_keywords(jpg, ("varos", "nyar"))

    # 320x240: a PicasaPy „csak a nagy képek" szűrője (60 000 képpont) ennél kisebbet elrejt
    foto.resize((320, 240), Image.Resampling.LANCZOS).quantize(32).save(
        cel / FAJLOK[1], "PNG", optimize=True
    )

    kocka = cv2.cvtColor(
        np.asarray(foto.resize((160, 120), Image.Resampling.LANCZOS)), cv2.COLOR_RGB2BGR
    )
    ki = cv2.VideoWriter(str(cel / FAJLOK[2]), cv2.VideoWriter_fourcc(*"mp4v"), 25.0, (160, 120))
    if not ki.isOpened():
        raise RuntimeError("az MP4 minta nem írható (cv2.VideoWriter)")
    for _ in range(50):
        ki.write(kocka)
    ki.release()

    (cel / "picasa.ini").write_text(
        "[Contacts2]\n"
        "0123456789abcdef=Kiss Anna;;\n"
        f"[{FAJLOK[0]}]\n"
        "faces=rect64(1000100080008000),0123456789abcdef\n",
        encoding="utf-8",
    )


def _keptar_masol(minta: Path, keptar: Path) -> None:
    cel = keptar / MAPPA
    cel.mkdir(parents=True, exist_ok=True)
    for index, nev in enumerate(FAJLOK):
        shutil.copyfile(minta / nev, cel / nev)
        ido = time.mktime((IDO_ALAP + datetime.timedelta(minutes=index)).timetuple())
        os.utime(cel / nev, (ido, ido))
    shutil.copyfile(minta / "picasa.ini", cel / ".picasa.ini")


def _bejar(gyoker):
    from PySide6.QtCore import QObject
    from PySide6.QtQuick import QQuickItem
    from shiboken6 import getCppPointer

    sor = [gyoker]
    lattam = set()
    while sor:
        elem = sor.pop(0)
        if not isinstance(elem, QObject):
            continue
        try:
            kulcs = getCppPointer(elem)[0]
        except RuntimeError:
            continue
        if kulcs in lattam:
            continue
        lattam.add(kulcs)
        yield elem
        sor.extend(elem.children())
        if isinstance(elem, QQuickItem):
            sor.extend(elem.childItems())


def _keres(gyoker, nev: str):
    talalat = next((e for e in _bejar(gyoker) if e.objectName() == nev), None)
    if talalat is None:
        raise RuntimeError(f"hiányzó elem: {nev}")
    return talalat


def _hely(elem) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        round(sarok.x()),
        round(sarok.y()),
        round(float(elem.property("width"))),
        round(float(elem.property("height"))),
    )


def _sorok_a_panelrol(qt_app, panel) -> list[tuple[str, str]]:
    """A panel MEGJELENÍTETT sorai (a ListView minden példányát létrehozatjuk)."""
    lista = _keres(panel, "propertyList")
    lista.setProperty("cacheBuffer", 100000)
    ath._var(qt_app, 30)
    delegaltak = []
    for elem in lista.property("contentItem").childItems():
        szovegek = [g for g in elem.childItems() if g.property("text") is not None]
        if len(szovegek) == 2 and elem.property("visible"):
            delegaltak.append((float(elem.property("y")), szovegek))
    sorok = [
        (str(s[0].property("text")), str(s[1].property("text")))
        for _, s in sorted(delegaltak, key=lambda par: par[0])
    ]
    lista.setProperty("cacheBuffer", 320)
    ath._var(qt_app, 10)
    return sorok


def _nincs_takaro_ablak(ablak) -> None:
    for elem in _bejar(ablak):
        if elem.property("opened") is True and elem.property("modal") is True:
            raise RuntimeError(f"modális ablak takarja a panelt: {elem.objectName()!r}")


def _semleges_utvonal() -> None:
    """A „Hely" sor valódi útvonalát a semleges mappára cseréli."""
    from picasapy.app import formatting

    eredeti = formatting.properties_entries

    def semleges(photo, *ervek):
        valodi = str(Path(photo.folder_path) / photo.name)
        return [
            (cimke, f"{SEMLEGES}/{photo.name}" if ertek == valodi else ertek)
            for cimke, ertek in eredeti(photo, *ervek)
        ]

    formatting.properties_entries = semleges


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-tulajdonsagok",
    )
    parser.add_argument("--uj-minta", action="store_true", help="a mintafájlok újragyártása")
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    minta = args.kimenet.resolve() / "minta"
    if args.uj_minta or not all((minta / nev).is_file() for nev in (*FAJLOK, "picasa.ini")):
        minta_keszit(minta, picasapy)
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)

    # az indító a saját próbaképtárát gyártaná: helyette a három mintafájl kerül be
    ath.racs.keptar_keszit = lambda keptar, _picasapy: _keptar_masol(minta, keptar)
    qt_app, state, ablak, _keptar = ath._indit(picasapy, munka)
    try:
        _meres(qt_app, state, ablak, args.kimenet.resolve())
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        from picasapy.app import application as app_mod

        app_mod._shutdown_application_qml(state, 0)


def _meres(qt_app, state, ablak, kimenet: Path) -> None:
    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtTest import QTest

    _semleges_utvonal()
    if state.controller.photos.rowCount() != len(FAJLOK):
        state.controller._reload()
        ath._var(qt_app, 30)
    if state.controller.photos.rowCount() != len(FAJLOK):
        nevek = [p.name for p in state.controller.photos.photos]
        raise RuntimeError(f"a rácsban {state.controller.photos.rowCount()} elem van: {nevek}")

    def kattints_a_bélyegre(index: int) -> None:
        terulet = next(
            e
            for e in _bejar(ablak)
            if e.objectName() == "thumbMouseArea"
            and e.parent() is not None
            and int(e.parent().property("index")) == index
        )
        x, y, sz, m = _hely(terulet)
        pont = QPointF(x + sz / 2, y + m / 2).toPoint()
        QTest.mouseMove(ablak, pont)
        qt_app.processEvents()
        QTest.mouseClick(
            ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont
        )
        ath._var(qt_app, 20)

    kattints_a_bélyegre(0)
    QTest.keyClick(ablak, Qt.Key.Key_Return, Qt.KeyboardModifier.AltModifier)
    ath._var(qt_app, 40)
    if ablak.property("activeDrawerTab") != "properties":
        raise RuntimeError("az Alt+Enter nem nyitotta meg a Tulajdonságok panelt")
    _nincs_takaro_ablak(ablak)

    fiok = _keres(ablak, "rightDrawer")
    panel = _keres(ablak, "propertiesPanel")
    # a mutató ne hagyjon rámutatást a panelen
    QTest.mouseMove(ablak, QPointF(10, 670).toPoint())
    kep = racs._var_allando_kepre(qt_app, ablak)
    kep.save(str(kimenet / "panel.png"))
    geometria = [("fiok", _hely(fiok))]
    for nev in (
        "rightDrawerHeader",
        "rightDrawerTitle",
        "rightDrawerSizeToggle",
        "rightDrawerClose",
    ):
        geometria.append((nev, _hely(_keres(fiok, nev))))
    for nev in (
        "propertiesFileTitle",
        "propertyList",
        "keywordsPropertyRow",
        "editKeywordsButton",
        "keywordsPropertyValue",
    ):
        geometria.append((nev, _hely(_keres(panel, nev))))

    sorfajl: list[str] = []
    for index, nev in enumerate(FAJLOK):
        kattints_a_bélyegre(index)
        ath._var(qt_app, 20)
        _nincs_takaro_ablak(ablak)
        cim = str(_keres(panel, "propertiesFileTitle").property("text"))
        kulcsszavak = str(_keres(panel, "keywordsPropertyValue").property("text"))
        sorok = [("@cim", cim), ("@kulcsszavak", kulcsszavak), *_sorok_a_panelrol(qt_app, panel)]
        for cimke, ertek in sorok:
            if "\t" in cimke + ertek or "\n" in cimke + ertek:
                raise RuntimeError(f"nem ábrázolható sor: {cimke!r} {ertek!r}")
            sorfajl.append(f"{nev}\t{cimke}\t{ertek}")
        if index == 0:
            geometria.extend(_delegalt_helyek(panel))
    (kimenet / "sorok.txt").write_text("\n".join(sorfajl) + "\n", encoding="utf-8")
    (kimenet / "geometria.txt").write_text(
        "".join(f"{nev} {x} {y} {sz} {m}\n" for nev, (x, y, sz, m) in geometria),
        encoding="utf-8",
    )
    print(f"kész: {len(sorfajl)} sor, {kimenet}")


def _delegalt_helyek(panel) -> list[tuple[str, tuple[int, int, int, int]]]:
    """Az első három látható adatsor helye a panel képén."""
    lista = _keres(panel, "propertyList")
    elemek = [
        e
        for e in lista.property("contentItem").childItems()
        if e.property("visible")
        and len([g for g in e.childItems() if g.property("text") is not None]) == 2
    ]
    elemek.sort(key=lambda e: float(e.property("y")))
    return [(f"sor{i}", _hely(e)) for i, e in enumerate(elemek[:3])]


if __name__ == "__main__":
    main()
