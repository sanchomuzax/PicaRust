"""A #971 album- és Legutóbb frissítve menüjének PicasaPy-képei.

A referencia a 1000x680-as magyar PicasaPy offscreen futtatásból készül (`Open Sans`): a
rendes album jobb gombos menüje (`album-menu.png`), a Legutóbb frissítve soré
(`friss-menu.png`), mindkettő Rendezés almenüje (`album-rendezes.png`, `friss-rendezes.png`)
és az „Album törlése” megerősítő ablaka (`album-torles.png`). A helyeket a `geometria.txt`
rögzíti. A menük valódi jobb és bal kattintással nyílnak.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/album_menu_kep_picasapy_971.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-album-menu-971 \\
        --kimenet crates/pr-app/referencia/picasapy-album-menu-971
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import megnyitas_ezzel_kep_picasapy as alap
import racs_kep_picasapy as racs
import talca_csuszka_picasapy as talca

TOKEN = "proba971"
NEV = "próbaalbum"
# a PySide az ablakburkolót törölheti, ezért minden használt ablak életben marad
_ELTARTOTT: list = []


def _varj(qt_app, feltetel, nev: str, timeout: float = 15.0):
    hatarido = time.monotonic() + timeout
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        ertek = feltetel()
        if ertek:
            return ertek
        time.sleep(0.02)
    raise RuntimeError(f"időtúllépés: {nev}")


def _keptar_albummal() -> None:
    """A közös mintaképtár első mappájának két képe egy albumba kerül."""
    eredeti = racs.keptar_keszit

    def bovitett(gyoker, picasapy, *args, **kwargs):
        eredmeny = eredeti(gyoker, picasapy, *args, **kwargs)
        elso = eredmeny[0][0].split("/")[0]
        nevek = [r[0].split("/")[1] for r in eredmeny if r[0].split("/")[0] == elso][:2]
        szakaszok = [f"[.album:{TOKEN}]\nname={NEV}\ntoken={TOKEN}\n"]
        szakaszok += [f"[{n}]\nalbums={TOKEN}\n" for n in nevek]
        (gyoker / elso / ".picasa.ini").write_text("".join(szakaszok), encoding="utf-8")
        # friss módosítási idővel a Legutóbb frissítve sor is látszik
        for fajl, _tartalom, _ido in eredmeny:
            os.utime(gyoker / fajl, None)
        return eredmeny

    racs.keptar_keszit = bovitett


def _kattint(ablak, elem, gomb, popupban: bool) -> None:
    from PySide6.QtCore import QPointF, Qt
    from PySide6.QtTest import QTest

    cel = elem.window() if popupban else ablak
    _ELTARTOTT.append(cel)
    pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2)).toPoint()
    QTest.mouseClick(cel, gomb, Qt.KeyboardModifier.NoModifier, pont)


def _submenu_sor(menu, submenu):
    cim = submenu.property("title")
    pending = [menu.property("contentItem")]
    while pending:
        elem = pending.pop()
        if elem is None:
            continue
        if (
            "MenuItem" in elem.metaObject().className()
            and elem.property("text") == cim
            and not elem.objectName()
        ):
            return elem
        pending.extend(elem.childItems())
    raise RuntimeError(f"hiányzó almenüsor: {cim!r}")


def _ment(qt_app, panel_obj, kimenet: Path, nev: str, geometria: list[str]) -> None:
    from PySide6.QtCore import QPointF

    bg = panel_obj.property("background")
    win = bg.window()
    _ELTARTOTT.append(win)
    sarok = bg.mapToScene(QPointF(0, 0))
    x, y = round(sarok.x()), round(sarok.y())
    w, h = round(bg.width()), round(bg.height())
    kep = racs._var_allando_kepre(qt_app, win)
    if not kep.copy(x, y, w, h).save(str(kimenet / nev)):
        raise RuntimeError(f"nem menthető: {nev}")
    geometria.append(f"{nev} {x},{y},{w}x{h}")
    print(f"MENU_IMAGE {nev} {w}x{h} at ({x},{y})", flush=True)


def _eger_el(qt_app, ablak) -> None:
    from PySide6.QtCore import QPoint
    from PySide6.QtTest import QTest

    QTest.mouseMove(ablak, QPoint(900, 400))
    for _ in range(10):
        qt_app.processEvents()
        time.sleep(0.02)


def _menut_ment(qt_app, keres, ablakot, sor_nev: str, menu_nev: str, almenu_nev: str, fajlok,
                kimenet, geo):
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    sor = _varj(qt_app, lambda: alap.keresd(ablakot(), sor_nev), sor_nev)
    _kattint(ablakot(), sor, Qt.MouseButton.RightButton, False)
    _varj(qt_app, lambda: keres(menu_nev) and keres(menu_nev).property("opened"), f"{menu_nev} nyitva")
    _eger_el(qt_app, ablakot())
    _ment(qt_app, keres(menu_nev), kimenet, fajlok[0], geo)
    sorai = _submenu_sor(keres(menu_nev), keres(almenu_nev))
    _kattint(ablakot(), sorai, Qt.MouseButton.LeftButton, True)
    _varj(qt_app, lambda: keres(almenu_nev) and keres(almenu_nev).property("opened"),
          f"{almenu_nev} nyitva")
    _eger_el(qt_app, ablakot())
    _ment(qt_app, keres(almenu_nev), kimenet, fajlok[1], geo)
    QTest.keyClick(ablakot(), Qt.Key.Key_Escape)
    QTest.keyClick(ablakot(), Qt.Key.Key_Escape)
    keres(menu_nev).setProperty("visible", False)
    _varj(qt_app, lambda: not keres(menu_nev).property("visible"), f"{menu_nev} zárva")


def main(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    _keptar_albummal()
    app_mod, state, qt_app, elso = talca._alkalmazas_felepit(picasapy, munka)
    _ELTARTOTT.append(elso)
    from PySide6.QtCore import QObject, QPointF, Qt

    def ablakot():
        ablak = state.engine.rootObjects()[0]
        _ELTARTOTT.append(ablak)
        return ablak

    def keres(nev: str):
        elem = ablakot().findChild(QObject, nev)
        if elem is not None:
            _ELTARTOTT.append(elem)
        return elem

    geo: list[str] = []
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
    for _ in range(40):
        qt_app.processEvents()
        time.sleep(0.02)

    _menut_ment(
        qt_app, keres, ablakot, f"albumItem_{TOKEN}", "albumContextMenu",
        "albumMenuSortAlbumBy", ("album-menu.png", "album-rendezes.png"), kimenet, geo,
    )
    _menut_ment(
        qt_app, keres, ablakot, "recentlyUpdatedItem", "recentlyUpdatedContextMenu",
        "recentMenuSortAlbumBy", ("friss-menu.png", "friss-rendezes.png"), kimenet, geo,
    )

    sor = _varj(qt_app, lambda: alap.keresd(ablakot(), f"albumItem_{TOKEN}"), "albumsor")
    _kattint(ablakot(), sor, Qt.MouseButton.RightButton, False)
    _varj(qt_app, lambda: keres("albumContextMenu") and keres("albumContextMenu").property("opened"),
          "menü nyitva")
    torles = _varj(qt_app, lambda: keres("albumMenuDelete"), "törlés sor")
    _kattint(ablakot(), torles, Qt.MouseButton.LeftButton, True)
    _varj(qt_app, lambda: keres("deleteAlbumDialog") and keres("deleteAlbumDialog").property("opened"),
          "törlő ablak nyitva")
    _eger_el(qt_app, ablakot())
    _ment(qt_app, keres("deleteAlbumDialog"), kimenet, "album-torles.png", geo)
    for nev in ("deleteAlbumMessageLabel", "deleteAlbumYesButton", "deleteAlbumNoButton"):
        elem = alap.keresd(ablakot(), nev) or keres(nev)
        if elem is not None:
            p = elem.mapToScene(QPointF(0, 0))
            geo.append(
                f"{nev} {round(p.x())},{round(p.y())},{round(elem.width())}x{round(elem.height())} "
                f"text={elem.property('text')!r} focus={elem.property('activeFocus')}"
            )
    (kimenet / "geometria.txt").write_text("\n".join(geo) + "\n", encoding="utf-8")
    print("\n".join(geo), flush=True)


if __name__ == "__main__":
    alap_ut = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(
            os.environ.get("PICASAPY_ROOT") or Path.home() / ".local/share/picarust-merce/picasapy"
        ),
    )
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument(
        "--kimenet", type=Path, default=alap_ut / "referencia" / "picasapy-album-menu-971"
    )
    args = parser.parse_args()
    main(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    sys.stdout.flush()
    os._exit(0)
