"""A #997 névjegy PicasaPy-oldali offscreen mérője.

Felépíti a futó PicasaPy főablakát (1000x680, magyar), a menüsorból valódi kattintással nyitja a
Súgó, névjegy pontot, és méri:
- az ablak és elemei helyét (`geometria.txt`);
- a gomb feliratát, a fókuszt, az Enter, a szóköz, az Esc, a mellékattintás és a gomb hatását
  (`viselkedes.txt`);
- az eredeti ablak képét, semleges mappaúttal (`picasapy-nevjegy-eredeti.png`);
- ugyanazt a PicaRust tartalmával: cím, verzió, hely, tároló-cím, a PicaRust saját jele és csak a
  Honlap hivatkozás (`picasapy-nevjegy.png`), hogy a két program elrendezése képpontra
  összevethető legyen;
- ugyanezt hosszú, több sorra törő elérési úttal (`picasapy-nevjegy-hosszu.png`).

Használat:

    QT_QPA_PLATFORM=offscreen ~/Documents/PicasaPy/.venv/bin/python -B \
        crates/pr-app/scripts/nevjegy_kep_picasapy.py \
        --picasapy $HOME/.local/share/picarust-merce/picasapy --munka .tmp/picasapy-nevjegy \
        --kimenet crates/pr-app/referencia/picasapy-nevjegy
"""

from __future__ import annotations

import os
import signal

signal.alarm(300)

import argparse  # noqa: E402
import re  # noqa: E402
import sys  # noqa: E402
import time  # noqa: E402
from pathlib import Path  # noqa: E402

sys.dont_write_bytecode = True
TESZTEK = Path(__file__).resolve().parents[1] / "tests"
sys.path.insert(0, str(TESZTEK))
import racs_kep_picasapy as racs  # noqa: E402
import talca_csuszka_picasapy as talca  # noqa: E402

# A PicaRust mérőpróbája pontosan ezeket a sorokat adja a névjegynek (nevjegy_tesztek.rs).
CIM = "A PicaRust névjegye"
SZOVEG = (
    "PicaRust v0.144.0 - Modern, nyílt Picasa-utód.\n"
    "Hely: /opt/picarust\n"
    "GPL-3.0 · github.com/sanchomuzax/PicaRust"
)
# a szóköz nélküli, hosszú út törése és az ablak megnyúlása
HOSSZU_HELY = "/opt/" + "nagyon-hosszu-mappanev/" * 4 + "picarust"
LOGO = (
    Path(__file__).resolve().parents[3]
    / "assets"
    / "logo"
    / "picarust-logo-vizszintes-vilagos.svg"
)


class Meres:
    def __init__(self, qt_app, ablak, kimenet: Path) -> None:
        self.qt_app = qt_app
        self.ablak = ablak
        self.kimenet = kimenet
        self.geometria: list[str] = []
        self.viselkedes: list[str] = []

    def rogzit(self, lista: list[str], sor: str) -> None:
        lista.append(sor)
        print(sor, flush=True)

    def var(self, masodperc: float = 0.5) -> None:
        hatarido = time.monotonic() + masodperc
        while time.monotonic() < hatarido:
            self.qt_app.processEvents()
            time.sleep(0.02)

    def kepet(self, nev: str) -> None:
        racs._var_allando_kepre(self.qt_app, self.ablak).save(str(self.kimenet / nev))

    def gyerekek(self, gyoker):
        """A QML-fa bejárása: a Qt-objektumgyerekek és a látható gyerekek együtt."""
        from PySide6.QtQuick import QQuickItem
        from shiboken6 import getCppPointer

        # a burkoló Python-objektum `id`-je újrahasznosul, a C++ cím nem
        latott: set[int] = set()
        sor = [gyoker]
        while sor:
            elem = sor.pop(0)
            if elem is None or getCppPointer(elem)[0] in latott:
                continue
            latott.add(getCppPointer(elem)[0])
            yield elem
            if isinstance(elem, QQuickItem):
                sor.extend(elem.childItems())
            sor.extend(elem.children())

    def osztaly(self, elem) -> str:
        return elem.metaObject().className()

    def hely(self, elem) -> tuple[int, int, int, int]:
        from PySide6.QtCore import QPointF

        p = elem.mapToScene(QPointF(0, 0))
        return (
            round(p.x()),
            round(p.y()),
            round(elem.property("width")),
            round(elem.property("height")),
        )

    def kattint(self, x: int, y: int) -> None:
        from PySide6.QtCore import QPoint, Qt
        from PySide6.QtTest import QTest

        QTest.mouseMove(self.ablak, QPoint(x, y))
        self.var(0.2)
        QTest.mouseClick(
            self.ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(x, y),
        )
        self.var()

    def kattint_elemre(self, elem) -> None:
        x, y, szel, mag = self.hely(elem)
        self.kattint(x + szel // 2, y + mag // 2)

    def keres(self, gyoker, feltetel, mit: str):
        for elem in self.gyerekek(gyoker):
            if feltetel(elem):
                return elem
        raise RuntimeError(f"nem található: {mit}")

    def gyoker(self):
        """A jelenet gyökere: a menüsor, a felugrók és a párbeszédek is alatta vannak."""
        return self.ablak.contentItem().parentItem() or self.ablak.contentItem()

    def parbeszed(self):
        """A halasztott névjegy példánya (`aboutDialog` egy DeferredDialog)."""
        from PySide6.QtCore import QObject
        from PySide6.QtQml import QQmlExpression, qmlContext

        kifejezes = QQmlExpression(
            qmlContext(self.ablak),
            self.ablak,
            "(function(){if(!aboutDialog.item)return false;"
            "aboutDialog.item.objectName='merendoNevjegy';return true})()",
        )
        kifejezes.evaluate()
        if kifejezes.hasError():
            raise RuntimeError(kifejezes.error().toString())
        return self.ablak.findChild(QObject, "merendoNevjegy")

    def sugo_nevjegyet_nyit(self):
        """Valódi kattintás a menüsor Súgó pontján, majd a névjegy során."""
        fejlec = self.keres(
            self.gyoker(),
            lambda e: "MenuBarItem" in self.osztaly(e)
            and str(e.property("text")).replace("&", "") in ("Súgó", "Help"),
            "a Súgó a menüsoron",
        )
        self.kattint_elemre(fejlec)
        sor = self.keres(
            self.gyoker(),
            lambda e: "MenuItem" in self.osztaly(e)
            and str(e.property("text")) == "A PicasaPy névjegye",
            "a névjegy sora",
        )
        self.kattint_elemre(sor)
        parbeszed = self.parbeszed()
        if parbeszed is None or not parbeszed.property("opened"):
            raise RuntimeError("a névjegy nem nyílt meg")
        return parbeszed


def _elemek(m: Meres, parbeszed):
    """A névjegy tartalmi elemei: fejléc, jel, szöveg, a három hivatkozás és a gomb."""
    tartalom = parbeszed.property("contentItem")
    jel = m.keres(tartalom, lambda e: "Image" in m.osztaly(e), "a jel")
    szoveg = m.keres(
        tartalom,
        lambda e: "QQuickText" == m.osztaly(e).split("_")[0]
        and "GPL-3.0" in str(e.property("text")),
        "a verzió szövege",
    )
    linkek = [
        m.keres(tartalom, lambda e, n=nev: e.objectName() == n, nev)
        for nev in ("aboutWebsiteLink", "aboutPrivacyLink", "aboutTermsLink")
    ]
    lablec = parbeszed.property("footer")
    gomb = m.keres(
        lablec,
        lambda e: "Button" in m.osztaly(e)
        and "ButtonBox" not in m.osztaly(e)
        and str(e.property("text")) != "None",
        "az ablak gombja",
    )
    fejlec = parbeszed.property("header")
    return fejlec, jel, szoveg, linkek, lablec, gomb


def _geometria(m: Meres, parbeszed, cimke: str) -> None:
    fejlec, jel, szoveg, linkek, lablec, gomb = _elemek(m, parbeszed)
    hatter = parbeszed.property("background")
    m.rogzit(m.geometria, f"{cimke} parbeszed {' '.join(map(str, m.hely(hatter)))}")
    for nev, elem in (("fejlec", fejlec), ("jel", jel), ("szoveg", szoveg)):
        m.rogzit(m.geometria, f"{cimke} {nev} {' '.join(map(str, m.hely(elem)))}")
    for elem in linkek:
        if elem.property("visible"):
            m.rogzit(
                m.geometria,
                f"{cimke} {elem.objectName()} {' '.join(map(str, m.hely(elem)))}",
            )
    m.rogzit(m.geometria, f"{cimke} lablec {' '.join(map(str, m.hely(lablec)))}")
    m.rogzit(m.geometria, f"{cimke} gomb {' '.join(map(str, m.hely(gomb)))}")
    m.rogzit(
        m.geometria,
        f"{cimke} gomb-felirat {gomb.property('text')!r} fejlec-felirat {parbeszed.property('title')!r}",
    )
    betu = szoveg.property("font")
    m.rogzit(
        m.geometria,
        f"{cimke} betu {betu.family()} {betu.pixelSize()}px suly={betu.weight()}",
    )


def _bezar_ha_nyitva(m: Meres, parbeszed) -> None:
    if parbeszed.property("opened"):
        parbeszed.setProperty("visible", False)
        m.var()


def _viselkedes(m: Meres) -> None:
    from PySide6.QtCore import Qt
    from PySide6.QtTest import QTest

    billentyuk = (
        ("Enter", Qt.Key.Key_Return),
        ("Enter(szambillentyuzet)", Qt.Key.Key_Enter),
        ("szokoz", Qt.Key.Key_Space),
        ("Esc", Qt.Key.Key_Escape),
    )
    for nev, billentyu in billentyuk:
        parbeszed = m.sugo_nevjegyet_nyit()
        fokusz = m.ablak.activeFocusItem()
        m.rogzit(
            m.viselkedes,
            f"{nev}: nyitaskor fokusz={m.osztaly(fokusz) if fokusz else '-'}",
        )
        QTest.keyClick(m.ablak, billentyu)
        m.var()
        nyitva = parbeszed.property("opened")
        m.rogzit(m.viselkedes, f"{nev}: utana nyitva={bool(nyitva)}")
        _bezar_ha_nyitva(m, parbeszed)

    # Tab után: a gomb fókuszt kap-e, és akkor az Enter/szóköz hat-e rá
    for nev, billentyu in billentyuk[:3]:
        parbeszed = m.sugo_nevjegyet_nyit()
        sorrend = []
        for _ in range(2):
            QTest.keyClick(m.ablak, Qt.Key.Key_Tab)
            m.var(0.2)
            elem = m.ablak.activeFocusItem()
            sorrend.append(
                f"{m.osztaly(elem).split('_')[0]}:{elem.property('text')!r}" if elem else "-"
            )
        QTest.keyClick(m.ablak, billentyu)
        m.var()
        m.rogzit(
            m.viselkedes,
            f"Tab,Tab ({' > '.join(sorrend)}), {nev}: nyitva={bool(parbeszed.property('opened'))}",
        )
        _bezar_ha_nyitva(m, parbeszed)

    parbeszed = m.sugo_nevjegyet_nyit()
    m.kattint(20, 660)
    m.rogzit(m.viselkedes, f"mellekattintas: utana nyitva={bool(parbeszed.property('opened'))}")
    _bezar_ha_nyitva(m, parbeszed)

    parbeszed = m.sugo_nevjegyet_nyit()
    m.kattint(500, 340)
    m.rogzit(m.viselkedes, f"kattintas az ablakon belul: utana nyitva={bool(parbeszed.property('opened'))}")
    _bezar_ha_nyitva(m, parbeszed)

    parbeszed = m.sugo_nevjegyet_nyit()
    *_, gomb = _elemek(m, parbeszed)
    m.kattint_elemre(gomb)
    m.rogzit(m.viselkedes, f"gomb: utana nyitva={bool(parbeszed.property('opened'))}")
    _bezar_ha_nyitva(m, parbeszed)


def _picarust_tartalom(m: Meres) -> None:
    """A névjegy a PicaRust szövegeivel, jelével és egyetlen hivatkozásával."""
    from PySide6.QtCore import QUrl

    parbeszed = m.sugo_nevjegyet_nyit()
    fejlec, jel, szoveg, linkek, _lablec, _gomb = _elemek(m, parbeszed)
    parbeszed.setProperty("title", CIM)
    jel.setProperty("source", QUrl.fromLocalFile(str(LOGO)))
    szoveg.setProperty("text", SZOVEG)
    for elem in linkek[1:]:
        elem.setProperty("visible", False)
    m.var(1.0)
    _geometria(m, parbeszed, "picarust-tartalom")
    m.kepet("picasapy-nevjegy.png")
    szoveg.setProperty("text", SZOVEG.replace("/opt/picarust", HOSSZU_HELY))
    m.var(1.0)
    _geometria(m, parbeszed, "picarust-hosszu")
    m.kepet("picasapy-nevjegy-hosszu.png")
    parbeszed.setProperty("visible", False)


def _elhelyezes(m: Meres) -> None:
    """Az ablak helye más ablakméreteknél: ebből adódik a középre igazítás szabálya."""
    for szel, mag in ((1000, 780), (1200, 680), (1000, 680)):
        m.ablak.resize(szel, mag)
        m.var(1.0)
        parbeszed = m.sugo_nevjegyet_nyit()
        hatter = parbeszed.property("background")
        szulo = parbeszed.property("parent")
        m.rogzit(
            m.geometria,
            f"ablak {szel}x{mag}: parbeszed {' '.join(map(str, m.hely(hatter)))} "
            f"szulo {' '.join(map(str, m.hely(szulo)))}",
        )
        _bezar_ha_nyitva(m, parbeszed)


def _semleges_hely(m: Meres, parbeszed) -> None:
    """A futó példány mappája a mérőgép saját útja: a repóba kerülő képen semleges út áll."""
    _fejlec, _jel, szoveg, *_ = _elemek(m, parbeszed)
    szoveg.setProperty(
        "text", re.sub(r"(Hely: )[^\n]*", r"\1/opt/picasapy", str(szoveg.property("text")))
    )
    m.var(1.0)


def meres(picasapy: Path, munka: Path, kimenet: Path) -> None:
    kimenet.mkdir(parents=True, exist_ok=True)
    _app_mod, _state, qt_app, ablak = talca._alkalmazas_felepit(picasapy, munka)
    ablak.resize(racs.SZELES, racs.MAGAS)
    m = Meres(qt_app, ablak, kimenet)
    m.var(1.0)

    parbeszed = m.sugo_nevjegyet_nyit()
    _geometria(m, parbeszed, "eredeti")
    _semleges_hely(m, parbeszed)
    m.kepet("picasapy-nevjegy-eredeti.png")
    parbeszed.setProperty("visible", False)
    m.var()

    _viselkedes(m)
    _elhelyezes(m)
    _picarust_tartalom(m)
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
