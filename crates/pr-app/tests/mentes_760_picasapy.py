"""A #760 PicasaPy-referenciái: az egymás alatti két értesítő, a csúszás és a halványulás
mért mintái, valamint a „Másolat mentése” kimenete ugyanarra a szerkesztett képre.

A kimeneti mappába kerül:

* ``ketto_cella.png``: a lebegő sáv ablaka két mentés után (247x90),
* ``negy_cella.png`` és ``negy_meres.txt``: négy egyidejű értesítés képe (247x180) és a sáv
  ablakának helye a képernyőhöz képest (``--csak-negy``: csak ez készül el),
* ``meres.txt``: a be- és kicsúszás, a halványulás mintái (idő, hely, átlátszóság),
* ``eset-<név>/``: ``forras.jpg``, ``picasa.ini`` és a PicasaPy ``mentett.jpg``-je.
"""

from __future__ import annotations

import argparse
import shutil
import sys
from pathlib import Path

#: eset neve -> a ``.picasa.ini`` szakaszának sorai
ESETEK = {
    "forgatott-szepia": "rotate=rotate(1)\nfilters=sepia=1;\n",
    "tukrozott-fekete-feher": "flipped=flipped(1)\nfilters=bw=1;\n",
    "vagott-javitott": (
        "crop=rect64(20002000e000e000)\n"
        "filters=crop64=1,20002000e000e000;enhance=1;\n"
    ),
}
CIM = "A másolat mentve"
TIPP = "a megtekintéshez kattintson ide"


def forras_kep(ut: Path) -> None:
    """320x240 képpontos, ismétlődés nélküli minta: színátmenet és néhány folt."""
    import cv2
    import numpy as np

    y, x = np.mgrid[0:240, 0:320].astype(np.float32)
    kep = np.dstack(
        [
            40 + x * 0.55,
            30 + y * 0.8,
            60 + (x + y) * 0.3,
        ]
    )
    for kozep_x, kozep_y, sugar, szin in (
        (70, 60, 34, (30, 60, 220)),
        (210, 150, 52, (200, 180, 40)),
        (260, 50, 24, (240, 240, 240)),
    ):
        folt = (x - kozep_x) ** 2 + (y - kozep_y) ** 2 < sugar**2
        kep[folt] = szin
    sikeres, adat = cv2.imencode(
        ".jpg", np.clip(kep, 0, 255).astype(np.uint8), [cv2.IMWRITE_JPEG_QUALITY, 95]
    )
    if not sikeres:
        raise RuntimeError("a forráskép nem kódolható")
    ut.write_bytes(adat.tobytes())


def mentesek(gyoker: Path, kimenet: Path) -> None:
    """A ``SaveCopyMixin._save_copies`` munkájának Qt nélküli útja, esetenként."""
    from picasapy.app.save_render import _render_for_save
    from picasapy.edit.save_copy import save_copy
    from picasapy.edit.session import EditSession

    for nev, sorok in ESETEK.items():
        mappa = kimenet / f"eset-{nev}"
        shutil.rmtree(mappa, ignore_errors=True)
        mappa.mkdir(parents=True)
        forras = mappa / "forras.jpg"
        forras_kep(forras)
        (mappa / ".picasa.ini").write_text(f"[forras.jpg]\n{sorok}", encoding="utf-8")
        mezok = dict(
            sor.split("=", 1) for sor in sorok.splitlines() if "=" in sor
        )
        forgatas = int(mezok.get("rotate", "rotate(0)").split("(")[1].rstrip(")"))
        tukrozes = int(mezok.get("flipped", "flipped(0)").split("(")[1].rstrip(")"))
        lanc = mezok.get("filters", "")
        kep = _render_for_save(forras, forgatas, lanc, tukrozes)
        eredmeny = save_copy(forras, kep, EditSession.from_value(lanc))
        cel = Path(eredmeny.target_path)
        cel.replace(mappa / "mentett.jpg")
        # a repóba rejtett fájl nélkül kerül, a próba átnevezi
        (mappa / ".picasa.ini").replace(mappa / "picasa.ini")
        print(f"eset {nev}: {kep.shape[1]}x{kep.shape[0]}")


def sav_epitese(gyoker: Path):
    """A valódi ``PicasaNotifier``, a program betűjével és stílusával."""
    from PySide6.QtCore import QUrl
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlComponent, QQmlEngine

    import picasapy.app.application as alkalmazas

    if not Path(alkalmazas.__file__).resolve().is_relative_to(gyoker):
        raise RuntimeError(f"Nem a mért PicasaPy töltődött be: {alkalmazas.__file__}")
    alkalmazas.allitsd_be_a_stilust()
    qt_app = QGuiApplication.instance() or QGuiApplication([])
    alkalmazas._install_ui_font(qt_app)

    motor = QQmlEngine()
    motor.addImportPath(str(alkalmazas._APP_DIR / "qml"))
    komponens = QQmlComponent(motor)
    komponens.setData(b"import QtQuick\nimport PicasaPy 1.0\nPicasaNotifier {}", QUrl())
    sav = komponens.create()
    if sav is None:
        raise RuntimeError("A PicasaNotifier nem épült fel: " + komponens.errorString())
    # a komponens nélkül a Python a sáv C++ objektumát is eldobja
    sav.komponens = komponens
    return qt_app, motor, sav


def ertesit(sav) -> None:
    from PySide6.QtCore import Q_ARG, QMetaObject, Qt

    QMetaObject.invokeMethod(
        sav,
        "notify",
        Qt.DirectConnection,
        Q_ARG("QVariant", "save-copy"),
        Q_ARG("QVariant", CIM),
        Q_ARG("QVariant", TIPP),
        Q_ARG("QVariant", "/tmp/kep-001.jpg"),
    )


def negy_cella(gyoker: Path, kimenet: Path) -> None:
    """Négy egyidejű értesítés: hol áll a sáv ablaka, és mennyi látszik a negyedikből."""
    from PySide6.QtTest import QTest

    qt_app, motor, sav = sav_epitese(gyoker)
    for _ in range(4):
        ertesit(sav)
    QTest.qWait(1200)
    kep = sav.grabWindow()
    if kep.isNull() or not kep.save(str(kimenet / "negy_cella.png")):
        raise RuntimeError("A PicasaPy négy értesítőjének képe nem menthető")
    kepernyo = sav.screen().geometry()
    munka = sav.screen().availableGeometry()
    ablak_alja = sav.y() + sav.height()
    negyedik_teteje = sav.y() + 3 * 45
    sorok = [
        f"kepernyo={kepernyo.width()}x{kepernyo.height()}",
        f"munkaterulet={munka.width()}x{munka.height()}",
        f"ablak x={sav.x()} y={sav.y()} szel={sav.width()} mag={sav.height()}",
        f"ablak_alja={ablak_alja} negyedik_cella_y={negyedik_teteje}..{negyedik_teteje + 45}",
        f"kepernyon_kivul={max(0, ablak_alja - kepernyo.height())}",
    ]
    (kimenet / "negy_meres.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))
    sav.close()
    motor.deleteLater()
    qt_app.processEvents()


def ertesito(gyoker: Path, kimenet: Path) -> None:
    """A valódi ``PicasaNotifier`` két értesítővel, mintavétellel és képpel."""
    from PySide6.QtCore import QElapsedTimer
    from PySide6.QtTest import QTest

    qt_app, motor, sav = sav_epitese(gyoker)

    def oszlop():
        return next(
            elem
            for elem in sav.contentItem().childItems()
            if elem.metaObject().indexOfProperty("move") >= 0
        )

    def cellak():
        return [
            elem
            for elem in oszlop().childItems()
            if elem.objectName().startswith("notifierCell")
        ]

    def mintak(cim: str, hossz_ms: int) -> list[str]:
        ora = QElapsedTimer()
        ora.start()
        sorok = []
        while ora.elapsed() <= hossz_ms:
            QTest.qWait(25)
            helyek = ",".join(f"{cella.x():.0f}/{cella.y():.0f}" for cella in cellak())
            sorok.append(
                f"{cim} t={ora.elapsed()} cellak=[{helyek}] "
                f"atlatszosag={oszlop().opacity():.2f} lathato={sav.isVisible()} "
                f"magas={sav.height()}"
            )
        return sorok

    meres = []
    ertesit(sav)
    meres += mintak("be1", 700)
    ertesit(sav)
    meres += mintak("be2", 700)
    kep = sav.grabWindow()
    if kep.isNull() or not kep.save(str(kimenet / "ketto_cella.png")):
        raise RuntimeError("A PicasaPy értesítőinek képe nem menthető")
    # a 6 másodperces élet vége: az első cella előbb megy, a második utána
    meres += mintak("elet", 6200)
    (kimenet / "meres.txt").write_text("\n".join(meres) + "\n", encoding="utf-8")
    print(f"PicasaPy értesítő: {kep.width()}x{kep.height()}, {len(meres)} minta")
    sav.close()
    motor.deleteLater()
    qt_app.processEvents()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    parser.add_argument("--csak-negy", action="store_true")
    args = parser.parse_args()
    gyoker = args.picasapy.resolve()
    sys.path.insert(0, str(gyoker / "src"))
    args.kimenet.mkdir(parents=True, exist_ok=True)
    if not args.csak_negy:
        ertesito(gyoker, args.kimenet)
        mentesek(gyoker, args.kimenet)
    negy_cella(gyoker, args.kimenet)


if __name__ == "__main__":
    main()
