"""A #997 Nyelv almenüjének és megerősítő ablakának PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát (1000x680, magyar), a menüsorból valódi egérrel nyitja az
Eszközök, Nyelv almenüt, és méri:
- az almenü első sorainak helyét, pipáját és a kérdés elemeinek helyét (`geometria.txt`);
- a kérdés billentyűit és gombjait, valamint a mostani nyelvre kattintást (`viselkedes.txt`);
- az almenü képét (`picasapy-nyelv-menu.png`);
- az eredeti kérdés képét (`picasapy-nyelv-kerdes-eredeti.png`) és ugyanazt a PicaRust nevével
  (`picasapy-nyelv-kerdes.png`).

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python -B \
        crates/pr-app/scripts/nyelv_kep_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy --munka .tmp/picasapy-nyelv \
        --kimenet crates/pr-app/referencia/picasapy-nyelv
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse  # noqa: E402
import sys  # noqa: E402
from pathlib import Path  # noqa: E402

sys.dont_write_bytecode = True
import nevjegy_kep_picasapy as nevjegy  # noqa: E402

racs = nevjegy.racs
talca = nevjegy.talca

ELOTAG = "menuLanguageConfirm"


class Nyelv(nevjegy.Meres):
    def nevvel(self, nev: str):
        from PySide6.QtCore import QObject

        return self.ablak.findChild(QObject, nev)

    def vezerlo(self):
        from PySide6.QtQml import QQmlExpression, qmlContext

        kifejezes = QQmlExpression(qmlContext(self.ablak), self.ablak, "controller")
        ertek = kifejezes.evaluate()
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def mozgat(self, elem) -> None:
        from PySide6.QtCore import QPoint
        from PySide6.QtTest import QTest

        x, y, szel, mag = self.hely(elem)
        QTest.mouseMove(self.ablak, QPoint(x + szel // 2 - 3, y + mag // 2))
        self.var(0.2)
        QTest.mouseMove(self.ablak, QPoint(x + szel // 2, y + mag // 2))
        self.var(0.8)

    def menusor(self, feliratok: tuple[str, ...]):
        return self.keres(
            self.gyoker(),
            lambda e: "MenuBarItem" in self.osztaly(e)
            and str(e.property("text")).replace("&", "") in feliratok,
            f"menüsor: {feliratok}",
        )

    def sor(self, felirat: str):
        return self.keres(
            self.gyoker(),
            lambda e: "MenuItem" in self.osztaly(e)
            and str(e.property("text")).replace("&", "") == felirat
            and e.property("visible"),
            f"menüsor tétele: {felirat}",
        )

    def almenut_nyit(self):
        """Eszközök, majd rámutatás és kattintás a Nyelv soron."""
        self.kattint_elemre(self.menusor(("Eszközök", "Tools")))
        nyelv = self.sor("Nyelv")
        self.mozgat(nyelv)
        try:
            return self.sor("Magyar")
        except RuntimeError:
            self.kattint_elemre(nyelv)
            return self.sor("Magyar")

    def zar(self) -> None:
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        for _ in range(3):
            QTest.keyClick(self.ablak, Qt.Key.Key_Escape)
            self.var(0.3)

    def kerdest_nyit(self, felirat: str = "English (US)"):
        self.almenut_nyit()
        self.kattint_elemre(self.sor(felirat))
        kerdes = self.nevvel(ELOTAG + "Dialog")
        if kerdes is None or not kerdes.property("opened"):
            raise RuntimeError("a kérdés nem nyílt meg")
        return kerdes

    def nyitva(self) -> bool:
        kerdes = self.nevvel(ELOTAG + "Dialog")
        return bool(kerdes is not None and kerdes.property("opened"))

    def bezar(self) -> None:
        kerdes = self.nevvel(ELOTAG + "Dialog")
        if kerdes is not None and kerdes.property("opened"):
            kerdes.setProperty("visible", False)
            self.var()


def _almenu(m: Nyelv) -> None:
    m.almenut_nyit()
    for felirat in ("English (US)", "Magyar"):
        elem = m.sor(felirat)
        m.rogzit(
            m.geometria,
            f"almenu '{felirat}' {' '.join(map(str, m.hely(elem)))} pipa={bool(elem.property('checked'))}",
        )
    elso = m.keres(
        m.gyoker(),
        lambda e: "MenuItem" in m.osztaly(e)
        and e.objectName() == "menuLanguageSystem",
        "a rendszer tétele",
    )
    m.rogzit(
        m.geometria,
        f"almenu rendszer {' '.join(map(str, m.hely(elso)))} felirat={elso.property('text')!r} "
        f"pipa={bool(elso.property('checked'))}",
    )
    m.kepet("picasapy-nyelv-menu.png")
    m.zar()


def _geometria(m: Nyelv, kerdes, cimke: str) -> None:
    hatter = kerdes.property("background")
    m.rogzit(m.geometria, f"{cimke} parbeszed {' '.join(map(str, m.hely(hatter)))}")
    for nev in ("MessageLabel", "RememberCheck", "YesButton", "NoButton", "CancelButton"):
        elem = m.nevvel(ELOTAG + nev)
        if elem is None:
            elem = m.keres(
                m.gyoker(), lambda e, n=ELOTAG + nev: e.objectName() == n, nev
            )
        m.rogzit(
            m.geometria,
            f"{cimke} {nev} {' '.join(map(str, m.hely(elem)))} lathato={bool(elem.property('visible'))} "
            f"felirat={elem.property('text')!r}",
        )


def _fokusz(m: Nyelv) -> str:
    elem = m.ablak.activeFocusItem()
    if elem is None:
        return "-"
    return f"{m.osztaly(elem).split('_')[0]}:{elem.objectName() or elem.property('text')!r}"


def _billentyuk(m: Nyelv) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    vezerlo = m.vezerlo()

    def varakozo() -> str:
        return str(vezerlo.property("pendingLanguage"))

    for nev, billentyu in (
        ("Enter", Qt.Key.Key_Return),
        ("szokoz", Qt.Key.Key_Space),
        ("Esc", Qt.Key.Key_Escape),
    ):
        m.kerdest_nyit()
        m.rogzit(m.viselkedes, f"{nev}: nyitaskor fokusz={_fokusz(m)}")
        QTest.keyClick(m.ablak, billentyu)
        m.var()
        m.rogzit(m.viselkedes, f"{nev}: utana nyitva={m.nyitva()} varakozo={varakozo()}")
        m.bezar()

    m.kerdest_nyit()
    sorrend = []
    for _ in range(5):
        QTest.keyClick(m.ablak, Qt.Key.Key_Tab)
        m.var(0.2)
        sorrend.append(_fokusz(m))
    m.rogzit(m.viselkedes, f"Tab x5: {' > '.join(sorrend)}")
    m.bezar()

    for lepes in (1, 2, 3, 4):
        for nev, billentyu in (("Enter", Qt.Key.Key_Return), ("szokoz", Qt.Key.Key_Space)):
            m.kerdest_nyit()
            for _ in range(lepes):
                QTest.keyClick(m.ablak, Qt.Key.Key_Tab)
                m.var(0.2)
            fokusz = _fokusz(m)
            QTest.keyClick(m.ablak, billentyu)
            m.var()
            m.rogzit(
                m.viselkedes,
                f"Tab x{lepes} ({fokusz}), {nev}: nyitva={m.nyitva()} varakozo={varakozo()}",
            )
            m.bezar()
            if varakozo() != "hu":
                vezerlo.setLanguage("hu")
                m.var()


def _gombok(m: Nyelv) -> None:
    vezerlo = m.vezerlo()
    for nev in ("NoButton", "CancelButton", "YesButton"):
        m.kerdest_nyit()
        m.kattint_elemre(m.nevvel(ELOTAG + nev))
        m.rogzit(
            m.viselkedes,
            f"{nev}: nyitva={m.nyitva()} varakozo={vezerlo.property('pendingLanguage')}",
        )
        m.bezar()
    # a már kért nyelvre kattintva nincs kérdés
    m.almenut_nyit()
    m.kattint_elemre(m.sor("English (US)"))
    m.rogzit(m.viselkedes, f"a mar kert nyelv: kerdes nyitva={m.nyitva()}")
    m.bezar()
    m.zar()
    m.kerdest_nyit("Magyar")
    m.kattint(20, 660)
    m.rogzit(
        m.viselkedes,
        f"mellekattintas: nyitva={m.nyitva()} varakozo={vezerlo.property('pendingLanguage')}",
    )
    m.bezar()


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    _app_mod, _state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    ablak.resize(racs.SZELES, racs.MAGAS)
    m = Nyelv(qt_app, ablak, kimenet)
    m.var(1.0)
    vezerlo = m.vezerlo()
    if vezerlo.property("pendingLanguage") != "hu":
        m.rogzit(m.viselkedes, f"kezdo varakozo={vezerlo.property('pendingLanguage')}")
        vezerlo.setLanguage("hu")
        m.var()

    _almenu(m)
    kerdes = m.kerdest_nyit()
    _geometria(m, kerdes, "eredeti")
    m.kepet("picasapy-nyelv-kerdes-eredeti.png")
    uzenet = m.nevvel(ELOTAG + "MessageLabel")
    m.rogzit(m.geometria, f"eredeti uzenet={uzenet.property('text')!r}")
    uzenet.setProperty("text", str(uzenet.property("text")).replace("PicasaPy", "PicaRust"))
    m.var(1.0)
    _geometria(m, kerdes, "picarust-tartalom")
    m.kepet("picasapy-nyelv-kerdes.png")
    m.bezar()

    _billentyuk(m)
    _gombok(m)
    (kimenet / "geometria.txt").write_text("\n".join(m.geometria) + "\n", encoding="utf-8")
    (kimenet / "viselkedes.txt").write_text("\n".join(m.viselkedes) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", required=True, type=Path)
    args = parser.parse_args()
    meres(
        args.picasapy.expanduser().resolve(),
        args.munka.resolve(),
        args.kimenet.resolve(),
    )
    sys.stdout.flush()
    # a PicasaPy leállítása beragadhat (agent #625): a folyamat itt ér véget
    os._exit(0)


if __name__ == "__main__":
    main()
