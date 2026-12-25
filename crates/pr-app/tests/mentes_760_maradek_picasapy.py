"""A #760 maradékának mérése a futó PicasaPy főablakán, valódi egéreseménnyel.

A mért esetek (1000x680-as, magyar felületű ablakban):

* ``kivul``: „Mentés másként…" a figyelt körön kívüli mappába, majd kattintás az értesítőre,
  görgetett rácsból is;
* ``almappa``: ugyanez a figyelt mappa alatti, még nem látott almappába;
* ``csillag`` és ``kereses``: csillagszűrő, illetve keresés mellett „Másolat mentése".

Ezen felül a mentett JPEG színmintavétele és ``originfast`` kulcsa, valamint a mentés
haladásjelző paneljének képe és helye (a mentés művi lassításával).

A kimeneti (referencia-) mappába ``meres.txt`` és ``haladas_panel.png`` kerül, a
munkamappába esetenként egy teljes ablakkép.
"""

from __future__ import annotations

import argparse
import os
import shutil
import sys
import threading
import time
from pathlib import Path

SZELES, MAGAS = 1000, 680


def kepek_keszit(mappa: Path, elotag: str, db: int) -> None:
    from PIL import Image, ImageDraw

    mappa.mkdir(parents=True, exist_ok=True)
    for sorszam in range(db):
        szin = (40 + sorszam * 30, 90 + sorszam * 17, 160 - sorszam * 20)
        kep = Image.new("RGB", (320, 240), szin)
        rajz = ImageDraw.Draw(kep)
        rajz.ellipse((60 + sorszam * 8, 40, 180 + sorszam * 8, 160), fill=(220, 40, 40))
        rajz.rectangle((200, 130, 280, 210), fill=(30, 200, 60))
        ut = mappa / f"{elotag}-{sorszam}.jpg"
        kep.save(ut, "JPEG", quality=92)
        ido = 1_700_000_000 + sorszam * 60
        os.utime(ut, (ido, ido))


def kornyezet(munka: Path) -> None:
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QUICK_BACKEND"] = "software"
    os.environ["QML_DISABLE_DISK_CACHE"] = "1"
    os.environ["QT_QPA_PLATFORMTHEME"] = ""
    os.environ["TZ"] = "UTC"
    if hasattr(time, "tzset"):
        time.tzset()
    for kulcs, al in (
        ("HOME", "home"),
        ("XDG_DATA_HOME", "xdg_data"),
        ("XDG_CACHE_HOME", "xdg_cache"),
        ("XDG_CONFIG_HOME", "xdg_config"),
    ):
        os.environ[kulcs] = str(munka / al)
        (munka / al).mkdir(parents=True, exist_ok=True)


class Program:
    """A valódi PicasaPy főablak, a program indulási lépéseivel."""

    def __init__(self, gyoker: Path, munka: Path, keptar: Path) -> None:
        sys.path.insert(0, str(gyoker / "src"))
        (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
        (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(
            f"{keptar}\n", encoding="utf-8"
        )
        from picasapy.app import application as app_mod
        from picasapy.app.application_services import _indulasi_idovonal
        from picasapy.app.application_startup_state import _startup_step_read_arguments
        from picasapy.app.quick_view import parse_launch_arguments
        from picasapy.index import open_index
        from picasapy.index.sync import sync_tree
        from PySide6.QtCore import QSettings, Qt
        from PySide6.QtGui import QGuiApplication

        if not Path(app_mod.__file__).resolve().is_relative_to(gyoker):
            raise RuntimeError(f"Nem a mért PicasaPy töltődött be: {app_mod.__file__}")
        QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
        app_mod.allitsd_be_a_stilust()
        self.qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy"])
        self.qt_app.setApplicationName("PicasaPy")
        self.qt_app.setOrganizationName("PicasaPy")
        app_mod._install_ui_font(self.qt_app)
        if app_mod._install_translator(self.qt_app, "hu") is None:
            raise RuntimeError("a magyar fordítás nem tölthető be")
        beallitas = QSettings("PicasaPy", "PicasaPy")
        beallitas.setValue("general/language", "hu")
        beallitas.setValue("general/language_asked", True)
        beallitas.setValue("view/paneSort", "name")
        beallitas.setValue("view/folderTreeView", False)
        beallitas.setValue("view/thumbCaption", "none")
        beallitas.sync()

        argv = ["picasapy", str(keptar)]
        elso = _startup_step_read_arguments(argv, None)
        idovonal, argv = _indulasi_idovonal(elso.argv)
        allapot = app_mod._startup_step_prepare_state(
            elso, argv, idovonal, parse_launch_arguments(argv), argv
        )
        allapot.app = self.qt_app
        allapot.early_error_log = munka / "early.log"
        app_mod._startup_step_prepare_storage(
            allapot, bootstrap_storage=lambda: app_mod._bootstrap_storage()
        )
        allapot.startup_status.finish()
        allapot.roots = (str(keptar),)
        app_mod._startup_step_prepare_index_and_main_controller(allapot)
        app_mod._startup_step_create_edit_and_file_controllers(allapot)
        app_mod._startup_step_create_library_controllers(allapot)
        app_mod._startup_step_create_qml_engine(allapot)
        app_mod._startup_step_register_qml_context(allapot)
        if app_mod._startup_step_load_qml(allapot) is not None:
            raise RuntimeError("a Main.qml betöltése sikertelen")
        self.allapot = allapot
        self.vezerlo = allapot.controller
        self.ablak = allapot.engine.rootObjects()[0]
        self.ablak.resize(SZELES, MAGAS)
        self.ablak.show()
        with open_index(allapot.data_dir / "index.db") as kapcsolat:
            sync_tree(kapcsolat, keptar)
        kesz = [False]
        self.vezerlo.syncFinished.connect(lambda: kesz.__setitem__(0, True))
        self.vezerlo.start()
        self.var(lambda: kesz[0], "a kezdeti szinkron nem fejeződött be", 20)
        self.pihen(0.5)
        if self.vezerlo.photos.rowCount() == 0:
            self.vezerlo._reload()
            self.pihen(0.5)

    def pihen(self, mp: float) -> None:
        veg = time.monotonic() + mp
        while time.monotonic() < veg:
            self.qt_app.processEvents()
            time.sleep(0.02)

    def var(self, feltetel, hiba: str, mp: float = 30.0):
        veg = time.monotonic() + mp
        while time.monotonic() < veg:
            self.qt_app.processEvents()
            ertek = feltetel()
            if ertek:
                return ertek
            time.sleep(0.02)
        raise RuntimeError(hiba)

    def elem(self, nev: str):
        from PySide6.QtCore import QObject
        from PySide6.QtQuick import QQuickItem
        from shiboken6 import getCppPointer

        sor = [self.ablak.contentItem(), self.ablak]
        lattak = set()
        while sor:
            x = sor.pop(0)
            if not isinstance(x, QObject):
                continue
            kulcs = getCppPointer(x)[0]
            if kulcs in lattak:
                continue
            lattak.add(kulcs)
            if x.objectName() == nev:
                return x
            sor.extend(x.children())
            if isinstance(x, QQuickItem):
                sor.extend(x.childItems())
        return None

    def kattint(self, x: float, y: float, ablak=None) -> None:
        from PySide6.QtCore import QPoint, Qt
        from PySide6.QtTest import QTest

        QTest.mouseClick(
            ablak or self.ablak,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
            QPoint(round(x), round(y)),
        )

    def kattint_elem(self, nev: str, dx: float | None = None) -> None:
        from PySide6.QtCore import QPointF

        elem = self.var(lambda: self.elem(nev), f"nincs {nev}")
        sarok = elem.mapToScene(QPointF(0, 0))
        x = sarok.x() + (dx if dx is not None else float(elem.property("width")) / 2)
        self.kattint(x, sarok.y() + float(elem.property("height")) / 2)
        self.pihen(0.3)

    def kattint_kep(self, sorszam: int) -> None:
        """Valódi kattintás a rács `sorszam`-adik látható bélyegképére."""
        from PySide6.QtCore import QPointF
        from PySide6.QtQuick import QQuickItem

        belyegek = []
        sor = [self.elem("photoGrid")]
        while sor:
            x = sor.pop(0)
            if isinstance(x, QQuickItem):
                if x.objectName() == "thumbFrame" and x.isVisible():
                    belyegek.append(x)
                sor.extend(x.childItems())
        if not belyegek:
            raise RuntimeError("nincs látható bélyegkép a rácsban")
        belyegek.sort(
            key=lambda b: (b.mapToScene(QPointF(0, 0)).y(), b.mapToScene(QPointF(0, 0)).x())
        )
        b = belyegek[sorszam]
        kozep = b.mapToScene(
            QPointF(float(b.property("width")) / 2, float(b.property("height")) / 2)
        )
        self.kattint(kozep.x(), kozep.y())
        self.pihen(0.3)

    def ertesito_ablak(self):
        from PySide6.QtQuick import QQuickWindow

        for ablak in self.qt_app.allWindows():
            if isinstance(ablak, QQuickWindow) and ablak.property("cellCount") is not None:
                return ablak
        return None

    def ertesitore_kattint(self) -> None:
        sav = self.var(
            lambda: (a := self.ertesito_ablak()) and a.property("cellCount") > 0 and a,
            "nem jött értesítés",
        )
        self.pihen(0.9)
        self.kattint(100, 32, ablak=sav)
        self.pihen(1.5)

    def pillanatkep(self, cel: Path) -> None:
        self.pihen(0.4)
        if not self.ablak.grabWindow().save(str(cel)):
            raise RuntimeError(f"nem menthető: {cel}")

    def racs_allapot(self) -> str:
        racs = self.elem("photoGrid")
        mezo = self.elem("searchField")
        fotok = self.vezerlo._photos.photos
        mappak = sorted({Path(f.folder_path).name for f in fotok})
        csillag = self.elem("starFilterButton")
        return " ".join(
            [
                f"currentFolder={Path(self.vezerlo.currentFolder).name!r}",
                f"view_mode={self.vezerlo._view_mode[0]}",
                f"filterActive={self.vezerlo.filterActive}",
                f"searchActive={getattr(self.vezerlo, 'searchActive', None)}",
                f"keresomezo={mezo.property('text')!r}",
                f"racs_sorai={len(fotok)}",
                f"racs_mappai={mappak}",
                f"contentY={racs.property('contentY')}",
                f"anchorPath={Path(str(racs.property('anchorPath'))).name!r}",
                f"csillag_aktiv={csillag.property('ctlFilterActive')}",
            ]
        )


class Naplo:
    def __init__(self) -> None:
        self.sorok: list[str] = []

    def __call__(self, sor: str) -> None:
        self.sorok.append(sor)
        print(sor, flush=True)


def mentes_maskent(program: Program, cel: Path) -> None:
    from PySide6.QtCore import QUrl

    program.vezerlo.saveRowAs(0, QUrl.fromLocalFile(str(cel)).toString())
    program.var(cel.is_file, "a mentés másként nem készült el")
    program.ertesitore_kattint()


def rackon_kivul(program: Program, keptar: Path, kivul: Path, munka: Path, naplo: Naplo) -> None:
    from picasapy.dedup.fastkey import picasa_fast_key
    from picasapy.index import open_index
    from picasapy.index.origin import origin_key
    from PIL import Image
    from PIL.JpegImagePlugin import get_sampling

    program.kattint_kep(0)
    cel = kivul / "alma-0-001.jpg"
    mentes_maskent(program, cel)
    naplo(f"kivul: {program.racs_allapot()}")
    program.pillanatkep(munka / "kivul.png")

    forras = keptar / "a-mappa" / "alma-0.jpg"
    with Image.open(cel) as kep:
        naplo(f"jpeg: sampling={get_sampling(kep)} (0=4:4:4, 2=4:2:0) meret={kep.size}")
    with open_index(program.vezerlo._db_path) as kapcsolat:
        orokolt = origin_key(kapcsolat, cel)
        tarolt = kapcsolat.execute("SELECT path, origin_key FROM origin_keys").fetchall()
    naplo(
        f"originfast: a_masolat_kulcsa_egyezik_a_forraseval="
        f"{orokolt == picasa_fast_key(forras)} "
        f"tarolt_sorok={[(Path(p).name, k) for p, k in tarolt]}"
    )

    program.elem("photoGrid").setProperty("contentY", 150.0)
    program.pihen(0.5)
    program.kattint_kep(1)
    naplo(f"kivul-gorgetve-elott: {program.racs_allapot()}")
    mentes_maskent(program, kivul / "gorgetve-001.jpg")
    naplo(f"kivul-gorgetve-utana: {program.racs_allapot()}")


def uj_almappa(program: Program, keptar: Path, munka: Path, naplo: Naplo) -> None:
    program.vezerlo.selectFolder(str(keptar / "a-mappa"))
    program.pihen(0.8)
    program.kattint_kep(0)
    mentes_maskent(program, keptar / "uj-almappa" / "uj-001.jpg")
    naplo(f"almappa-utana: {program.racs_allapot()}")
    program.pillanatkep(munka / "almappa.png")


def szurok(program: Program, keptar: Path, munka: Path, naplo: Naplo) -> None:
    from PySide6.QtTest import QTest

    program.vezerlo.selectFolder(str(keptar / "a-mappa"))
    program.pihen(0.8)
    program.kattint_elem("starFilterButton")
    naplo(f"csillag-szurve: {program.racs_allapot()}")
    program.kattint_kep(0)
    program.vezerlo.saveCopyRows([0])
    program.ertesitore_kattint()
    naplo(f"csillag-utana: {program.racs_allapot()}")
    program.pillanatkep(munka / "csillag.png")

    program.ablak.requestActivate()
    program.pihen(0.5)
    program.kattint_elem("searchField", dx=30.0)
    for jel in "alma":
        QTest.keyClick(program.ablak, jel)
        program.pihen(0.1)
    program.pihen(1.0)
    naplo(f"kereses-szurve: {program.racs_allapot()}")
    program.vezerlo.saveCopyRows([0])
    program.ertesitore_kattint()
    naplo(f"kereses-utana: {program.racs_allapot()}")
    program.pillanatkep(munka / "kereses.png")


def haladas(program: Program, keptar: Path, kimenet: Path, munka: Path, naplo: Naplo) -> None:
    from PySide6.QtCore import QPointF

    import picasapy.app.save_as_copy as mentes_modul

    eredeti = mentes_modul._render_for_save
    engedely = threading.Event()

    def lassu(*args, **kwargs):
        engedely.wait(20)
        return eredeti(*args, **kwargs)

    def mentes_kozben(sorszam: int):
        engedely.clear()
        program.kattint_kep(sorszam)
        program.vezerlo.saveCopyRows([sorszam])
        panel = program.var(
            lambda: (p := program.elem("saveProgressPanel")) and p.property("visible") and p,
            "a haladásjelző panel nem látszik",
        )
        program.pihen(0.5)
        return panel

    def befejez(panel) -> None:
        engedely.set()
        program.var(lambda: not panel.property("visible"), "a panel nem tűnt el")

    mentes_modul._render_for_save = lassu
    program.vezerlo.clearButtonFilter()
    program.vezerlo.selectFolder(str(keptar / "a-mappa"))
    program.pihen(0.8)
    panel = mentes_kozben(3)
    sarok = panel.mapToScene(QPointF(0, 0))
    x, y = round(sarok.x()), round(sarok.y())
    szel, mag = round(panel.property("width")), round(panel.property("height"))
    kep = program.ablak.grabWindow()
    kep.copy(x, y, szel, mag).save(str(kimenet / "haladas_panel.png"))
    kep.save(str(munka / "haladas.png"))
    szoveg = program.elem("saveProgressPanelText").property("text")
    naplo(f"haladas: x={x} y={y} szel={szel} mag={mag} szoveg={szoveg!r}")
    befejez(panel)
    naplo("haladas: a mentés végén a panel eltűnt")

    program.ablak.resize(1280, 800)
    program.pihen(0.8)
    panel = mentes_kozben(1)
    sarok = panel.mapToScene(QPointF(0, 0))
    naplo(f"haladas-1280x800: x={round(sarok.x())} y={round(sarok.y())}")
    befejez(panel)
    mentes_modul._render_for_save = eredeti


def meres(gyoker: Path, munka: Path, kimenet: Path) -> None:
    kornyezet(munka)
    keptar = munka / "keptar"
    kepek_keszit(keptar / "a-mappa", "alma", 5)
    kepek_keszit(keptar / "b-mappa", "barack", 12)
    kivul = munka / "kivul"
    kivul.mkdir()
    (keptar / "a-mappa" / ".picasa.ini").write_text(
        "[alma-1.jpg]\nstar=yes\n[alma-2.jpg]\nstar=yes\n", encoding="utf-8"
    )
    program = Program(gyoker, munka, keptar)
    naplo = Naplo()
    naplo(f"kezdet: {program.racs_allapot()}")
    rackon_kivul(program, keptar, kivul, munka, naplo)
    uj_almappa(program, keptar, munka, naplo)
    szurok(program, keptar, munka, naplo)
    haladas(program, keptar, kimenet, munka, naplo)
    (kimenet / "meres.txt").write_text("\n".join(naplo.sorok) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, required=True)
    parser.add_argument("--munka", type=Path, required=True)
    parser.add_argument("--kimenet", type=Path, required=True)
    args = parser.parse_args()
    shutil.rmtree(args.munka, ignore_errors=True)
    args.munka.mkdir(parents=True)
    args.kimenet.mkdir(parents=True, exist_ok=True)
    meres(args.picasapy.resolve(), args.munka.resolve(), args.kimenet.resolve())
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
