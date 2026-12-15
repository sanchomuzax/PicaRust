#!/usr/bin/env python3
"""A #342 képernyőkép-összevetés PicasaPy-oldala.

Közös próbaképtárat készít a ``MUNKA/kepek`` alá, felépíti rajta a futó PicasaPy
főablakát kijelző nélkül, és a kért állapotban menti a bal hasábot:

- ``fa``: Nézet, Mappanézet, Fanézet;
- ``lapos``: egyszerű mappanézet, név szerint rendezve.

Használat (a PicasaPy venv Pythonjával, memóriaplafon alatt)::

    PICASAPY_ROOT=... python mappalista_kep_picasapy.py fa .tmp/mappalista

Az építő a PicasaPy tesztkészletéből jön, ezért ``pytest`` kell hozzá. Ha a
futtató Pythonban nincs, a ``PYTEST_HELY`` változó adja meg azokat a mappákat
(``os.pathsep`` elválasztóval), ahol megvan: ezek a keresési út végére kerülnek.

``MUNKA`` üres mappa; a fanézet sorai az útvonalát is mutatják, ezért a PicaRust
oldalnak ugyanezen az útvonalon kell a képtárat látnia. Alapértelmezett kimenet:
``crates/pr-app/referencia/picasapy-toolbar``. A kimenet kapja a teljes
ablakot (``picasapy-<állapot>.png``), a bal hasábot 230 képpont szélesen
(``-hasab.png``) és a Mappák gyűjtemény fejlécétől lefelé eső részt (``-mappak.png``).
"""

from __future__ import annotations

import os
import sys
import time
from pathlib import Path

# (mappa, képek száma, módosítás ideje, a képek színe)
MAPPAK = (
    ("2022 tel", 2, 1_642_204_800, (70, 110, 160)),
    ("alma", 1, 1_622_505_600, (170, 60, 50)),
    ("nyaralas/balaton", 3, 1_688_169_600, (60, 140, 90)),
    ("nyaralas/hegyek", 2, 1_714_521_600, (120, 90, 150)),
    ("zeta", 1, 1_600_000_000, (190, 150, 40)),
)
SZELES, MAGAS = 1000, 680
HASAB_SZELES = 230
#: A PicaRust bal hasábja: a menüsor alatt kezdődik, az állapotsor felett ér véget.
PICARUST_HASAB_MAGAS = MAGAS - 42
FEJLEC_MAGAS = 22
ALLAPOTOK = {
    "fa": ("view/folderTreeView=true", "folderHierarchyView"),
    "lapos": ("view/folderTreeView=false", "folderListView"),
}


def keptar_keszit(gyoker: Path) -> None:
    """A közös képtár: egyszínű képek rögzített módosítási idővel."""
    from PIL import Image

    for nev, darab, ido, szin in MAPPAK:
        mappa = gyoker / nev
        mappa.mkdir(parents=True, exist_ok=True)
        for sorszam in range(darab):
            ut = mappa / f"kep-{sorszam}.jpg"
            Image.new("RGB", (160, 120), szin).save(ut, "JPEG", quality=90)
            os.utime(ut, (ido, ido))


def beallitast_ir(munka: Path, allapot: str) -> None:
    nezet = ALLAPOTOK[allapot][0].split("/", 1)[1]
    (munka / "settings.ini").write_text(
        f"[view]\n{nezet}\npaneSort=name\n", encoding="utf-8"
    )


def boritokat_beko(munka: Path) -> None:
    """A tesztépítő nem regisztrálja a mappaborítók szolgáltatóját; az éles program igen."""
    import PySide6.QtQml
    from picasapy.app.application import _create_folder_cover_provider
    from picasapy.thumbs import ThumbnailCache

    class BoritosMotor(PySide6.QtQml.QQmlApplicationEngine):
        def __init__(self, *args, **kwargs) -> None:
            super().__init__(*args, **kwargs)
            self.borito = _create_folder_cover_provider(
                munka, ThumbnailCache(munka / "thumbs", size=256)
            )
            self.addImageProvider("foldercover", self.borito)

    PySide6.QtQml.QQmlApplicationEngine = BoritosMotor


def var_allando_kepre(alkalmazas, ablak):
    """Addig várja a rajzot, amíg tíz egymást követő ablakkép azonos."""
    hatarido = time.monotonic() + 30
    elozo, egyezes = None, 0
    while time.monotonic() < hatarido:
        alkalmazas.processEvents()
        time.sleep(0.1)
        kep = ablak.grabWindow()
        egyezes = egyezes + 1 if elozo is not None and kep == elozo else 0
        elozo = kep
        if egyezes >= 10:
            return kep
    raise RuntimeError("a PicasaPy ablaka nem állt be a határidőig")


def kivag(kep, x: int, y: int, magas: int):
    return kep.copy(x, y, HASAB_SZELES, min(magas, kep.height() - y))


def main(allapot: str, munka: Path, kimenet: Path) -> None:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    gyoker = Path(os.environ["PICASAPY_ROOT"])
    sys.path[:0] = [str(gyoker / "src"), str(gyoker / "tests")]
    sys.path.extend(filter(None, os.environ.get("PYTEST_HELY", "").split(os.pathsep)))

    from PySide6.QtCore import QObject, QPointF
    from PySide6.QtGui import QGuiApplication
    from app.qml_functional.conftest import _build_qml_app

    alkalmazas = QGuiApplication.instance() or QGuiApplication(["mappalista-kep"])
    # a PicaRust felülete magyar: a PicasaPy is magyarul rajzoljon
    from picasapy.app.application_services import _install_translator

    if _install_translator(alkalmazas, "hu") is None:
        raise RuntimeError("a magyar fordítás nem tölthető be")
    munka.mkdir(parents=True, exist_ok=True)
    kimenet.mkdir(parents=True, exist_ok=True)
    beallitast_ir(munka, allapot)
    boritokat_beko(munka)
    epito = _build_qml_app(
        alkalmazas,
        munka,
        kepeket_keszit=keptar_keszit,
        belyegkep_meret=256,
        valodi_belyegkep=True,
    )
    ablak, vezerlo, _motor = next(epito)
    try:
        vezerlo.setUITransitionsEnabled(False)
        ablak.resize(SZELES, MAGAS)
        ablak.show()
        kep = var_allando_kepre(alkalmazas, ablak)
        hasab = ablak.findChild(QObject, "folderPane")
        lista = ablak.findChild(QObject, ALLAPOTOK[allapot][1])
        if hasab is None or lista is None:
            raise RuntimeError("a bal hasáb vagy a mappalista nem található")
        sarok = hasab.mapToScene(QPointF(0, 0))
        lista_sarok = lista.mapToScene(QPointF(0, 0))
        alja = int(sarok.y() + hasab.property("height"))
        x, y = int(sarok.x()), int(sarok.y())
        fejlec = int(lista_sarok.y()) - FEJLEC_MAGAS
        nev = f"picasapy-{allapot}"
        kep.save(str(kimenet / f"{nev}.png"))
        kivag(kep, x, y, min(alja - y, PICARUST_HASAB_MAGAS)).save(
            str(kimenet / f"{nev}-hasab.png")
        )
        kivag(kep, x, fejlec, alja - fejlec).save(str(kimenet / f"{nev}-mappak.png"))
        print(
            f"{allapot}: ablak {kep.width()}x{kep.height()}, hasab x={x} y={y} "
            f"szeles={hasab.property('width')} alja={alja}, mappak fejlece y={fejlec}"
        )
    finally:
        epito.close()


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4) or sys.argv[1] not in ALLAPOTOK:
        raise SystemExit(__doc__)
    kimenet = (
        Path(sys.argv[3])
        if len(sys.argv) == 4
        else Path(__file__).resolve().parents[1] / "referencia" / "picasapy-toolbar"
    )
    main(sys.argv[1], Path(sys.argv[2]), kimenet)
