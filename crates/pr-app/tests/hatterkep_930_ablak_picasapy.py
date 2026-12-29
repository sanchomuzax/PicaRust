import os
import signal

signal.alarm(300)

"""A #930 megerősítő ablakának, gombjainak és üzenetsávjának PicasaPy-referenciája.

Magyar főablak 1000x680-ban, a rácsmérő szintetikus képtárán, egy kijelölt képpel. A kérdést a
Létrehozás menü tétele nyitja, az igen gombra valódi kattintás jön; a rendszer háttérképét a
szkript nem állítja át (a beállító lánc helyére egy `gsettings` nevet adó függvény kerül).

Kimenet: `megerosites.png` (az ablak doboza), `uzenetsav.png` (a siker sávja) és `geometria.txt`
(`név x y szélesség magasság`, az `uzenetszin` sorban a sáv kitöltése).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/hatterkep_930_ablak_picasapy.py --picasapy <PicasaPy> \
        --munka .tmp/930-ablak --kimenet crates/pr-app/referencia/picasapy-hatterkep-930
"""

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import athelyezes_kep_picasapy as ath


def main(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    qt_app, _state, ablak, keptar = ath._indit(picasapy, munka)

    from PySide6.QtCore import QObject, QRect, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    from picasapy.app import wallpaper

    def beallito(bmp, **_k):
        print(f"beállító hívás: {Path(bmp).name}", flush=True)
        return "gsettings"

    wallpaper.set_desktop_background = beallito

    def kifejezes(targy, szoveg: str):
        kif = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = kif.evaluate()
        if kif.hasError():
            raise RuntimeError(kif.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def keres(nev: str) -> QObject:
        targy = ablak.findChild(QObject, nev)
        if targy is None:
            raise RuntimeError(f"nincs ilyen elem: {nev}")
        return targy

    def teglalap(targy) -> QRect:
        x = kifejezes(targy, "mapToItem(null, 0, 0).x")
        y = kifejezes(targy, "mapToItem(null, 0, 0).y")
        return QRect(
            round(x), round(y), round(targy.property("width")), round(targy.property("height"))
        )

    def sor(nev: str, hely: QRect) -> str:
        return f"{nev} {hely.x()} {hely.y()} {hely.width()} {hely.height()}"

    def ment(hely: QRect, nev: str):
        kep = ablak.grabWindow()
        if kep.devicePixelRatio() != 1.0:
            raise RuntimeError(f"váratlan képpontarány: {kep.devicePixelRatio()}")
        kivagas = kep.copy(hely)
        if not kivagas.save(str(kimenet / nev)):
            raise RuntimeError(f"nem menthető: {nev}")
        return kivagas

    mappa = sorted(u for u in keptar.iterdir() if u.is_dir())[0]
    _state.controller.selectFolder(str(mappa))
    ath._var(qt_app, 60)
    if kifejezes(ablak, "selectedIndexes=[0]; selectedIndex=0; selectedIndex") < 0:
        raise RuntimeError("a kép nincs kijelölve")
    ath._var(qt_app, 30)

    tetel = keres("menuCreateWallpaper")
    if not tetel.property("enabled"):
        raise RuntimeError("a háttérkép-tétel szürke")
    kifejezes(tetel, "triggered()")
    ath._var(qt_app, 40)
    parbeszed = keres("wallpaperConfirmDialog")
    if not parbeszed.property("visible"):
        raise RuntimeError("a megerősítő ablak nem nyílt meg")
    tartalom = parbeszed.property("contentItem")
    lap = teglalap(tartalom.parentItem())
    geometria = [sor("ablak", lap)]
    for nev, azonosito in (("igen", "YesButton"), ("nem", "NoButton")):
        geometria.append(sor(nev, teglalap(keres(f"wallpaperConfirm{azonosito}"))))
    ment(lap, "megerosites.png")
    print("\n".join(geometria), flush=True)

    igen = teglalap(keres("wallpaperConfirmYesButton"))
    QTest.mouseClick(
        ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, igen.center()
    )
    sav = keres("errorBanner")
    for _ in range(100):
        ath._var(qt_app, 2)
        if sav.property("visible"):
            break
    else:
        raise RuntimeError(
            f"az üzenetsáv nem jelent meg; ablak nyitva: {parbeszed.property('visible')}, "
            f"szöveg: {keres('errorBannerText').property('text')!r}"
        )
    ath._var(qt_app, 20)
    szoveg = keres("errorBannerText").property("text")
    savhely = teglalap(sav)
    kivagas = ment(savhely, "uzenetsav.png")
    szin = kivagas.pixelColor(3, 3).name()
    geometria += [sor("uzenetsav", savhely), f"uzenetszin {szin}"]
    (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    print(f"uzenet: {szoveg}\n" + "\n".join(geometria), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="A #930 ablakának PicasaPy-referenciája.")
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    main(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    os._exit(0)
