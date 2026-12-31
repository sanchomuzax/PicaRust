"""A #983 e-mail küldés mérője a futó PicasaPy-n: mit visz a levél, és mikor él a gomb.

A valódi főablakot építi fel (offscreen), a tálca E-mail gombjára valódi egérkattintást ad, a
levelező indítása helyén pedig rögzít: a `xdg-email` parancssorából a csatolt fájlneveket írja ki.

Használat:

    PICASAPY_ROOT=~/.local/share/picarust-merce/picasapy QT_QPA_PLATFORM=offscreen \
        ~/Documents/PicasaPy/.venv/bin/python crates/pr-app/tests/email_talca_picasapy.py \
        --picasapy ~/.local/share/picarust-merce/picasapy --munka .tmp/email_meres \
        --kimenet crates/pr-app/referencia/picasapy-email-983
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse  # noqa: E402
import sys  # noqa: E402
import time  # noqa: E402
from pathlib import Path  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402


def _ir(sor: str) -> None:
    print(sor, flush=True)


def _porget(qt_app, mp: float = 0.4) -> None:
    hatarido = time.monotonic() + mp
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.01)


class _Folyamat:
    def wait(self, timeout=None):
        return 0


def _leiras(nevu: str, e) -> str:
    from PySide6.QtCore import QPointF

    sarok = e.mapToScene(QPointF(0, 0))
    return (
        f"{nevu}: x={sarok.x():.1f},y={sarok.y():.1f},w={e.width():.1f},h={e.height():.1f},"
        f"text={e.property('text')!r}"
    )


def _keperenyo_es_parbeszed(qt_app, ablak, state, kijelol, alaphelyzet, kimenet: Path) -> None:
    """A tálca egy kijelölt képpel, és a 20 fölötti kérdés (a valódi jelzés útján)."""
    from PySide6.QtCore import QObject

    kimenet.mkdir(parents=True, exist_ok=True)
    alaphelyzet()
    kijelol([0])
    ablak.resize(1200, racs.MAGAS)
    _porget(qt_app, 1.5)
    racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / "picasapy-1200x680-kijeloles.png"))
    ablak.resize(racs.SZELES, racs.MAGAS)
    _porget(qt_app, 1.5)
    state.email_controller.sendConfirmRequested.emit([0], 25)
    _porget(qt_app, 1.5)
    parbeszed = ablak.findChild(QObject, "emailCountConfirmDialog")
    hatter = parbeszed.property("background")
    _ir(_leiras("parbeszed-hatter", hatter))
    _ir(f"parbeszed cim={parbeszed.property('title')!r}")
    for nevu in ("emailCountConfirmMessageLabel", "emailCountConfirmYesButton",
                 "emailCountConfirmCancelButton"):
        _ir(_leiras(nevu, parbeszed.findChild(QObject, nevu)))
    fejlec = parbeszed.property("header")
    if fejlec is not None:
        _ir(_leiras("parbeszed-fejlec", fejlec))
    racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / "picasapy-1000x680-kerdes.png"))
    _zaras_merese(qt_app, ablak, state)


def _zaras_merese(qt_app, ablak, state) -> None:
    """Mit tesz az Enter, az Esc és a mellékattintás a kérdésnél (25 képre kérdez)."""
    from PySide6.QtCore import QObject, QPoint, Qt
    from PySide6.QtTest import QTest

    parbeszed = ablak.findChild(QObject, "emailCountConfirmDialog")
    elkuldve = []
    state.email_controller.sendSelection = lambda *a: elkuldve.append(a)
    muveletek = (
        ("Enter", lambda: QTest.keyClick(ablak, Qt.Key.Key_Return)),
        ("Esc", lambda: QTest.keyClick(ablak, Qt.Key.Key_Escape)),
        ("mellekattintas", lambda: QTest.mouseClick(
            ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(5, 400))),
    )
    for nevu, muvelet in muveletek:
        if not parbeszed.property("visible"):
            state.email_controller.sendConfirmRequested.emit([0], 25)
            _porget(qt_app, 1.0)
        muvelet()
        _porget(qt_app, 1.0)
        _ir(f"parbeszed {nevu}: nyitva={parbeszed.property('visible')} kuldes={len(elkuldve)}")


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    ideiglenes = munka.parent / "email_meres_tmp"
    ideiglenes.mkdir(parents=True, exist_ok=True)
    os.environ["TMPDIR"] = str(ideiglenes)
    src = str(racs._picasapy_src(picasapy))
    sys.path.insert(0, src)
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)

    from PySide6.QtCore import QObject, QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    from picasapy.app import email_controller as ec

    kuldott: list[list[str]] = []

    def _popen(argv, *_a, **_k):
        nevek = [Path(argv[i + 1]).name for i, a in enumerate(argv) if a == "--attach"]
        kuldott.append(nevek)
        return _Folyamat()

    ec._which = lambda _nev: "/usr/bin/xdg-email"
    ec._popen = _popen
    ec._platform = lambda: "linux"
    state.email_controller.setUseDefaultClient(True)
    ctl = state.controller
    photos = ctl.photos
    hatarido = time.monotonic() + 30.0
    while photos.rowCount() == 0 and time.monotonic() < hatarido:
        _porget(qt_app, 0.5)
    if photos.rowCount() == 0:
        raise RuntimeError("a kepek nem toltodtek be")
    _porget(qt_app, 3.0)

    def nev(sor: int) -> str:
        return Path(photos.filePathAt(sor)).name

    _ir("kepek=" + ",".join(nev(i) for i in range(photos.rowCount())))

    def talca_nevek() -> list[str]:
        return [Path(p.folder_path, p.name).name for p in ctl._tray_records()]

    def elem(nevu: str):
        return ablak.findChild(QObject, nevu)

    def kozep(e):
        p = e.mapToScene(QPointF(e.width() / 2, e.height() / 2))
        return QPoint(int(p.x()), int(p.y()))

    def kijelol(sorok: list[int]) -> None:
        ablak.setProperty("selectedIndexes", list(sorok))
        ablak.setProperty("selectedIndex", sorok[-1] if sorok else -1)
        _porget(qt_app)

    def kattint(e) -> None:
        QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, kozep(e))
        _porget(qt_app, 1.5)

    def alaphelyzet() -> None:
        if ablak.property("viewerOpen"):
            ablak.setProperty("viewerOpen", False)
            _porget(qt_app)
        kijelol([])
        ctl.clearHeld()
        _porget(qt_app)

    def allapot(cimke: str) -> None:
        gomb = elem("trayEmailButton")
        menu = elem("menuFileEmail")
        nezo = bool(ablak.property("viewerOpen"))
        nezett = ""
        if nezo:
            nezet = ablak.findChild(QObject, "photoViewer")
            nezett = f" nezett={nev(int(nezet.property('currentIndex')))}" if nezet else " nezett=?"
        _ir(
            f"{cimke}: nezo={nezo}{nezett} talca={talca_nevek()} "
            f"gomb_lathato={gomb.isVisible() if gomb else None} "
            f"gomb_el={gomb.isEnabled() if gomb else None} "
            f"menu_el={menu.property('enabled') if menu else None}"
        )

    def kuld(cimke: str) -> None:
        allapot(cimke)
        gomb = elem("trayEmailButton")
        if gomb is None or not gomb.isVisible():
            _ir(f"{cimke}: nincs lathato gomb")
            return
        elotte = len(kuldott)
        kattint(gomb)
        ment = kuldott[-1] if len(kuldott) > elotte else None
        _ir(f"{cimke}: tálcagomb -> {ment}")

    alaphelyzet()
    kuld("S0 ures talca, nincs kijeloles")

    alaphelyzet()
    kijelol([0])
    kuld("S1 csak 0 kijelolve")

    alaphelyzet()
    kijelol([0])
    ctl.holdRows([0])
    _porget(qt_app)
    kijelol([1])
    kuld("S2 0 megtartva, 1 kijelolve")

    alaphelyzet()
    kijelol([0])
    ctl.holdRows([0])
    _porget(qt_app)
    kijelol([])
    kuld("S3 0 megtartva, nincs kijeloles")

    alaphelyzet()
    kijelol([0])
    ablak.openPhotoViewer(0)
    _porget(qt_app, 1.5)
    nezo = ablak.findChild(QObject, "photoViewer")
    _ir(f"nezo objektum={nezo is not None}")
    ablak.openPhotoViewer(2)
    _porget(qt_app, 1.5)
    kuld("S4 racsban 0, nezoben 2, nincs megtartas")

    alaphelyzet()
    kijelol([0])
    ctl.holdRows([0])
    _porget(qt_app)
    kijelol([1])
    ablak.openPhotoViewer(2)
    _porget(qt_app, 1.5)
    kuld("S5 megtartott 0, racsban 1, nezoben 2")

    alaphelyzet()
    ablak.openPhotoViewer(3)
    _porget(qt_app, 1.5)
    kuld("S6 kijeloles nelkul nyitott nezo 3")

    def nyil(billentyu, darab: int) -> None:
        for _ in range(darab):
            QTest.keyClick(ablak, billentyu)
            _porget(qt_app, 1.0)

    alaphelyzet()
    kijelol([0])
    ablak.openPhotoViewer(0)
    _porget(qt_app, 1.5)
    nyil(Qt.Key.Key_Right, 2)
    _ir(f"S9 lapozas utan selectedIndexes={list(ablak.property('selectedIndexes'))}")
    kuld("S9 racsban 0, nezoben nyillal ket kepet lapozva")

    alaphelyzet()
    ablak.openPhotoViewer(3)
    _porget(qt_app, 1.5)
    nyil(Qt.Key.Key_Right, 1)
    _ir(f"S10 lapozas utan selectedIndexes={list(ablak.property('selectedIndexes'))}")
    kuld("S10 kijeloles nelkul nyitott nezo 3, egy lapozas")

    alaphelyzet()
    kijelol([0])
    ctl.holdRows([0])
    _porget(qt_app)
    kijelol([1])
    allapot("S7 Ctrl+E elott")
    elotte = len(kuldott)
    QTest.keyClick(ablak, Qt.Key.Key_E, Qt.KeyboardModifier.ControlModifier)
    _porget(qt_app, 1.5)
    _ir(f"S7 Ctrl+E -> {kuldott[-1] if len(kuldott) > elotte else None}")

    alaphelyzet()
    kijelol([0])
    ctl.holdRows([0])
    _porget(qt_app)
    kijelol([])
    elotte = len(kuldott)
    QTest.keyClick(ablak, Qt.Key.Key_E, Qt.KeyboardModifier.ControlModifier)
    _porget(qt_app, 1.5)
    _ir(f"S8 megtartott, nincs kijeloles, Ctrl+E -> {kuldott[-1] if len(kuldott) > elotte else None}")

    _keperenyo_es_parbeszed(qt_app, ablak, state, kijelol, alaphelyzet, kimenet)


def main() -> int:
    elemzo = argparse.ArgumentParser(description=__doc__)
    elemzo.add_argument("--picasapy", type=Path, required=True)
    elemzo.add_argument("--munka", type=Path, required=True)
    elemzo.add_argument("--kimenet", type=Path, required=True)
    args = elemzo.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    kod = main()
    sys.stdout.flush()
    # a PicasaPy leállító lépései offscreen futásnál beragadhatnak
    os._exit(kod)
