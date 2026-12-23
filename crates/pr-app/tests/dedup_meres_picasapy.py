"""A #630 Duplikátum-kereső PicasaPy-oldali offscreen mérő- és referenciakép-készítője.

1. Létrehoz egy determinisztikus közös mintakészletet (`minta/`: azonos, átméretezett,
   módosított-hasonló és eltérő képek), lefuttatja rajta a PicasaPy `find_duplicates`
   motorját és kiírja a pontos dHash-eket, csoportokat és távolságokat (`meres.txt`).
2. A PicasaPy `DedupDialog.qml` ablakát (640x520) magyar felülettel és Open Sans betűvel
   kirajzolja több állapotban (`ures`, `figyelmeztetes`, `kereses`, `talalatok`, `hiba`, `hosszunev`,
   `lenyitva`),
   és kiírja az elemek pontos geometriáját (`geometria.txt`).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software python3 \
        crates/pr-app/tests/dedup_meres_picasapy.py \
        --picasapy "$PICASAPY_ROOT" \
        --kimenet crates/pr-app/referencia/picasapy-dedup
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import time
from pathlib import Path

SZELES, MAGAS = 640, 520

QML = """
import QtQuick
import PicasaPy
DedupDialog { }
"""

GEOMETRIA_ELEMEK = (
    "dedupScopeBox",
    "dedupScanButton",
    "dedupScopeWarning",
    "dedupProgressPanel",
    "dedupProgressLabel",
    "dedupCancelButton",
    "dedupProgressBarFill",
    "dedupErrorText",
    "dedupEmptyText",
    "dedupGroupsFlick",
    "dedupGroup:0",
    "dedupGroupLabel:0",
    "dedupThumbFrame:0:0",
    "dedupThumbFrame:0:1",
    "dedupMoveButton:0",
    "dedupDeleteButton:0",
    "dedupGroup:1",
    "dedupGroupLabel:1",
    "dedupGroup:2",
    "dedupGroupLabel:2",
    "dedupCloseButton",
)

# A `hosszunev` állapot három fájlneve; a Rust-próba ugyanezekkel a nevekkel dolgozik.
HOSSZU_NEVEK = (
    "IMG_20240102_123456 (1).jpg",
    "IMG_20240102_123456 (2).jpg",
    "nyaralas_balaton_2024_vegleges_masolat.jpeg",
)


def _picasapy_src(picasapy: Path) -> Path:
    src = picasapy / "src"
    if (src / "picasapy").is_dir():
        return src
    if (picasapy / "picasapy").is_dir():
        return picasapy
    raise FileNotFoundError(f"Nem talalhato a picasapy csomag itt: {picasapy}")


def _bejar(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from _bejar(gyerek)


def mintak_keszitese(minta_mappa: Path) -> list[Path]:
    from PIL import Image, ImageDraw

    if minta_mappa.exists():
        shutil.rmtree(minta_mappa)
    minta_mappa.mkdir(parents=True, exist_ok=True)

    # A: átlós átmenet + kör + téglalap (640x480 -> redukált JPEG dekódolást is mér)
    img_a = Image.new("RGB", (640, 480))
    px = img_a.load()
    for y in range(480):
        for x in range(640):
            r = int(20 + 210 * (x / 639))
            g = int(30 + 180 * (y / 479))
            b = int(220 - 170 * ((x + y) / 1118))
            px[x, y] = (r, g, b)
    draw_a = ImageDraw.Draw(img_a)
    draw_a.ellipse((60, 60, 280, 280), fill=(250, 240, 40))
    draw_a.rectangle((360, 220, 580, 420), fill=(20, 40, 180))
    img_a.save(minta_mappa / "a1.jpg", "JPEG", quality=92)
    shutil.copyfile(minta_mappa / "a1.jpg", minta_mappa / "a2.jpg")

    img_a_small = img_a.resize((160, 120), Image.Resampling.BILINEAR)
    img_a_small.save(minta_mappa / "a3_kicsi.jpg", "JPEG", quality=75)

    # C: külön minta átméretezett + sarkon módosított párral (nem 0 távolság, de <= 10)
    img_c = Image.new("RGB", (320, 240))
    px_c = img_c.load()
    for y in range(240):
        for x in range(320):
            r = int(230 - 200 * (x / 319))
            g = int(200 - 150 * (y / 239))
            b = int(40 + 190 * (x / 319))
            px_c[x, y] = (r, g, b)
    draw_c = ImageDraw.Draw(img_c)
    draw_c.polygon([(160, 20), (290, 210), (30, 210)], fill=(25, 190, 80))
    img_c.save(minta_mappa / "c1.png", "PNG")

    img_c_mod = img_c.resize((160, 120), Image.Resampling.BICUBIC)
    draw_cm = ImageDraw.Draw(img_c_mod)
    draw_cm.rectangle((100, 5, 155, 45), fill=(240, 240, 240))
    img_c_mod.save(minta_mappa / "c2_mod.jpg", "JPEG", quality=82)

    # B: sakktábla (teljesen eltérő, nem csoportosul)
    img_b = Image.new("RGB", (320, 240))
    px_b = img_b.load()
    for y in range(240):
        for x in range(320):
            if ((x // 40) + (y // 40)) % 2 == 0:
                px_b[x, y] = (240, 240, 240)
            else:
                px_b[x, y] = (15, 15, 15)
    img_b.save(minta_mappa / "b1.jpg", "JPEG", quality=90)

    return sorted(minta_mappa.iterdir())


def meres_kiirasa(minta_mappa: Path, utak: list[Path], meres_fajl: Path) -> dict:
    from picasapy.dedup import compute_dhash, find_duplicates, hamming_distance

    sorok = []
    dhashek = {}
    for p in utak:
        h = compute_dhash(p)
        dhashek[p.name] = h
        sorok.append(f"dhash\t{p.name}\t{h:#018x}\t{h}")

    for i, p1 in enumerate(utak):
        for p2 in utak[i + 1 :]:
            d = hamming_distance(dhashek[p1.name], dhashek[p2.name])
            sorok.append(f"dist\t{p1.name}\t{p2.name}\t{d}")

    jelentes = find_duplicates(utak)
    for g in jelentes.exact_groups:
        nevek = ",".join(p.name for p in g.paths)
        sorok.append(f"exact\t{g.content_hash}\t{nevek}")
    for g in jelentes.similar_groups:
        nevek = ",".join(p.name for p in g.paths)
        sorok.append(f"similar\t{g.max_distance}\t{nevek}")

    meres_fajl.write_text("\n".join(sorok) + "\n", encoding="utf-8")
    return {"dhashek": dhashek, "jelentes": jelentes}


def kepet_keszit(picasapy: Path, kimenet: Path) -> None:
    src = _picasapy_src(picasapy)
    sys.path.insert(0, str(src))
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    kimenet.mkdir(parents=True, exist_ok=True)

    minta_mappa = kimenet / "minta"
    utak = mintak_keszitese(minta_mappa)
    eredmeny = meres_kiirasa(minta_mappa, utak, kimenet / "meres.txt")
    jelentes = eredmeny["jelentes"]

    from picasapy.app import application as app_mod
    from PySide6.QtCore import Property, QObject, QPoint, QPointF, Qt, QUrl, Signal, Slot
    from PySide6.QtGui import QGuiApplication, QImage
    from PySide6.QtQml import QQmlComponent, QQmlEngine
    from PySide6.QtQuick import QQuickImageProvider
    from PySide6.QtTest import QTest

    class MintaThumbProvider(QQuickImageProvider):
        def __init__(self, kepek: dict[str, Path]) -> None:
            super().__init__(QQuickImageProvider.ImageType.Image)
            self._kepek = kepek

        def requestImage(self, img_id: str, size, requested_size):
            tiszta = img_id.split("?", 1)[0]
            ut = self._kepek.get(tiszta)
            if ut is None:
                return QImage()
            kep = QImage(str(ut))
            if not kep.isNull():
                kep = kep.scaled(144, 144, Qt.AspectRatioMode.KeepAspectRatio, Qt.TransformationMode.SmoothTransformation)
            return kep

    class Vezerlo(QObject):
        @Property(str, constant=True)
        def currentFolder(self):
            return str(minta_mappa)

    class DedupVezerlo(QObject):
        scanStarted = Signal()
        scanProgress = Signal(str, int, int)
        scanFinished = Signal("QVariantList")
        scanCancelled = Signal()
        scanFailed = Signal(str)
        itemResolved = Signal(str)
        photoRelocated = Signal(str, str)
        operationFailed = Signal(str, str)

        @Slot()
        def cancelScan(self):
            pass

        @Slot()
        def releaseThumbnails(self):
            pass

        @Slot()
        def scanForDuplicates(self):
            pass

        @Slot(str)
        def scanFolder(self, _folder):
            pass

        @Slot("QVariantList")
        def scanSelection(self, _paths):
            pass

    QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
    app_mod.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy"])
    app_mod._install_ui_font(qt_app)
    if app_mod._install_translator(qt_app, "hu") is None:
        raise RuntimeError("a magyar forditas nem toltheto be")

    thumb_map = {str(-1_000_000 - i): p for i, p in enumerate(utak)}
    path_to_id = {str(p): -1_000_000 - i for i, p in enumerate(utak)}

    motor = QQmlEngine()
    motor.addImportPath(str(src / "picasapy" / "app" / "qml"))
    motor.addImageProvider("thumbs", MintaThumbProvider(thumb_map))
    vezerlo = Vezerlo()
    dedup_vezerlo = DedupVezerlo()
    motor.rootContext().setContextProperty("controller", vezerlo)
    motor.rootContext().setContextProperty("dedupController", dedup_vezerlo)

    komponens = QQmlComponent(motor)
    komponens.setData(QML.encode("utf-8"), QUrl.fromLocalFile(str(src / "meres.qml")))
    ablak = komponens.create()
    if ablak is None:
        raise RuntimeError(komponens.errorString())

    def porog(masodperc: float) -> None:
        hatarido = time.monotonic() + masodperc
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            time.sleep(0.02)

    def mentes(nev: str, geometria_sorok: list[str] | None = None) -> None:
        porog(0.4)
        kep = ablak.grabWindow()
        if (kep.width(), kep.height()) != (SZELES, MAGAS):
            raise RuntimeError(f"varatlan kepmeret ({nev}): {kep.width()}x{kep.height()}")
        kep.save(str(kimenet / f"picasapy-dedup-{nev}.png"))
        if geometria_sorok is not None:
            elemek = {e.objectName(): e for e in _bejar(ablak.contentItem()) if e.objectName()}
            for elem_nev in GEOMETRIA_ELEMEK:
                elem = elemek.get(elem_nev)
                if elem is None:
                    continue
                sarok = elem.mapToScene(QPointF(0, 0))
                geometria_sorok.append(
                    f"{nev}\t{elem_nev}\tx={sarok.x():.1f}\ty={sarok.y():.1f}\t"
                    f"sz={elem.width():.1f}\tm={elem.height():.1f}\tvis={int(elem.isVisible())}"
                )

    geom: list[str] = []

    ablak.setProperty("visible", True)
    # 1. Üres állapot (nincs találat)
    ablak.setProperty("scopeIndex", 1)
    ablak.setProperty("scanning", False)
    ablak.setProperty("groups", [])
    ablak.setProperty("lastError", "")
    mentes("ures", geom)

    # 2. Teljes könyvtár figyelmeztetés
    ablak.setProperty("scopeIndex", 2)
    mentes("figyelmeztetes", geom)

    # 3. Keresés folyamatban (haladásjelző + Mégse)
    ablak.setProperty("scopeIndex", 1)
    ablak.setProperty("scanning", True)
    ablak.setProperty("progressPhase", "phash")
    ablak.setProperty("progressDone", 3)
    ablak.setProperty("progressTotal", 6)
    mentes("kereses", geom)

    # 4. Találatok (pontos + hasonló csoportok valódi bélyegképekkel)
    groups = []
    for g in jelentes.exact_groups:
        groups.append(
            {
                "kind": "exact",
                "maxDistance": -1,
                "items": [
                    {"path": str(p), "thumbUrl": f"image://thumbs/{path_to_id[str(p)]}"}
                    for p in g.paths
                ],
            }
        )
    for g in jelentes.similar_groups:
        groups.append(
            {
                "kind": "similar",
                "maxDistance": g.max_distance,
                "items": [
                    {"path": str(p), "thumbUrl": f"image://thumbs/{path_to_id[str(p)]}"}
                    for p in g.paths
                ],
            }
        )
    ablak.setProperty("scanning", False)
    ablak.setProperty("groups", groups)
    mentes("talalatok", geom)

    # 5. Hibaüzenet
    ablak.setProperty(
        "lastError",
        'Ez a kép már a „Duplikátumok” mappában van; helyben hagyva, nehogy a mappa önmagába ágyazódjon.',
    )
    mentes("hiba", geom)

    # 6. Hosszú fájlnevek: a 72 képpontos névmező középen rövidít (`ElideMiddle`)
    hosszu_kep = f"image://thumbs/{path_to_id[str(utak[0])]}"
    ablak.setProperty("lastError", "")
    ablak.setProperty(
        "groups",
        [
            {
                "kind": "exact",
                "maxDistance": -1,
                "items": [
                    {"path": str(minta_mappa / nev), "thumbUrl": hosszu_kep}
                    for nev in HOSSZU_NEVEK
                ],
            }
        ],
    )
    mentes("hosszunev")

    # 7. Lenyitott hatókörlista az üres állapot fölött. A végén áll, hogy a lenyitás után megmaradó
    # fókusz a többi képet ne változtassa. Valódi kattintás nyitja, mert a programozott `open()`
    # nem jelöl ki sort.
    ablak.setProperty("groups", [])
    ablak.setProperty("scopeIndex", 1)
    porog(0.4)
    elemek = {e.objectName(): e for e in _bejar(ablak.contentItem()) if e.objectName()}
    doboz = elemek["dedupScopeBox"]
    kozep = doboz.mapToScene(QPointF(doboz.width() / 2, doboz.height() / 2))
    pont = QPoint(round(kozep.x()), round(kozep.y()))
    QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    mentes("lenyitva")

    (kimenet / "geometria.txt").write_text("\n".join(geom) + "\n", encoding="utf-8")
    ablak.setProperty("visible", False)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", ".")),
        help="a PicasaPy forras vagy gyoker utvonala",
    )
    parser.add_argument("--kimenet", type=Path, required=True, help="kimeneti mappa")
    args = parser.parse_args()
    kepet_keszit(args.picasapy.expanduser().resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
