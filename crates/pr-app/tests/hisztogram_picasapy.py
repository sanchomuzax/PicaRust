"""A #611 mért 16x16-os RGB-mintája és PicasaPy offscreen képmérője.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
      "$HOME/Documents/PicasaPy/.venv/bin/python" \
      crates/pr-app/tests/hisztogram_picasapy.py \
      --munka .tmp/hisztogram-picasapy \
      --kimenet crates/pr-app/referencia/picasapy-hisztogram

Az EXIF-összevetéshez add meg a `--exif-minta` kapcsolót, és használj külön
kimeneti könyvtárat (`picasapy-hisztogram-exif`).
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

SAMPLE_SZEL = 16
ABLAKMAGASSAGOK = (675, 680, 685)
EREDETI_KEPTAR_KESZIT = racs.keptar_keszit
EXIF_MINTA = False


def meresi_minta():
    import numpy as np

    kep = np.empty((SAMPLE_SZEL, SAMPLE_SZEL, 3), dtype=np.uint8)
    for y in range(SAMPLE_SZEL):
        for x in range(SAMPLE_SZEL):
            ertek = y * SAMPLE_SZEL + x
            kep[y, x] = (ertek, ertek // 2, (ertek // 4) * 4)
    return kep


def keptar_keszit(gyoker: Path, _picasapy: Path):
    from PIL import Image

    kepek = EREDETI_KEPTAR_KESZIT(gyoker, _picasapy)
    regi_ut = gyoker / "2024-nyar" / "kep-0.jpg"
    ut = gyoker / "2024-nyar" / "kep-0.png"
    minta = meresi_minta()
    nagy = minta.repeat(32, axis=0).repeat(32, axis=1)
    exif = None
    if EXIF_MINTA:
        from PIL import TiffImagePlugin

        exif = Image.Exif()
        exif[0x010F] = "NIKON CORPORATION"
        exif[0x0110] = "NIKON D850"
        exif_ifd = exif.get_ifd(0x8769)
        exif_ifd[0x829A] = TiffImagePlugin.IFDRational(2, 5)
        exif_ifd[0x829D] = TiffImagePlugin.IFDRational(28, 10)
        # egyértékű ISO: a többértékűt a PicasaPy kihagyja (ld. `kamera_exif_picasapy.py`)
        exif_ifd[0x8827] = 100
        exif_ifd[0x920A] = TiffImagePlugin.IFDRational(35, 1)
        exif_ifd[0xA405] = 24
        exif[0x8769] = exif_ifd
    Image.fromarray(nagy, mode="RGB").save(ut, format="PNG", exif=exif)
    regi_ut.unlink()
    ido = 1_700_000_000
    os.utime(ut, (ido, ido))
    return kepek


#: A ritkítás mérőképei: 500 000 képpontig minden képpont számít, fölötte minden n-edik.
RITKITAS_MERETEK = ((1000, 500), (1000, 600), (2000, 1500))


def ritkitas_minta(szel: int, mag: int):
    """Olyan kép, amelynek görbéjéből kiolvasható, mely képpontok számítanak: a vörös a
    képpont 4-es maradékait, a zöld 64 oszlopsávot, a kék 80 sorsávot kódol. A sávok
    binje nem telik be, ezért az értékük a mintavett képpontok számát is elárulja."""
    import numpy as np

    y, x = np.mgrid[0:mag, 0:szel]
    kep = np.empty((mag, szel, 3), dtype=np.uint8)
    kep[:, :, 0] = 10 + 16 * (x % 4) + 64 * (y % 4)
    kep[:, :, 1] = 4 * (x * 64 // szel)
    kep[:, :, 2] = 3 * (y * 80 // mag)
    return kep


def ritkitas_merese(kimenet: Path) -> None:
    from picasapy.app.histogram_helper import compute_rgb_histogram

    sorok = []
    for szel, mag in RITKITAS_MERETEK:
        meres = compute_rgb_histogram(ritkitas_minta(szel, mag))
        for csatorna in ("r", "g", "b"):
            for index, ertek in enumerate(meres[csatorna]):
                if ertek:
                    sorok.append(f"{szel}x{mag}\t{csatorna}\t{index}\t{ertek:.17g}\n")
    (kimenet / "ritkitas-meres.tsv").write_text("".join(sorok), encoding="utf-8")
    print(f"picasapy_ritkitas sorok={len(sorok)}")


def varj(qt_app, feltetel, leiras: str, masodperc: float = 10.0):
    hatarido = time.monotonic() + masodperc
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        if feltetel():
            return
        time.sleep(0.05)
    raise RuntimeError(f"időtúllépés: {leiras}")


def qml_vizualis_elem(gyoker, nev: str, index: int | None = None):
    """Keresés a QQuickItem vizuális fáján, a ListView-delegátumokkal együtt."""
    vizsgalando = [gyoker]
    while vizsgalando:
        elem = vizsgalando.pop()
        if elem.objectName() == nev:
            szulo = elem.parentItem()
            if index is None or (szulo is not None and szulo.property("index") == index):
                return elem
        vizsgalando.extend(elem.childItems())
    return None


def qml_vizualis_elemek(gyoker):
    elemek = []
    vizsgalando = [gyoker]
    while vizsgalando:
        elem = vizsgalando.pop()
        elemek.append(elem)
        vizsgalando.extend(elem.childItems())
    return elemek


def kepeket_keszit(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from picasapy.app.histogram_helper import compute_rgb_histogram

    kimenet.mkdir(parents=True, exist_ok=True)
    (kimenet / "geometria.txt").write_text("", encoding="utf-8")
    minta = meresi_minta()
    meres = compute_rgb_histogram(minta)
    assert all(abs(ertek - 1 / 6) < 1e-12 for ertek in meres["r"])
    assert all(abs(ertek - 1 / 3) < 1e-12 for ertek in meres["g"][:128])
    assert all(meres["g"][128 + i] == 0 for i in range(128))
    assert all(abs(meres["b"][i] - (2 / 3 if i % 4 == 0 else 0)) < 1e-12 for i in range(256))
    print("picasapy_minta R[0]=1/6 G[0]=1/3 B[0]=2/3")
    (kimenet / "hisztogram-meres.tsv").write_text(
        "".join(
            f"{csatorna}\t{index}\t{ertek:.17g}\n"
            for csatorna in ("r", "g", "b")
            for index, ertek in enumerate(meres[csatorna])
        ),
        encoding="utf-8",
    )

    ritkitas_merese(kimenet)

    racs.keptar_keszit = keptar_keszit
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    # az ablak minimális magassága a rácsban és nyitott nézővel (`Main.qml` `minimumHeight`)
    minimumok = {"racs": {round(ablak.minimumHeight())}, "nezo": set()}
    if EXIF_MINTA:
        from picasapy.metadata.reader import _camera

        normalizalas = (
            "NIKON CORPORATION\tNIKON D850\t"
            + str(_camera("NIKON CORPORATION", "NIKON D850"))
            + "\n"
            + "nikon corporation\tnikon d850\t"
            + str(_camera("nikon corporation", "nikon d850"))
            + "\n"
        )
        (kimenet / "kamera-normalizalas.txt").write_text(
            normalizalas, encoding="utf-8"
        )
        print("picasapy_kamera_normalizalas=" + repr(normalizalas))

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    try:
        for magassag in ABLAKMAGASSAGOK:
            ablak.resize(1000, magassag)
            varj(qt_app, lambda: round(ablak.height()) == magassag, "ablakméret")
            varj(qt_app, lambda: round(ablak.width()) == 1000, "ablakszélesség")
            varj(
                qt_app,
                lambda: state.controller.photos.rowCount() > 0,
                "a képmodell betöltése",
            )
            ablak.setProperty("selectedIndexes", [0])
            ablak.setProperty("selectedIndex", 0)
            racs._var_allando_kepre(qt_app, ablak)

            cel = qml_vizualis_elem(ablak.contentItem(), "thumbMouseArea", 0)
            if cel is None:
                racs_kep = racs._var_allando_kepre(qt_app, ablak)
                racs_kep.save(str(munka / "racs-debug.png"))
                nevek = [
                    str(elem.objectName())
                    for elem in ablak.findChildren(QObject)
                    if elem.objectName()
                ]
                grid = ablak.findChild(QObject, "photoGrid")
                csoportok = state.controller.feedGroups
                feed_adat = grid.property("model") if grid is not None else None
                raise RuntimeError(
                    "a rács thumbMouseArea eleme nem található; "
                    f"photoGrid={grid is not None}; photos={state.controller.photos.rowCount()}; "
                    f"grid.count={grid.property('count') if grid else None}; "
                    f"feedGroups={csoportok}; model={feed_adat}; "
                    f"currentFolder={state.controller.currentFolder}; "
                    f"QML elemek: {nevek[:80]}"
                )
            sarok = cel.mapToScene(QPointF(0, 0))
            pont = QPoint(
                round(float(sarok.x()) + float(cel.property("width")) / 2),
                round(float(sarok.y()) + float(cel.property("height")) / 2),
            )
            QTest.mouseDClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)

            viewer = None
            varj(
                qt_app,
                lambda: ablak.findChild(QObject, "photoViewer") is not None,
                "a képnéző megnyitása dupla kattintással",
            )
            viewer = ablak.findChild(QObject, "photoViewer")
            varj(
                qt_app,
                lambda: bool(state.edit_controller._photo_id),
                "a szerkesztett előnézet betöltése",
            )
            doboz = qml_vizualis_elem(ablak.contentItem(), "viewerHistogramBox")
            if doboz is None:
                raise RuntimeError("a HistogramBox nem található a képnézőben")
            adat = doboz.property("histogramData")
            if not adat or len(adat.get("r", [])) != 256:
                raise RuntimeError("a PicasaPy hisztogram nem töltődött be")
            minimumok["nezo"].add(round(ablak.minimumHeight()))

            kep = racs._var_allando_kepre(qt_app, ablak)
            cel_kep = kimenet / f"picasapy-hisztogram-{magassag}.png"
            if not kep.save(str(cel_kep)):
                raise RuntimeError(f"a képernyőkép nem menthető: {cel_kep}")
            if EXIF_MINTA:
                (kimenet / "hisztogram-exif-minta.png").write_bytes(
                    (munka / "keptar" / "2024-nyar" / "kep-0.png").read_bytes()
                )
                osszefoglalo = str(doboz.property("cameraSummary"))
                if not osszefoglalo:
                    raise RuntimeError("a PicasaPy nem olvasta be a szintetikus EXIF-adatokat")
                (kimenet / "kamera-osszefoglalo.txt").write_text(
                    osszefoglalo + "\n", encoding="utf-8"
                )
                print("picasapy_kamera_osszefoglalo=" + repr(osszefoglalo))
                cella_sorok = []
                for elem in qml_vizualis_elemek(doboz):
                    if elem.objectName() not in ("cameraCellLeft", "cameraCellRight"):
                        continue
                    sor = (
                        f"{elem.objectName()} text={elem.property('text')!r} "
                        f"lineCount={elem.property('lineCount')} "
                        f"truncated={elem.property('truncated')} "
                        f"height={elem.property('height')} "
                        f"implicitHeight={elem.property('implicitHeight')}"
                    )
                    cella_sorok.append(sor)
                (kimenet / "kamera-cellak.txt").write_text(
                    "\n".join(cella_sorok) + "\n", encoding="utf-8"
                )
                print("\n".join(cella_sorok))
            sarok = doboz.mapToScene(QPointF(0, 0))
            geometria = (
                f"{magassag} {round(sarok.x())} {round(sarok.y())} "
                f"{round(doboz.property('width'))} {round(doboz.property('height'))}\n"
            )
            with (kimenet / "geometria.txt").open("a", encoding="utf-8") as fajl:
                fajl.write(geometria)
            print(
                f"picasapy ablak={magassag}: hisztogram="
                f"({round(sarok.x())},{round(sarok.y())},"
                f"{round(doboz.property('width'))}x{round(doboz.property('height'))})"
            )
            QTest.keyClick(ablak, Qt.Key.Key_Escape)
            varj(
                qt_app,
                lambda: not bool(viewer.property("visible")),
                "vissza a rácsba",
            )
        if any(len(ertekek) != 1 for ertekek in minimumok.values()):
            raise RuntimeError(f"az ablak minimális magassága nem állandó: {minimumok}")
        (kimenet / "ablak-minimum.txt").write_text(
            "".join(f"{nev} {min(ertekek)}\n" for nev, ertekek in minimumok.items()),
            encoding="utf-8",
        )
        print(f"picasapy_ablak_minimum={minimumok}")
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path.home() / "Documents" / "PicasaPy")
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--exif-minta",
        action="store_true",
        help="szintetikus EXIF-adatú, többértékű ISO-jú mérőképet készít",
    )
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "referencia" / "picasapy-hisztogram",
    )
    args = parser.parse_args()
    global EXIF_MINTA
    EXIF_MINTA = args.exif_minta
    kepeket_keszit(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
