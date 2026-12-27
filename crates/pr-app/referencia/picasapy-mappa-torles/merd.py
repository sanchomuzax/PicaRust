"""A #942 mérője: a PicasaPy mappatörlése és mappaeltávolítása futtatva.

A valódi PicasaPy indul el (offscreen, magyar felület, Open Sans) egy szintetikus képtáron, saját
HOME-mal és lomtárral. A két kérdést a mappapanel függvényei nyitják meg, ahogy a menük; a
billentyűket és a gombokat valódi események adják. Kimenet:

- `meres.txt`: a kérdések szövege, gombjai, fókusza, billentyűi, és a két művelet végállapota
  (lemez, lomtár, ini, figyelt mappák, scanlist, index, aktív mappa, kijelölés);
- `torles.png`, `eltavolitas.png` és `geometria.txt`: a két kérdés képe (csak a párbeszéd,
  rögzített mintaúttal) és helye az 1000x680-as ablakban.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-mappa-torles/merd.py --munka .tmp/picasapy-mappa-torles
"""

from __future__ import annotations

import argparse
import os
import shutil
import sqlite3
import sys
from pathlib import Path

ITT = Path(__file__).resolve().parent
sys.path.insert(0, str(ITT.parents[1] / "tests"))

import athelyezes_kep_picasapy as ath  # noqa: E402

PARBESZEDEK = {
    "torles": ("deleteFolderConfirmDialog", "torlesLomtarba"),
    "eltavolitas": ("removeFolderConfirmDialog", "eltavolitasAPicasabol"),
}

#: a képekhez: rögzített, gépfüggetlen utak (nem kell létezniük)
MINTA_UTAK = {"torles": "/kepek/2024-nyar", "eltavolitas": "/kepek/2025-tel"}


def _kifejezes(targy, szoveg):
    from PySide6.QtQml import QQmlExpression, qmlContext

    kifejezes = QQmlExpression(qmlContext(targy), targy, szoveg)
    ertek = kifejezes.evaluate()
    if kifejezes.hasError():
        raise RuntimeError(kifejezes.error().toString())
    return ertek[0] if isinstance(ertek, tuple) else ertek


def _js(targy, nev: str):
    ertek = _kifejezes(targy, f"JSON.stringify({nev})")
    return str(ertek)


def _faallapot(gyoker: Path) -> list[str]:
    if not gyoker.exists():
        return ["(nincs)"]
    return sorted(
        ut.relative_to(gyoker).as_posix() + ("/" if ut.is_dir() else "")
        for ut in gyoker.rglob("*")
    )


def _szoveg(ut: Path, keptar: Path) -> str:
    if not ut.is_file():
        return "(nincs)"
    return ut.read_text(encoding="utf-8", errors="replace").replace(str(keptar), "<keptar>")


def _index(data_dir: Path, keptar: Path) -> list[str]:
    conn = sqlite3.connect(data_dir / "index.db")
    try:
        sorok = []
        tablak = [t for (t,) in conn.execute("SELECT name FROM sqlite_master WHERE type='table'")]
        for tabla in sorted(tablak):
            oszlopok = [o[1] for o in conn.execute(f"PRAGMA table_info({tabla})")]
            for oszlop in ("path", "folder_path"):
                if oszlop in oszlopok and tabla in {"folders", "removed_folders", "photos"}:
                    utak = sorted(
                        str(u).replace(str(keptar), "<keptar>")
                        for (u,) in conn.execute(f"SELECT {oszlop} FROM {tabla}")
                    )
                    sorok.append(f"{tabla}.{oszlop}: {utak}")
        return sorok
    finally:
        conn.close()


class _Meres:
    def __init__(self, picasapy: Path, munka: Path, kimenet: Path) -> None:
        shutil.rmtree(munka, ignore_errors=True)
        munka.mkdir(parents=True)
        self.munka = munka
        self.kimenet = kimenet
        self.sorok: list[str] = []
        self.geometria: list[str] = []
        self.qt_app, self.state, self.ablak, self.keptar = ath._indit(picasapy, munka)
        self.pane = self._keres("folderPane")

    def _keres(self, nev):
        from PySide6.QtCore import QObject

        elem = self.ablak.findChild(QObject, nev)
        if elem is None:
            raise RuntimeError(f"nincs {nev}")
        return elem

    def var(self, db: int = 40) -> None:
        ath._var(self.qt_app, db)

    def ir(self, sor: str) -> None:
        self.sorok.append(sor.replace(str(self.keptar), "<keptar>").replace(str(self.munka), "<munka>"))

    def dialogus(self, fajta: str, mappa: Path):
        nev, fuggveny = PARBESZEDEK[fajta]
        _kifejezes(self.pane, f'{fuggveny}("{mappa}")')
        self.var()
        return self._keres(nev)

    def leiras(self, fajta: str, parbeszed) -> None:
        from PySide6.QtCore import QObject

        self.ir(f"[{fajta}] cim={parbeszed.property('title')!r}")
        self.ir(f"[{fajta}] uzenet={parbeszed.property('message')!r}")
        for tulajdonsag in (
            "iconType", "yesText", "noText", "cancelText", "noVisible", "cancelVisible",
            "rememberVisible", "focusYesOnOpen", "focusNoOnOpen",
        ):
            ertek = parbeszed.property(tulajdonsag)
            if ertek is not None:
                self.ir(f"[{fajta}] {tulajdonsag}={ertek!r}")
        elotag = parbeszed.property("namePrefix")
        for utotag in ("YesButton", "NoButton", "CancelButton"):
            gomb = parbeszed.findChild(QObject, f"{elotag}{utotag}")
            if gomb is not None and gomb.property("visible"):
                self.ir(f"[{fajta}] gomb {utotag} felirat={gomb.property('text')!r} "
                        f"fokusz={bool(gomb.property('activeFocus'))}")

    def kep(self, fajta: str) -> None:
        """A kérdés képe rögzített mintaúttal: a PicaRust próbája ugyanezt az utat írja ki.

        Csak maga a párbeszéd kerül a képbe, így gépfüggő útvonal nem jut a repóba."""
        parbeszed = self.dialogus(fajta, Path(MINTA_UTAK[fajta]))
        x = _kifejezes(parbeszed, "contentItem.parent.mapToItem(null, 0, 0).x")
        y = _kifejezes(parbeszed, "contentItem.parent.mapToItem(null, 0, 0).y")
        szelesseg = _kifejezes(parbeszed, "width")
        magassag = _kifejezes(parbeszed, "height")
        self.geometria.append(f"{fajta} {x:.0f} {y:.0f} {szelesseg:.0f} {magassag:.0f}")
        kivagas = self.ablak.grabWindow().copy(
            round(x), round(y), round(szelesseg), round(magassag)
        )
        if not kivagas.save(str(self.kimenet / f"{fajta}.png")):
            raise RuntimeError("a kep nem mentheto")
        _kifejezes(parbeszed, "close()")
        self.var(10)

    def billentyu(self, fajta: str, mappa: Path) -> None:
        """Melyik billentyű zárja be a kérdést, és megtörténik-e a művelet (a lemez ellenőrzésével).

        Mindegyik billentyű friss próbamappán fut, hogy a kimenetek ne keveredjenek."""
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        for nev, kod, mod in (
            ("Esc", Qt.Key.Key_Escape, Qt.KeyboardModifier.NoModifier),
            ("Enter", Qt.Key.Key_Return, Qt.KeyboardModifier.NoModifier),
            ("Szokoz", Qt.Key.Key_Space, Qt.KeyboardModifier.NoModifier),
            ("Tab,Enter", None, Qt.KeyboardModifier.NoModifier),
        ):
            proba = mappa.parent / f"proba-{fajta}-{nev.replace(',', '-')}"
            shutil.copytree(mappa, proba)
            self.state.controller.rescan()
            self.var(80)
            parbeszed = self.dialogus(fajta, proba)
            if kod is None:
                QTest.keyClick(self.ablak, Qt.Key.Key_Tab, mod)
                self.var(10)
                QTest.keyClick(self.ablak, Qt.Key.Key_Return, mod)
            else:
                QTest.keyClick(self.ablak, kod, mod)
            self.var(80)
            nyitva = bool(parbeszed.property("visible"))
            figyelt = f"lemezen={proba.exists()} indexben={self._indexben(proba)}"
            self.ir(f"[{fajta}] billentyu {nev}: parbeszed_nyitva={nyitva} {figyelt}")
            if nyitva:
                _kifejezes(parbeszed, "close()")
                self.var(10)

    def _indexben(self, mappa: Path) -> bool:
        conn = sqlite3.connect(self.state.data_dir / "index.db")
        try:
            sor = conn.execute("SELECT COUNT(*) FROM folders WHERE path = ?", (str(mappa),))
            return sor.fetchone()[0] > 0
        finally:
            conn.close()

    def allapot(self, cimke: str) -> None:
        controller = self.state.controller
        self.ir(f"--- {cimke} ---")
        self.ir(f"lemez: {_faallapot(self.keptar)}")
        lomtar = self.munka / "xdg_data" / "Trash"
        self.ir(f"lomtar/files: {_faallapot(lomtar / 'files')}")
        for info in sorted((lomtar / "info").glob("*.trashinfo")) if lomtar.exists() else []:
            sorok = _szoveg(info, self.keptar).splitlines()
            self.ir(f"lomtar/info/{info.name}: {[s for s in sorok if not s.startswith('DeletionDate')]}")
        beallitas = self.munka / "xdg_config" / "picasapy"
        fajlok = sorted(beallitas.glob("*.txt")) + sorted(self.state.data_dir.glob("*.txt"))
        for ut in (f for f in fajlok if f.name.lower() != "errorlog.txt"):
            self.ir(f"beallitas {ut.name}: {_szoveg(ut, self.keptar).splitlines()}")
        for sor in _index(self.state.data_dir, self.keptar):
            self.ir(f"index {sor}")
        self.ir(f"aktiv mappa: {controller.property('currentFolder')!r}")
        self.ir(f"racs: {[f'{Path(f.folder_path).name}/{f.name}' for f in controller.photos.photos]}")
        self.ir(f"mappalista: {[(sor[0], sor[1], sor[3]) for sor in controller.folders._rows]}")
        self.ir(f"kijeloles: {_js(self.ablak, 'selectedIndexes')}")

    def mappat_valaszt(self, mappa: Path) -> None:
        self.state.controller.selectFolder(str(mappa))
        self.var()

    def zaras(self, nev: str) -> None:
        (self.kimenet / nev).write_text("\n".join(self.sorok) + "\n", encoding="utf-8")
        if self.geometria:
            (self.kimenet / "geometria.txt").write_text(
                "\n".join(self.geometria) + "\n", encoding="utf-8"
            )


def _probakeptar(keptar: Path) -> None:
    """A közös mintaképtár mellé: almappa, nem képfájl és saját ini a törlendő mappában."""
    nyar = keptar / "2024-nyar"
    (nyar / "al").mkdir(exist_ok=True)
    shutil.copy2(next(nyar.glob("*.jpg")), nyar / "al" / "al-kep.jpg")
    (nyar / "jegyzet.txt").write_text("nem kep\n", encoding="utf-8")
    (nyar / ".picasa.ini").write_bytes(b"[Picasa]\r\nname=Nyar\r\n")
    tel = keptar / "2025-tel"
    (tel / "al").mkdir(exist_ok=True)
    shutil.copy2(tel / "tel-0.jpg", tel / "al" / "al-tel.jpg")
    marado = keptar / "2026-marad"
    marado.mkdir(exist_ok=True)
    shutil.copy2(tel / "tel-1.jpg", marado / "marad.jpg")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path, default=ITT)
    # külön futás: a billentyűk próbamappái nem keverednek a végállapotba
    parser.add_argument("--billentyuk", action="store_true", help="csak a billentyűk mérése")
    args = parser.parse_args()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    meres = _Meres(args.picasapy.expanduser().resolve(), args.munka.resolve(), args.kimenet)
    keptar = meres.keptar
    _probakeptar(keptar)
    meres.state.controller.rescan()
    meres.var(120)
    celok = (("torles", keptar / "2024-nyar"), ("eltavolitas", keptar / "2025-tel"))
    if args.billentyuk:
        for fajta, mappa in celok:
            meres.billentyu(fajta, mappa)
        meres.zaras("billentyuk.txt")
        print("\n".join(meres.sorok))
        os._exit(0)
    meres.ir(f"mappak a keptarban: {_faallapot(keptar)}")

    for fajta, mappa in celok:
        meres.mappat_valaszt(mappa)
        meres.allapot(f"{fajta} elott")
        parbeszed = meres.dialogus(fajta, mappa)
        meres.leiras(fajta, parbeszed)
        _kifejezes(parbeszed, "close()")
        meres.var(10)
        meres.kep(fajta)
        parbeszed = meres.dialogus(fajta, mappa)
        _kifejezes(parbeszed, "accept()")
        meres.var(120)
        meres.allapot(f"{fajta} utan")
    meres.zaras("meres.txt")
    print("\n".join(meres.sorok))
    os._exit(0)


if __name__ == "__main__":
    main()
