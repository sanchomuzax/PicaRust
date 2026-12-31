"""PicasaPy referencia az Eszközök, Kísérleti almenü másodpéldány-sorához (#995).

Két képet ír (1000x680, magyar felület, a rácsmérő mintakönyvtára): a nyitott almenüt
kiemelés nélkül és a másodpéldány-sort kiemelve. A futás végén a Ctrl+F6 kétszeri leütése
utáni nézetmódot is kiírja. A PicasaPy leállító lépései nélkül lép ki (agent #625).
"""

from __future__ import annotations

import argparse
import os
import signal
import subprocess
import sys
from pathlib import Path

BEILLESZTES_HELYE = '''            sorra_kattint(
                eszkoz_menu,
                "it.subMenu && it.subMenu.objectName === 'menuToolsExperimental'",
            )
            sorra_kattint(
                kiserleti_menu,
                "it.subMenu && (it.subMenu.title === 'Keresés...'"
'''

MASODPELDANY_MERES = '''            sorra_kattint(
                eszkoz_menu,
                "it.subMenu && it.subMenu.objectName === 'menuToolsExperimental'",
            )
            for sorszam, nev in ((-1, "almenu"), (1, "kiemelt")):
                QTest.mouseMove(ablak, QPoint(SZELES - 10, 660))
                kiserleti_menu.setProperty("currentIndex", sorszam)
                _var_allando_kepre(qt_app, ablak).save(str(kimenet / f"picasapy-{nev}.png"))
            invoke(kiserleti_menu, "close()")
            invoke(eszkoz_menu, "close()")
            _var_allando_kepre(qt_app, ablak)
            print("nézetmód indulás után:", state.controller.viewModeName, flush=True)
            for leutes in (1, 2):
                QTest.keyClick(ablak, Qt.Key.Key_F6, Qt.KeyboardModifier.ControlModifier)
                # a keresés háttérszálon fut, a hét mintaképre ennyi bőven elég
                hatarido = time.monotonic() + 3.0
                while time.monotonic() < hatarido:
                    qt_app.processEvents()
                    time.sleep(0.02)
                print(f"nézetmód a {leutes}. Ctrl+F6 után:",
                      state.controller.viewModeName, flush=True)
            sys.stdout.flush()
            os._exit(0)
            sorra_kattint(
                kiserleti_menu,
                "it.subMenu && (it.subMenu.title === 'Keresés...'"
'''


def main() -> None:
    signal.alarm(300)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()

    repo = Path(__file__).resolve().parents[3]
    szoveg = (repo / "crates/pr-app/tests/racs_kep_picasapy.py").read_text(encoding="utf-8")
    belepes = "    raise SystemExit(main())"
    if BEILLESZTES_HELYE not in szoveg or belepes not in szoveg:
        raise RuntimeError("a PicasaPy menümérő szerkezete megváltozott")
    szoveg = szoveg.replace(BEILLESZTES_HELYE, MASODPELDANY_MERES, 1)
    szoveg = szoveg.replace(belepes, "    signal.alarm(300)\n" + belepes, 1)
    szoveg = szoveg.replace("import argparse\n", "import argparse\nimport signal\n", 1)

    ideiglenes = repo / ".tmp/racs_kep_picasapy_masodpeldany.py"
    ideiglenes.parent.mkdir(parents=True, exist_ok=True)
    ideiglenes.write_text(szoveg, encoding="utf-8")
    munka = args.munka.expanduser().resolve()
    kimenet = args.kimenet.expanduser().resolve()
    kimenet.mkdir(parents=True, exist_ok=True)
    staging = munka.with_name(munka.name + "-kepek")
    try:
        subprocess.run(
            [
                sys.executable, "-B", str(ideiglenes),
                "--picasapy", str(args.picasapy.expanduser().resolve()),
                "--munka", str(munka),
                "--kimenet", str(staging),
                "--menusor-measure",
            ],
            check=True,
            timeout=330,
            env={**os.environ, "QT_QPA_PLATFORM": "offscreen", "QT_QUICK_BACKEND": "software"},
        )
        for nev in ("picasapy-almenu.png", "picasapy-kiemelt.png"):
            (staging / nev).replace(kimenet / nev)
    finally:
        ideiglenes.unlink(missing_ok=True)
        if staging.is_dir():
            for fajl in staging.iterdir():
                fajl.unlink()
            staging.rmdir()


if __name__ == "__main__":
    main()
    sys.stdout.flush()
    os._exit(0)
