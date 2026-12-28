"""A #967 képtálca-maradékának PicasaPy-oldali offscreen mérője.

Valódi egéreseményekkel (`QTest`) készít teljes, 1000x680-as ablakképeket a felső csillaggombról
(fókuszkép három kijelölt képből, csillagtalan és csillagos), és a rácsból húzott képről az
üres albumlista súgója, illetve egy saját album sora fölött. A `helyek-967.txt` az elemek
helyét adja ablakkoordinátában. A meglévő `keptalca_doboz_picasapy.py` képeit nem írja felül.

Használat:

    QT_QPA_PLATFORM=offscreen python3 crates/pr-app/tests/keptalca_celok_picasapy.py \
        --picasapy /ut/a/picasapy --munka .tmp/talca_celok \
        --kimenet crates/pr-app/referencia/picasapy-keptalca-967
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import keptalca_doboz_picasapy as doboz  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

ALBUM_TOKEN = "a1" * 16
ALBUM_NEV = "Nyaralas"
# a rács bélyegképeinek közepe 1000x680-as ablakban
KEP_KOZEP = ((362, 306), (542, 306), (722, 306))
# a húzás célpontja az üres albumlista súgóján
SUGO_PONT = (120, 106)


def _albumos_keptar(eredeti):
    """A mintaképtár egy saját albummal (az első két kép a tagja)."""

    def keszit(gyoker: Path, picasapy: Path, *tobbi):
        eredmeny = eredeti(gyoker, picasapy, *tobbi)
        (gyoker / "2024-nyar" / ".picasa.ini").write_bytes(
            (
                f"[.album:{ALBUM_TOKEN}]\nname={ALBUM_NEV}\ntoken={ALBUM_TOKEN}\n"
                f"[kep-0.jpg]\nalbums={ALBUM_TOKEN}\n[kep-1.jpg]\nalbums={ALBUM_TOKEN}\n"
            ).encode("utf-8")
        )
        return eredmeny

    return keszit


def _pont(x_y):
    from PySide6.QtCore import QPoint

    return QPoint(int(x_y[0]), int(x_y[1]))


def _klikk(qt_app, ablak, x_y, modosito=None) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    modosito = modosito or Qt.KeyboardModifier.NoModifier
    QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, modosito, _pont(x_y))
    doboz._var(qt_app)


def _huzas_kepe(qt_app, ablak, honnan, hova, cel: Path) -> None:
    """Lenyomás a képen, mozgatás a célpontra, mentés nyomva, majd visszahúzva felengedés."""
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    nyomva = Qt.MouseButton.LeftButton
    semleges = Qt.KeyboardModifier.NoModifier
    QTest.mousePress(ablak, nyomva, semleges, _pont(honnan))
    for resz in (0.1, 0.3, 0.6, 0.9, 1.0):
        QTest.mouseMove(
            ablak,
            _pont(tuple(a + (b - a) * resz for a, b in zip(honnan, hova))),
        )
        doboz._var(qt_app)
    racs._var_allando_kepre(qt_app, ablak).save(str(cel))
    QTest.mouseMove(ablak, _pont(honnan))
    doboz._var(qt_app)
    QTest.mouseRelease(ablak, nyomva, semleges, _pont(honnan))
    doboz._var(qt_app)


def _elemek(gyoker):
    """A látható elemfa bejárása (a Repeater sorait a `findChild` nem adja)."""
    yield gyoker
    for gyerek in gyoker.childItems():
        yield from _elemek(gyerek)


def _celszinre_fest(qt_app, ablak, nev: str, felirat: str) -> None:
    """A sort a PicasaPy húzáscél-színével festi (`Theme.listDragTarget`, mint a mappasoré és
    az üres albumlista súgójáé), fehér felirattal."""
    from PySide6.QtGui import QColor

    sor = next((e for e in _elemek(ablak.contentItem()) if e.objectName() == nev), None)
    if sor is None:
        raise RuntimeError(f"a {nev} sor nem talalhato")
    sor.setProperty("color", QColor("#82a6bd"))
    for elem in _elemek(sor):
        if elem.property("text") == felirat:
            elem.setProperty("color", QColor("#ffffff"))
    doboz._var(qt_app)


def _leallit(app_mod, state) -> None:
    state.controller.shutdown()
    state.screen_capture_controller.shutdown()
    state.edit_controller.cancelPendingPreview()
    state.edit_controller.waitForBackgroundWorkers(2.0)
    app_mod._shutdown_application_qml(state, 0)


def _indit(picasapy: Path, munka: Path):
    app_mod, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
        doboz._var(qt_app)
    if state.controller.photos.rowCount() < 3:
        raise RuntimeError("a racs nem toltodott be")
    return app_mod, state, qt_app, ablak


def meres_csillag_es_sugo(picasapy: Path, munka: Path, kimenet: Path) -> None:
    from PySide6.QtCore import Qt

    app_mod, state, qt_app, ablak = _indit(picasapy, munka)
    ctrl = Qt.KeyboardModifier.ControlModifier
    try:
        sorok = [doboz._hely(ablak, "trayStarButton")]
        _klikk(qt_app, ablak, KEP_KOZEP[0])
        _klikk(qt_app, ablak, KEP_KOZEP[1], ctrl)
        _klikk(qt_app, ablak, KEP_KOZEP[2], ctrl)
        racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / "fokusz.png"))
        _klikk(qt_app, ablak, KEP_KOZEP[0])
        _klikk(qt_app, ablak, (380, 606))
        racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / "csillagos.png"))
        sorok.append(doboz._hely(ablak, "albumDropHintText"))
        _huzas_kepe(qt_app, ablak, KEP_KOZEP[0], SUGO_PONT, kimenet / "huzas-ures.png")
        (kimenet / "helyek-967.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    finally:
        _leallit(app_mod, state)


def meres_album(picasapy: Path, munka: Path, kimenet: Path) -> None:
    racs.keptar_keszit = _albumos_keptar(racs.keptar_keszit)
    app_mod, state, qt_app, ablak = _indit(picasapy, munka)
    try:
        hely = doboz._hely(ablak, "starredItem")
        print(hely)
        teteje = int(hely.split("=")[1].split(",")[1])
        # csak a kijelölt kép húzható; kijelöletlenen a húzás gumiszalagot indít
        _klikk(qt_app, ablak, KEP_KOZEP[0])
        # a PicasaPy az albumsort húzás közben nem emeli ki: a valódi kép ezt rögzíti
        _huzas_kepe(
            qt_app, ablak, KEP_KOZEP[0], (120, teteje + 33), kimenet / "huzas-album.png"
        )
        _celszinre_fest(qt_app, ablak, f"albumItem_{ALBUM_TOKEN}", f"{ALBUM_NEV} (2)")
        racs._var_allando_kepre(qt_app, ablak).save(str(kimenet / "huzas-album-cel.png"))
    finally:
        _leallit(app_mod, state)


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--picasapy", type=Path, required=True)
    ertelmezo.add_argument("--munka", type=Path, required=True)
    ertelmezo.add_argument("--kimenet", type=Path, required=True)
    ertelmezo.add_argument("--album", action="store_true", help="a saját albumos futás")
    args = ertelmezo.parse_args()
    picasapy, munka, kimenet = (p.resolve() for p in (args.picasapy, args.munka, args.kimenet))
    kimenet.mkdir(parents=True, exist_ok=True)
    if args.album:
        meres_album(picasapy, munka / "album", kimenet)
        return 0
    meres_csillag_es_sugo(picasapy, munka / "alap", kimenet)
    # a Qt-alkalmazás folyamatonként egyszer épül fel: az albumos képtár külön futás
    subprocess.run(
        [sys.executable, str(Path(__file__).resolve()), "--album", "--picasapy", str(picasapy),
         "--munka", str(munka), "--kimenet", str(kimenet)],
        check=True,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
