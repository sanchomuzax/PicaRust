"""A mappa áthelyezésének (#937) mérése a futtatott PicasaPy-n, ablak nélkül.

Három rész:

- ``--logika``: a `fileops.move_folder` és a `FileOpsController` végállapota a lemezen és az
  ini-ben, a hibaesetek szövege, a védett mappák, a célválasztó kiinduló helye. Az eredmény a
  `meres.txt`.
- ``--kepek``: a teljes PicasaPy főablak 1000x680-ban; a Mappa menü, a mappasor és a fanézet
  helyi menüje élő és szürke mozgatás tétellel, a tétel helyével (`geometria.txt`), valamint a
  lemez és az index állapota az áthelyezés után (`app.txt`).
- ``--foglalt``: van-e olyan állapot, amelyben egy második kérés elvész (a mozgatás a felület
  szálán fut-e, a mappaválasztó modális-e). Az eredmény a `foglalt.txt`.

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen PICASAPY_ROOT=<PicasaPy> <PicasaPy>/.venv/bin/python -B \
        crates/pr-app/referencia/picasapy-mappa-athelyezes/mappa_athelyezes_meres_picasapy.py \
        --logika --kepek --munka .tmp/picasapy-mappa-athelyezes
"""

from __future__ import annotations

import argparse
import errno
import os
import shutil
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
ITT = Path(__file__).resolve().parent
TESZTEK = ITT.parents[1] / "tests"
INI = "[Picasa]\r\nname=Nyári\r\n[a.jpg]\r\nstar=yes\r\ncaption=Tó ősszel\r\n"


def _fa(gyoker: Path) -> list[str]:
    """A fa bejegyzései relatív útvonallal, a fájlok tartalmának hosszával."""
    if not gyoker.exists():
        return [f"(nincs: {gyoker.name})"]
    sorok = []
    for ut in sorted(gyoker.rglob("*"), key=lambda p: p.as_posix()):
        rel = ut.relative_to(gyoker).as_posix()
        if ut.is_symlink():
            sorok.append(f"{rel} -> (link)")
        elif ut.is_dir():
            sorok.append(f"{rel}/")
        else:
            sorok.append(f"{rel} {len(ut.read_bytes())}")
    return sorok


def _minta(gyoker: Path) -> Path:
    """Ékezetes nevű, almappás forrásmappa kísérőfájlokkal."""
    forras = gyoker / "Nyári képek"
    (forras / "al mappa" / "Őszi").mkdir(parents=True)
    (forras / ".picasaoriginals").mkdir()
    (forras / "a.jpg").write_bytes(b"A" * 10)
    (forras / "a.thm").write_bytes(b"T" * 3)
    (forras / "al mappa" / "Őszi" / "b.jpg").write_bytes(b"B" * 7)
    (forras / ".picasaoriginals" / "a.jpg").write_bytes(b"O" * 5)
    (forras / ".picasa.ini").write_bytes(INI.encode("utf-8"))
    (gyoker / "Cél mappa").mkdir()
    return forras


def _uj_munka(munka: Path, nev: str) -> Path:
    ut = munka / nev
    if ut.exists():
        for p in ut.rglob("*"):
            if p.is_dir() and not p.is_symlink():
                p.chmod(0o755)
        shutil.rmtree(ut)
    ut.mkdir(parents=True)
    return ut


def _probal(mf, forras: Path, cel: Path) -> str:
    try:
        return f"siker -> {mf.move_folder(forras, cel).as_posix()}"
    except mf.FolderMoveError as hiba:
        return f"FolderMoveError: {hiba}"


def logika(munka: Path) -> list[str]:
    import importlib

    mf = importlib.import_module("picasapy.fileops.move_folder")

    sorok: list[str] = []
    g = _uj_munka(munka, "siker")
    forras = _minta(g)
    ini_elotte = (forras / ".picasa.ini").read_bytes()
    mtime = (forras / "a.jpg").stat().st_mtime_ns
    sorok.append("== siker ==")
    sorok.append(_probal(mf, forras, g / "Cél mappa").replace(g.as_posix(), "<G>"))
    sorok.extend(_fa(g))
    uj = g / "Cél mappa" / "Nyári képek"
    sorok.append(f"ini azonos: {(uj / '.picasa.ini').read_bytes() == ini_elotte}")
    sorok.append(f"a.jpg mtime azonos: {(uj / 'a.jpg').stat().st_mtime_ns == mtime}")

    def eset(nev, elokeszit, cel_fn=lambda g, f: g / "Cél mappa", forras_fn=None):
        g = _uj_munka(munka, nev)
        forras = _minta(g)
        elokeszit(g, forras)
        cel = cel_fn(g, forras)
        forrasa = forras_fn(g, forras) if forras_fn else forras
        eredmeny = _probal(mf, forrasa, cel).replace(g.as_posix(), "<G>")
        sorok.append(f"== {nev} ==")
        sorok.append(eredmeny)
        sorok.append(f"forras sertetlen: {(forras / 'a.jpg').exists()}")
        return g

    eset("foglalt_nev", lambda g, f: (g / "Cél mappa" / "Nyári képek").mkdir())
    eset("foglalt_fajl", lambda g, f: (g / "Cél mappa" / "Nyári képek").write_text("x"))
    eset("onmaga", lambda g, f: None, cel_fn=lambda g, f: f)
    eset("sajat_almappa", lambda g, f: None, cel_fn=lambda g, f: f / "al mappa")
    eset("mar_ott_van", lambda g, f: None, cel_fn=lambda g, f: g)
    eset("nincs_cel", lambda g, f: None, cel_fn=lambda g, f: g / "nincs")
    eset("nincs_forras", lambda g, f: None, forras_fn=lambda g, f: g / "nincs")
    eset("irasvedett_cel", lambda g, f: (g / "Cél mappa").chmod(0o555))

    # másik meghajtó: a rename EXDEV-vel bukik
    valodi_rename, valodi_copytree, valodi_rmtree = mf._rename, mf._copytree, mf._rmtree

    def exdev(a, b):
        if Path(a).name == "Nyári képek":
            raise OSError(errno.EXDEV, "Invalid cross-device link", a)
        return valodi_rename(a, b)

    try:
        mf._rename = exdev
        g = eset("masik_meghajto", lambda g, f: None)
        sorok.extend(_fa(g))

        def masolas_hiba(a, b):
            Path(b).mkdir()
            (Path(b) / "fel").write_text("x")
            raise OSError(errno.ENOSPC, "No space left on device", b)

        mf._copytree = masolas_hiba
        g = eset("masolas_hiba", lambda g, f: None)
        sorok.extend(_fa(g / "Cél mappa"))
        mf._copytree = valodi_copytree

        def torles_hiba(ut, *a, **kw):
            if Path(ut).name == "Nyári képek":
                # a valódi rmtree a tartalmat törli, a mappát nem tudja
                for p in sorted(Path(ut).iterdir()):
                    shutil.rmtree(p) if p.is_dir() else p.unlink()
                raise OSError(errno.EACCES, "Permission denied", ut)
            return valodi_rmtree(ut, *a, **kw)

        mf._rmtree = torles_hiba
        g = eset("torles_hiba_reszleges", lambda g, f: None)
        sorok.extend(_fa(g))
        mf._rmtree = valodi_rmtree
    finally:
        mf._rename, mf._copytree, mf._rmtree = valodi_rename, valodi_copytree, valodi_rmtree

    # valódi adatvesztés: a forrás SZÜLŐJE írásvédett (a rename elbukik, a másolás sikerül,
    # a törlés a tartalmat viszi, a mappát nem)
    g = _uj_munka(munka, "irasvedett_szulo")
    (g / "ro").mkdir()
    forras = _minta(g / "ro")
    (g / "cel2").mkdir()
    (g / "ro").chmod(0o555)
    sorok.append("== irasvedett_forras_szulo ==")
    sorok.append(_probal(mf, forras, g / "cel2").replace(g.as_posix(), "<G>"))
    (g / "ro").chmod(0o755)
    sorok.append(f"forras a.jpg megmaradt: {(forras / 'a.jpg').exists()}")
    sorok.append(f"a celban a.jpg megvan: {(g / 'cel2' / 'Nyári képek' / 'a.jpg').exists()}")

    sorok.append("== vedett (is_system_path) ==")
    os.environ["HOME"] = str(munka / "home")
    (munka / "home" / "Pictures" / "nyar").mkdir(parents=True, exist_ok=True)
    for ut in ["/", "/usr", "/usr/share", "/var", "/tmp", "/home", "/usr/local/share",
               "/media", str(Path.home()), str(Path.home() / "Pictures"),
               str(Path.home() / "Pictures" / "nyar"), str(Path.home() / "Documents"),
               str(Path.home() / "Desktop"), str(Path.home() / "Music"),
               str(Path.home() / "Videos"), str(Path.home() / ".local" / "share"),
               str(Path.home() / ".config"), str(Path.home() / "Downloads")]:
        cimke = ut.replace(str(Path.home()), "~")
        sorok.append(f"{cimke}: {mf.is_system_path(Path(ut))}")
    return sorok


def vezerlo(munka: Path) -> list[str]:
    from PySide6.QtCore import QCoreApplication, QSettings
    from picasapy.app.fileops_controller import FileOpsController

    app = QCoreApplication.instance() or QCoreApplication([])
    app.setOrganizationName("PicasaPyMeres")
    app.setApplicationName("Meres937")
    g = _uj_munka(munka, "vezerlo")
    forras = _minta(g)
    ini = QSettings(str(g / "beallitas.ini"), QSettings.Format.IniFormat)
    vez = FileOpsController()
    vez._get_settings = lambda: ini
    hibak: list[str] = []
    jelek: list[str] = []
    vez.operationFailed.connect(lambda m, u: hibak.append(f"{m}: {u}".replace(g.as_posix(), "<G>")))
    vez.folderMoved.connect(lambda a, b: jelek.append(f"{a} -> {b}".replace(g.as_posix(), "<G>")))
    sorok = ["== vezerlo =="]

    def kezdo(f):
        return vez.moveFolderStartUrl(str(f)).toString().replace(g.as_posix(), "<G>")

    sorok.append(f"kezdohely mentett nelkul: {kezdo(forras)}")
    vez.moveFolder(str(forras), "")
    sorok.append(f"ures cel: {hibak[-1] if hibak else '-'}")
    vez.moveFolder(str(forras), str(forras))
    sorok.append(f"onmaga: hibak={len(hibak)} jelek={len(jelek)} mentett={ini.value('Preferences/MoveFolderLastPath', '')}".replace(g.as_posix(), "<G>"))
    (g / "Cél mappa" / "Nyári képek").mkdir()
    vez.moveFolder(str(forras), (g / "Cél mappa").as_uri())
    sorok.append(f"foglalt: {hibak[-1]}")
    sorok.append(f"mentett hiba utan is: {ini.value('Preferences/MoveFolderLastPath', '')}".replace(g.as_posix(), "<G>"))
    sorok.append(f"kezdohely mentettel: {kezdo(forras)}")
    shutil.rmtree(g / "Cél mappa")
    sorok.append(f"kezdohely eltunt mentettel: {kezdo(forras)}")
    sorok.append(f"vedett /usr: {vez.isMoveProtectedFolder('/usr')} ures: {vez.isMoveProtectedFolder('')}")
    return sorok


def foglalt(munka: Path) -> list[str]:
    """Fut-e közben bármi a felület szálán, és modális-e a mappaválasztó."""
    from PySide6.QtCore import QElapsedTimer, QSettings, QTimer, QUrl
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlComponent, QQmlEngine
    from picasapy.app import fileops_controller as modul

    app = QGuiApplication.instance() or QGuiApplication([])
    g = _uj_munka(munka, "foglalt")
    forras = _minta(g)
    ini = QSettings(str(g / "beallitas.ini"), QSettings.Format.IniFormat)
    vez = modul.FileOpsController()
    vez._get_settings = lambda: ini
    valodi = modul.move_folder
    ora = QElapsedTimer()
    idok: list[tuple[str, int]] = []

    def lassu(forras_ut, cel):
        time.sleep(1.0)
        return valodi(forras_ut, cel)

    modul.move_folder = lassu
    try:
        ora.start()
        # a mozgatás indulása utáni 0,2 mp-re kért második kérés helye
        QTimer.singleShot(200, lambda: idok.append(("masodik keres", ora.elapsed())))
        vez.moveFolder(str(forras), str(g / "Cél mappa"))
        idok.append(("moveFolder visszatert", ora.elapsed()))
        _var(app, 0.3)
    finally:
        modul.move_folder = valodi
    motor = QQmlEngine()
    komponens = QQmlComponent(motor)
    komponens.setData(b"import QtQuick.Dialogs\nFolderDialog {}", QUrl())
    valaszto = komponens.create()
    sorrend = [nev for nev, _ in idok]
    return [
        "== foglalt ==",
        f"sorrend: {sorrend}",
        f"a masodik keres a mozgatas utan jutott szohoz: {sorrend == ['moveFolder visszatert', 'masodik keres']}",
        f"a mozgatas a felulet szalat tartotta (ms >= 1000): {idok[0][1] >= 1000}",
        f"FolderDialog modality (0 nem modalis, 1 ablak, 2 alkalmazas): {int(valaszto.property('modality').value)}",
    ]


# -- a teljes főablak --------------------------------------------------------


def _var(app, masodperc: float) -> None:
    veg = time.monotonic() + masodperc
    while time.monotonic() < veg:
        app.processEvents()
        time.sleep(0.02)


def _keptar(keptar: Path, _picasapy: Path) -> None:
    """Két figyelt fa: a rácsmérő képeivel egy sima és egy védett (ismert) mappa."""
    from PIL import Image

    keptar.mkdir(parents=True, exist_ok=True)
    for mappa, szin in (("Nyári képek", (200, 90, 40)), ("Cél mappa", (40, 120, 200))):
        (keptar / mappa).mkdir(exist_ok=True)
        for i in range(2):
            Image.new("RGB", (320, 240), szin).save(keptar / mappa / f"kep{i}.jpg", quality=90)
    (keptar / "Nyári képek" / ".picasa.ini").write_bytes(INI.encode("utf-8"))


def _indit(picasapy: Path, munka: Path, tovabbi_gyokerek: list[Path]):
    sys.path.insert(0, str(TESZTEK))
    import athelyezes_kep_picasapy as ak
    import racs_kep_picasapy as racs

    racs.keptar_keszit = _keptar
    eredeti_write = Path.write_text

    def write_text(self, data, *a, **kw):
        if self.name == "WatchedFolders.txt" and tovabbi_gyokerek:
            data = data + "".join(f"{g}\n" for g in tovabbi_gyokerek)
        return eredeti_write(self, data, *a, **kw)

    Path.write_text = write_text
    try:
        return ak._indit(picasapy, munka)
    finally:
        Path.write_text = eredeti_write


def _keres(ablak, nev: str):
    from PySide6.QtCore import QObject

    talalat = ablak.findChild(QObject, nev)
    if talalat is None:
        raise RuntimeError(f"nincs ilyen elem: {nev}")
    return talalat


def _teglalap(elem) -> tuple[int, int, int, int]:
    from PySide6.QtCore import QPointF

    p = elem.mapToScene(QPointF(0, 0))
    return (round(p.x()), round(p.y()), round(elem.width()), round(elem.height()))


def kepek(picasapy: Path, munka: Path, kimenet: Path) -> list[str]:
    from PySide6.QtCore import Q_ARG, QMetaObject, Qt

    if munka.exists():
        shutil.rmtree(munka)
    home = munka / "home"
    kepek_mappa = home / "Pictures"
    kepek_mappa.mkdir(parents=True, exist_ok=True)
    from PIL import Image

    Image.new("RGB", (320, 240), (90, 160, 90)).save(kepek_mappa / "p.jpg", quality=90)
    app, state, ablak, keptar = _indit(picasapy, munka, [kepek_mappa])
    controller = state.controller
    fileops = state.engine.rootContext().contextProperty("fileOpsController")
    sorok = ["== app =="]
    geometria: list[str] = []
    forras = keptar / "Nyári képek"

    def valaszd(ut: Path) -> None:
        controller.selectFolder(str(ut))
        _var(app, 1.0)

    from PySide6.QtCore import QObject
    from PySide6.QtQml import QQmlExpression, qmlContext

    def invoke(obj, kifejezes: str) -> None:
        eredmeny = QQmlExpression(qmlContext(obj), obj, kifejezes)
        eredmeny.evaluate()
        if eredmeny.hasError():
            raise RuntimeError(eredmeny.error().toString())

    def menu_cimmel(cim: str):
        for elem in ablak.findChildren(QObject):
            if str(elem.property("title") or "").replace("&", "") == cim:
                return elem
        raise RuntimeError(f"nincs ilyen menu: {cim}")

    def tetel_keres(nev: str):
        talalatok = ablak.findChildren(QObject, nev)
        if not talalatok:
            raise RuntimeError(f"nincs ilyen elem: {nev}")
        return talalatok[0]

    def menu_kep(nev: str, menu, tetel: str, nyit: str = "open()") -> None:
        invoke(menu, nyit)
        _var(app, 1.0)
        elem = tetel_keres(tetel)
        x, y, w, h = _teglalap(elem)
        kep = ablak.grabWindow()
        kep.copy(x, y, w, h).save(str(kimenet / f"{nev}.png"))
        kep.save(str(munka / f"{nev}-ablak.png"))
        geometria.append(f"{nev} {x} {y} {w} {h} enabled={elem.property('enabled')}")
        invoke(menu, "close()")
        _var(app, 0.5)

    mappa_menu = menu_cimmel("Mappa")
    # Mappa menü a menüsorban: az élő tétel a sima, a szürke a Képek mappán
    for allapot, ut in (("elo", forras), ("szurke", kepek_mappa)):
        valaszd(ut)
        menu_kep(f"mappa-menu-{allapot}", mappa_menu, "menuFolderMove")
    # a mappasor helyi menüje
    for allapot, ut in (("elo", forras), ("szurke", kepek_mappa)):
        valaszd(ut)
        kontextus = tetel_keres("folderContextMenu")
        kontextus.setProperty("folderPath", str(ut))
        menu_kep(f"helyi-menu-{allapot}", kontextus, "folderMenuMoveFolder", "popup(20, 60)")

    valaszd(forras)
    sorok.append(f"aktiv elotte: {controller.property('currentFolder')}".replace(str(keptar), "<K>"))
    sorok.append(f"kezdohely: {fileops.moveFolderStartUrl(str(forras)).toString()}".replace(str(keptar), "<K>"))
    hibak: list[str] = []
    fileops.operationFailed.connect(lambda m, u: hibak.append(u))
    fileops.moveFolder(str(forras), str(keptar / "Cél mappa"))
    _var(app, 8.0)
    sorok.append(f"hibak: {hibak}")
    sorok.append(f"aktiv utana: {controller.property('currentFolder')}".replace(str(keptar), "<K>"))
    sorok.extend(_fa(keptar))
    index_fajl = state.data_dir / "index.db"
    import sqlite3

    with sqlite3.connect(index_fajl) as conn:
        for sor in conn.execute("SELECT path FROM folders ORDER BY path"):
            sorok.append(f"index mappa: {sor[0]}".replace(str(keptar), "<K>").replace(str(home), "~"))
        for sor in conn.execute("SELECT * FROM photos WHERE name = 'a.jpg' OR name LIKE 'kep%' ORDER BY folder_id, name"):
            sorok.append(f"index kep: {sor}")

    # a figyelt fán kívülre mozgatás
    kivul = munka / "kivul"
    kivul.mkdir(exist_ok=True)
    uj_hely = keptar / "Cél mappa" / "Nyári képek"
    fileops.moveFolder(str(uj_hely), str(kivul))
    _var(app, 8.0)
    with sqlite3.connect(index_fajl) as conn:
        for sor in conn.execute("SELECT path FROM folders ORDER BY path"):
            sorok.append(f"kivulre, index mappa: {sor[0]}".replace(str(keptar), "<K>").replace(str(home), "~").replace(str(kivul), "<KV>"))
    sorok.append(f"kivulre, aktiv: {controller.property('currentFolder')}".replace(str(keptar), "<K>").replace(str(kivul), "<KV>"))
    (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    return sorok + geometria


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", type=Path, default=Path(os.environ.get("PICASAPY_ROOT", ".")))
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path, default=ITT)
    parser.add_argument("--logika", action="store_true")
    parser.add_argument("--kepek", action="store_true")
    parser.add_argument("--foglalt", action="store_true")
    args = parser.parse_args()
    args.picasapy = args.picasapy.resolve()
    args.munka = args.munka.resolve()
    args.munka.mkdir(parents=True, exist_ok=True)
    args.kimenet.mkdir(parents=True, exist_ok=True)
    sys.path.insert(0, str(args.picasapy / "src"))
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    if args.logika:
        sorok = vezerlo(args.munka) + logika(args.munka)
        (args.kimenet / "meres.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    if args.foglalt:
        sorok = foglalt(args.munka)
        (args.kimenet / "foglalt.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))
    if args.kepek:
        sorok = kepek(args.picasapy, args.munka / "app", args.kimenet)
        (args.kimenet / "app.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")
        print("\n".join(sorok))


if __name__ == "__main__":
    main()
