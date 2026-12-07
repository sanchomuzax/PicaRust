#!/usr/bin/env python3
"""A PicasaPy gyűjtemény-jelszó párbeszédének, vezérlőjének és lenyomatának mérése (#329).

Futtatás a munkafa gyökeréből, a PicasaPy saját `.venv`-jével:

    PYTHONDONTWRITEBYTECODE=1 PICASAPY_ROOT=/ut/a/PicasaPy \\
        ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/gyujtemeny_jelszo_meres.py [--check]

Kapcsoló nélkül a `tests/data/gyujtemeny_jelszo_mintak.rs` beágyazott tábláit (a
`src/gyujtemeny_jelszo_meres_tesztek.rs` bemenetét) írja újra, a `--check` kapcsolóval csak
összeveti őket a méréssel (eltérésnél 1 a kilépési kód). A `PICASAPY_ROOT` hiányában a
`~/Documents/PicasaPy` a mért fa.

A valódi `CollectionPasswordDialog.qml` fut a valódi `CustomCollectionsMixin` és
`HiddenFoldersMixin` mögött, ideiglenes beállításfájllal, valódi egérkattintásokkal és
Enter-lenyomással. A Nézet menü rejtett képek kapcsolójának kezelője a `PicasaViewMenu.qml`
forrásából kivágva fut. Az erősebb védelem sója a méréshez rögzített. Minden ideiglenes fájl a
munkafa `.tmp/` mappájába kerül; a PicasaPy munkafájába a mérő nem ír. A jelszavak mintaértékek.
"""

from __future__ import annotations

import base64
import contextlib
import functools
import hashlib
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

_MUNKAFA = Path(__file__).resolve().parents[3]
_RUST = _MUNKAFA / "crates/pr-app/tests/data/gyujtemeny_jelszo_mintak.rs"
_FEJLEC = """\
// GENERÁLT FÁJL: a `tests/gyujtemeny_jelszo_meres.py` írja a PicasaPy futtatott értékeiből,
// kézzel ne szerkeszd. A mezők jelentése a `src/gyujtemeny_jelszo_meres_tesztek.rs`
// fejkommentjében áll. A jelszavak mintaértékek.
"""
SO = bytes(range(16))
GYUJTEMENY = "Család"
REJTETT = "rejtett"
_ELOTAG = "picasapy-pbkdf2-sha256$"

MD5_JELSZAVAK: tuple[str, ...] = (
    "", "a", "titok", "Titok", " titok ", "árvíztűrő tükörfúrógép", "😀 kulcs", "a|b", "a\\b",
    "x" * 55, "x" * 56, "x" * 63, "x" * 64, "x" * 65, "y" * 119, "y" * 120, "z" * 200,
)
MODERN_JELSZAVAK: tuple[str, ...] = ("titok", "árvíztűrő")
# (jelszó, sóhossz, körszám): a HMAC kulcs- és az első kör üzenethatárai
KIS_KOROK: tuple[tuple[str, int, int], ...] = (
    ("titok", 16, 1), ("titok", 16, 2), ("titok", 16, 1000), ("", 16, 3),
    ("árvíztűrő", 1, 2), ("k" * 63, 51, 1), ("k" * 64, 52, 2), ("k" * 65, 55, 1),
    ("k" * 119, 59, 1), ("k" * 120, 60, 2), ("k" * 200, 64, 1), ("😀", 100, 5),
)
B64_SOK: tuple[str, ...] = (
    "QUJD", "QUI=", "QQ==", "QR==", "QUJ=", "QUJDQQ==", "+/8=", "QQ=", "QQ", "QQ===", "=QQ=",
    "Q=Q=", "QQ==QUJD", " QUJD", "QUJD\n", "QU JD", "QUJ-", "QUJ_", "", "====", "QUJDQ",
    "QUJD=", "A===", "AA=A", "QUJDé",
)
KOROK_SZOVEGEK: tuple[str, ...] = (
    "1", "01", "000002", "", "abc", "1.0", "0x1", "-1", "0", "00", "1,0",
)
# a PicasaPy `int()`-je elfogadja, a modell szigorúbb: (körszöveg, a számolt körszám)
LAZA_KOROK: tuple[tuple[str, int], ...] = (
    ("+1", 1), (" 1", 1), ("1 ", 1), ("1_0", 10), ("١", 1), ("1\n", 1), ("１", 1),
)
# a kivonatoló határa fölötti körszámok
TUL_NAGY_KOROK: tuple[int, ...] = (2**31, 2**64)

# név, cél, tárolt, feloldva, rejtett kapcsoló, lépések
JELENETEK: tuple[tuple[str, str, str, bool, bool, tuple[str, ...]], ...] = (
    ("beallitas", GYUJTEMENY, "", False, False, (
        "nyit", "U=titok", "E=tito", "E=titok", "U=", "U=titok", "kuld",
        "nyit", "J=rossz", "kuld", "J=Titok", "kuld", "J=titok", "kuld",
        "ujra", "nyit", "J=titok", "enter=J",
    )),
    ("csere_zart", GYUJTEMENY, "md5:regi", False, False, (
        "nyit", "csere", "J=hibas", "csere", "J=regi", "csere", "U=uj", "E=ujj", "E=uj",
        "kuld", "ujra", "nyit", "J=regi", "kuld", "J=uj", "kuld",
    )),
    ("csere_rossz_regivel", GYUJTEMENY, "md5:regi", False, False, (
        "nyit", "J=regi", "csere", "J=masik", "U=uj", "E=uj", "kuld", "J=regi", "kuld",
        "ujra", "nyit", "J=uj", "kuld",
    )),
    ("eltavolitas", GYUJTEMENY, "md5:titok", False, False, (
        "nyit", "torol", "J=x", "torol", "J=titok", "torol", "nyit",
    )),
    ("megse", GYUJTEMENY, "md5:titok", False, False, (
        "nyit", "J=titok", "megse", "nyit", "J=titok", "csere", "U=uj", "E=uj", "megse",
        "nyit",
    )),
    ("enter", GYUJTEMENY, "", False, False, (
        "nyit", "M=1", "U=p", "enter=U", "E=p", "enter=E",
        "nyit", "enter=J", "J=x", "enter=J", "J=p", "csere", "U=q", "E=q", "enter=J", "enter=U",
    )),
    ("ekezetes", GYUJTEMENY, "", False, False, (
        "nyit", "U=árvíztűrő", "E=árvíztűrő", "kuld", "nyit", "J=arvizturo", "kuld",
        "J=árvíztűrő", "kuld",
    )),
    ("serult_lenyomat", GYUJTEMENY, "nem-lenyomat", False, False, (
        "nyit", "J=x", "kuld", "J=x", "csere", "J=x", "torol",
    )),
    ("rejtett_beallitas", REJTETT, "", False, True, (
        "nyit", "U=titok", "E=titok", "kuld", "nyit", "J=rossz", "kuld", "J=titok", "kuld",
    )),
    ("rejtett_erosebb", REJTETT, "", False, False, (
        "nyit", "U=titok", "E=titok", "M=1", "kuld", "nyit", "J=rossz", "kuld",
        "J=titok", "kuld",
    )),
    ("rejtett_csere", REJTETT, "modern:titok", False, True, (
        "nyit", "J=titok", "csere", "U=uj", "E=uj", "M=1", "kuld",
        "nyit", "J=uj", "csere", "U=uj2", "E=uj2", "kuld", "nyit",
    )),
    ("rejtett_pipa", REJTETT, "", False, False, (
        "nyit", "M=1", "megse", "nyit", "M=1", "M=0", "U=a", "E=a", "kuld",
    )),
    ("rejtett_eltavolitas", REJTETT, "md5:titok", False, True, (
        "nyit", "torol", "J=x", "torol", "J=titok", "torol", "nyit",
    )),
    ("rejtett_picasa", REJTETT, "201016e8206a5f42aa527090511504d5", False, False, (
        "nyit", "J=titok", "kuld",
    )),
    ("rejtett_eltavolitas_erosebb", REJTETT, "modern:titok", False, False, (
        "nyit", "J=titok", "torol",
    )),
)

# ahol a modell a spec szerint eltér: feloldott jelszó, illetve a változatlan jelszó cseréje
ELTERO_JELENETEK: tuple[tuple[str, str, str, bool, bool, tuple[str, ...]], ...] = (
    ("feloldott_csere", GYUJTEMENY, "md5:titok", True, False, (
        "nyit", "csere", "J=x", "csere",
    )),
    ("feloldott_eltavolitas", GYUJTEMENY, "md5:titok", True, False, ("nyit", "torol")),
    ("feloldott_rejtett", REJTETT, "md5:titok", True, True, ("nyit", "csere", "torol")),
    ("valtozatlan_jelszo", GYUJTEMENY, "md5:titok", False, False, (
        "nyit", "J=titok", "csere", "U=titok", "E=titok", "kuld",
    )),
    ("valtozatlan_rejtett", REJTETT, "md5:titok", False, False, (
        "nyit", "J=titok", "csere", "U=titok", "E=titok", "kuld",
    )),
    ("ures_uj", GYUJTEMENY, "", False, False, ("nyit", "kuld")),
)

FORDITASOK: tuple[tuple[str, str], ...] = (
    ("CollectionPasswordDialog", "Password Entry"),
    ("CollectionPasswordDialog", "Please enter a password to use for this collection"),
    ("CollectionPasswordDialog", "Please enter a password to open this collection"),
    ("CollectionPasswordDialog", "Please verify your password"),
    ("CollectionPasswordDialog", "The passwords did not match."),
    ("CollectionPasswordDialog", "&Add/Change a password..."),
    ("CollectionPasswordDialog", "Remove the password"),
    ("CollectionPasswordDialog", "Open"),
    ("ConfirmDialog", "Cancel"),
    ("CollectionPasswordDialog", "Stronger protection (Picasa cannot open it)"),
    ("HiddenPasswordDialog",
     "This only hides the folders inside PicasaPy. The files stay on the disk and can be "
     "opened with any file manager."),
)

_BUROK = """
import QtQuick
import QtQuick.Controls
import PicasaPy 1.0
ApplicationWindow {
    visible: true
    width: 900
    height: 700
    CollectionPasswordDialog { controller: gazdaVezerlo }
}
"""

_MEZOK = {"J": "collectionPasswordCurrent", "U": "collectionPasswordField",
          "E": "collectionPasswordVerify"}
_GOMBOK = {"kuld": "collectionPasswordSubmit", "csere": "collectionPasswordChangeButton",
           "torol": "collectionPasswordRemoveButton"}


def _commit(gyoker: Path) -> str:
    def git(*parameterek: str) -> subprocess.CompletedProcess:
        parancs = ["git", "--no-optional-locks", "-C", str(gyoker), *parameterek]
        return subprocess.run(parancs, capture_output=True, text=True)

    fej = git("rev-parse", "HEAD")
    if fej.returncode != 0:
        return "(nem git munkafa)"
    modositott = git("status", "--porcelain", "--", "src").stdout.strip()
    return fej.stdout.strip() + (" (módosított forrásfa)" if modositott else "")


def _jelek(szoveg: str) -> str:
    """Egy tábla mezője: a láthatatlan jelek, a `|` és a `\\` kódpontként."""
    return "".join(
        f"\\{{{ord(jel):x}}}" if jel in "\\|" or not jel.isprintable() else jel
        for jel in szoveg
    )


def _b(ertek) -> str:
    return "1" if ertek else "0"


def _sorok(sorok: list[str]) -> str:
    return "".join(sor + "\n" for sor in sorok)


def _b64(adat: bytes) -> str:
    return base64.b64encode(adat).decode("ascii")


def _tarolt(leiras: str) -> str:
    from picasapy.hidden_password import modern_lenyomat, picasa_lenyomat

    if leiras.startswith("md5:"):
        return picasa_lenyomat(leiras[4:])
    if leiras.startswith("modern:"):
        return modern_lenyomat(leiras[7:], so=SO)
    return leiras


# -- lenyomatok ---------------------------------------------------------------


def _md5_tabla() -> str:
    from picasapy.hidden_password import picasa_lenyomat

    return _sorok([f"{_jelek(j)}|{picasa_lenyomat(j)}" for j in MD5_JELSZAVAK])


def _modern_tabla() -> str:
    from picasapy.hidden_password import modern_lenyomat

    return _sorok(
        [f"{_jelek(j)}|{SO.hex()}|{modern_lenyomat(j, so=SO)}" for j in MODERN_JELSZAVAK]
    )


def _modern_alak(korok_szoveg: str, so_b64: str, lenyomat_b64: str) -> str:
    return f"{_ELOTAG}{korok_szoveg}${so_b64}${lenyomat_b64}"


def _kiszamolt(jelszo: str, so: bytes, korok: int) -> str:
    return _b64(hashlib.pbkdf2_hmac("sha256", jelszo.encode("utf-8"), so, korok))


def _szigoru_b64(szoveg: str) -> bytes | None:
    try:
        return base64.b64decode(szoveg, validate=True)
    except ValueError:
        return None


def _egyezes_esetek() -> list[tuple[str, str]]:
    from picasapy.hidden_password import picasa_lenyomat

    md5 = picasa_lenyomat("titok")
    esetek = [("", "titok"), ("", ""), (md5, "titok"), (md5, "Titok"), (md5, "titok "),
              (md5, ""), (picasa_lenyomat(""), ""), (md5.upper(), "titok"), (md5[:31], "titok"),
              (md5 + "0", "titok"), (md5 + "\n", "titok"), (" " + md5[1:], "titok"),
              ("g" * 32, "titok"), ("titok", "titok")]
    for i, (jelszo, so_hossz, korok) in enumerate(KIS_KOROK):
        so = bytes((i * 31 + k * 7 + 1) % 256 for k in range(so_hossz))
        tarolt = _modern_alak(str(korok), _b64(so), _kiszamolt(jelszo, so, korok))
        esetek += [(tarolt, jelszo), (tarolt, jelszo + "x")]
    jo_so = _b64(SO)
    jo = _kiszamolt("titok", SO, 1)
    nyers = base64.b64decode(jo)
    esetek += [(_modern_alak("1", jo_so, jo), "titok"),
               (_modern_alak("2", jo_so, jo), "titok")]
    for korok_szoveg in KOROK_SZOVEGEK:
        try:
            korok = max(int(korok_szoveg), 1)
        except ValueError:
            korok = 1
        esetek.append(
            (_modern_alak(korok_szoveg, jo_so, _kiszamolt("titok", SO, korok)), "titok")
        )
    for so_b64 in B64_SOK:
        so = _szigoru_b64(so_b64) if so_b64.isascii() else None
        esetek.append((_modern_alak("1", so_b64, _kiszamolt("titok", so or b"A", 1)), "titok"))
    # a lenyomat mező változatai: csonka, hosszabb, laza és hibás base64
    utolso = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    nem_kanonikus = jo[:42] + utolso[utolso.index(jo[42]) ^ 1] + "="
    for valtozat in (_b64(nyers[:31]), _b64(nyers + b"\x00"), jo.rstrip("="), jo + "=",
                     jo + "\n", " " + jo, nem_kanonikus, "", "!!!!"):
        esetek.append((_modern_alak("1", jo_so, valtozat), "titok"))
    esetek += [(_ELOTAG, "titok"), (f"{_ELOTAG}1${jo_so}", "titok"),
               (f"{_ELOTAG}1${jo_so}${jo}$", "titok"),
               (_modern_alak("1", jo_so, jo).replace("sha256", "sha512"), "titok"),
               (_modern_alak("1", jo_so, jo).upper(), "titok"),
               (" " + _modern_alak("1", jo_so, jo), "titok")]
    return esetek


def _egyezes_tabla() -> str:
    from picasapy.hidden_password import egyezik

    return _sorok(
        [f"{_jelek(t)}|{_jelek(j)}|{_b(egyezik(t, j))}" for t, j in _egyezes_esetek()]
    )


def _eltero_lenyomat_tabla() -> str:
    """`fajta|tárolt vagy jelszó|jelszó|a PicasaPy eredménye`: ahol a modell eltér."""
    from picasapy.hidden_password import egyezik, picasa_lenyomat

    jo_so = _b64(SO)
    sorok = []
    for korok_szoveg, korok in LAZA_KOROK:
        tarolt = _modern_alak(korok_szoveg, jo_so, _kiszamolt("titok", SO, korok))
        sorok.append(f"laza_korszam|{_jelek(tarolt)}|titok|{_b(egyezik(tarolt, 'titok'))}")
    for korok in TUL_NAGY_KOROK:
        tul_nagy = _modern_alak(str(korok), jo_so, _kiszamolt("titok", SO, 1))
        try:
            eredmeny = _b(egyezik(tul_nagy, "titok"))
        except OverflowError:
            eredmeny = "OverflowError"
        sorok.append(f"tul_nagy_korszam|{tul_nagy}|titok|{eredmeny}")
    sorok.append(f"nul_utan|{_jelek('ti' + chr(0) + 'tok')}||{picasa_lenyomat('ti' + chr(0) + 'tok')}")
    sorok.append(f"nul_elott|ti||{picasa_lenyomat('ti')}")
    return _sorok(sorok)


# -- vezérlő és párbeszéd -----------------------------------------------------


def _gazda_osztaly():
    from PySide6.QtCore import QObject

    from picasapy.app.controller_hidden_folders_mixin import HiddenFoldersMixin
    from picasapy.app.controller_signals import AppControllerSignalsMixin
    from picasapy.app.custom_collections_controller import CustomCollectionsMixin

    class Gazda(HiddenFoldersMixin, CustomCollectionsMixin, AppControllerSignalsMixin, QObject):
        """A két valódi jelszó-mixin; az indexet és a nézetfrissítést elhagyja."""

        def __init__(self, beallitas):
            super().__init__()
            self._beallitas = beallitas

        def _get_settings(self):
            return self._beallitas

        def _hidden_folder_paths(self):
            return frozenset()

        def _rejtett_lathatosag_kozlese(self):
            pass

        def _rejtett_lathatosag_valtozott(self, *, emberek=True):
            self.statusChanged.emit()

        def _gyujtemenyek_ujrarajzolasa(self):
            self.customCollectionsChanged.emit()

    return Gazda


def _porog(korok: int = 5) -> None:
    from PySide6.QtCore import QCoreApplication

    for _ in range(korok):
        QCoreApplication.processEvents()


def _varj(feltetel, mit: str) -> None:
    from PySide6.QtTest import QTest

    for _ in range(500):
        _porog()
        if feltetel():
            return
        QTest.qWait(10)
    raise RuntimeError(f"Nem teljesült: {mit}")


def _uj_gazda(beallitas_ut: Path):
    from PySide6.QtCore import QSettings

    return _gazda_osztaly()(QSettings(str(beallitas_ut), QSettings.Format.IniFormat))


def _kezdoallapot(gazda, cel: str, tarolt: str, feloldva: bool, kapcsolo: bool) -> None:
    if cel == REJTETT:
        if tarolt:
            gazda.setHiddenPasswordHash(tarolt)
        gazda._get_settings().setValue("view/showHidden", kapcsolo)
        gazda._hidden_unlocked = feloldva
        return
    gazda.createCollection(cel)
    if tarolt and not gazda._store_collection_password(cel, tarolt, authenticated=feloldva):
        raise RuntimeError("A kezdő lenyomat nem tárolódott")


def _vezerlo_allapot(gazda, cel: str) -> str:
    """`tárolt|zárolt|rejtett képek látszanak:tárolt kapcsoló` (felhasználóinál `-`)."""
    if cel == REJTETT:
        zarolt = gazda.hiddenPasswordSet and not gazda.hiddenUnlocked
        kapcsolo = f"{_b(gazda.showHidden)}:{_b(gazda._show_hidden_setting())}"
        return f"{_jelek(gazda.hiddenPasswordHash)}|{_b(zarolt)}|{kapcsolo}"
    gyujtemeny = gazda._collection_by_name(cel)
    return f"{_jelek(gyujtemeny.password_hash)}|{_b(gazda.collectionPasswordLocked(cel))}|-"


class _Munkamenet:
    """Egy programindítás: friss vezérlő és párbeszéd a megadott beállításfájllal."""

    def __init__(self, picasapy: Path, beallitas_ut: Path, cel: str):
        from PySide6.QtCore import QObject, QUrl
        from PySide6.QtQml import QQmlComponent, QQmlEngine
        from PySide6.QtQuick import QQuickItem  # noqa: F401  (a gombok QQuickItem burka)
        from PySide6.QtTest import QTest

        self.cel = cel
        self.gazda = _uj_gazda(beallitas_ut)
        self.motor = QQmlEngine()
        self.motor.addImportPath(str(picasapy / "src/picasapy/app/qml"))
        self.motor.rootContext().setContextProperty("gazdaVezerlo", self.gazda)
        self.komponens = QQmlComponent(self.motor)
        self.komponens.setData(_BUROK.encode("utf-8"), QUrl())
        self.ablak = self.komponens.create()
        if self.ablak is None:
            raise RuntimeError(f"A mérőablak nem jött létre: {self.komponens.errors()}")
        if not QTest.qWaitForWindowExposed(self.ablak):
            raise RuntimeError("A mérőablak nem jelent meg")
        self.parbeszed = self.ablak.findChild(QObject, "collectionPasswordDialog")
        _porog()

    def lezar(self) -> None:
        self.ablak.close()
        self.ablak.deleteLater()
        _porog()

    def elem(self, nev: str):
        from PySide6.QtCore import QObject

        talalat = self.parbeszed.findChild(QObject, nev)
        if talalat is None:
            raise RuntimeError(f"Hiányzik a vezérlőelem: {nev}")
        return talalat

    def _hivd(self, objektum, nev: str, *ertekek) -> None:
        from PySide6.QtCore import Q_ARG, QMetaObject, Qt

        argumentumok = (Q_ARG("QVariant", e) for e in ertekek)
        if not QMetaObject.invokeMethod(
            objektum, nev, Qt.ConnectionType.DirectConnection, *argumentumok
        ):
            raise RuntimeError(f"A hívás nem futott le: {nev}")

    def _nyitva(self) -> bool:
        return bool(self.parbeszed.property("visible"))

    def _megallapodott(self) -> bool:
        return self.parbeszed.property("visible") == self.parbeszed.property("opened")

    def _kattint(self, elem) -> None:
        """Valódi kattintás; a rejtett vagy tiltott gomb nem kattintható."""
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtTest import QTest

        if not (elem.property("visible") and elem.property("enabled")):
            return
        _varj(lambda: elem.width() > 0 and elem.height() > 0, "a gombnak nincs mérete")
        pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2)).toPoint()
        QTest.mouseClick(
            self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont
        )

    def _enter(self, elem) -> None:
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        if not elem.property("visible"):
            return
        self._hivd(elem, "forceActiveFocus")
        _varj(lambda: elem.property("activeFocus"), "a mező nem kapta meg a fókuszt")
        QTest.keyClick(self.ablak, Qt.Key.Key_Return)

    def lepj(self, lepes: str) -> None:
        muvelet, elvalaszto, ertek = lepes.partition("=")
        if muvelet == "nyit":
            if self.cel == REJTETT:
                self._hivd(self.parbeszed, "openForHiddenCollection")
            else:
                self._hivd(self.parbeszed, "openForCollection", self.cel)
            _varj(lambda: self.parbeszed.property("opened"), "a párbeszéd nem nyílt meg")
            return
        if not self._nyitva():
            raise RuntimeError(f"Zárt párbeszédre nincs lépés: {lepes}")
        if elvalaszto and muvelet in _MEZOK:
            mezo = self.elem(_MEZOK[muvelet])
            if mezo.property("visible"):
                mezo.setProperty("text", ertek)
        elif muvelet == "M":
            pipa = self.elem("collectionPasswordModern")
            if pipa.property("visible"):
                pipa.setProperty("checked", ertek == "1")
        elif muvelet == "enter":
            self._enter(self.elem(_MEZOK[ertek]))
        elif muvelet == "megse":
            self._hivd(self.parbeszed, "reject")
        elif muvelet in _GOMBOK:
            self._kattint(self.elem(_GOMBOK[muvelet]))
        else:
            raise RuntimeError(f"Ismeretlen lépés: {lepes}")
        _porog()
        _varj(self._megallapodott, "a párbeszéd nem állapodott meg")

    def lenyomat(self) -> str:
        allapot = _vezerlo_allapot(self.gazda, self.cel)
        if not self._nyitva():
            return f"zarva|{allapot}"
        mezok = [self.elem(_MEZOK[k]) for k in "JUE"]
        kuldes = self.elem("collectionPasswordSubmit")
        hiba = self.elem("collectionPasswordError")
        pipa = self.elem("collectionPasswordModern")
        reszek = (
            "nyitva",
            self.parbeszed.property("mode"),
            self.parbeszed.property("title"),
            self.elem("collectionPasswordPrompt").property("text"),
            "".join(_b(m.property("visible")) for m in mezok),
            *(_jelek(m.property("text")) for m in mezok),
            kuldes.property("text"),
            _b(kuldes.property("enabled")),
            _b(self.elem("collectionPasswordChangeButton").property("visible"))
            + _b(self.elem("collectionPasswordRemoveButton").property("visible")),
            _b(self.elem("collectionPasswordMismatch").property("visible")),
            hiba.property("text") if hiba.property("visible") else "",
            _b(pipa.property("visible")) + _b(pipa.property("checked")),
            allapot,
        )
        return "|".join(reszek)


def _jelenet_tabla(picasapy: Path, ideiglenes: Path, jelenetek) -> str:
    """Az első sor `név|kezdet|cél|tárolt|feloldva|kapcsoló`, utána `név|lépés|` és a lenyomat."""
    sorok = []
    for nev, cel, leiras, feloldva, kapcsolo, lepesek in jelenetek:
        beallitas_ut = ideiglenes / f"{nev}.ini"
        tarolt = _tarolt(leiras)
        munkamenet = _Munkamenet(picasapy, beallitas_ut, cel)
        _kezdoallapot(munkamenet.gazda, cel, tarolt, feloldva, kapcsolo)
        sorok.append(f"{nev}|kezdet|{cel}|{_jelek(tarolt)}|{_b(feloldva)}|{_b(kapcsolo)}")
        for lepes in lepesek:
            if lepes == "ujra":
                munkamenet.gazda._get_settings().sync()
                munkamenet.lezar()
                munkamenet = _Munkamenet(picasapy, beallitas_ut, cel)
                allapot = f"zarva|{_vezerlo_allapot(munkamenet.gazda, cel)}"
                sorok.append(f"{nev}|{lepes}|{allapot}")
                continue
            try:
                munkamenet.lepj(lepes)
            except RuntimeError as hiba:
                raise RuntimeError(f"{nev} / {lepes}: {hiba}") from hiba
            sorok.append(f"{nev}|{_jelek(lepes)}|{munkamenet.lenyomat()}")
        munkamenet.lezar()
    return _sorok(sorok)


def _kapcsolo_kezelo(picasapy: Path) -> str:
    """A Nézet menü rejtett képek tételének `onTriggered` törzse a QML forrásból."""
    forras = (picasapy / "src/picasapy/app/qml/PicasaPy/PicasaViewMenu.qml").read_text(
        encoding="utf-8"
    )
    resz = forras[forras.index('objectName: "menuViewHidden"'):]
    resz = re.sub(r"//[^\n]*", "", resz)
    nyito = re.search(r"onTriggered:\s*\{", resz)
    if nyito is None:
        raise RuntimeError("Hiányzik a rejtett képek kezelője")
    melyseg = 0
    for i in range(nyito.end() - 1, len(resz)):
        melyseg += {"{": 1, "}": -1}.get(resz[i], 0)
        if melyseg == 0:
            return resz[nyito.end():i]
    raise RuntimeError("A kezelő zárójele hiányzik")


def _kapcsolo_tabla(picasapy: Path, ideiglenes: Path) -> str:
    """`jelszó|feloldva|tárolt kapcsoló|látszik|jelszót kér|utána látszik|utána tárolt`."""
    from PySide6.QtCore import QMetaObject, QUrl
    from PySide6.QtQml import QQmlComponent, QQmlEngine

    burok = f"""
    import QtQml
    QtObject {{
        id: bar
        property var controllerRef: gazdaVezerlo
        property bool checked: false
        property int keres: 0
        signal hiddenUnlockRequested()
        onHiddenUnlockRequested: keres += 1
        function kattintas() {{{_kapcsolo_kezelo(picasapy)}}}
    }}
    """
    sorok = []
    esetek = [(j, f, k) for j in (False, True) for f in (False, True) for k in (False, True)]
    for i, (van, feloldva, kapcsolo) in enumerate(esetek):
        gazda = _uj_gazda(ideiglenes / f"kapcsolo-{i}.ini")
        _kezdoallapot(gazda, REJTETT, _tarolt("md5:titok") if van else "", feloldva, kapcsolo)
        motor = QQmlEngine()
        motor.rootContext().setContextProperty("gazdaVezerlo", gazda)
        komponens = QQmlComponent(motor)
        komponens.setData(burok.encode("utf-8"), QUrl())
        menu = komponens.create()
        if menu is None:
            raise RuntimeError(f"A kapcsoló-próba nem jött létre: {komponens.errors()}")
        elotte = gazda.showHidden
        if not QMetaObject.invokeMethod(menu, "kattintas"):
            raise RuntimeError("A kapcsoló kezelője nem futott le")
        _porog()
        sorok.append("|".join((
            _b(van), _b(feloldva), _b(kapcsolo), _b(elotte), str(menu.property("keres")),
            _b(gazda.showHidden), _b(gazda._show_hidden_setting()),
        )))
    return _sorok(sorok)


@contextlib.contextmanager
def _magyarul(picasapy: Path, ideiglenes: Path):
    """A magyar fordítás a mért fa `.ts` forrásából, ideiglenes `.qm` fájlba fordítva."""
    from PySide6.QtCore import QCoreApplication, QTranslator

    qm = ideiglenes / "picasapy_hu.qm"
    lrelease = Path(sys.executable).parent / "pyside6-lrelease"
    forras = picasapy / "src/picasapy/app/i18n/picasapy_hu.ts"
    parancs = [str(lrelease), str(forras), "-qm", str(qm), "-silent"]
    forditas = subprocess.run(parancs, capture_output=True, text=True)
    if forditas.returncode != 0:
        raise RuntimeError(f"A fordítás lefordítása sikertelen: {forditas.stderr}")
    fordito = QTranslator()
    if not fordito.load(str(qm)):
        raise RuntimeError("A magyar fordítás nem tölthető be")
    QCoreApplication.installTranslator(fordito)
    try:
        yield
    finally:
        QCoreApplication.removeTranslator(fordito)


def _forditas_tabla(picasapy: Path, ideiglenes: Path) -> str:
    """`kontextus|angol|magyar` a `picasapy_hu.ts` szerint."""
    from PySide6.QtCore import QCoreApplication

    with _magyarul(picasapy, ideiglenes):
        return _sorok([
            f"{kontextus}|{szoveg}|{QCoreApplication.translate(kontextus, szoveg)}"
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

    alkalmazas = QApplication.instance() or QApplication([])
    eredeti = rejtett_modul.modern_lenyomat
    rejtett_modul.modern_lenyomat = functools.partial(hidden_password.modern_lenyomat, so=SO)
    try:
        return {
            "PICASAPY_MD5": _md5_tabla(),
            "PICASAPY_MODERN": _modern_tabla(),
            "PICASAPY_EGYEZIK": _egyezes_tabla(),
            "PICASAPY_ELTERO_LENYOMATOK": _eltero_lenyomat_tabla(),
            "PICASAPY_JELENETEK": _jelenet_tabla(picasapy, ideiglenes, JELENETEK),
            "PICASAPY_ELTERO_JELENETEK": _jelenet_tabla(picasapy, ideiglenes, ELTERO_JELENETEK),
            "PICASAPY_KAPCSOLO": _kapcsolo_tabla(picasapy, ideiglenes),
            "PICASAPY_FORDITASOK": _forditas_tabla(picasapy, ideiglenes),
        }
    finally:
        rejtett_modul.modern_lenyomat = eredeti
        del alkalmazas


def _mert_fajl(tablak: dict[str, str]) -> str:
    return _FEJLEC + "".join(
        f'\npub const {nev}: &str = r###"{tartalom}"###;\n' for nev, tartalom in tablak.items()
    )


@contextlib.contextmanager
def _ideiglenes_mappa():
    """Ideiglenes mappa a munkafa `.tmp/` alatt, saját HOME-mal; a végén eltűnik."""
    szulo = _MUNKAFA / ".tmp"
    uj_szulo = not szulo.exists()
    szulo.mkdir(exist_ok=True)
    try:
        with tempfile.TemporaryDirectory(prefix="pr329-meres-", dir=szulo) as mappa:
            ideiglenes = Path(mappa).resolve()
            for valtozo in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME",
                            "TMPDIR"):
                (ideiglenes / valtozo.lower()).mkdir()
                os.environ[valtozo] = str(ideiglenes / valtozo.lower())
            os.environ["QT_QPA_PLATFORM"] = "offscreen"
            os.environ["QML_DISABLE_DISK_CACHE"] = "1"
            yield ideiglenes
    finally:
        if uj_szulo and not any(szulo.iterdir()):
            szulo.rmdir()


def main() -> int:
    alap = Path.home() / "Documents" / "PicasaPy"
    picasapy = Path(os.environ.get("PICASAPY_ROOT") or alap).resolve()
    print(f"PicasaPy commit: {_commit(picasapy)}")
    with _ideiglenes_mappa() as ideiglenes:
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
