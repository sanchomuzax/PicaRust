"""A „Megnyitás ezzel” mérőjének (#332) felületi segédei: a PicasaPy valódi QML-je egy ablakban.

A `megnyitas_ezzel_meres.py` importálja; önmagában nem fut.
"""

from __future__ import annotations

import time
from pathlib import Path

_IDOKORLAT_MP = 20.0


class Felulet:
    """Az `OpenWithDialog.qml` és a `PhotoContextMenu.qml` egy saját ablakban."""

    def __init__(self, picasapy: Path, vezerlo, forditas: Path | None = None):
        from PySide6.QtCore import QTranslator, QUrl
        from PySide6.QtGui import QGuiApplication
        from PySide6.QtQml import QQmlComponent, QQmlEngine
        from PySide6.QtQuick import QQuickWindow
        from PySide6.QtTest import QTest

        import picasapy.app.application as alkalmazas

        if not Path(alkalmazas.__file__).resolve().is_relative_to(picasapy):
            raise RuntimeError(f"Nem a mért PicasaPy töltődött be: {alkalmazas.__file__}")
        self.app = QGuiApplication.instance()
        self.vezerlo = vezerlo
        self.fordito = None
        if forditas is not None:
            self.fordito = QTranslator()
            if not self.fordito.load(str(forditas)):
                raise RuntimeError(f"A fordítás nem tölthető be: {forditas}")
            self.app.installTranslator(self.fordito)
        self.figyelmeztetesek: list[str] = []
        self.motor = QQmlEngine()
        self.motor.warnings.connect(
            lambda lista: self.figyelmeztetesek.extend(hiba.toString() for hiba in lista)
        )
        self.motor.addImportPath(str(alkalmazas._APP_DIR / "qml"))
        self.motor.rootContext().setContextProperty("fileOpsController", vezerlo)
        self.komponens = QQmlComponent(self.motor)
        # az `onAccepted` a `MainWindowCommands.qml` bekötése (a mérő a forrásban ellenőrzi)
        self.komponens.setData(
            b"import QtQuick\nimport QtQuick.Controls\nimport PicasaPy 1.0\n"
            b"Window { visible: true; width: 1024; height: 700\n"
            b"    OpenWithDialog { objectName: \"openWithDialog\"\n"
            b"        onAccepted: fileOpsController.openWithApp(photoPath, selectedAppId) }\n"
            b"    PhotoContextMenu { }\n"
            b"}\n",
            QUrl(),
        )
        self.ablak = self.komponens.create()
        if self.ablak is None:
            raise RuntimeError(f"A mérőablak nem jött létre: {self.komponens.errors()}")
        if not isinstance(self.ablak, QQuickWindow) or not QTest.qWaitForWindowExposed(self.ablak):
            raise RuntimeError("A mérőablak nem jelent meg")

    def lezar(self) -> None:
        self.pihen()
        self.ablak.close()
        self.ablak.deleteLater()
        self.pihen()
        if self.fordito is not None:
            self.app.removeTranslator(self.fordito)
        sajat = [
            szoveg for szoveg in self.figyelmeztetesek
            if "OpenWithDialog" in szoveg or "PhotoContextMenu" in szoveg
        ]
        if sajat:
            raise RuntimeError(f"QML-hiba a mért felületen: {sajat}")

    # -- közös ----------------------------------------------------------

    def pihen(self) -> None:
        for _ in range(8):
            self.app.processEvents()

    def varj(self, feltetel, mire: str) -> None:
        hatar = time.monotonic() + _IDOKORLAT_MP
        while time.monotonic() < hatar:
            self.app.processEvents()
            if feltetel():
                return
            time.sleep(0.005)
        raise RuntimeError(f"Időtúllépés: {mire}")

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

    def kattints(self, elem) -> None:
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtTest import QTest

        self.varj(lambda: elem.width() > 0 and elem.height() > 0, elem.objectName())
        # a saját ablakra kattintunk: az `elem.window()` átmeneti burkolója a gyűjtéskor
        # magát az ablakot törölné
        ablak = self.ablak
        pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2)).toPoint()
        if not (0 <= pont.x() < ablak.width() and 0 <= pont.y() < ablak.height()):
            raise RuntimeError(f"A kattintás az ablakon kívülre esne: {elem.objectName()} {pont}")
        QTest.mouseClick(ablak, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, pont)
        self.pihen()

    # -- a választó -----------------------------------------------------

    def nyisd_meg(self, ut: str) -> None:
        from PySide6.QtCore import Q_ARG, QMetaObject, Qt

        parbeszed = self.elem("openWithDialog")
        if not QMetaObject.invokeMethod(
            parbeszed, "openFor", Qt.ConnectionType.DirectConnection, Q_ARG("QVariant", ut)
        ):
            raise RuntimeError("A választó nem nyitható meg")
        self.varj(lambda: parbeszed.property("opened"), "a választó megnyílása")
        self.pihen()

    def zarva(self) -> None:
        parbeszed = self.elem("openWithDialog")
        self.varj(lambda: not parbeszed.property("visible"), "a választó bezárása")
        self.pihen()

    def sorok(self) -> list:
        """A látható listasorok felülről lefelé."""
        lista = self.elem("openWithAppList")
        sorok = [
            elem for elem in lista.property("contentItem").childItems()
            if elem.objectName() == "openWithAppItem" and elem.property("visible") is True
        ]
        return sorted(sorok, key=lambda elem: elem.y())

    def allapot(self) -> tuple[int, bool, bool, bool, list[str]]:
        """Kijelölt sor, élő Open gomb, üres-felirat, lista, a látható sorok nevei."""
        lista_latszik = bool(self.elem("openWithAppList").property("visible"))
        return (
            int(self.elem("openWithDialog").property("selectedIndex")),
            bool(self.elem("openWithOpenButton").property("enabled")),
            bool(self.elem("openWithEmptyLabel").property("visible")),
            lista_latszik,
            [str(s.property("text")) for s in self.sorok()] if lista_latszik else [],
        )

    def kijelolt(self) -> int:
        return int(self.elem("openWithDialog").property("selectedIndex"))

    def valaszd(self, sorszam: int) -> None:
        self.varj(lambda: len(self.sorok()) > sorszam, f"{sorszam}. listasor")
        self.kattints(self.sorok()[sorszam])

    def gomb(self, nev: str) -> None:
        self.kattints(self.elem(nev))
        self.zarva()

    def feliratok(self) -> dict[str, str]:
        return {
            "valaszto_cim": str(self.elem("openWithDialog").property("title")),
            "megnyitas": str(self.elem("openWithOpenLabel").property("text")),
            "megse": str(self.elem("openWithCancelLabel").property("text")),
            "ures_lista": str(self.elem("openWithEmptyLabel").property("text")),
        }

    # -- a helyi menü „Társítás” része ------------------------------------

    def menu(self, alkalmazasok: list, nativ: bool) -> tuple[list[str], list[str]]:
        """A menü `Társítás` tételei és (almenü esetén) az almenü látható sorai."""
        from PySide6.QtCore import QMetaObject, Qt

        menu = self.elem("photoContextMenu")
        menu.setProperty("openWithApps", alkalmazasok)
        menu.setProperty("nativeOpenWith", nativ)
        self.pihen()
        QMetaObject.invokeMethod(menu, "open", Qt.ConnectionType.DirectConnection)
        self.varj(lambda: menu.property("opened"), "a helyi menü megnyílása")
        self.pihen()
        tetelek = []
        for nev in ("contextMenuOpenWith", "contextMenuOpenWithNative"):
            tetel = self.elem(nev)
            if tetel.property("visible"):
                felirat = tetel.property("text") or tetel.property("subMenu").property("title")
                tetelek.append(f"{nev}:{felirat}")
        sorok = []
        if not nativ:
            almenu = self.elem("contextMenuOpenWithMenu")
            QMetaObject.invokeMethod(almenu, "open", Qt.ConnectionType.DirectConnection)
            self.varj(lambda: almenu.property("opened"), "az almenü megnyílása")
            self.pihen()
            sorok = self._menu_sorai(almenu)
            QMetaObject.invokeMethod(almenu, "close", Qt.ConnectionType.DirectConnection)
        QMetaObject.invokeMethod(menu, "close", Qt.ConnectionType.DirectConnection)
        self.varj(lambda: not menu.property("visible"), "a helyi menü bezárása")
        return tetelek, sorok

    def _menu_sorai(self, almenu) -> list[str]:
        from PySide6.QtCore import Q_RETURN_ARG, QMetaObject, Qt
        from PySide6.QtQuick import QQuickItem

        sorok = []
        for hely in range(int(almenu.property("count"))):
            from PySide6.QtCore import Q_ARG

            tetel = QMetaObject.invokeMethod(
                almenu, "itemAt", Qt.ConnectionType.DirectConnection,
                Q_RETURN_ARG(QQuickItem), Q_ARG(int, hely),
            )
            if tetel is None or not tetel.property("visible"):
                continue
            felirat = tetel.property("text")
            if felirat is None:
                sorok.append("elvalaszto")
            else:
                sorok.append(f"{tetel.objectName()}:{felirat}")
        return sorok
