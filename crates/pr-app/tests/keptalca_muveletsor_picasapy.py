"""A #445 képtálca műveletsorának PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (magyar felülettel), és valódi
egéreseményekkel (`QTest`) kiméri:
- a gombok, a „További lehetőségek...” menü és a menütételek helyét, méretét, feliratát,
  engedélyezettségét két ablakszélességen, üres és egy képes kijelöléssel;
- a menü nyitását és zárását (kívülre kattintás, a gomb újabb lenyomása, `Esc`, tiltott
  tételre kattintás), és hogy a kívülre kattintás eljut-e az alatta lévő elemhez;
- az eszköztippek megjelenését, helyét és szövegét;
- a képernyőképeket a felülethűségi összevetéshez.

Használat:

    PICASAPY_ROOT=/ut/a/picasapy QT_QPA_PLATFORM=offscreen python3 \
        crates/pr-app/tests/keptalca_muveletsor_picasapy.py \
        --munka .tmp/muveletsor_munka --kimenet crates/pr-app/referencia/picasapy-keptalca-445
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

GOMBOK = (
    "trayPrintButton",
    "trayEmailButton",
    "trayExportButton",
    "trayOrderButton",
    "trayShareButton",
    "trayBlogButton",
    "trayCollageButton",
    "trayMovieButton",
    "trayMoreButton",
)


def _porget(qt_app, mp: float = 0.2) -> None:
    hatarido = time.monotonic() + mp
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.01)


def _atmeretez(qt_app, ablak, szelesseg: int) -> None:
    ablak.resize(szelesseg, racs.MAGAS)
    _porget(qt_app, 0.4)


def _kozep(elem):
    from PySide6.QtCore import QPoint, QPointF

    pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2))
    return QPoint(int(pont.x()), int(pont.y()))


def _leiras(elem) -> str:
    from PySide6.QtCore import QPointF

    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        f"x={sarok.x():.1f},y={sarok.y():.1f},w={elem.width():.1f},h={elem.height():.1f},"
        f"visible={elem.isVisible()},enabled={elem.isEnabled()},"
        f"text={elem.property('text')!r}"
    )


def _gombok(ablak, sorok: list[str]) -> dict:
    from PySide6.QtCore import QObject

    elemek = {}
    for nev in GOMBOK:
        elem = ablak.findChild(QObject, nev)
        elemek[nev] = elem
        sorok.append(f"{nev}={_leiras(elem) if elem is not None else 'nincs'}")
    return elemek


def _menu(ablak):
    from PySide6.QtCore import QObject

    return ablak.findChild(QObject, "trayMoreMenu")


def _menu_tetelek(menu) -> list:
    tetelek = []
    sor = [menu.property("contentItem")]
    while sor:
        elem = sor.pop(0)
        if elem is None:
            continue
        if elem.objectName() == "trayMoreItem":
            tetelek.append(elem)
        sor.extend(elem.childItems())
    return sorted(tetelek, key=lambda e: e.mapToScene(e.boundingRect().topLeft()).y())


def _kattint(qt_app, ablak, pont) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
    _porget(qt_app, 0.3)


def _nyitott(ablak) -> bool:
    menu = _menu(ablak)
    return bool(menu is not None and menu.property("visible"))


def _menu_nyitas(qt_app, ablak, elemek) -> None:
    if not _nyitott(ablak):
        _kattint(qt_app, ablak, _kozep(elemek["trayMoreButton"]))


def _elemfa(gyoker):
    sor = [gyoker]
    while sor:
        elem = sor.pop(0)
        yield elem
        sor.extend(elem.childItems())


def _buborek_hatter(ablak):
    gyoker = ablak.contentItem()
    while gyoker.parentItem() is not None:
        gyoker = gyoker.parentItem()
    for elem in _elemfa(gyoker):
        if elem.objectName() == "picasaToolTipHatter" and elem.isVisible():
            return elem
    return None


def _buborek(qt_app, ablak, elem, sorok: list[str], cimke: str) -> bool:
    from PySide6.QtCore import QPoint, QPointF
    from PySide6.QtTest import QTest

    QTest.mouseMove(ablak, QPoint(5, 400))
    _porget(qt_app, 0.9)
    QTest.mouseMove(ablak, _kozep(elem))
    _porget(qt_app, 1.2)
    hatter = _buborek_hatter(ablak)
    if hatter is None:
        sorok.append(f"buborek {cimke}: nem jelenik meg (hovered={elem.property('hovered')})")
        return False
    sarok = hatter.mapToScene(QPointF(0, 0))
    sorok.append(
        f"buborek {cimke}: x={sarok.x():.1f},y={sarok.y():.1f},"
        f"w={hatter.width():.1f},h={hatter.height():.1f}"
    )
    return True


# a töréspontok körüli ablakszélességek: a gombsor, a menü és a feltételes elemek változásai
SZELESSEGEK = (400, 480, 500, 560, 600, 620, 621, 640, 670, 675, 676, 700, 763, 900, 935, 936, 1000, 1108, 1109, 1200, 1400)


def _tabla(qt_app, ablak) -> list[str]:
    from PySide6.QtCore import QObject, QPointF

    sorok = []
    for szelesseg in SZELESSEGEK:
        _atmeretez(qt_app, ablak, szelesseg)
        gombok = []
        for nev in GOMBOK:
            elem = ablak.findChild(QObject, nev)
            if elem is not None and elem.isVisible():
                rovid = nev.removeprefix("tray").removesuffix("Button")
                gombok.append(f"{rovid}:{elem.mapToScene(QPointF(0, 0)).x():.0f}")
        elvalasztok = sorted(
            e.mapToScene(QPointF(0, 0)).x()
            for e in _elemfa(ablak.contentItem())
            if e.objectName() == "trayActionSeparatorRule" and e.isVisible()
        )
        menu = _menu(ablak)
        rejtett = int(menu.property("height") // 36) if menu is not None else 0
        more = ablak.findChild(QObject, "trayMoreButton")
        if more is None or not more.isVisible():
            rejtett = 0
        vonalak = ",".join(f"{x:.0f}" for x in elvalasztok)
        sorok.append(f"{szelesseg}|{' '.join(gombok)}|vonal={vonalak}|rejtett={rejtett}")
    return sorok


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    # offscreen platformon a Quick Controls a rámutatást alapból nem kezeli; asztali gépen igen
    os.environ["QT_QUICK_CONTROLS_HOVER_ENABLED"] = "1"
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QPoint, QPointF, Qt
    from PySide6.QtTest import QTest

    sorok: list[str] = []
    # az első bejárás a felépítés után is dolgozik még: a képek megjelenéséig várunk
    _porget(qt_app, 4.0)

    def _kijeloltek() -> list:
        ertek = ablak.property("selectedIndexes")
        return ertek.toVariant() if hasattr(ertek, "toVariant") else list(ertek or [])

    try:
        sorok.append(f"minimumWidth={ablak.property('minimumWidth')}")
        for sor in _tabla(qt_app, ablak):
            sorok.append("tabla " + sor)
        for szelesseg in (1200, 670):
            _atmeretez(qt_app, ablak, szelesseg)
            sorok.append(f"ablak={szelesseg}x{racs.MAGAS} kijelolt=0")
            elemek = _gombok(ablak, sorok)
            racs._var_allando_kepre(qt_app, ablak).save(
                str(kimenet / f"picasapy-{szelesseg}x{racs.MAGAS}.png")
            )
            for nev in ("trayOrderButton", "trayBlogButton", "trayShareButton",
                        "trayPrintButton", "trayMoreButton"):
                if elemek[nev] is not None and elemek[nev].isVisible():
                    if _buborek(qt_app, ablak, elemek[nev], sorok, f"{nev}@{szelesseg}"):
                        qt_app.processEvents()
                        ablak.grabWindow().save(
                            str(kimenet / f"picasapy-{szelesseg}-buborek-{nev}.png")
                        )
            QTest.mouseMove(ablak, QPoint(5, 400))
            _porget(qt_app, 0.9)

        # a 670-es menü: nyitás valódi kattintással, tételek, mérete
        _atmeretez(qt_app, ablak, 670)
        elemek = _gombok(ablak, [])
        _menu_nyitas(qt_app, ablak, elemek)
        QTest.mouseMove(ablak, QPoint(5, 400))
        _porget(qt_app, 0.9)
        menu = _menu(ablak)
        hatter = menu.property("background")
        sarok = hatter.mapToScene(QPointF(0, 0))
        sorok.append(
            f"menu nyitva={_nyitott(ablak)} x={sarok.x():.1f},y={sarok.y():.1f},"
            f"w={hatter.width():.1f},h={hatter.height():.1f}"
        )
        for tetel in _menu_tetelek(menu):
            sorok.append(f"trayMoreItem={_leiras(tetel)}")
        racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / "picasapy-670x680-menu.png"))

        # tiltott tételre kattintás
        _kattint(qt_app, ablak, _kozep(_menu_tetelek(menu)[0]))
        sorok.append(f"tiltott tetelre kattintas utan nyitva={_nyitott(ablak)}")

        # Esc
        _menu_nyitas(qt_app, ablak, elemek)
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        _porget(qt_app)
        sorok.append(f"Esc utan nyitva={_nyitott(ablak)}")

        # a More gomb újabb lenyomása
        _menu_nyitas(qt_app, ablak, elemek)
        _kattint(qt_app, ablak, _kozep(elemek["trayMoreButton"]))
        sorok.append(f"More gomb ujabb kattintasa utan nyitva={_nyitott(ablak)}")
        if _nyitott(ablak):
            menu.setProperty("visible", False)
            _porget(qt_app)

        # kívülre kattintás a tálcán belül és egy bélyegképen. A kijelölés változása mutatja,
        # hogy a kattintás eljut-e az alatta lévő elemhez; a kontrollsor menü nélkül ugyanarra
        # a pontra kattint, hogy lássuk, a pont valóban kijelöl-e
        belyegkep = QPoint(366, 305)
        _kattint(qt_app, ablak, belyegkep)
        sorok.append(f"kontroll (menu nelkul {belyegkep.x()},{belyegkep.y()}) kijelolt={_kijeloltek()!r}")
        for cimke, pont in (("talca", QPoint(120, 660)), ("belyegkep", belyegkep)):
            ablak.setProperty("selectedIndexes", [])
            _porget(qt_app, 0.6)
            _menu_nyitas(qt_app, ablak, elemek)
            elotte = _kijeloltek()
            _kattint(qt_app, ablak, pont)
            sorok.append(
                f"kivul ({cimke} {pont.x()},{pont.y()}) utan nyitva={_nyitott(ablak)} "
                f"kijelolt={elotte!r}->{_kijeloltek()!r}"
            )

        # egy kijelölt képpel
        _atmeretez(qt_app, ablak, 1200)
        ablak.setProperty("selectedIndexes", [])
        _porget(qt_app, 0.6)
        _kattint(qt_app, ablak, belyegkep)
        sorok.append(f"ablak=1200x{racs.MAGAS} kijelolt={_kijeloltek()!r}")
        _gombok(ablak, sorok)
        racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / "picasapy-1200x680-kijelolt.png"))
        _atmeretez(qt_app, ablak, 670)
        elemek = _gombok(ablak, [])
        _menu_nyitas(qt_app, ablak, elemek)
        for tetel in _menu_tetelek(_menu(ablak)):
            sorok.append(f"trayMoreItem(kijelolt)={_leiras(tetel)}")

        szoveg = "\n".join(sorok) + "\n"
        (kimenet / "geometria.txt").write_text(szoveg, encoding="utf-8")
        print(szoveg)
    finally:
        state.controller.shutdown()
        state.screen_capture_controller.shutdown()
        state.edit_controller.cancelPendingPreview()
        state.edit_controller.waitForBackgroundWorkers(2.0)
        app_mod._shutdown_application_qml(state, 0)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", ".")),
        help="a PicasaPy forras vagy gyoker utvonala",
    )
    parser.add_argument("--munka", type=Path, required=True, help="ideiglenes munkamappa")
    parser.add_argument("--kimenet", type=Path, required=True, help="kimeneti kepmappa")
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
