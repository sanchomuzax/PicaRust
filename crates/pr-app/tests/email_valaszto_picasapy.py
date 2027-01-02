"""A #983 levelező-választó ablakának és a Beállítások E-mail fülének mérője a futó PicasaPy-n.

Magyar főablak 1000x680-ban, a rácsmérő szintetikus képtárán, levelező indítása nélkül. Kiírja a
két felület képét és elemeinek helyét, valamint a választó zárásának viselkedését.

Használat (a repó gyökeréből):

    PICASAPY_ROOT=<PicasaPy> QT_QPA_PLATFORM=offscreen <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/tests/email_valaszto_picasapy.py --picasapy <PicasaPy> \
        --munka .tmp/email_valaszto --kimenet crates/pr-app/referencia/picasapy-email-983
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse  # noqa: E402
import sys  # noqa: E402
from pathlib import Path  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parent))
import athelyezes_kep_picasapy as ath  # noqa: E402


def _ir(sor: str) -> None:
    print(sor, flush=True)


def _bejar(elem):
    yield elem
    for gyerek in elem.childItems():
        yield from _bejar(gyerek)


def _sorok(gyoker) -> list[str]:
    """A látható, nevesített vagy feliratos elemek helye."""
    from PySide6.QtCore import QPointF

    sorok = []
    for elem in _bejar(gyoker):
        nev = elem.objectName()
        szoveg = elem.property("text")
        if not elem.isVisible() or elem.width() <= 0:
            continue
        if not nev and not (isinstance(szoveg, str) and szoveg.strip()):
            continue
        pont = elem.mapToScene(QPointF(0, 0))
        sorok.append(
            f"{nev or elem.metaObject().className()} {pont.x():.1f} {pont.y():.1f} "
            f"{elem.width():.1f} {elem.height():.1f} {szoveg!r}"
        )
    return sorok


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    munka = args.munka.resolve()
    ideiglenes = munka / "tmp"
    ideiglenes.mkdir(parents=True, exist_ok=True)
    os.environ["TMPDIR"] = str(ideiglenes)
    qt_app, state, ablak, keptar = ath._indit(args.picasapy.expanduser().resolve(), munka)

    from PySide6.QtCore import QObject, QPoint, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    from picasapy.app import email_controller as ec

    ec._get_default_mail_client_name = lambda: None
    kuldott: list[list[str]] = []

    class _Folyamat:
        def wait(self, timeout=None):
            return 0

    def _popen(argv, *_a, **_k):
        kuldott.append([Path(argv[i + 1]).name for i, a in enumerate(argv) if a == "--attach"])
        return _Folyamat()

    ec._which = lambda _nev: "/usr/bin/xdg-email"
    ec._popen = _popen
    ec._platform = lambda: "linux"

    def kifejezes(targy, forras: str):
        expr = QQmlExpression(qmlContext(targy), targy, forras)
        ertek = expr.evaluate()
        if expr.hasError():
            raise RuntimeError(expr.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    state.controller.setLanguage("hu")
    ath._var(qt_app, 30)
    ablak.resize(1000, 680)
    ath._var(qt_app, 60)
    ctl = state.email_controller
    photos = state.controller.photos
    for _ in range(60):
        if photos.rowCount() > 0:
            break
        ath._var(qt_app, 25)
    _ir(f"alap useDefaultClient={ctl.useDefaultClient} meret={ctl.emailSize} "
        f"kepek={photos.rowCount()}")

    def ment(nev: str, kep) -> None:
        if not kep.save(str(args.kimenet / nev)):
            raise RuntimeError(f"nem menthető a kép: {nev}")

    # A választó a valódi jelzés útján: friss profilon a küldés ezt nyitja
    ctl.sendSelection([0], False)
    ath._var(qt_app, 60)
    parbeszed = kifejezes(ablak, "emailChoiceDialog.item")
    _ir(f"valaszto nyitva={parbeszed.property('visible')} kuldes={len(kuldott)}")
    geometria = [f"ablak {ablak.width()} {ablak.height()}"]
    tartalom = parbeszed.property("contentItem")
    hatter = parbeszed.property("background")
    geometria += _sorok(hatter.parentItem())
    ment("valaszto.png", ablak.grabWindow())

    def nyitva() -> bool:
        return bool(parbeszed.property("visible"))

    def ujra() -> None:
        if not nyitva():
            ctl.sendSelection([0], False)
            ath._var(qt_app, 40)

    sugo = tartalom.findChild(QObject, "emailChoiceHelpButton")
    kifejezes(parbeszed, "showHelp = true")
    ath._var(qt_app, 30)
    geometria.append("--- sugo ---")
    geometria += _sorok(hatter.parentItem())
    ment("valaszto-sugo.png", ablak.grabWindow())
    _ir(f"sugo gomb={sugo is not None}")
    kifejezes(parbeszed, "showHelp = false")

    for nevu, muvelet in (
        ("Enter", lambda: QTest.keyClick(ablak, Qt.Key.Key_Return)),
        ("Szokoz", lambda: QTest.keyClick(ablak, Qt.Key.Key_Space)),
        ("Esc", lambda: QTest.keyClick(ablak, Qt.Key.Key_Escape)),
        ("mellekattintas", lambda: QTest.mouseClick(
            ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(5, 400))),
    ):
        ujra()
        elotte = len(kuldott)
        muvelet()
        ath._var(qt_app, 40)
        _ir(f"valaszto {nevu}: nyitva={nyitva()} kuldes={len(kuldott) - elotte} "
            f"useDefaultClient={ctl.useDefaultClient}")

    # A megjegyzés jelölő és a Mégse: nem jegyzi meg
    ujra()
    kifejezes(parbeszed, "close()")
    ath._var(qt_app, 30)
    ujra()
    ctl.setUseDefaultClient(False)
    radio = parbeszed.property("contentItem")
    geometria.append("--- megjegyzes ---")
    jelolo = None
    alap_radio = None
    for elem in _bejar(hatter.parentItem()):
        if elem.objectName() == "emailChoiceRemember":
            jelolo = elem
        if elem.objectName() == "emailChoiceDefaultButton":
            alap_radio = elem
    del radio
    from PySide6.QtCore import QPointF

    def kattint(elem) -> None:
        pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2))
        QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier,
                         QPoint(int(pont.x()), int(pont.y())))
        ath._var(qt_app, 40)

    kattint(jelolo)
    _ir(f"jelolo bejelolve={jelolo.property('checked')}")
    ment("valaszto-megjegyzes.png", ablak.grabWindow())
    elotte = len(kuldott)
    kattint(alap_radio)
    _ir(f"alap radio: nyitva={nyitva()} kuldes={kuldott[elotte:]} "
        f"useDefaultClient={ctl.useDefaultClient}")

    # Piszkozat kollázs: a küldés tilalma és amit a felhasználó lát
    elso = Path(photos.filePathAt(0))
    (elso.parent / "autosave.cxf").write_text("<collage/>", encoding="utf-8")
    ctl.setUseDefaultClient(True)
    elotte = len(kuldott)
    ctl.sendSelection([0], False)
    ath._var(qt_app, 40)
    _ir(f"piszkozat: kuldes={len(kuldott) - elotte} "
        f"sav={kifejezes(ablak, 'errorBannerText.text')!r}")
    (elso.parent / "autosave.cxf").unlink()

    # A Beállítások E-mail füle
    ctl.setUseDefaultClient(False)
    kifejezes(ablak, "optionsDialog.open()")
    ath._var(qt_app, 30)
    opciok = next(w for w in qt_app.topLevelWindows() if w.objectName() == "optionsDialog")
    for elem in _bejar(opciok.contentItem()):
        if elem.objectName() == "optionsTabEmail":
            pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2))
            QTest.mouseClick(opciok, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier,
                             QPoint(int(pont.x()), int(pont.y())))
    ath._var(qt_app, 40)
    geometria.append("--- beallitasok email ---")
    geometria += _sorok(opciok.contentItem())
    ment("options-email.png", opciok.grabWindow())

    szoveg = "\n".join(geometria).replace(str(keptar), "<munka>/keptar")
    szoveg = szoveg.replace(str(munka), "<munka>")
    (args.kimenet / "geometria-valaszto.txt").write_text(szoveg + "\n", encoding="utf-8")
    _ir(szoveg)
    os._exit(0)


if __name__ == "__main__":
    main()
