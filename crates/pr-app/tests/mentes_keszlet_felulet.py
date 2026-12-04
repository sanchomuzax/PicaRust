"""A mentés-készlet mérőjének (#310) felületi segédei: környezet, vezérlő-alosztály, ablak.

A `mentes_keszlet_meres.py` importálja; önmagában nem fut.
"""

from __future__ import annotations

import time
from pathlib import Path

_IDOKORLAT_MP = 20.0
_HIBAKULCSOK = {
    "Give the backup set a name.": "nincs_nev",
    "Choose where to save the backup.": "nincs_cel",
    "A backup set with this name already exists.": "nev_foglalt",
}


def kodol(szoveg: str) -> str:
    """Táblamező: a nem nyomtatható, a határoló és a széleken álló szóköz `{uXXXX}` alakban."""
    utolso = len(szoveg) - 1
    reszek = []
    for hely, jel in enumerate(szoveg):
        marad = jel.isprintable() and jel not in '|;~{}"'
        if jel == " ":
            marad = 0 < hely < utolso
        reszek.append(jel if marad else f"{{u{ord(jel):04x}}}")
    return "".join(reszek)


def osszefuz(sorok: list[str]) -> str:
    return "".join(sor + "\n" for sor in sorok)


def jelzo(ertek) -> str:
    return "1" if ertek else "0"


def listava(ertek) -> list:
    """A QML tömbtulajdonsága Python-listaként."""
    return ertek.toVariant() if hasattr(ertek, "toVariant") else list(ertek)


class Kornyezet:
    """A mérés közös alapja: Qt-alkalmazás, ideiglenes mappák, vezérlő-alosztály."""

    def __init__(self, picasapy: Path, gyoker: Path):
        from PySide6.QtGui import QGuiApplication

        import picasapy.app.application as alkalmazas
        from picasapy.app import backup_controller

        if not Path(backup_controller.__file__).resolve().is_relative_to(picasapy):
            raise RuntimeError(f"Nem a mért PicasaPy töltődött be: {backup_controller.__file__}")
        alkalmazas.allitsd_be_a_stilust()
        self.app = QGuiApplication.instance() or QGuiApplication([])
        alkalmazas._install_ui_font(self.app)
        self.alkalmazas = alkalmazas
        self.modul = backup_controller
        self.picasapy = picasapy
        self.gyoker = gyoker
        self.kepek = gyoker / "Kepek"
        self.kepek.mkdir()
        self.figyelt = gyoker / "figyelt"
        self.figyelt.mkdir()
        self.sorszam = 0
        self.kepek_utja = str(self.kepek)
        backup_controller._kepek_mappaja = lambda: self.kepek_utja
        self.vezerlo_osztaly = rogzito_osztaly()

    def csere(self, szoveg: str) -> str:
        """`@K` és `@T` → valódi út."""
        return szoveg.replace("@K", str(self.kepek)).replace("@T", str(self.gyoker))

    def vissza(self, szoveg: str) -> str:
        return szoveg.replace(str(self.kepek), "@K").replace(str(self.gyoker), "@T")

    def mezo(self, szoveg: str) -> str:
        return kodol(self.vissza(szoveg))

    def varj(self, feltetel, mire: str) -> None:
        hatar = time.monotonic() + _IDOKORLAT_MP
        while time.monotonic() < hatar:
            self.app.processEvents()
            if feltetel():
                return
            time.sleep(0.005)
        raise RuntimeError(f"Időtúllépés: {mire}")

    def pihen(self) -> None:
        for _ in range(5):
            self.app.processEvents()

    def vezerlo(self, figyelt: Path | None = None):
        """Új, üres adatbázisú és beállítástárú vezérlő."""
        self.sorszam += 1
        mappa = self.gyoker / f"eset{self.sorszam}"
        mappa.mkdir()
        return self.vezerlo_osztaly(
            mappa / "index.db", (str(figyelt or self.figyelt),), mappa / "b.ini"
        )

    def keszleteket_ir(self, vezerlo, keszletek) -> None:
        from picasapy.index import open_index
        from picasapy.index.backup_sets import keszlet_letrehozasa, keszlet_modositasa

        with open_index(vezerlo._db_path) as kapcsolat:
            for nev, tipus, cel, szuro in keszletek:
                uj = keszlet_letrehozasa(kapcsolat, nev, self.csere(cel), szuro, tipus=tipus)
                if uj.nev != nev:
                    # a létrehozás levágja a név széleit, az átnevezés nem
                    keszlet_modositasa(kapcsolat, uj.id, nev=nev)
            kapcsolat.commit()

    def keszlet_mezok(self, vezerlo) -> str:
        return ";".join(
            f"{k['id']}~{self.mezo(k['nev'])}~{k['tipus']}~{self.mezo(k['cel'])}~{k['szuro']}"
            for k in vezerlo.keszletek()
        )


def rogzito_osztaly():
    from PySide6.QtCore import QSettings, Slot

    from picasapy.app.backup_controller import BackupController

    class Rogzito(BackupController):
        def __init__(self, adatbazis, gyokerek, ini):
            super().__init__(adatbazis, gyokerek)
            self.ini = ini
            self.tervek: list[tuple[int, str]] = []
            self.visszaallitasok: list[tuple[str, str]] = []
            self.hibak: list[str] = []
            self.eredmenyek: list[tuple[int, int]] = []
            self.hibatJelez.connect(self.hibak.append)
            self.visszaallitasKesz.connect(lambda a, b: self.eredmenyek.append((a, b)))

        def _get_settings(self):
            return QSettings(str(self.ini), QSettings.Format.IniFormat)

        @Slot(int, "QVariantList", str, result=int)
        def tervezdHattereben(self, keszlet_id, _mappak, media):  # noqa: N802
            self.tervek.append((int(keszlet_id), str(media)))
            return 1

        @Slot(str, str)
        def visszaallitastFuttat(self, forras, cel):  # noqa: N802
            self.visszaallitasok.append((str(forras), str(cel)))

    return Rogzito


class Ablak:
    """A valódi `BackupHost.qml` egy saját ablakban, saját vezérlővel."""

    def __init__(self, k: Kornyezet, vezerlo):
        from PySide6.QtCore import QUrl
        from PySide6.QtQml import QQmlComponent, QQmlEngine
        from PySide6.QtQuick import QQuickWindow
        from PySide6.QtTest import QTest

        self.k = k
        self.vezerlo = vezerlo
        self.figyelmeztetesek: list[str] = []
        self.motor = QQmlEngine()
        self.motor.warnings.connect(
            lambda lista: self.figyelmeztetesek.extend(hiba.toString() for hiba in lista)
        )
        self.motor.addImportPath(str(k.alkalmazas._APP_DIR / "qml"))
        self.motor.rootContext().setContextProperty("backupController", vezerlo)
        self.komponens = QQmlComponent(self.motor)
        self.komponens.setData(
            b"import QtQuick\nimport QtQuick.Controls\nimport PicasaPy 1.0\n"
            b"Window { visible: true; width: 1024; height: 700\n"
            b"    BackupHost { objectName: \"backupHost\"; width: parent.width;"
            b" anchors.bottom: parent.bottom } }\n",
            QUrl(),
        )
        self.ablak = self.komponens.create()
        if self.ablak is None:
            raise RuntimeError(f"A mérőablak nem jött létre: {self.komponens.errors()}")
        if not isinstance(self.ablak, QQuickWindow) or not QTest.qWaitForWindowExposed(self.ablak):
            raise RuntimeError("A mérőablak nem jelent meg")
        self.host = self.elem("backupHost")
        self.allits("nyitva", True)

    def lezar(self) -> None:
        if not self.vezerlo.waitForBackgroundWorkers(30.0):
            raise RuntimeError("A háttérmunka nem állt le")
        self.k.pihen()
        self.ablak.close()
        self.ablak.deleteLater()
        self.k.pihen()
        sajat = [
            szoveg for szoveg in self.figyelmeztetesek
            if "BackupHost" in szoveg or "PublishPanel" in szoveg or "ConfirmDialog" in szoveg
        ]
        if sajat:
            raise RuntimeError(f"QML-hiba a mért felületen: {sajat}")

    def _bejar(self):
        from PySide6.QtCore import QObject
        from PySide6.QtQuick import QQuickItem
        from shiboken6 import getCppPointer

        sor = [self.ablak, self.ablak.contentItem()]
        lattak = set()
        while sor:
            elem = sor.pop(0)
            if not isinstance(elem, QObject):
                continue
            kulcs = getCppPointer(elem)[0]
            if kulcs in lattak:
                continue
            lattak.add(kulcs)
            yield elem
            sor.extend(elem.children())
            if isinstance(elem, QQuickItem):
                sor.extend(elem.childItems())

    def elem(self, nev: str):
        for talalat in self._bejar():
            if talalat.objectName() == nev:
                return talalat
        raise RuntimeError(f"Hiányzik a vezérlőelem: {nev}")

    def ertek(self, nev: str, tulajdonsag: str):
        return self.elem(nev).property(tulajdonsag)

    def lathato(self, nev: str) -> str:
        return jelzo(self.ertek(nev, "visible"))

    def engedelyezett(self, nev: str) -> str:
        return jelzo(self.ertek(nev, "enabled"))

    def nyitva(self, nev: str) -> None:
        parbeszed = self.elem(nev)
        self.k.varj(lambda: parbeszed.property("opened"), f"{nev} megnyílása")
        self.k.pihen()

    def zarva(self, nev: str) -> None:
        parbeszed = self.elem(nev)
        self.k.varj(lambda: not parbeszed.property("visible"), f"{nev} bezárása")
        self.k.pihen()

    def kattints(self, nev: str) -> None:
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtTest import QTest

        elem = self.elem(nev)
        self.k.varj(lambda: elem.width() > 0 and elem.height() > 0, nev)
        pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2)).toPoint()
        if not (0 <= pont.x() < self.ablak.width() and 0 <= pont.y() < self.ablak.height()):
            raise RuntimeError(f"A kattintás az ablakon kívülre esne: {nev} {pont}")
        QTest.mouseClick(
            self.ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont
        )
        self.k.pihen()

    def hivd(self, nev: str, *ertekek) -> None:
        from PySide6.QtCore import Q_ARG, QMetaObject, Qt

        if not QMetaObject.invokeMethod(
            self.host, nev, Qt.ConnectionType.DirectConnection,
            *(Q_ARG("QVariant", ertek) for ertek in ertekek),
        ):
            raise RuntimeError(f"A hívás nem sikerült: {nev}")
        self.k.pihen()

    def allits(self, tulajdonsag: str, ertek) -> None:
        if not self.host.setProperty(tulajdonsag, ertek):
            raise RuntimeError(f"A tulajdonság nem állítható: {tulajdonsag}")
        self.k.pihen()

    def valaszd(self, sorszam: int) -> None:
        self.allits("kivalasztott", sorszam)
        if not self.vezerlo.waitForBackgroundWorkers(30.0):
            raise RuntimeError("A háttérmunka nem állt le")
        self.k.pihen()

    def frissits(self) -> None:
        self.hivd("frissitsd")

    # -- az Új/Módosítás űrlap ------------------------------------------

    def urlapot_nyit(self, gomb: str) -> None:
        self.kattints(gomb)
        self.nyitva("backupSetDialog")

    def szurot_valaszt(self, sorszam: int) -> None:
        from PySide6.QtCore import Q_ARG, QMetaObject, Qt

        lenyilo = self.elem("backupSetFilter")
        lenyilo.setProperty("currentIndex", sorszam)
        if not QMetaObject.invokeMethod(
            lenyilo, "activated", Qt.ConnectionType.DirectConnection, Q_ARG(int, sorszam)
        ):
            raise RuntimeError("A szűrő-választás nem sikerült")
        self.k.pihen()

    def mentsd(self) -> str:
        """Valódi kattintás a mentés gombra: `ok`, `tiltott` vagy `hiba:kulcs`."""
        engedelyezett = self.ertek("backupFormSave", "enabled")
        elotte = self.k.keszlet_mezok(self.vezerlo)
        self.kattints("backupFormSave")
        if not engedelyezett:
            if not self.host.property("szerkesztes") or self.k.keszlet_mezok(self.vezerlo) != elotte:
                raise RuntimeError("A tiltott gomb mégis mentett")
            return "tiltott"
        if not self.host.property("szerkesztes"):
            self.zarva("backupSetDialog")
            return "ok"
        if self.k.keszlet_mezok(self.vezerlo) != elotte:
            raise RuntimeError("Elutasított mentés mégis írt")
        return f"hiba:{_HIBAKULCSOK[self.host.property('urlapHiba')]}"

    def urlap_allapot(self) -> str:
        cd = self.elem("backupTypeCdDvd")
        lemez = self.elem("backupTypeDisk")
        if cd.property("checked") == lemez.property("checked"):
            raise RuntimeError("A két típus-rádió nem zárja ki egymást")
        szuro = self.elem("backupSetFilter")
        felirat = listava(self.host.property("szuroFeliratok"))[szuro.property("currentIndex")]
        if szuro.property("displayText") != felirat:
            raise RuntimeError(f"A lenyíló mást mutat: {szuro.property('displayText')} / {felirat}")
        return "|".join((
            self.ertek("backupSetDialog", "title"),
            self.ertek("backupFormSave", "text"),
            self.k.mezo(self.ertek("backupSetName", "text")),
            "cddvd" if cd.property("checked") else "lemez",
            jelzo(cd.property("enabled")),
            jelzo(lemez.property("enabled")),
            self.k.mezo(self.ertek("backupSetTarget", "text")),
            jelzo(self.ertek("backupSetTarget", "enabled")),
            jelzo(self.ertek("backupChooseTarget", "enabled")),
            str(szuro.property("currentIndex")),
            jelzo(self.ertek("backupFormSave", "enabled")),
        ))

    def lepj(self, lepes: str) -> None:
        fajta, _, adat = lepes.partition("=")
        if fajta == "uj":
            self.urlapot_nyit("publishNewBackupSet")
        elif fajta == "szerkeszt":
            self.urlapot_nyit("publishEditBackupSet")
        elif fajta == "nev":
            self.allits("urlapNev", self.k.csere(adat))
        elif fajta == "cel":
            if not self.ertek("backupSetTarget", "enabled"):
                raise RuntimeError("A tiltott célmezőbe nem lehet írni")
            self.allits("urlapCel", self.k.csere(adat))
        elif fajta == "tipus":
            self.kattints("backupTypeCdDvd" if adat == "cddvd" else "backupTypeDisk")
        elif fajta == "szuro":
            self.szurot_valaszt(int(adat))
        else:
            raise RuntimeError(f"Ismeretlen lépés: {lepes}")
