"""A #990 PicasaPy-mérése: album nézetében a nézőből kivett utolsó vagy egyetlen kép állapota.

Használat (a repó gyökeréből):

    python3 -B crates/pr-app/tests/albumtagsag_nezo_utolso_990_picasapy.py \
        --picasapy ~/.local/share/picarust-merce/picasapy \
        --munka .tmp/picasapy-nezo-990 \
        --kimenet crates/pr-app/referencia/picasapy-nezo-utolso-990.txt
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse
import shutil
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402


def _keptar_990(keptar: Path, _picasapy: Path) -> None:
    from PIL import Image

    album_mappa = keptar / "01-Album"
    album_mappa.mkdir(parents=True, exist_ok=True)
    Image.new("RGB", (320, 240), (220, 40, 40)).save(album_mappa / "a.jpg", "JPEG")
    Image.new("RGB", (320, 240), (40, 90, 220)).save(album_mappa / "b.jpg", "JPEG")
    (album_mappa / ".picasa.ini").write_text(
        "[.album:alb-ketto]\r\n"
        "name=Ketto\r\n"
        "token=alb-ketto\r\n"
        "[.album:alb-egy]\r\n"
        "name=Egy\r\n"
        "token=alb-egy\r\n"
        "[a.jpg]\r\n"
        "albums=alb-ketto,alb-egy\r\n"
        "albumorder=alb-ketto:1.0,alb-egy:1.0\r\n"
        "[b.jpg]\r\n"
        "albums=alb-ketto\r\n"
        "albumorder=alb-ketto:2.0\r\n",
        encoding="utf-8",
    )


def _var(qt_app, db: int = 20) -> None:
    for _ in range(db):
        qt_app.processEvents()
        time.sleep(0.02)


def _kifejezes(targy, szoveg: str):
    from PySide6.QtQml import QQmlExpression, qmlContext

    kif = QQmlExpression(qmlContext(targy), targy, szoveg)
    ertek = kif.evaluate()
    if kif.hasError():
        raise RuntimeError(kif.error().toString())
    return ertek[0] if isinstance(ertek, tuple) else ertek


def _allapot(ablak, controller, cimke: str) -> str:
    from PySide6.QtCore import QObject

    viewer = ablak.findChild(QObject, "photoViewer")
    if viewer is None:
        return f"{cimke}: nincs photoViewer"
    img = ablak.findChild(QObject, "viewerImage")
    filmstrip = ablak.findChild(QObject, "viewerFilmstrip")
    visible = bool(viewer.property("visible"))
    idx = int(viewer.property("currentIndex"))
    path = str(viewer.property("currentFilePath") or "")
    rows = int(controller.photos.rowCount())
    fs_count = int(filmstrip.property("count")) if filmstrip is not None else -1
    has_prev = bool(_kifejezes(viewer, "hasPrevious()"))
    has_next = bool(_kifejezes(viewer, "hasNext()"))
    img_src = str(img.property("source").toString()) if img is not None else ""
    img_status = int(_kifejezes(img, "status")) if img is not None else -1
    img_pw = float(img.property("paintedWidth") or 0.0) if img is not None else -1.0
    img_ph = float(img.property("paintedHeight") or 0.0) if img is not None else -1.0
    kep = ablak.grabWindow()
    kp = kep.pixelColor(640, 340)
    kozep_rgb = (kp.red(), kp.green(), kp.blue())
    return (
        f"{cimke}: visible={visible} currentIndex={idx} currentFilePath={Path(path).name if path else ''} "
        f"photos={rows} filmstrip={fs_count} hasPrev={has_prev} hasNext={has_next} "
        f"imgStatus={img_status} imgPainted={img_pw:.0f}x{img_ph:.0f} "
        f"imgSrc={Path(img_src).name if img_src else ''} centerRGB={kozep_rgb}"
    )


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True, exist_ok=True)
    racs.keptar_keszit = _keptar_990

    import athelyezes_kep_picasapy as ath
    from PySide6.QtCore import QMetaObject, QObject, Qt
    from PySide6.QtTest import QTest

    qt_app, state, ablak, keptar = ath._indit(picasapy, munka)
    controller = state.controller
    sorok: list[str] = []

    def varj_feltetel(leiras: str, f, ido: float = 10.0) -> None:
        veg = time.monotonic() + ido
        while time.monotonic() < veg:
            _var(qt_app, 1)
            if f():
                return
        raise RuntimeError(f"ido alatt nem allt elo: {leiras}")

    # 1. eset: 2 kepes album, utolso (b.jpg, idx=1) kivetele a nezobol
    controller.showAlbum("alb-ketto")
    varj_feltetel("alb-ketto betolt", lambda: controller.photos.rowCount() == 2)
    _kifejezes(ablak, "openPhotoViewer(1)")
    _var(qt_app, 30)
    viewer = ablak.findChild(QObject, "photoViewer")
    sorok.append(_allapot(ablak, controller, "1_elotte_b"))

    controller.removeRowsFromAlbum([1], "alb-ketto")
    varj_feltetel("b.jpg kikerul az albumból", lambda: controller.photos.rowCount() == 1)
    _var(qt_app, 20)
    sorok.append(_allapot(ablak, controller, "1_kivett_utan"))

    QTest.keyClick(ablak, Qt.Key.Key_Left)
    _var(qt_app, 15)
    sorok.append(_allapot(ablak, controller, "1_balra_utan"))

    QTest.keyClick(ablak, Qt.Key.Key_Right)
    _var(qt_app, 15)
    sorok.append(_allapot(ablak, controller, "1_jobbra_utan"))

    QTest.keyClick(ablak, Qt.Key.Key_S)
    _var(qt_app, 15)
    ini_szoveg = (keptar / "01-Album" / ".picasa.ini").read_text(encoding="utf-8")
    sorok.append(f"1_csillag_a_ini={('star=yes' in ini_szoveg)}")

    # Nezo bezarasa
    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    _var(qt_app, 15)
    sorok.append(_allapot(ablak, controller, "1_esc_utan"))

    # 2. eset: 1 kepes album, az egyetlen (a.jpg, idx=0) kivetele a nezobol
    controller.showAlbum("alb-egy")
    varj_feltetel("alb-egy betolt", lambda: controller.photos.rowCount() == 1)
    _kifejezes(ablak, "openPhotoViewer(0)")
    _var(qt_app, 30)
    sorok.append(_allapot(ablak, controller, "2_elotte_a"))

    controller.removeRowsFromAlbum([0], "alb-egy")
    varj_feltetel("a.jpg kikerul az albumból", lambda: controller.photos.rowCount() == 0)
    _var(qt_app, 20)
    sorok.append(_allapot(ablak, controller, "2_kivett_utan"))

    QTest.keyClick(ablak, Qt.Key.Key_Left)
    _var(qt_app, 15)
    sorok.append(_allapot(ablak, controller, "2_balra_utan"))

    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    _var(qt_app, 15)
    sorok.append(_allapot(ablak, controller, "2_esc_utan"))

    kimenet.parent.mkdir(parents=True, exist_ok=True)
    szoveg = "\n".join(sorok) + "\n"
    kimenet.write_text(szoveg, encoding="utf-8")
    print(szoveg, flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", "~/.local/share/picarust-merce/picasapy")),
    )
    parser.add_argument("--munka", type=Path, default=Path(".tmp/picasapy-nezo-990"))
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path("crates/pr-app/referencia/picasapy-nezo-utolso-990.txt"),
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    os._exit(0)


if __name__ == "__main__":
    raise SystemExit(main())
