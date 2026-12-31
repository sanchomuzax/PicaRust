"""A mappamenü Névcímkék hozzáadása pontjának PicasaPy-viselkedése (#986).

Valódi egérkattintásokkal méri, mely képek kerülnek az arckereső elé, mi történik a második
kattintásra (futó keresés közben is), és mit lát a felhasználó hiányzó arcmodellnél. A mért
sorok a `viselkedes.txt` fájlba kerülnek; a PicaRust próbái ezt követik.
"""

import os
import signal

signal.alarm(300)

import argparse
import logging
import shutil
import sys
import time
from pathlib import Path

ITT = Path(__file__).resolve().parent
sys.path.insert(0, str(ITT.parents[1] / "tests"))

import athelyezes_kep_picasapy as inditas

NEVES_ARC = "rect64(3f845bcb59418507),1a2b3c4d5e6f7788"
NEVTELEN_ARC = "rect64(3f845bcb59418507),0"
MELLOZOTT_ARC = "rect64(3f845bcb59418507),ffffffffffffffff"

MAPPAK = {
    "cel": ("a.jpg", "b-neves.jpg", "c-video.mov", "d-nevtelen.jpg", "e-mellozott.jpg"),
    "masik": ("m1.jpg", "m2.jpg"),
    "kizart": ("k1.jpg",),
    "lassu": ("l1.jpg", "l2.jpg", "l3.jpg", "l4.jpg"),
    "uj": ("u1.jpg",),
}


def keptar_keszit(gyoker: Path, _picasapy: Path, *_args) -> None:
    from PIL import Image
    from PySide6.QtCore import QSettings

    for mappa, nevek in MAPPAK.items():
        (gyoker / mappa).mkdir(parents=True, exist_ok=True)
        for sorszam, nev in enumerate(nevek):
            ut = gyoker / mappa / nev
            if ut.suffix == ".mov":
                ut.write_bytes(b"\x00\x00\x00\x14ftypqt  ")
            else:
                Image.new("RGB", (64 + sorszam, 48), (90, 120, 150)).save(ut, "JPEG")
    (gyoker / "cel" / ".picasa.ini").write_text(
        f"[b-neves.jpg]\nfaces={NEVES_ARC}\n"
        f"[d-nevtelen.jpg]\nfaces={NEVTELEN_ARC}\n"
        f"[e-mellozott.jpg]\nfaces={MELLOZOTT_ARC}\n",
        encoding="utf-8",
    )
    # az induláskori önműködő keresés ne előzze meg a kattintást
    beallitas = QSettings("PicasaPy", "PicasaPy")
    beallitas.setValue("faces/automaticDetection", False)
    beallitas.sync()


class Detektor:
    """Arcot nem talál; a késleltetéssel a futó keresés közben lehet kattintani."""

    def __init__(self, available: bool) -> None:
        self.available = available
        self.kesleltetes = 0.0

    def detect(self, _kep):
        time.sleep(self.kesleltetes)
        return ()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    args = parser.parse_args()
    munka = args.munka.resolve()
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True)
    inditas.racs.keptar_keszit = keptar_keszit
    app, state, window, keptar = inditas._indit(args.picasapy.resolve(), munka)

    from PySide6.QtCore import Q_ARG, QMetaObject, QObject, QPointF, QSettings, Qt
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtTest import QTest

    naplo: list[str] = []
    esemenyek: list[str] = []
    feldolgozott: list[str] = []

    class Gyujto(logging.Handler):
        def emit(self, rekord):
            if "arcfelismer" in rekord.getMessage():
                naplo.append(f"{rekord.levelname}: {rekord.getMessage().split(':')[0]}")

    logging.getLogger().addHandler(Gyujto())

    scanner = state.engine.rootContext().contextProperty("faceScanController")
    scanner._settings = QSettings(str(munka / "arc.ini"), QSettings.Format.IniFormat)
    scanner.setSuggestionsEnabled(False)
    scanner.setAutomaticDetectionEnabled(False)
    detektor = Detektor(True)
    scanner._detector = detektor
    eredeti = scanner._detect

    def rogzit(ut, **kulcsszavas):
        feldolgozott.append(f"{ut.parent.name}/{ut.name}")
        return eredeti(ut, **kulcsszavas)

    scanner._detect = rogzit
    scanner.scanStarted.connect(lambda: esemenyek.append("scanStarted"))
    scanner.scanCancelled.connect(lambda: esemenyek.append("scanCancelled"))
    scanner.modelUnavailable.connect(lambda: esemenyek.append("modelUnavailable"))
    scanner.scanFinished.connect(
        lambda talalt, vizsgalt: esemenyek.append(f"scanFinished({talalt},{vizsgalt})")
    )
    state.controller.setFaceDetectionEnabled(str(keptar / "kizart"), False)
    inditas._var(app, 20)

    pane = window.findChild(QObject, "folderPane")

    kattintasok: list[str] = []

    def nyit(mappa: str) -> None:
        QMetaObject.invokeMethod(
            pane,
            "openFolderContextMenu",
            Qt.ConnectionType.DirectConnection,
            Q_ARG("QVariant", str(keptar / mappa)),
        )
        inditas._var(app, 30)

    def kattint(mappa: str) -> None:
        nyit(mappa)
        tetel = window.findChild(QObject, "folderMenuAddNameTags")
        if not tetel.property("visible") or not tetel.property("enabled"):
            raise RuntimeError(f"a tétel nem kattintható: {mappa}")
        kozep = tetel.mapToScene(
            QPointF(tetel.width() / 2, tetel.height() / 2)
        ).toPoint()
        QTest.mouseMove(tetel.window(), kozep, 10)
        inditas._var(app, 5)
        QTest.mouseClick(
            tetel.window(),
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            kozep,
        )
        app.processEvents()
        # a menü kattintásra bezárul; ha nyitva maradt, a mérés hamis lenne
        inditas._var(app, 3)
        if tetel.property("visible"):
            raise RuntimeError(f"a kattintás nem ért célba: {mappa}")
        kattintasok.append(mappa)

    def bevar() -> None:
        hatarido = time.monotonic() + 30.0
        inditas._var(app, 5)
        while scanner._stop_event is not None and time.monotonic() < hatarido:
            inditas._var(app, 1)
        inditas._var(app, 25)

    sorok: list[str] = []

    def eset(nev: str) -> None:
        sor = f"{nev}: feldolgozott={feldolgozott} esemenyek={esemenyek}"
        sorok.append(sor)
        print(sor, flush=True)
        feldolgozott.clear()
        esemenyek.clear()

    # bemelegítés: az első menünyitás a jelenetet is felépíti
    nyit("cel")
    QTest.keyClick(window, Qt.Key.Key_Escape)
    inditas._var(app, 30)
    feldolgozott.clear()
    esemenyek.clear()

    kattint("cel")
    bevar()
    eset("elso-kattintas-cel")
    kattint("cel")
    bevar()
    eset("masodik-kattintas-cel")
    kattint("kizart")
    bevar()
    eset("kizart-mappa")

    detektor.kesleltetes = 1.0
    kattint("lassu")
    inditas._var(app, 10)
    kattint("masik")
    bevar()
    inditas._var(app, 80)
    eset("futo-keresesre-masik-mappa")
    detektor.kesleltetes = 0.0

    scanner._detector = Detektor(False)
    inditas._var(app, 30)
    lathato_elotte = sorted(
        w.title() for w in QGuiApplication.topLevelWindows() if w.isVisible()
    )
    kep_elotte = window.grabWindow()
    kattint("uj")
    bevar()
    QTest.mouseMove(window, QPointF(900, 640).toPoint(), 10)
    inditas._var(app, 60)
    lathato_utana = sorted(
        w.title() for w in QGuiApplication.topLevelWindows() if w.isVisible()
    )
    kep_utana = window.grabWindow()
    eltero = sum(
        1
        for y in range(kep_elotte.height())
        for x in range(kep_elotte.width())
        if kep_elotte.pixel(x, y) != kep_utana.pixel(x, y)
    )
    kep_elotte.save(str(munka / "modell-elotte.png"))
    kep_utana.save(str(munka / "modell-utana.png"))
    eset("hianyzo-modell")
    for sor in (
        f"hianyzo-modell-lathato-ablakok: elotte={lathato_elotte} utana={lathato_utana}",
        f"hianyzo-modell-foablak-eltero-kepponot: {eltero}",
        f"hianyzo-modell-naplo: {naplo}",
    ):
        sorok.append(sor)
        print(sor, flush=True)

    (ITT / "viselkedes.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    os._exit(0)


if __name__ == "__main__":
    main()
