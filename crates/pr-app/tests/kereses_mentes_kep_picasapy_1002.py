"""A keresés mentését megerősítő ablak PicasaPy-képe (#1002).

A referencia a 1000x680-as magyar PicasaPy offscreen futtatásból készül (`Open Sans`). Az
ablakot a mérő ugyanazzal a hívással nyitja, amelyet a `MainMenuBar.qml` 1000 találat felett
futtat, mert a mintaképtár kicsi; az ablak szövege és elrendezése a találatszámtól nem függ.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/kereses_mentes_kep_picasapy_1002.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-kereses-mentes-1002 \\
        --kimenet crates/pr-app/referencia/picasapy-kereses-mentes-1002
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
import album_menu_kep_picasapy_971 as minta
import megnyitas_ezzel_kep_picasapy as alap
import talca_csuszka_picasapy as talca

ELEMEK = ("saveSearchMessageLabel", "saveSearchYesButton", "saveSearchNoButton",
          "saveSearchCancelButton")


def main(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    _app_mod, state, qt_app, elso = talca._alkalmazas_felepit(picasapy, munka)
    minta._ELTARTOTT.append(elso)
    from PySide6.QtCore import QObject, QPointF
    from PySide6.QtQml import QQmlExpression, qmlContext

    def ablakot():
        ablak = state.engine.rootObjects()[0]
        minta._ELTARTOTT.append(ablak)
        return ablak

    for _ in range(40):
        qt_app.processEvents()
        time.sleep(0.02)

    def keres(nev: str):
        elem = ablakot().findChild(QObject, nev) or alap.keresd(ablakot(), nev)
        if elem is not None:
            minta._ELTARTOTT.append(elem)
        return elem

    betolto = keres("saveSearchDialogLoader")
    if betolto is None:
        raise RuntimeError("nincs meg a saveSearchDialogLoader")

    # a MainMenuBar.qml onSaveSearchRequested ágának szövege, a magyar fordítóval
    kifejezes = QQmlExpression(
        qmlContext(betolto),
        betolto,
        'ensure().ask("", qsTranslate("MainMenuBar", "This will create an album with more than '
        '1000 images.  Do you want to continue?"))',
    )
    kifejezes.evaluate()
    if kifejezes.hasError():
        raise RuntimeError(kifejezes.error().toString())
    minta._varj(
        qt_app,
        lambda: keres("saveSearchConfirm") and keres("saveSearchConfirm").property("opened"),
        "a megerősítő ablak nyitva",
    )
    minta._eger_el(qt_app, ablakot())
    geo: list[str] = []
    minta._ment(qt_app, keres("saveSearchConfirm"), kimenet, "kereses-mentes.png", geo)
    for nev in ELEMEK:
        elem = keres(nev)
        if elem is None:
            continue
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
        "--kimenet", type=Path, default=alap_ut / "referencia" / "picasapy-kereses-mentes-1002"
    )
    args = parser.parse_args()
    main(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    sys.stdout.flush()
    os._exit(0)
