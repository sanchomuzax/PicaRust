#!/usr/bin/env python3
"""A PicasaPy felületi betűjének (Open Sans) szélességmérése, kijelző nélkül (#419).

A PicasaPy a saját `_install_ui_font` hívásával tölti be a csomagolt Open Sans Regular és Bold
betűt, és ezt állítja az alkalmazás betűjének. A szkript ugyanezt hívja meg, majd valódi QML
`Text` elemekkel méri a feliratok szélességét `Theme.fontSize` méreten (12 px), tehát ugyanazzal a
Qt-szövegelrendezéssel, amelyet a PicasaPy felülete használ. A gombra a `PicasaButton` valódi
`implicitWidth` értéke is mérve van (a diavetítés Kilépés gombja, `✕ Kilépés`); ez a
táblában csak megjegyzés, mert a `✕` jelet tartalék betű adja, amely gépenként más.

A mérés parancsa a PicasaPy saját `.venv`-jével, a PicaRust munkafa gyökeréből:

    PICASAPY_ROOT=/ut/a/PicasaPy /ut/a/PicasaPy/.venv/bin/python -B \
        crates/pr-app/tests/betu_picasapy_meres.py > crates/pr-app/tests/data/betu_picasapy_meres.rs

Bájtra összevetés a beágyazott táblával (eltérésnél 1-gyel lép ki):

    PICASAPY_ROOT=/ut/a/PicasaPy /ut/a/PicasaPy/.venv/bin/python -B \
        crates/pr-app/tests/betu_picasapy_meres.py --check crates/pr-app/tests/data/betu_picasapy_meres.rs

A szkript nem hoz létre fájlt, és a QML-gyorsítótárat kikapcsolja.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

sys.dont_write_bytecode = True

#: A főmenü nyolc magyar címe, a PicaRust menüsorában kirajzolt feliratokkal egyezően.
MENUCIMEK = (
    "Fájl",
    "Szerkesztés",
    "Nézet",
    "Mappa",
    "Kép",
    "Létrehozás",
    "Eszközök",
    "Súgó",
)
#: Vastag feliratok: az alsó állapotsor Bold betűvel rajzol.
ALLAPOTSZOVEGEK = (
    "Kilépés",
    "13 KB a lemezen",
    "7 kép, 2 mappa",
    "Címkék: nyár (2), tel (2), 2024 (1), család (1)",
)
#: A diavetítés Kilépés gombjának felirata: a PicasaPy `"✕ " + qsTr("Exit")`, magyarul.
KILEPES_GOMB = "✕ Kilépés"
#: A felirat nélküli, de ugyanazon betűvel mért mondat: ékezetek, számok, írásjelek.
MONDAT = "Árvíztűrő tükörfúrógép, 2024. május 7. (12 kép)"


def _picasapy_src(gyoker: Path) -> Path:
    src = gyoker / "src"
    if (src / "picasapy").is_dir():
        return src
    if (gyoker / "picasapy").is_dir():
        return gyoker
    raise FileNotFoundError(f"Nem található a picasapy csomag itt: {gyoker}")


class Mero:
    """Valódi QML elemekkel mér a PicasaPy betűbeállítása mellett."""

    def __init__(self, gyoker: Path) -> None:
        src = _picasapy_src(gyoker)
        sys.path.insert(0, str(src))
        os.environ["QT_QPA_PLATFORM"] = "offscreen"
        os.environ["QML_DISABLE_DISK_CACHE"] = "1"
        from PySide6.QtGui import QGuiApplication
        from PySide6.QtQml import QQmlEngine

        from picasapy.app import application as app_mod

        self._app = QGuiApplication(["betu_picasapy_meres"])
        app_mod._install_ui_font(self._app)
        if self._app.font().family() != "Open Sans":
            raise RuntimeError("a PicasaPy nem az Open Sans betűt állította be")
        self._motor = QQmlEngine()
        self._motor.addImportPath(str(src / "picasapy" / "app" / "qml"))
        self._tartas: list[object] = []
        self.betumeret = int(self._elem("Item { property int ertek: Theme.fontSize }", "ertek"))
        if self.betumeret != 12:
            raise RuntimeError(f"a Theme.fontSize nem 12, hanem {self.betumeret}")
        self.verzio = _verzio(src)

    def _elem(self, kod: str, tulajdonsag: str) -> float:
        from PySide6.QtCore import QUrl
        from PySide6.QtQml import QQmlComponent

        osszetevo = QQmlComponent(self._motor)
        osszetevo.setData(f"import QtQuick\nimport PicasaPy\n{kod}".encode(), QUrl("file:///meres.qml"))
        objektum = osszetevo.create()
        if objektum is None:
            raise RuntimeError(f"a mérő QML nem épül fel: {osszetevo.errors()}")
        # a PySide az elemet az összetevővel együtt törli: mindkettőt életben kell tartani
        self._tartas.extend([osszetevo, objektum])
        return float(objektum.property(tulajdonsag))

    def szoveg(self, szoveg: str, vastag: bool) -> float:
        kod = (
            f'Text {{ text: "{szoveg}"; font.pixelSize: Theme.fontSize; '
            f"font.bold: {str(vastag).lower()} }}"
        )
        return self._elem(kod, "implicitWidth")

    def gomb(self, szoveg: str) -> float:
        return self._elem(f'PicasaButton {{ text: "{szoveg}" }}', "implicitWidth")


def _verzio(src: Path) -> str:
    try:
        from picasapy import __version__

        return str(__version__)
    except Exception:  # a verzió csak tájékoztató sor, a mérést nem érinti
        return "ismeretlen"


def _szam(ertek: float) -> str:
    # ezredképpontra kerekítve: ennél pontosabb szám f32-ben már "túl pontos" lenne a clippynek
    return f"{ertek:.3f}"


def tabla(gyoker: Path) -> str:
    mero = Mero(gyoker)
    sorok = [
        "// A betu_picasapy_meres.py kimenete (#419): a PicasaPy Open Sans feliratainak szélessége.",
        f"// Mért PicasaPy verzió: {mero.verzio}, betűméret: {mero.betumeret} px.",
        "",
        "pub struct SzovegMeres {",
        "    pub szoveg: &'static str,",
        "    pub vastag: bool,",
        "    pub szelesseg: f32,",
        "}",
        "",
        "pub const SZOVEG_MERESEK: &[SzovegMeres] = &[",
    ]
    for szoveg in (*MENUCIMEK, "Kilépés", MONDAT):
        sorok.append(_sor(szoveg, False, mero.szoveg(szoveg, False)))
    for szoveg in (*ALLAPOTSZOVEGEK, MONDAT):
        sorok.append(_sor(szoveg, True, mero.szoveg(szoveg, True)))
    sorok += [
        "];",
        "",
        "// Tájékoztató: a `PicasaButton` valódi szélessége a diavetítés Kilépés gombjának",
        f'// feliratával ("{KILEPES_GOMB}"): {_szam(mero.gomb(KILEPES_GOMB))} px.',
        "",
    ]
    return "\n".join(sorok)


def _sor(szoveg: str, vastag: bool, szelesseg: float) -> str:
    return (
        f'    SzovegMeres {{ szoveg: "{szoveg}", vastag: {str(vastag).lower()}, '
        f"szelesseg: {_szam(szelesseg)} }},"
    )


def main() -> int:
    ertelmezo = argparse.ArgumentParser(description=__doc__)
    ertelmezo.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    ertelmezo.add_argument("--check", type=Path, help="a beágyazott tábla, amellyel bájtra összevet")
    args = ertelmezo.parse_args()
    kimenet = tabla(args.picasapy.resolve())
    if args.check is None:
        sys.stdout.write(kimenet)
        return 0
    if args.check.read_text(encoding="utf-8") != kimenet:
        print(f"ELTÉRÉS: {args.check} nem egyezik a mérés kimenetével", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
