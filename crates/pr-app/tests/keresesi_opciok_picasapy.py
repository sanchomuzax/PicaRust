"""A #443 keresési beállítások legördülőjének PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát kijelző nélkül (magyar felülettel, 1000x680) a Rust-próba
mintaképtárával, valódi egér- és billentyűeseményekkel (`QTest`) bejárja a legördülő állapotait,
és kiírja:
- a keresőmező, a `⌄` gomb, a törlőgomb, a legördülő és a benne lévő elemek helyét és méretét;
- a nyitás, zárás, gépelés és `Esc` viselkedését;
- az összevetéshez a képernyőképeket.

Használat:

    PICASAPY_ROOT=/ut/a/picasapy QT_QPA_PLATFORM=offscreen python3 \
        crates/pr-app/tests/keresesi_opciok_picasapy.py \
        --munka .tmp/opciok_munka --kimenet crates/pr-app/referencia/picasapy-keresesi-opciok
"""

from __future__ import annotations

import argparse
import os
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

SZELES, MAGAS = 1000, 680
KEPEK = (
    "csalad/kutya.png",
    "csalad/tenger-este.png",
    "csalad/Árvíz.png",
    "nyaralas/Tenger-reggel.png",
    "nyaralas/hegy.png",
)


def _keptar(keptar: Path, _picasapy: Path) -> None:
    """A Rust-próba (`kereses_felulet_tesztek.rs`) mintaképtára."""
    from PIL import Image

    for nev in KEPEK:
        ut = keptar / nev
        ut.parent.mkdir(parents=True, exist_ok=True)
        Image.new("RGB", (320, 240), (40, 90, 160)).save(ut, "PNG")
    (keptar / "nyaralas" / "balaton.mp4").write_bytes(b"nem valodi video")
    (keptar / "nyaralas" / ".picasa.ini").write_text(
        "[Tenger-reggel.png]\r\nstar=yes\r\n[hegy.png]\r\nstar=yes\r\n", encoding="utf-8"
    )


def _porget(qt_app, mp: float = 0.3) -> None:
    hatarido = time.monotonic() + mp
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.01)


def _geo(elem) -> str:
    from PySide6.QtCore import QPointF

    if elem is None:
        return "nincs"
    sarok = elem.mapToScene(QPointF(0, 0))
    return (
        f"x={sarok.x():.0f},y={sarok.y():.0f},w={elem.width():.0f},h={elem.height():.0f},"
        f"visible={elem.isVisible()},text={elem.property('text')!r}"
    )


def _kozep(elem):
    from PySide6.QtCore import QPoint, QPointF

    pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2))
    return QPoint(int(pont.x()), int(pont.y()))


def _elemek(ablak):
    from PySide6.QtCore import QObject

    nevek = (
        "toolbarSearchBox", "searchField", "searchbutton", "searchClear", "searchresult",
        "facesearch", "dupesearch", "starFilterButton", "faceFilter", "movieFilter",
        "dupeFilter", "mainToolbar",
    )
    return {nev: ablak.findChild(QObject, nev) for nev in nevek}


def _popup(ablak):
    from PySide6.QtCore import QObject

    return ablak.findChild(QObject, "searchOptionsPopup")


def _allapot(ablak, vezerlo, cimke: str, sorok: list[str]) -> None:
    from PySide6.QtCore import QPointF

    elemek = _elemek(ablak)
    popup = _popup(ablak)
    sorok.append(f"--- {cimke}")
    sorok.append(
        f"popup nyitva={popup.property('visible')} mezo_fokusz={elemek['searchField'].property('activeFocus')} "
        f"szoveg={elemek['searchField'].property('text')!r} mod={vezerlo.viewModeName} "
        f"gomb={vezerlo.buttonFilterName!r} kepek={vezerlo.photos.rowCount()} "
        f"sav={vezerlo.searchBarText!r}"
    )
    if popup.property("visible"):
        hatter = popup.property("background")
        sarok = hatter.mapToScene(QPointF(0, 0))
        sorok.append(
            f"popup x={sarok.x():.0f},y={sarok.y():.0f},w={hatter.width():.0f},h={hatter.height():.0f}"
        )
    for nev, elem in elemek.items():
        if nev == "mainToolbar" or elem is None:
            continue
        sorok.append(f"{nev}: {_geo(elem)}")
    sorok.append(f"mainToolbar: {_geo(elemek['mainToolbar'])}")


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    racs.keptar_keszit = _keptar
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QMetaObject, QPoint, Qt
    from PySide6.QtTest import QTest

    vezerlo = state.controller
    ablak.resize(SZELES, MAGAS)
    _porget(qt_app, 2.0)
    sorok: list[str] = []

    def mezo():
        return _elemek(ablak)["searchField"]

    def kattint(pont) -> None:
        QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
        _porget(qt_app)

    def gepel(szoveg: str) -> None:
        for jel in szoveg:
            QTest.keyClick(ablak, jel)
        _porget(qt_app, 0.8)

    def esc() -> None:
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        _porget(qt_app)

    def kep(nev: str) -> None:
        QTest.mouseMove(ablak, QPoint(5, 400))
        _porget(qt_app, 0.9)
        meret_mappa = kimenet / str(ablak.width())
        meret_mappa.mkdir(parents=True, exist_ok=True)
        racs._var_allando_kepre(qt_app, ablak).save(
            str(meret_mappa / f"picasapy-{nev}.png")
        )

    def nyitva() -> bool:
        return bool(_popup(ablak).property("visible"))

    def nyit() -> None:
        # a `⌄` csak fókuszban lévő vagy kitöltött mezőnél látszik, ezért a kapcsolók méréséhez
        # a legördülő a `Ctrl+F` útján, a vezérlő `openSearchOptions` hívásával nyílik
        if not nyitva():
            ablak.requestActivate()
            QMetaObject.invokeMethod(_elemek(ablak)["mainToolbar"], "openSearchOptions")
            _porget(qt_app, 0.8)

    def zar() -> None:
        if nyitva():
            kattint(QPoint(500, 400))

    def kapcsol(nev: str, mp: float = 1.5) -> None:
        nyit()
        _porget(qt_app, 0.6)
        elem = _elemek(ablak)[nev]
        sorok.append(f"kapcsolas elott: nyitva={nyitva()} {nev}: {_geo(elem)}")
        kattint(_kozep(elem))
        _porget(qt_app, mp)

    try:
        ablak.requestActivate()
        _porget(qt_app, 1.0)
        # az első egéresemény az ablak aktiválásáé
        kattint(QPoint(500, 400))
        _allapot(ablak, vezerlo, "indulas", sorok)
        kep("indulas")
        kattint(_kozep(mezo()))
        _allapot(ablak, vezerlo, "mezo fokuszban", sorok)
        kep("mezo")
        kattint(_kozep(_elemek(ablak)["searchbutton"]))
        _allapot(ablak, vezerlo, "nyitva kereses nelkul", sorok)
        kep("nyitva-ures")
        kattint(_kozep(_elemek(ablak)["searchbutton"]))
        _allapot(ablak, vezerlo, "ujra a gombra", sorok)
        kattint(_kozep(mezo()))
        gepel("tenger")
        _allapot(ablak, vezerlo, "tenger beirva", sorok)
        kep("mezo-szoveg")
        kattint(_kozep(_elemek(ablak)["searchbutton"]))
        _allapot(ablak, vezerlo, "nyitva keresessel", sorok)
        kep("nyitva-kereses")
        ablak.resize(1280, MAGAS)
        _porget(qt_app, 0.4)
        nyit()
        _allapot(ablak, vezerlo, "nyitva keresessel 1280", sorok)
        kep("nyitva-kereses")
        ablak.resize(SZELES, MAGAS)
        _porget(qt_app, 0.4)
        nyit()
        esc()
        _allapot(ablak, vezerlo, "Esc a gombfokusszal", sorok)
        nyit()
        kattint(_kozep(mezo()))
        _allapot(ablak, vezerlo, "nyitva, mezobe kattintva", sorok)
        gepel("x")
        _allapot(ablak, vezerlo, "nyitva, x gepelve", sorok)
        QTest.keyClick(ablak, Qt.Key.Key_Backspace)
        _porget(qt_app, 0.8)
        _allapot(ablak, vezerlo, "nyitva, x torolve", sorok)
        esc()
        _allapot(ablak, vezerlo, "Esc a mezobol", sorok)
        # kapcsolók keresés nélkül
        zar()
        kapcsol("facesearch")
        _allapot(ablak, vezerlo, "arc kapcsolo be, a legordulo nyitva marad-e", sorok)
        kep("arc")
        esc()
        _allapot(ablak, vezerlo, "Esc a legordulo gombjan", sorok)
        kapcsol("facesearch")
        _allapot(ablak, vezerlo, "arc kapcsolo ki", sorok)
        kapcsol("dupesearch", 2.5)
        _allapot(ablak, vezerlo, "dupe kapcsolo be", sorok)
        kep("dupe")
        zar()
        _allapot(ablak, vezerlo, "dupe, zarva (eszkoztar)", sorok)
        kep("dupe-zarva")
        esc()
        _allapot(ablak, vezerlo, "dupe Esc zarva", sorok)
        nyit()
        kattint(QPoint(300, 45))
        _allapot(ablak, vezerlo, "kivul kattintas az eszkoztaron", sorok)
        kattint(QPoint(500, 400))
        _allapot(ablak, vezerlo, "kivul kattintas a racson", sorok)
    finally:
        (kimenet / "meres.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", default=os.environ.get("PICASAPY_ROOT"), required=False)
    parser.add_argument("--munka", required=True)
    parser.add_argument("--kimenet", required=True)
    args = parser.parse_args()
    if not args.picasapy:
        print("Állítsd be a PICASAPY_ROOT változót vagy add meg a --picasapy kapcsolót.", file=sys.stderr)
        return 2
    meres(Path(args.picasapy), Path(args.munka).resolve(), Path(args.kimenet).resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
