"""A #455 színindex-sávjának PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (magyar felülettel, 1000x680) 65 egyszínű
piros képpel, a besorolást az első képnél megállítja, `color:red` keresést indít, majd kiírja
a tájékoztató sáv, a szöveg és a két gomb helyét és méretét, és menti a sáv képét. A Rust
összevető (`a_sav_kepe_megfelel_a_picasapy_savjanak`) ezt a képet olvassa.

Használat:

    PICASAPY_ROOT=/ut/a/picasapy QT_QPA_PLATFORM=offscreen python3 \
        crates/pr-app/tests/szinindex_sav_picasapy.py \
        --munka .tmp/szinindex_munka --kimenet crates/pr-app/referencia/picasapy-szinindex
"""

from __future__ import annotations

import argparse
import os
import sys
import threading
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

SZELES, MAGAS = 1000, 680
DARAB = 65
HIBAUZENET = "A .picasa.ini fájl írása nem sikerült: engedély megtagadva a 01-album mappában."


def piros_keptar(gyoker: Path, _picasapy: Path) -> None:
    """A mérő képtára: csupa piros kép, mind a `color:red` találata lenne."""
    from PIL import Image

    mappa = gyoker / "szinek"
    mappa.mkdir(parents=True, exist_ok=True)
    for sorszam in range(DARAB):
        Image.new("RGB", (48, 36), (255, 0, 0)).save(mappa / f"szin-{sorszam:03}.png", "PNG")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path)
    parser.add_argument("--hibasav", action="store_true")
    parser.add_argument("--szelesseg", type=int, default=SZELES)
    args = parser.parse_args()
    if args.kimenet is None:
        keszlet = "picasapy-hibasav" if args.hibasav else "picasapy-szinindex"
        args.kimenet = Path(__file__).resolve().parents[1] / "referencia" / keszlet
    picasapy = Path(os.environ["PICASAPY_ROOT"])

    racs.keptar_keszit = piros_keptar
    _app, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, args.munka.resolve())

    from PySide6.QtCore import QObject, QPointF

    vezerlo = state.controller
    szelesseg = args.szelesseg if args.hibasav else SZELES
    ablak.resize(szelesseg, MAGAS)

    def porget(masodperc: float) -> None:
        veg = time.monotonic() + masodperc
        while time.monotonic() < veg:
            qt_app.processEvents()
            time.sleep(0.005)

    porget(2.0)

    import picasapy.index.colors as colors

    kapu = threading.Event()

    def megallit(_ut):
        kapu.wait(30)
        return None

    colors.compute_photo_color = megallit
    vezerlo.search("color:red")
    porget(0.8)

    def teglalap(nev: str) -> tuple[int, int, int, int]:
        elem = ablak.findChild(QObject, nev)
        hely = elem.mapToScene(QPointF(0, 0))
        adat = (int(hely.x()), int(hely.y()), int(elem.width()), int(elem.height()))
        print(nev, "x=%d y=%d w=%d h=%d" % adat)
        return adat

    sav = teglalap("errorBanner")
    for nev in ("errorBannerText", "errorBannerStopButton", "errorBannerCloseButton"):
        teglalap(nev)
    kapu.set()
    vezerlo.cancelColorIndex()
    leallasi_hatarido = time.monotonic() + 20.0
    while vezerlo._color_index_running and time.monotonic() < leallasi_hatarido:
        qt_app.processEvents()
        time.sleep(0.02)
    if vezerlo._color_index_running:
        raise RuntimeError("a szinindex-feltoltes nem allt le a hataridoig")

    args.kimenet.mkdir(parents=True, exist_ok=True)
    if args.hibasav:
        # A méretváltást az eseményhurok dolgozza fel, a képet a tényleges geometriához kötve mentjük.
        hatarido = time.monotonic() + 3.0
        elozo = None
        egyezes = 0
        kep = None
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            jelenlegi = ablak.grabWindow()
            egyezes = egyezes + 1 if elozo is not None and jelenlegi == elozo else 0
            elozo = jelenlegi
            kep = jelenlegi
            if egyezes >= 3:
                break
            time.sleep(0.05)
        if kep is None:
            raise RuntimeError("a hibasav ablakkepe nem keszult el")
        banner = ablak.findChild(QObject, "errorBanner")
        felirat = ablak.findChild(QObject, "errorBannerText")
        if banner is None or felirat is None:
            raise RuntimeError("a hibasav elemei nem talalhatok")
        # A QML értesítő időzítője 8 másodperc után töröl. Állítsuk le a korábbi
        # színkeresési szöveggel együtt, hogy a célüzenetnek saját határideje legyen.
        felirat.setProperty("text", "")
        qt_app.processEvents()
        banner.setProperty("notice", False)
        banner.setProperty("colorNoticeActive", False)
        felirat.setProperty("text", HIBAUZENET)
        hatarido = time.monotonic() + 3.0
        elozo = None
        egyezes = 0
        hiba_kep = None
        while time.monotonic() < hatarido:
            qt_app.processEvents()
            if not banner.isVisible() or felirat.property("text") != HIBAUZENET:
                time.sleep(0.05)
                continue
            jelenlegi = ablak.grabWindow()
            egyezes = egyezes + 1 if elozo is not None and jelenlegi == elozo else 0
            elozo = jelenlegi
            if egyezes >= 3:
                hiba_kep = jelenlegi
                break
            time.sleep(0.05)
        if hiba_kep is None:
            raise RuntimeError("a piros hibasav nem allt be a kep elkeszulteig")
        if not hiba_kep.save(str(args.kimenet / f"picasapy-hiba-{szelesseg}.png")):
            raise RuntimeError("a hibasav PicasaPy-kep mentese nem sikerult")
        hiba = teglalap("errorBanner")
        geometria = args.kimenet / "geometria.txt"
        regi_sorok = (
            geometria.read_text(encoding="utf-8").splitlines()
            if geometria.exists()
            else []
        )
        prefixek = (f"{szelesseg} ", f"hiba {szelesseg} ")
        sorok = [sor for sor in regi_sorok if not sor.startswith(prefixek)]
        sorok.extend(
            (
                f"{szelesseg} x={sav[0]} y={sav[1]} w={sav[2]} h={sav[3]}",
                f"hiba {szelesseg} x={hiba[0]} y={hiba[1]} w={hiba[2]} h={hiba[3]}",
            )
        )
        geometria.write_text("\n".join(sorok) + "\n", encoding="utf-8")
    else:
        kep = ablak.grabWindow()
        kep.save(str(args.kimenet / "picasapy-ablak.png"))
        kep.copy(*sav).save(str(args.kimenet / "picasapy-sav.png"))

    vezerlo.cancelColorIndex()
    porget(0.5)


if __name__ == "__main__":
    main()
