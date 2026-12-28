"""A #1014 jegy PicasaPy-mérése: a főablak legkisebb mérete és az 1013 px-es kép.

Magyar főablak, Open Sans, a rácsmérő szintetikus képtára. Az `ablak-minimum.txt` a
`minimumWidth`/`minimumHeight` értéke három állapotban: friss rácsban, nyitott nézővel és a
néző bezárása utáni rácsban. A kép a legkisebb szélességű (1013x680) rács, kijelölés nélkül.

Használat:

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software PYTHONDONTWRITEBYTECODE=1 \
      "$HOME/Documents/PicasaPy/.venv/bin/python" -B \
      crates/pr-app/referencia/picasapy-foablak-1014/foablak_minimum_picasapy.py \
      --picasapy "$HOME/.local/share/picarust-merce/picasapy" \
      --munka .tmp/foablak-1014 --kimenet crates/pr-app/referencia/picasapy-foablak-1014
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests"))

import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402


def _porget(qt_app, mp: float) -> None:
    hatarido = time.monotonic() + mp
    while time.monotonic() < hatarido:
        qt_app.processEvents()
        time.sleep(0.02)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    _, state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    from PySide6.QtCore import QObject, QPointF

    sorok: list[str] = []

    def rogzit(allapot: str) -> None:
        sorok.append(f"{allapot} {ablak.minimumWidth()} {ablak.minimumHeight()}")

    _porget(qt_app, 1.0)
    if state.controller.photos.rowCount() == 0:
        state.controller._reload()
        _porget(qt_app, 1.0)
    if state.controller.photos.rowCount() == 0:
        raise RuntimeError("a képtár képei nem töltődtek be")
    rogzit("racs")
    szeles = ablak.minimumWidth()
    ablak.resize(szeles, racs.MAGAS)
    _porget(qt_app, 0.6)
    kep = racs._var_allando_kepre(qt_app, ablak)
    if not kep.save(str(kimenet / f"picasapy-{szeles}x{racs.MAGAS}.png")):
        raise RuntimeError("a kép nem menthető")
    for nev in ("trayPrintButton", "trayEmailButton", "trayExportButton", "trayMoreButton"):
        elem = ablak.findChild(QObject, nev)
        if elem is not None:
            sarok = elem.mapToScene(QPointF(0, 0))
            print(
                f"{nev}: x={sarok.x():.1f} y={sarok.y():.1f} "
                f"w={elem.width():.1f} h={elem.height():.1f} visible={elem.isVisible()}"
            )

    ablak.setProperty("selectedIndexes", [0])
    ablak.setProperty("selectedIndex", 0)
    ablak.setProperty("viewerOpen", True)
    _porget(qt_app, 4.0)
    rogzit("nezo")
    ablak.setProperty("viewerOpen", False)
    _porget(qt_app, 2.0)
    rogzit("nezo-utani-racs")
    (kimenet / "ablak-minimum.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    print("\n".join(sorok))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    meres(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
