"""A #987 pótmércéje: nyitott szerkesztőeszköz melletti billentyűk és sérült képfájl.

A `forgatas_csillag_987_picasapy.py` futtatóját használja. Minden eset saját mappát kap.

Kimenet: `eszkoz.txt` (soronként `eszkoz|<eszköz>|<billentyű>|aktiv=<bool>|<ini>`: a
nézőben nyitott eszköz mellett leütött billentyű utáni `.picasa.ini`) és `serult.txt`
(`listaban|`, `hibasav|`, `uzenet|` és `ini|` sorok egy nem olvasható `.jpg` fájlra);
`vagas_forgatas.png`: az ablak képe nyitott vágás mellett, Ctrl+R után;
`vagas_kijeloles_forgatva.png`: ugyanez megrajzolt vágási kijelöléssel, Ctrl+R után;
`nezo_tukrozes.png`: a néző 1000x680-as képe Ctrl+Shift+H után (a nagy kép és a filmszalag);
`broken_photo_dialog.png`: a sérült képek elrejtését felajánló `brokenPhotoDialog` 1000x680-ban.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/forgatas_csillag_987_eszkoz_picasapy.py \\
        --picasapy <PicasaPy> --munka .tmp/picasapy-forgatas-eszkoz
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path

import forgatas_csillag_987_picasapy as alap

SERULT = "s.jpg"
VAGAS_KEP = "vagas_kep"
NEGYED_KEP = "negyed_kep"
SERULT_ABLAK = "serult_ablak"
ESZKOZOK = ("crop", "tilt", "redeye", "retouch", "text")
# minden eszköz mellett ugyanez az öt billentyű, a mappa kiinduló ini nélkül indul
ESZKOZ_BILLENTYUK = ("ctrl+r", "ctrl+shift+r", "ctrl+shift+h", "ctrl+shift+v", "f4")
# eset: (kijelölt nevek, lépések)
SERULT_ESETEK: tuple[tuple[str, tuple[str, ...], tuple[str, ...]], ...] = (
    # parancs nélkül: megmutatja, hogy az elrejtést ajánló ablakot a betöltés hozza-e fel
    ("serult_megnyitas", (), ()),
    ("serult_forgatas", (SERULT,), ("ctrl+r",)),
    ("serult_tukrozes", (SERULT,), ("ctrl+shift+h",)),
    ("serult_csillag", (SERULT,), ("f4",)),
    ("serult_es_ep", ("a.jpg", SERULT), ("ctrl+r",)),
    ("serult_nezo", (SERULT,), ("nezo", "ctrl+r", "ctrl+shift+h", "f4")),
)


def _keptar_keszit(gyoker: Path, _picasapy: Path, csak_broken: bool = False) -> None:
    from PIL import Image

    if csak_broken:
        hely = gyoker / SERULT_ABLAK
        hely.mkdir(parents=True, exist_ok=True)
        Image.new("RGB", (320, 240), (70, 110, 160)).save(hely / "a.jpg", quality=92)
        (hely / SERULT).write_bytes(b"ez nem kep")
        return

    mappak = (
        [f"eszkoz_{nev}" for nev in ESZKOZOK]
        + [nev for nev, _, _ in SERULT_ESETEK]
        + [NEGYED_KEP]
    )
    kep_mappa = gyoker / VAGAS_KEP
    kep_mappa.mkdir(parents=True, exist_ok=True)
    # aszimmetrikus kép: a forgatás a rajzon látszik (bal fél piros, jobb fél kék)
    minta = Image.new("RGB", (320, 240), (230, 20, 20))
    minta.paste((20, 20, 230), (160, 0, 320, 240))
    minta.save(kep_mappa / "a.jpg", quality=92)
    negyed = Image.new("RGB", (600, 400), (230, 20, 20))
    negyed.paste((20, 200, 20), (300, 0, 600, 200))
    negyed.paste((20, 20, 230), (0, 200, 300, 400))
    negyed.paste((230, 220, 20), (300, 200, 600, 400))
    for mappa in mappak:
        hely = gyoker / mappa
        hely.mkdir(parents=True, exist_ok=True)
        for nev in alap.KEPEK:
            if mappa == NEGYED_KEP:
                negyed.save(hely / nev, quality=92)
            else:
                Image.new("RGB", (320, 240), (70, 110, 160)).save(hely / nev, quality=92)
        if mappa.startswith("serult"):
            (hely / SERULT).write_bytes(b"ez nem kep")


class EszkozFuttato(alap.Futtato):
    def vizualis(self, nev: str):
        """Elem keresése a látható fában: a betöltőkben álló elemet a findChild nem adja."""
        return next((e for e in self.elemek() if e.objectName() == nev), None)

    def modalisok(self) -> str:
        from PySide6.QtCore import QObject

        nevek = [
            o.objectName() or o.metaObject().className()
            for o in self.ablak.findChildren(QObject)
            if o.property("modal") is True and o.property("visible") is True
        ]
        return ",".join(sorted(nevek))

    def ini_most(self, mappa: str) -> str:
        hely = self.keptar / mappa / ".picasa.ini"
        return alap._sorosit(hely.read_bytes() if hely.exists() else None)

    def eszkozt_nyit(self, nev: str) -> None:
        """A szerkesztő eszközgombjára valódi kattintás."""
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtTest import QTest

        gomb = self.vizualis(f"editTool{nev.capitalize()}")
        if gomb is None:
            raise RuntimeError(f"az eszköz gombja hiányzik: {nev}")
        kozep = gomb.mapToScene(QPointF(gomb.width() / 2, gomb.height() / 2))
        QTest.mouseClick(
            self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, kozep.toPoint()
        )
        self.bevar()
        if self.vizualis("viewerEditorPanel").property(f"{nev}Active") is not True:
            raise RuntimeError(f"az eszköz nem nyílt meg: {nev}")

    def vissza(self) -> None:
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        for _ in range(2):
            if self.ablak.property("viewerOpen"):
                QTest.keyClick(self.ablak, Qt.Key.Key_Escape)
                self.var(20)

    def eszkozok(self) -> list[str]:
        sorok_ki: list[str] = []
        for eszkoz in ESZKOZOK:
            mappa = f"eszkoz_{eszkoz}"
            sorok = self.sorok(mappa)
            self.fokusz()
            self.kijelol([sorok["a.jpg"]])
            self.lep(mappa, "nezo")
            self.eszkozt_nyit(eszkoz)
            for billentyu in ESZKOZ_BILLENTYUK:
                self.lep(mappa, billentyu)
                aktiv = bool(self.vizualis("viewerEditorPanel").property(f"{eszkoz}Active"))
                sorok_ki.append(
                    f"eszkoz|{eszkoz}|{billentyu}|aktiv={aktiv}|{self.ini_most(mappa)}"
                )
                print(sorok_ki[-1], flush=True)
            self.vissza()
        return sorok_ki

    def vagas_kep(self, cel: Path) -> None:
        """Az ablak képe nyitott vágás mellett, Ctrl+R után."""
        self.zarj_modalt()
        # a PicaRust-próba ablakával azonos méret
        self.ablak.setProperty("width", 1000)
        self.ablak.setProperty("height", 680)
        sorok = self.sorok(VAGAS_KEP)
        self.fokusz()
        self.kijelol([sorok["a.jpg"]])
        self.lep(VAGAS_KEP, "nezo")
        for _ in range(3):
            self.bevar()
        self.zarj_modalt()
        self.eszkozt_nyit("crop")
        self.lep(VAGAS_KEP, "ctrl+r")
        for _ in range(4):
            self.bevar()
        if not self.ablak.grabWindow().save(str(cel)):
            raise RuntimeError("a kép nem menthető")
        self.vissza()

    def vagas_kijeloles_kep(self, cel: Path) -> None:
        """Megrajzolt vágási kijelöléssel, nyitott vágás mellett Ctrl+R után (1013x680)."""
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtTest import QTest

        self.zarj_modalt()
        self.ablak.setProperty("width", 1013)
        self.ablak.setProperty("height", 680)
        sorok = self.sorok(NEGYED_KEP)
        self.fokusz()
        self.kijelol([sorok["a.jpg"]])
        self.lep(NEGYED_KEP, "nezo")
        for _ in range(3):
            self.bevar()
        self.zarj_modalt()
        self.eszkozt_nyit("crop")
        co = self.vizualis("cropOverlay")
        if co is None:
            raise RuntimeError("hiányzik a cropOverlay")
        p1 = co.mapToScene(QPointF(co.width() * 0.1, co.height() * 0.1)).toPoint()
        p2 = co.mapToScene(QPointF(co.width() * 0.5, co.height() * 0.6)).toPoint()
        QTest.mousePress(self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p1)
        self.var(5)
        QTest.mouseMove(self.ablak, p2)
        self.var(5)
        QTest.mouseRelease(self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, p2)
        self.var(10)
        self.lep(NEGYED_KEP, "ctrl+r")
        for _ in range(3):
            self.bevar()
        if not self.ablak.grabWindow().save(str(cel)):
            raise RuntimeError("a vágás kijelölés képe nem menthető")
        self.vissza()

    def nezo_tukrozes_kep(self, cel: Path) -> None:
        """A néző 1000x680-as képe Ctrl+Shift+H után (aszimmetrikus képen)."""
        self.zarj_modalt()
        self.ablak.setProperty("width", 1000)
        self.ablak.setProperty("height", 680)
        sorok = self.sorok(NEGYED_KEP)
        self.fokusz()
        self.kijelol([sorok["b.jpg"]])
        self.lep(NEGYED_KEP, "nezo")
        for _ in range(3):
            self.bevar()
        self.lep(NEGYED_KEP, "ctrl+shift+h")
        for _ in range(3):
            self.bevar()
        if not self.ablak.grabWindow().save(str(cel)):
            raise RuntimeError("a néző tükrözés képe nem menthető")
        self.vissza()

    def broken_dialog_kep(self, cel: Path) -> None:
        """A `brokenPhotoDialog` képe sérült fájllal a rácsban (1000x680)."""
        import time
        from PySide6.QtCore import QObject

        self.zarj_modalt()
        self.ablak.setProperty("width", 1000)
        self.ablak.setProperty("height", 680)
        self.ablak.requestActivate()
        self.sorok(SERULT_ABLAK)
        megjelent = False
        for _ in range(60):
            self.qt_app.processEvents()
            time.sleep(0.05)
            d = self.ablak.findChild(QObject, "brokenPhotoDialog")
            if d is not None and d.property("visible") is True:
                megjelent = True
                break
        if not megjelent:
            raise RuntimeError("a brokenPhotoDialog nem jelent meg")
        self.var(5)
        if not self.ablak.grabWindow().save(str(cel)):
            raise RuntimeError("a brokenPhotoDialog képe nem menthető")
        self.zarj_modalt()

    def serultek(self) -> list[str]:
        sorok_ki: list[str] = []
        for nev, kijelolt, lepesek in SERULT_ESETEK:
            self.zarj_modalt()
            elso = len(sorok_ki)
            sorok = self.sorok(nev)
            self.fokusz()
            sorok_ki.append(f"listaban|{nev}|{','.join(sorted(sorok))}")
            if all(k in sorok for k in kijelolt):
                sav, szoveg = self.keres("errorBanner"), self.keres("errorBannerText")
                sav.setProperty("visible", False)
                szoveg.setProperty("text", "")
                elotte = len(self.uzenetek)
                # a betöltési hiba ablaka a billentyű előtt jön: rögzítjük, bezárjuk
                for _ in range(3):
                    self.bevar()
                sorok_ki.append(f"betoltes_utan|{nev}|{self.modalisok()}")
                self.zarj_modalt()
                self.fokusz()
                self.kijelol([sorok[k] for k in kijelolt])
                for lepes in lepesek:
                    self.lep(nev, lepes)
                latszik = bool(sav.property("visible")) and bool(szoveg.property("text"))
                sorok_ki.append(f"hibasav|{nev}|{latszik}")
                sorok_ki.extend(self.uzenetek[elotte:])
                sorok_ki.append(f"modalis|{nev}|{self.modalisok()}")
                self.vissza()
                sorok_ki.append(f"ini|{nev}|{self.ini_most(nev)}")
            print("\n".join(sorok_ki[elso:]), flush=True)
        return sorok_ki


def meres(picasapy: Path, kimenet: Path, munka: Path, csak_broken: bool = False) -> None:
    alap._keptar_keszit = lambda g, p: _keptar_keszit(g, p, csak_broken=csak_broken)
    futtato = EszkozFuttato(picasapy, munka)
    kimenet.mkdir(parents=True, exist_ok=True)
    if csak_broken:
        futtato.broken_dialog_kep(kimenet / "broken_photo_dialog.png")
    else:
        futtato.vagas_kep(kimenet / "vagas_forgatas.png")
        futtato.vagas_kijeloles_kep(kimenet / "vagas_kijeloles_forgatva.png")
        futtato.nezo_tukrozes_kep(kimenet / "nezo_tukrozes.png")
        serult = futtato.serultek()
        eszkoz = futtato.eszkozok()
        (kimenet / "serult.txt").write_text("\n".join(serult) + "\n", encoding="utf-8")
        (kimenet / "eszkoz.txt").write_text("\n".join(eszkoz) + "\n", encoding="utf-8")
    futtato.ablak.setProperty("visible", False)
    futtato.var(5)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet", type=Path, default=alap.REPO / "referencia" / "picasapy-forgatas-csillag"
    )
    parser.add_argument("--csak-broken", action="store_true")
    args = parser.parse_args()
    meres(
        args.picasapy.expanduser().resolve(),
        args.kimenet.resolve(),
        args.munka.resolve(),
        csak_broken=args.csak_broken,
    )


if __name__ == "__main__":
    main()
