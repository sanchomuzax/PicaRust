"""Az Összes szerkesztés visszavonása kérdésének PicasaPy-képe (#1000).

A referencia a 1000x680-as magyar PicasaPy offscreen futtatásból készül (`Open Sans`). Az ablakot
a mérő ugyanazzal a hívással nyitja, mint a könyvtár menüje: `openForLibrary([0])`.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/osszes_visszavonas_kep_picasapy_1000.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-osszes-visszavonas-1000 \\
        --kimenet crates/pr-app/referencia/picasapy-osszes-visszavonas-1000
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

# a vörösszemes eset szövegét a mérő teszi ki: a kép neve a magyar minta %1 helyére kerül
ESETEK = (
    ("osszes-visszavonas", "ensure().openForLibrary([0])"),
    ("egy-kep", "ensure().openFor([0])"),
    (
        "vorosszem",
        '(function() { var d = ensure(); d.openForLibrary([0]); d.message += "\\n\\n" + '
        'qsTranslate("MainDialogs", "Red eye fixes have been applied to %1.\\nIf you remove all '
        'edits, your red eye fixes cannot be recovered with redo. \\nAre you sure you want to '
        'remove the fixes forever?").arg("kep.jpg"); })()',
    ),
)
ELEMEK = ("undoAllEditsMessageLabel", "undoAllEditsYesButton", "undoAllEditsNoButton")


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

    geo: list[str] = []

    def futtat(hivas: str):
        betolto = keres("undoAllEditsDialogLoader")
        if betolto is None:
            raise RuntimeError("nincs meg az undoAllEditsDialogLoader")
        kifejezes = QQmlExpression(qmlContext(betolto), betolto, hivas)
        ertek = kifejezes.evaluate()
        if kifejezes.hasError():
            raise RuntimeError(kifejezes.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    for nev, hivas in ESETEK:
        futtat(hivas)
        minta._varj(qt_app, lambda: futtat("ensure().opened"), f"{nev} nyitva")
        minta._eger_el(qt_app, ablakot())
        minta._ment(qt_app, keres("undoAllEditsDialog"), kimenet, f"{nev}.png", geo)
        for elemnev in ELEMEK:
            elem = keres(elemnev)
            p = elem.mapToScene(QPointF(0, 0))
            geo.append(
                f"{elemnev} {round(p.x())},{round(p.y())},"
                f"{round(elem.width())}x{round(elem.height())} "
                f"text={elem.property('text')!r} focus={elem.property('activeFocus')}"
            )
        futtat("ensure().close()")
        minta._varj(qt_app, lambda: not futtat("ensure().visible"), f"{nev} bezárva")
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
        "--kimenet", type=Path, default=alap_ut / "referencia" / "picasapy-osszes-visszavonas-1000"
    )
    args = parser.parse_args()
    main(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    sys.stdout.flush()
    os._exit(0)
