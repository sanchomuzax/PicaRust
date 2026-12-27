"""A #987 forgatás, tükrözés és csillag mércéje a futó PicasaPy-ból.

A PicasaPy főablakán valódi billentyűleütésekkel (Ctrl+R, Ctrl+Shift+R, Ctrl+Shift+H,
Ctrl+Shift+V, F4, Ctrl+8) és a helyi menük tételeivel dolgozunk. Minden eset saját mappát
kap, a kapott `.picasa.ini` bájtjait mentjük (a `backuphash` értéke `X`).

Kimenet: `ini.txt`, soronként `kiindulas|<eset>|<bájtok>` és `eredmeny|<eset>|<bájtok>`
(a `\\r` és `\\n` a sorvéget jelöli, a `-` a hiányzó fájlt); `uzenetek.txt`: a programtól
kapott üzenetek és az engedélyek.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \\
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/forgatas_csillag_987_picasapy.py \\
        --picasapy <PicasaPy> --munka .tmp/picasapy-forgatas-csillag
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
from pathlib import Path

import athelyezes_kep_picasapy as ath

REPO = Path(__file__).resolve().parents[1]
CRLF = "\r\n"
KEPEK = ("a.jpg", "b.jpg", "c.jpg")
VIDEO = "v.mp4"


def ini(*szakaszok: tuple[str, tuple[str, ...]]) -> str:
    """A szakaszok sorai egy `.picasa.ini` tartalmává, CRLF sorvéggel."""
    sorok: list[str] = []
    for nev, kulcsok in szakaszok:
        sorok.append(f"[{nev}]")
        sorok.extend(kulcsok)
    return CRLF.join(sorok) + CRLF


CSAK_CSILLAG_B = ini(("b.jpg", ("star=yes",)))
# eset: (kiinduló ini, kijelölt nevek, lépések)
ESETEK: tuple[tuple[str, str | None, tuple[str, ...], tuple[str, ...]], ...] = (
    ("forgatas_jobbra", None, ("a.jpg", "b.jpg"), ("ctrl+r",)),
    ("forgatas_balra", None, ("a.jpg", "b.jpg"), ("ctrl+shift+r",)),
    ("forgatas_oda_vissza", None, ("a.jpg",), ("ctrl+r", "ctrl+shift+r")),
    (
        "forgatas_meglevore",
        ini(("a.jpg", ("rotate=rotate(3)", "star=yes"))),
        ("a.jpg",),
        ("ctrl+r",),
    ),
    ("tukrozes_vizszintes", None, ("a.jpg", "b.jpg"), ("ctrl+shift+h",)),
    ("tukrozes_fuggoleges", None, ("a.jpg",), ("ctrl+shift+v",)),
    ("tukrozes_mindketto", None, ("a.jpg",), ("ctrl+shift+h", "ctrl+shift+v")),
    ("tukrozes_vissza", None, ("a.jpg",), ("ctrl+shift+h", "ctrl+shift+h")),
    ("csillag_f4_tobbes", CSAK_CSILLAG_B, ("a.jpg", "b.jpg"), ("f4",)),
    ("csillag_ctrl8_tobbes", CSAK_CSILLAG_B, ("a.jpg", "b.jpg"), ("ctrl+8",)),
    ("csillag_f4_egy_le", CSAK_CSILLAG_B, ("b.jpg",), ("f4",)),
    ("csillag_f4_egy_fel", None, ("a.jpg",), ("f4",)),
    ("csillag_menu", CSAK_CSILLAG_B, ("a.jpg", "b.jpg"), ("menu:contextMenuAddToStarredPhotos",)),
    ("csillag_menu_mar_csillagos", CSAK_CSILLAG_B, ("b.jpg",), ("menu:contextMenuAddToStarredPhotos",)),
    ("menu_forgatas_jobbra", None, ("a.jpg", "b.jpg"), ("menu:contextMenuRotateRight",)),
    ("menu_forgatas_balra", None, ("a.jpg",), ("menu:contextMenuRotateLeft",)),
    ("video_es_kep", None, ("a.jpg", VIDEO), ("ctrl+r",)),
    ("video_tukrozes", None, (VIDEO,), ("ctrl+shift+h",)),
    ("video_csillag", None, (VIDEO,), ("f4",)),
    ("nezo_forgatas", None, ("a.jpg",), ("nezo", "ctrl+r")),
    ("nezo_forgatas_balra", None, ("a.jpg",), ("nezo", "ctrl+shift+r")),
    ("nezo_tukrozes", None, ("a.jpg",), ("nezo", "ctrl+shift+h")),
    ("nezo_tukrozes_fuggoleges", None, ("a.jpg",), ("nezo", "ctrl+shift+v")),
    ("nezo_csillag_f4", None, ("a.jpg",), ("nezo", "f4")),
    ("nezo_csillag_ctrl8", None, ("a.jpg",), ("nezo", "ctrl+8")),
    ("nezo_menu_forgatas", None, ("a.jpg",), ("nezo", "nezomenu:viewerMenuRotateRight")),
    ("nezo_menu_csillag", None, ("a.jpg",), ("nezo", "nezomenu:viewerMenuAddToStarredPhotos")),
    ("nincs_kijeloles", None, (), ("ctrl+r", "ctrl+shift+h", "f4")),
)
VEDETT = "zz-vedett"
INI_MAPPA = "zz-ini-mappa"


def _sorosit(bajtok: bytes | None) -> str:
    if bajtok is None:
        return "-"
    szoveg = re.sub(r"backuphash=\d+", "backuphash=X", bajtok.decode("utf-8"))
    return szoveg.replace("\r", "\\r").replace("\n", "\\n")


def _keptar_keszit(gyoker: Path, _picasapy: Path) -> None:
    from PIL import Image

    for mappa, kezdet, _, _ in ESETEK + ((VEDETT, None, (), ()), (INI_MAPPA, None, (), ())):
        hely = gyoker / mappa
        hely.mkdir(parents=True, exist_ok=True)
        for nev in KEPEK:
            Image.new("RGB", (320, 240), (70, 110, 160)).save(hely / nev, quality=92)
        # a videó csak a videót is tartalmazó esetekben kell
        if mappa.startswith("video"):
            subprocess.run(
                ["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                 "color=c=blue:s=160x120:d=1:r=10", "-pix_fmt", "yuv420p", str(hely / VIDEO)],
                check=True,
            )
        if kezdet is not None:
            (hely / ".picasa.ini").write_bytes(kezdet.encode("utf-8"))


class Futtato:
    def __init__(self, picasapy: Path, munka: Path) -> None:
        ath.racs.keptar_keszit = _keptar_keszit
        self.qt_app, self.state, self.ablak, self.keptar = ath._indit(picasapy, munka)
        self.vezerlo = self.state.controller
        self.uzenetek: list[str] = []
        self.zarj_modalt()

    def var(self, db: int = 15) -> None:
        ath._var(self.qt_app, db)

    def keres(self, nev: str):
        from PySide6.QtCore import QObject

        return self.ablak.findChild(QObject, nev)

    def elemek(self, elem=None):
        elem = self.ablak.contentItem() if elem is None else elem
        yield elem
        for gyerek in elem.childItems():
            yield from self.elemek(gyerek)

    def zarj_modalt(self) -> None:
        from PySide6.QtCore import QObject

        self.var(10)
        for o in self.ablak.findChildren(QObject):
            if o.property("modal") is True and o.property("visible") is True:
                o.setProperty("visible", False)
        self.var(5)

    def fokusz(self) -> None:
        self.ablak.requestActivate()
        next(e for e in self.elemek() if e.objectName() == "photoGrid").forceActiveFocus()
        self.var(3)

    def sorok(self, mappa: str) -> dict[str, int]:
        self.vezerlo.selectFolder(str(self.keptar / mappa))
        self.var(10)
        return {
            foto.name: i
            for i, foto in enumerate(self.vezerlo._photos.photos)
            if Path(foto.folder_path).name == mappa
        }

    def kijelol(self, rows: list[int]) -> None:
        self.ablak.setProperty("selectedIndexes", rows)
        self.ablak.setProperty("selectedIndex", rows[0] if rows else -1)
        self.var(3)

    def bevar(self) -> None:
        self.var(25)
        self.vezerlo.waitForBackgroundWorkers(20.0)
        self.var(10)

    def uzenet(self) -> str | None:
        ablak = self.keres("operationInfoDialog")
        if ablak is None or not ablak.property("visible"):
            return None
        szoveg = self.keres("operationInfoText").property("text")
        ablak.setProperty("visible", False)
        self.var(5)
        return szoveg

    def lep(self, eset: str, lepes: str) -> None:
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest

        if lepes == "nezo":
            self.fokusz()
            QTest.keyClick(self.ablak, Qt.Key.Key_Return)
            self.var(50)
            if self.ablak.property("viewerOpen") is not True:
                raise RuntimeError(f"a néző nem nyílt meg: {eset}")
            return
        if lepes.startswith("menu:") or lepes.startswith("nezomenu:"):
            self.menu(lepes)
            return
        billentyuk = {
            "r": Qt.Key.Key_R, "h": Qt.Key.Key_H, "v": Qt.Key.Key_V,
            "f4": Qt.Key.Key_F4, "8": Qt.Key.Key_8,
        }
        *modok, nev = lepes.split("+")
        maszk = Qt.KeyboardModifier.NoModifier
        for mod in modok:
            maszk |= {"ctrl": Qt.KeyboardModifier.ControlModifier,
                      "shift": Qt.KeyboardModifier.ShiftModifier}[mod]
        self.ablak.requestActivate()
        self.var(3)
        QTest.keyClick(self.ablak, billentyuk[nev], maszk)
        self.bevar()
        uzenet = self.uzenet()
        if uzenet:
            self.uzenetek.append(f"uzenet|{eset}|{lepes}|{uzenet}")
            if not self.ablak.property("viewerOpen"):
                self.fokusz()

    def menu(self, lepes: str) -> None:
        tipus, nev = lepes.split(":", 1)
        if tipus == "nezomenu":
            from PySide6.QtCore import QMetaObject

            toltes = self.keres("viewerContextMenuLoader")
            QMetaObject.invokeMethod(toltes, "ensure")
            self.var(10)
        menu = self.keres("viewerContextMenu" if tipus == "nezomenu" else "photoContextMenu")
        from PySide6.QtCore import QObject

        tetel = menu.findChild(QObject, nev)
        if tetel is None or not tetel.property("enabled"):
            raise RuntimeError(f"a menütétel hiányzik vagy tiltott: {nev}")
        tetel.triggered.emit()
        self.bevar()

    def eset(self, nev: str, kezdet: str | None, kijelolt: tuple[str, ...], lepesek) -> str:
        sorok = self.sorok(nev)
        self.fokusz()
        self.kijelol([sorok[k] for k in kijelolt])
        for lepes in lepesek:
            self.lep(nev, lepes)
        if self.ablak.property("viewerOpen"):
            from PySide6.QtCore import Qt
            from PySide6.QtTest import QTest

            QTest.keyClick(self.ablak, Qt.Key.Key_Escape)
            self.var(20)
        hely = self.keptar / nev / ".picasa.ini"
        return _sorosit(hely.read_bytes() if hely.exists() else None)

    def engedelyek(self) -> None:
        """A menütételek engedélye: kijelölés nélkül és videón is aktívak-e."""
        from PySide6.QtCore import QObject

        sorok = self.sorok("video_es_kep")
        self.kijelol([sorok[VIDEO]])
        menu = self.keres("photoContextMenu")
        for nev in ("contextMenuRotateRight", "contextMenuRotateLeft", "contextMenuAddToStarredPhotos"):
            tetel = menu.findChild(QObject, nev)
            self.uzenetek.append(f"engedely|video_kijelolve|{nev}|{bool(tetel.property('enabled'))}")

    def vedett(self) -> None:
        """Írásvédett mappa: mit mond a program egy és két képnél."""
        sorok = self.sorok(VEDETT)
        hely = self.keptar / VEDETT
        os.chmod(hely, 0o555)
        try:
            for nevek in (("a.jpg",), KEPEK[:2]):
                for lepes in ("ctrl+r", "ctrl+shift+h", "f4"):
                    sav, szoveg = self.keres("errorBanner"), self.keres("errorBannerText")
                    sav.setProperty("visible", False)
                    szoveg.setProperty("text", "")
                    self.fokusz()
                    self.kijelol([sorok[n] for n in nevek])
                    self.lep(VEDETT, lepes)
                    latszik = bool(sav.property("visible")) and bool(szoveg.property("text"))
                    self.uzenetek.append(f"vedett|{len(nevek)}_kep|{lepes}|hibasav={latszik}")
                    if latszik:
                        hiba = str(szoveg.property("text"))
                        hiba = hiba.replace(str(hely), "<MAPPA>")
                        hiba = re.sub("[.]picasapy-atomic-[^']+[.]tmp", "<TEMP>", hiba)
                        self.uzenetek.append(
                            f"hibasav_szoveg|{len(nevek)}_kep|{lepes}|{hiba}"
                        )
        finally:
            os.chmod(hely, 0o755)

    def ini_mappa_hiba(self) -> None:
        """Egy F4 hibája, amikor az ini célútja mappa."""
        sorok = self.sorok(INI_MAPPA)
        hely = self.keptar / INI_MAPPA
        (hely / ".picasa.ini").mkdir()
        sav, szoveg = self.keres("errorBanner"), self.keres("errorBannerText")
        sav.setProperty("visible", False)
        szoveg.setProperty("text", "")
        self.fokusz()
        self.kijelol([sorok["a.jpg"]])
        self.lep(INI_MAPPA, "f4")
        latszik = bool(sav.property("visible")) and bool(szoveg.property("text"))
        self.uzenetek.append(f"hiba_ini_mappa|{latszik}")
        if latszik:
            hiba = str(szoveg.property("text")).replace(str(hely), "<MAPPA>")
            self.uzenetek.append(f"hibasav_szoveg|1_kep_ini_mappa|f4|{hiba}")


def meres(picasapy: Path, kimenet: Path, munka: Path) -> None:
    futtato = Futtato(picasapy, munka)
    sorok = []
    for nev, kezdet, kijelolt, lepesek in ESETEK:
        print(f"eset: {nev}", flush=True)
        sorok.append(f"kiindulas|{nev}|{_sorosit(None if kezdet is None else kezdet.encode())}")
        sorok.append(f"eredmeny|{nev}|{futtato.eset(nev, kezdet, kijelolt, lepesek)}")
    futtato.engedelyek()
    futtato.vedett()
    futtato.ini_mappa_hiba()
    kimenet.mkdir(parents=True, exist_ok=True)
    (kimenet / "ini.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    (kimenet / "uzenetek.txt").write_text("\n".join(futtato.uzenetek) + "\n", encoding="utf-8")
    futtato.ablak.setProperty("visible", False)
    futtato.var(5)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument(
        "--kimenet", type=Path, default=REPO / "referencia" / "picasapy-forgatas-csillag"
    )
    args = parser.parse_args()
    meres(args.picasapy.expanduser().resolve(), args.kimenet.resolve(), args.munka.resolve())


if __name__ == "__main__":
    main()
