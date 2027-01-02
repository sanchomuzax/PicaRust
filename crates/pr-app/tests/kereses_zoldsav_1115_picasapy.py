"""A zöld sáv PicasaPy-mérése keresés közbeni mappára szűkítés mellett (#1115).

Magyar főablak 1000x680-ban (`Open Sans`), a `kereses_albumok_1115_picasapy.py`
mintaképtárával. A keresés a `tenger` szóra fut, majd a `nyaralas` mappára
szűkít a `selectFolderKeepSearch` úton, ahogy a hasáb mappasorra kattintás
is teszi. Kimenet: `picasapy-zoldsav-1115.png` és `geometria.txt` a
`filterResultsBar`, a `searchBackToViewAll` és a `filterStatusLabel`
helyével és szövegével.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        "$HOME/Documents/PicasaPy/.venv/bin/python" -B \\
        crates/pr-app/tests/kereses_zoldsav_1115_picasapy.py \\
        --picasapy "$HOME/.local/share/picarust-merce/picasapy" \\
        --munka .tmp/picasapy-kereses-zoldsav-1115 \\
        --kimenet crates/pr-app/referencia/picasapy-kereses-zoldsav-1115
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
import kereses_albumok_1115_picasapy as albumok  # noqa: E402
import racs_kep_picasapy as racs  # noqa: E402

ELEMEK = ("filterResultsBar", "searchBackToViewAll", "filterStatusLabel")


def _var(qt_app, db: int = 25) -> None:
    for _ in range(db):
        qt_app.processEvents()
        time.sleep(0.02)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    if munka.exists():
        shutil.rmtree(munka)
    munka.mkdir(parents=True, exist_ok=True)
    racs.keptar_keszit = albumok._keptar_albumokkal

    import athelyezes_kep_picasapy as ath
    from PySide6.QtCore import QObject, QPoint, QPointF
    from PySide6.QtTest import QTest

    qt_app, state, ablak, keptar = ath._indit(picasapy, munka)
    controller = state.controller
    controller.search("tenger")
    _var(qt_app, 30)
    controller.selectFolderKeepSearch(str(keptar / "nyaralas"))
    _var(qt_app, 30)
    QTest.mouseMove(ablak, QPoint(5, 400))
    _var(qt_app, 20)

    geo: list[str] = [
        f"searchActive={controller.searchActive} "
        f"resultCount={controller.searchResultCount} "
        f"filterStatusText={controller.filterStatusText!r}"
    ]
    for nev in ELEMEK:
        elem = ablak.findChild(QObject, nev)
        if elem is None:
            geo.append(f"{nev} hianyzik")
            continue
        p = elem.mapToScene(QPointF(0, 0))
        geo.append(
            f"{nev} {round(p.x())},{round(p.y())},"
            f"{round(elem.width())}x{round(elem.height())} "
            f"visible={elem.isVisible()} text={elem.property('text')!r}"
        )
    out_1000 = kimenet / "1000"
    out_1000.mkdir(parents=True, exist_ok=True)
    ablak.grabWindow().save(str(out_1000 / "picasapy-zoldsav-1115.png"))
    (kimenet / "geometria.txt").write_text("\n".join(geo) + "\n", encoding="utf-8")
    print("\n".join(geo), flush=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", "~/.local/share/picarust-merce/picasapy")),
    )
    parser.add_argument("--munka", type=Path, default=Path(".tmp/picasapy-kereses-zoldsav-1115"))
    parser.add_argument(
        "--kimenet",
        type=Path,
        default=Path("crates/pr-app/referencia/picasapy-kereses-zoldsav-1115"),
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet.resolve())
    os._exit(0)


if __name__ == "__main__":
    raise SystemExit(main())
