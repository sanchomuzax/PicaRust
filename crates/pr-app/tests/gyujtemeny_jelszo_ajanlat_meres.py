#!/usr/bin/env python3
"""A rejtett mappák jelszóajánlatának mérése a PicasaPy-n (#329).

Futtatás a munkafa gyökeréből, a PicasaPy saját `.venv`-jével:

    PYTHONDONTWRITEBYTECODE=1 PICASAPY_ROOT=/ut/a/PicasaPy \\
        ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/gyujtemeny_jelszo_ajanlat_meres.py [--check]

Kapcsoló nélkül a `tests/data/gyujtemeny_jelszo_ajanlat_mintak.rs` beágyazott tábláit (a
`src/gyujtemeny_jelszo_ajanlat_tesztek.rs` bemenetét) írja újra, a `--check` kapcsolóval csak
összeveti őket a méréssel (eltérésnél 1 a kilépési kód).

A valódi `toggleFolderHidden` és `moveFolderToCollection` fut ideiglenes index és ideiglenes
mappák fölött. Az ajánlat, a jelszópárbeszéd és a bekötésük a `MainWindowDialogStack.qml`
forrásából kivágva fut, a valódi `ConfirmDialog.qml`-lel, `ConfirmSettingsBridge`-dzsel és
`CollectionPasswordDialog.qml`-lel, valódi egérkattintásokkal és billentyűkkel. A közös
segédeket a `gyujtemeny_jelszo_meres.py` adja. Minden ideiglenes fájl a munkafa `.tmp/`
mappájába kerül; a PicasaPy munkafájába a mérő nem ír.

Az `irhatatlan=x` és az `eltunik=x` lépés egy elrejtés lemezhiba mellett: a mérő előbb
írhatatlanná teszi a mappa ini fájlját, illetve törli a mappát, majd elrejti, és az elrejtés
utáni állapotot méri.
"""

from __future__ import annotations

import logging
import os
import re
import shutil
import sys
from pathlib import Path

sys.dont_write_bytecode = True

import gyujtemeny_jelszo_meres as kozos  # noqa: E402  (a mérő saját mappájából)

_RUST = Path(__file__).resolve().parent / "data/gyujtemeny_jelszo_ajanlat_mintak.rs"
_FEJLEC = """\
// GENERÁLT FÁJL: a `tests/gyujtemeny_jelszo_ajanlat_meres.py` írja a PicasaPy futtatott
// értékeiből, kézzel ne szerkeszd. A mezők jelentése a `src/gyujtemeny_jelszo_ajanlat_tesztek.rs`
// fejkommentjében áll. A jelszavak mintaértékek.
"""
KULCS = "confirm/DoNotConfirmHiddenPwd/remember"
MAPPAK = ("a", "b", "c")
# elrejtés lemezhiba mellett
HIBAS_REJTESEK = ("irhatatlan", "eltunik")

# név, a rejtett mappák tárolt lenyomata, lépések
JELENETEK: tuple[tuple[str, str, tuple[str, ...]], ...] = (
    ("nem_jeloles_nelkul", "", (
        "rejt=a", "nem", "fed=a", "nezet=1", "nezet=0", "rejt=b", "nem", "ujra", "rejt=c",
    )),
    ("nem_jelolve", "", (
        "rejt=a", "jelol", "nem", "fed=a", "rejt=a", "ujra", "rejt=b",
    )),
    ("igen_jeloles_nelkul", "", ("rejt=a", "igen", "megse", "rejt=b")),
    ("igen_jelolve", "", ("rejt=a", "jelol", "igen", "megse", "rejt=b", "ujra", "rejt=c")),
    ("igen_jelszoval", "", (
        "rejt=a", "igen", "U=titok", "E=titok", "kuld", "rejt=b", "ujra", "rejt=c",
        "torol_jelszo=titok", "fed=c", "rejt=c",
    )),
    ("jelolo_vissza", "", ("rejt=a", "jelol", "jelol", "nem", "rejt=b")),
    ("escape", "", ("rejt=a", "jelol", "escape", "rejt=b")),
    ("enter", "", ("rejt=a", "enter", "megse", "rejt=b")),
    ("athelyezes", "", ("athelyez=a", "jelol", "nem", "athelyez=b")),
    ("irhatatlan_ini", "", ("irhatatlan=a", "nem")),
    ("eltunt_mappa", "", ("eltunik=a", "nem")),
    ("jelszoval_nem_ajanl", "md5:titok", ("rejt=a", "athelyez=b", "fed=a")),
)

# Enter a fókusz helye szerint: a jelölőre kattintás után a fókusz a jelölőn marad
FOKUSZ_JELENETEK: tuple[tuple[str, str, tuple[str, ...]], ...] = (
    ("jelolon", "", ("rejt=a", "jelol", "enter", "fokusz=i", "enter", "megse", "rejt=b")),
    ("nem_gombon", "", ("rejt=a", "fokusz=n", "enter", "rejt=b")),
    ("nem_gombon_jelolve", "", ("rejt=a", "jelol", "fokusz=n", "enter", "rejt=b")),
)

TAROLT_ERTEKEK: tuple[str | None, ...] = (
    None, "true", "false", "True", "TRUE", "1", "0", "yes", " true", "",
)
LENYOMATOK: tuple[str, ...] = ("", "md5:titok", "modern:titok", "nem-lenyomat")

FORDITASOK: tuple[tuple[str, str], ...] = (
    ("MainWindowDialogStack", "Add Password"),
    ("MainWindowDialogStack",
     "The \"Hidden Folders\" collection is not currently password protected.\n"
     "Would you like to add a password now?"),
    ("MainWindowDialogStack", "Add Password"),
    ("MainWindowDialogStack", "Don't Add Password"),
    ("MainWindowDialogStack", "Do not ask me again."),
)


def _gazda_osztaly():
    from picasapy.app.controller_folder_description_mixin import (
        AppControllerFolderDescriptionMixin as Leiras,
    )

    class Gazda(kozos._gazda_osztaly()):
        """A jelszómérő gazdája, a rejtés valódi útjaihoz szükséges tagokkal."""

        _set_folder_hidden_in_ini = Leiras._set_folder_hidden_in_ini

        def __init__(self, beallitas, index: Path):
            super().__init__(beallitas)
            self._db_path = index
            self._current_folder = ""
            self._view_mode = ("folder", "")

        def _show(self, sorok):
            pass

    return Gazda


class _Vilag:
    """Egy jelenet lemeze: beállításfájl, index és három mappa."""

    def __init__(self, ideiglenes: Path, nev: str):
        from picasapy.index import open_index

        self.mappa = ideiglenes / nev
        self.mappa.mkdir()
        self.beallitas = self.mappa / "beallitas.ini"
        self.index = self.mappa / "index.db"
        with open_index(self.index) as kapcsolat:
            for mappanev in MAPPAK:
                (self.mappa / mappanev).mkdir()
                kapcsolat.execute(
                    "INSERT INTO folders (path) VALUES (?)", (self.ut(mappanev),)
                )
            kapcsolat.commit()

    def ut(self, mappanev: str) -> str:
        return str(self.mappa / mappanev)

    def gazda(self):
        from PySide6.QtCore import QSettings

        beallitas = QSettings(str(self.beallitas), QSettings.Format.IniFormat)
        return _gazda_osztaly()(beallitas, self.index)

    def tarolt_beallitas(self, gazda) -> str:
        """A beállításfájlba írt nyers érték, hiányzó kulcsnál `-`.

        A fájl szövegéből olvas: a Qt folyamaton belüli gyorsítótára a most írt logikai
        értéket adná vissza, nem azt, ami a lemezre került."""
        gazda._get_settings().sync()
        if not self.beallitas.exists():
            return "-"
        talalat = re.search(
            r"(?m)^DoNotConfirmHiddenPwd\\remember=(.*)$",
            self.beallitas.read_text(encoding="utf-8"),
        )
        return "-" if talalat is None else f"={talalat.group(1)}"

    def rejtett(self, gazda, mappanev: str) -> bool:
        return gazda.isFolderHidden(self.ut(mappanev))

    def _lemezhiba(self, fajta: str, mappanev: str) -> None:
        if fajta == "irhatatlan":
            # az ini helyén álló mappa miatt az ini nem írható
            (self.mappa / mappanev / ".picasa.ini").mkdir()
        else:
            shutil.rmtree(self.mappa / mappanev)

    def lepj(self, gazda, muvelet: str, ertek: str) -> None:
        """A mappát vagy a vezérlőt érintő lépés, a hatás ellenőrzésével."""
        if muvelet in HIBAS_REJTESEK:
            self._lemezhiba(muvelet, ertek)
        if muvelet in ("rejt", "fed", *HIBAS_REJTESEK):
            if self.rejtett(gazda, ertek) != (muvelet == "fed"):
                raise RuntimeError(f"A mappa nem a várt állapotban van: {muvelet}={ertek}")
            gazda.toggleFolderHidden(self.ut(ertek))
        elif muvelet == "athelyez":
            gazda.moveFolderToCollection(self.ut(ertek), "Hidden Folders")
        elif muvelet == "nezet":
            gazda.setShowHidden(ertek == "1")
            return
        elif muvelet == "torol_jelszo":
            if not gazda.clearHiddenPassword(ertek):
                raise RuntimeError("A jelszó nem törlődött")
            return
        else:
            raise RuntimeError(f"Ismeretlen lépés: {muvelet}")
        if self.rejtett(gazda, ertek) != (muvelet != "fed"):
            raise RuntimeError(f"A rejtés nem történt meg: {muvelet}={ertek}")


def _blokk(forras: str, kezdet: str) -> str:
    """A `kezdet` mintával induló QML-blokk a zárójeléig, kommentek nélkül."""
    talalat = re.search(kezdet, forras)
    if talalat is None:
        raise RuntimeError(f"Hiányzik a QML-blokk: {kezdet}")
    nyito = forras.index("{", talalat.start())
    melyseg = 0
    for i in range(nyito, len(forras)):
        melyseg += {"{": 1, "}": -1}.get(forras[i], 0)
        if melyseg == 0:
            return forras[talalat.start():i + 1]
    raise RuntimeError(f"A blokk zárójele hiányzik: {kezdet}")


def _burok(picasapy: Path) -> str:
    forras = (picasapy / "src/picasapy/app/qml/PicasaPy/MainWindowDialogStack.qml").read_text(
        encoding="utf-8"
    )
    forras = re.sub(r"(?m)^\s*//[^\n]*\n", "", forras)
    jel = forras.index("function onHiddenPasswordOfferRequested")
    bekotes = _blokk(forras[forras.rindex("Connections", 0, jel):], r"Connections\s*\{")
    if "onHiddenPasswordOfferRequested" not in bekotes:
        raise RuntimeError("Hiányzik az ajánlat bekötése")
    blokkok = "\n".join((
        _blokk(forras, r"DeferredDialog\s*\{\s*id: collectionPasswordDialog\b"),
        _blokk(forras, r"DeferredDialog\s*\{\s*id: hiddenPasswordOfferDialog\b"),
        bekotes,
    ))
    return f"""
import QtQuick
import QtQuick.Controls
import PicasaPy 1.0
ApplicationWindow {{
    id: hostWindow
    visible: true
    width: 900
    height: 700
    property var appController: controller
{blokkok}
}}
"""


class _Munkamenet:
    """Egy programindítás: friss vezérlő, ablak és beállításhíd."""

    def __init__(self, picasapy: Path, vilag: _Vilag):
        from PySide6.QtCore import QUrl
        from PySide6.QtQml import QQmlComponent, QQmlEngine
        from PySide6.QtQuick import QQuickItem  # noqa: F401  (a gombok QQuickItem burka)
        from PySide6.QtTest import QTest

        from picasapy.app.confirm_settings_bridge import ConfirmSettingsBridge

        self.vilag = vilag
        self.gazda = vilag.gazda()
        self.ajanlatok = 0
        self.gazda.hiddenPasswordOfferRequested.connect(self._szamol)
        self.hid = ConfirmSettingsBridge(self.gazda._get_settings())
        self.motor = QQmlEngine()
        self.motor.addImportPath(str(picasapy / "src/picasapy/app/qml"))
        self.motor.rootContext().setContextProperty("controller", self.gazda)
        self.motor.rootContext().setContextProperty("confirmSettings", self.hid)
        self.komponens = QQmlComponent(self.motor)
        self.komponens.setData(_burok(picasapy).encode("utf-8"), QUrl())
        self.ablak = self.komponens.create()
        if self.ablak is None:
            raise RuntimeError(f"A mérőablak nem jött létre: {self.komponens.errors()}")
        self.ablak.requestActivate()
        if not QTest.qWaitForWindowExposed(self.ablak):
            raise RuntimeError("A mérőablak nem jelent meg")
        kozos._porog()

    def _szamol(self) -> None:
        self.ajanlatok += 1

    def lezar(self) -> None:
        self.gazda._get_settings().sync()
        self.ablak.close()
        self.ablak.deleteLater()
        kozos._porog()

    def _keres(self, nev: str):
        from PySide6.QtCore import QObject

        return self.ablak.findChild(QObject, nev)

    def elem(self, nev: str):
        talalat = self._keres(nev)
        if talalat is None:
            raise RuntimeError(f"Hiányzik a vezérlőelem: {nev}")
        return talalat

    def _latszik(self, nev: str) -> bool:
        talalat = self._keres(nev)
        return talalat is not None and bool(talalat.property("visible"))

    def _megallapodott(self) -> bool:
        for nev in ("hiddenPasswordOfferDialog", "collectionPasswordDialog"):
            p = self._keres(nev)
            if p is not None and p.property("visible") != p.property("opened"):
                return False
        return True

    def _kattint(self, elem) -> None:
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtTest import QTest

        if not (elem.property("visible") and elem.property("enabled")):
            raise RuntimeError(f"Nem kattintható: {elem.objectName()}")
        kozos._varj(lambda: elem.width() > 0 and elem.height() > 0, "a gombnak nincs mérete")
        pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2)).toPoint()
        QTest.mouseClick(
            self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont
        )

    def _hivd(self, objektum, nev: str) -> None:
        from PySide6.QtCore import QMetaObject, Qt

        if not QMetaObject.invokeMethod(objektum, nev, Qt.ConnectionType.DirectConnection):
            raise RuntimeError(f"A hívás nem futott le: {nev}")

    def _billentyu(self, nev: str) -> None:
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        QTest.keyClick(self.ablak, getattr(Qt.Key, nev))

    def lepj(self, lepes: str) -> None:
        muvelet, _, ertek = lepes.partition("=")
        gombok = {"igen": "hiddenPasswordOfferYesButton", "nem": "hiddenPasswordOfferNoButton",
                  "jelol": "hiddenPasswordOfferRememberCheck",
                  "kuld": "collectionPasswordSubmit"}
        mezok = {"U": "collectionPasswordField", "E": "collectionPasswordVerify"}
        if muvelet in gombok:
            self._kattint(self.elem(gombok[muvelet]))
        elif muvelet in ("enter", "escape"):
            self._billentyu("Key_Return" if muvelet == "enter" else "Key_Escape")
        elif muvelet in mezok:
            self.elem(mezok[muvelet]).setProperty("text", ertek)
        elif muvelet == "megse":
            self.elem("collectionPasswordDialog").reject()
        elif muvelet == "fokusz":
            nev = {"i": "YesButton", "n": "NoButton"}[ertek]
            gomb = self.elem(f"hiddenPasswordOffer{nev}")
            self._hivd(gomb, "forceActiveFocus")
            kozos._varj(lambda: gomb.property("activeFocus"), "a gomb nem kapott fókuszt")
        else:
            self.vilag.lepj(self.gazda, muvelet, ertek)
        kozos._porog()
        kozos._varj(self._megallapodott, f"a párbeszéd nem állapodott meg: {lepes}")
        elrejtes = muvelet in ("rejt", "athelyez", *HIBAS_REJTESEK)
        if elrejtes and self._latszik("hiddenPasswordOfferDialog"):
            igen = self.elem("hiddenPasswordOfferYesButton")
            kozos._varj(lambda: igen.property("activeFocus"), "az igen gomb nem kapott fókuszt")

    def _ajanlat(self) -> str:
        """`cím|üzenet|igen|nem|mégse látszik|jelölő felirata|jelölve|fókusz`, zárva `-`."""
        if not self._latszik("hiddenPasswordOfferDialog"):
            return "-"
        jelolo = self.elem("hiddenPasswordOfferRememberCheck")
        fokusz = "".join(
            betu for betu, nev in (("i", "YesButton"), ("n", "NoButton"), ("j", "RememberCheck"))
            if self.elem(f"hiddenPasswordOffer{nev}").property("activeFocus")
        )
        return "|".join((
            self.elem("hiddenPasswordOfferDialog").property("title"),
            kozos._jelek(self.elem("hiddenPasswordOfferMessageLabel").property("text")),
            self.elem("hiddenPasswordOfferYesButton").property("text"),
            self.elem("hiddenPasswordOfferNoButton").property("text"),
            kozos._b(self.elem("hiddenPasswordOfferCancelButton").property("visible")),
            jelolo.property("text"),
            kozos._b(jelolo.property("checked")),
            fokusz,
        ))

    def _jelszoablak(self) -> str:
        """`mód:rejtett` a jelszópárbeszédből, zárva `-`."""
        if not self._latszik("collectionPasswordDialog"):
            return "-"
        parbeszed = self.elem("collectionPasswordDialog")
        return f"{parbeszed.property('mode')}:{kozos._b(parbeszed.property('hiddenCollection'))}"

    def lenyomat(self) -> str:
        """`jelszóablak|jelszó|tárolt beállítás|ajánlatok száma|ajánlat mezői`."""
        return "|".join((
            self._jelszoablak(),
            kozos._jelek(self.gazda.hiddenPasswordHash),
            self.vilag.tarolt_beallitas(self.gazda),
            str(self.ajanlatok),
            self._ajanlat(),
        ))


def _jelenet_tabla(picasapy: Path, ideiglenes: Path, jelenetek) -> str:
    """Az első sor `név|kezdet|tárolt lenyomat`, utána `név|lépés|` és a lenyomat."""
    sorok = []
    for nev, leiras, lepesek in jelenetek:
        vilag = _Vilag(ideiglenes, nev)
        tarolt = kozos._tarolt(leiras)
        if tarolt:
            kezdo = vilag.gazda()
            kezdo.setHiddenPasswordHash(tarolt)
            kezdo._get_settings().sync()
        munkamenet = _Munkamenet(picasapy, vilag)
        sorok.append(f"{nev}|kezdet|{kozos._jelek(tarolt)}")
        for lepes in lepesek:
            try:
                if lepes == "ujra":
                    ajanlatok = munkamenet.ajanlatok
                    munkamenet.lezar()
                    munkamenet = _Munkamenet(picasapy, vilag)
                    munkamenet.ajanlatok = ajanlatok
                else:
                    munkamenet.lepj(lepes)
                sorok.append(f"{nev}|{lepes}|{munkamenet.lenyomat()}")
            except RuntimeError as hiba:
                raise RuntimeError(f"{nev} / {lepes}: {hiba}") from hiba
        munkamenet.lezar()
    return kozos._sorok(sorok)


def _ajanlatok_szama(vilag: _Vilag, parancs: str, lenyomat: str, feloldva: bool,
                     beallitas: str | None) -> int:
    """Egy parancs jelzéseinek száma a megadott kezdőállapotból, felület nélkül."""
    gazda = vilag.gazda()
    if parancs == "fed":
        gazda.toggleFolderHidden(vilag.ut("a"))
    if lenyomat:
        gazda.setHiddenPasswordHash(lenyomat)
    gazda._hidden_unlocked = feloldva
    if beallitas is not None:
        gazda._get_settings().setValue(KULCS, beallitas)
    gazda._get_settings().sync()
    friss = vilag.gazda()
    friss._hidden_unlocked = feloldva
    jelzesek = []
    friss.hiddenPasswordOfferRequested.connect(lambda: jelzesek.append(True))
    vilag.lepj(friss, parancs, "a")
    return len(jelzesek)


def _feltetel_tabla(ideiglenes: Path) -> str:
    """`parancs|tárolt lenyomat|feloldva|némítva|ajánlatok száma`."""
    sorok = []
    for parancs in ("rejt", "fed", "athelyez"):
        for i, leiras in enumerate(LENYOMATOK):
            for feloldva in (False, True):
                for nemitva in (False, True):
                    nev = f"feltetel-{parancs}-{i}-{int(feloldva)}{int(nemitva)}"
                    tarolt = kozos._tarolt(leiras)
                    szam = _ajanlatok_szama(
                        _Vilag(ideiglenes, nev), parancs, tarolt, feloldva,
                        "true" if nemitva else None,
                    )
                    sorok.append("|".join((
                        parancs, kozos._jelek(tarolt), kozos._b(feloldva), kozos._b(nemitva),
                        str(szam),
                    )))
    return kozos._sorok(sorok)


def _beallitas_tabla(ideiglenes: Path) -> str:
    """`tárolt beállítás (hiányzó: -, különben =érték)|ajánlatok száma elrejtéskor`."""
    sorok = []
    for i, ertek in enumerate(TAROLT_ERTEKEK):
        szam = _ajanlatok_szama(_Vilag(ideiglenes, f"beallitas-{i}"), "rejt", "", False, ertek)
        sorok.append(f"{'-' if ertek is None else '=' + ertek}|{szam}")
    return kozos._sorok(sorok)


def _forditas_tabla(picasapy: Path, ideiglenes: Path) -> str:
    """`kontextus|angol|magyar` a `picasapy_hu.ts` szerint."""
    from PySide6.QtCore import QCoreApplication

    with kozos._magyarul(picasapy, ideiglenes):
        return kozos._sorok([
            f"{kontextus}|{kozos._jelek(szoveg)}|"
            f"{kozos._jelek(QCoreApplication.translate(kontextus, szoveg))}"
            for kontextus, szoveg in FORDITASOK
        ])


def _mer(picasapy: Path, ideiglenes: Path) -> dict[str, str]:
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtWidgets import QApplication

    import picasapy as csomag
    from picasapy import hidden_password

    if not Path(csomag.__file__).resolve().is_relative_to(picasapy / "src"):
        raise RuntimeError(f"Nem a mért fából töltődött a csomag: {csomag.__file__}")
    from picasapy.app import controller_hidden_folders_mixin as rejtett_modul

    # az írhatatlan ini jelenete szándékosan váltja ki a vezérlő figyelmeztetését
    logging.getLogger("picasapy.app.controller").setLevel(logging.CRITICAL)
    alkalmazas = QApplication.instance() or QApplication([])
    eredeti = rejtett_modul.modern_lenyomat
    rejtett_modul.modern_lenyomat = lambda jelszo: hidden_password.modern_lenyomat(
        jelszo, so=kozos.SO
    )
    try:
        return {
            "AJANLAT_JELENETEK": _jelenet_tabla(picasapy, ideiglenes, JELENETEK),
            "AJANLAT_FOKUSZ": _jelenet_tabla(picasapy, ideiglenes, FOKUSZ_JELENETEK),
            "AJANLAT_FELTETEL": _feltetel_tabla(ideiglenes),
            "AJANLAT_BEALLITAS": _beallitas_tabla(ideiglenes),
            "AJANLAT_FORDITASOK": _forditas_tabla(picasapy, ideiglenes),
        }
    finally:
        rejtett_modul.modern_lenyomat = eredeti
        del alkalmazas


def _mert_fajl(tablak: dict[str, str]) -> str:
    return _FEJLEC + "".join(
        f'\npub const {nev}: &str = r###"{tartalom}"###;\n' for nev, tartalom in tablak.items()
    )


def main() -> int:
    alap = Path.home() / "Documents" / "PicasaPy"
    picasapy = Path(os.environ.get("PICASAPY_ROOT") or alap).resolve()
    print(f"PicasaPy commit: {kozos._commit(picasapy)}")
    with kozos._ideiglenes_mappa() as ideiglenes:
        tablak = _mer(picasapy, ideiglenes)
    uj = _mert_fajl(tablak)
    if "--check" in sys.argv[1:]:
        if not _RUST.is_file() or uj != _RUST.read_text(encoding="utf-8"):
            print("ELTÉR: a Rust teszt táblái nem egyeznek a méréssel.", file=sys.stderr)
            return 1
        print("A Rust teszt táblái egyeznek a méréssel.")
        return 0
    _RUST.write_text(uj, encoding="utf-8")
    print(f"Kiírva: {_RUST.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
