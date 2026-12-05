#!/usr/bin/env python3
"""A bélyegképfelirat futtatott PicasaPy-mérése (#305).

A képadatok a PicasaPy saját útján jutnak el a feliratig: valódi képfájlok (JPEG EXIF-tájolással,
IPTC-felirattal és IPTC-kulcsszavakkal, illetve egy nem olvasható RAW `.picasa.ini` adatokkal),
index-szinkron, `PhotoRecord`, `PhotoGridModel` (`photo_grid_access.py` és
`photo_grid_navigation.py`), végül a `ThumbDelegate.qml`. A felbontás határeseteit (érvénytelen
tájolás, féloldalas vagy nulla méret) az indexelt rekord módosított másolata méri ugyanezen az
úton. A menü sorrendjét a futó `PicasaViewMenu.qml` tételeinek kiváltása adja.

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből:

    python -B crates/pr-app/tests/belyegfelirat_picasapy_meres.py \\
        --picasapy <PicasaPy gyökér> > crates/pr-app/tests/data/belyegfelirat_picasapy_meres.rs

Bájtra összevetés a beágyazott táblával:

    python -B crates/pr-app/tests/belyegfelirat_picasapy_meres.py \\
        --picasapy <PicasaPy gyökér> \\
        --check crates/pr-app/tests/data/belyegfelirat_picasapy_meres.rs
"""

from __future__ import annotations

import argparse
import ast
import dataclasses
import os
import sys
import tempfile
from pathlib import Path
from typing import Any, NamedTuple

sys.dont_write_bytecode = True

GYOKER = Path(__file__).resolve().parents[3]
BEALLITAS_KULCS = "view/thumbCaption"
KEPMERET = (40, 30)
EXIF_TAJOLAS = 0x0112


class Kep(NamedTuple):
    """Egy mintakép. `tajolas` nélkül a fájl nem olvasható RAW, adatai a `.picasa.ini`-ben."""

    nev: str
    tajolas: int | None = None
    felirat: str = ""
    cimkek: tuple[str, ...] = ()


class Eset(NamedTuple):
    """Egy mérési eset; a `felulirt` az indexelt rekord módosított mezőit adja."""

    nev: str
    mod: str
    kep: str
    felulirt: tuple[tuple[str, int | None], ...] = ()


class Sor(NamedTuple):
    """A beágyazott tábla egy sora: a képadat és a PicasaPy kimenete."""

    eset: str
    mod_ertek: str
    fajlnev: str
    felirat: str
    cimkek: tuple[str, ...]
    szelesseg: int | None
    magassag: int | None
    tajolas: int
    vart_szoveg: str
    vart_sav: int


KEPEK = (
    Kep("nyaralas.jpg", 6, "Tópart", ("család", "nyaralás", "2026")),
    Kep("ures.jpg", 1),
    Kep("egy.jpg", 1, cimkek=("család",)),
    Kep("szokoz.jpg", 1, cimkek=("Balaton part", "nyár")),
    # A második elem vezető szóköze az ini nyers értékéből jön: `keywords=alpha, beta`.
    Kep("nyers.cr2", felirat="Nyers", cimkek=("alpha", " beta")),
    *(Kep(f"tajolas{allas}.jpg", allas) for allas in range(1, 9)),
)

ESETEK = (
    Eset("nincs", "none", "nyaralas.jpg"),
    Eset("fajlnev", "filename", "nyaralas.jpg"),
    Eset("felirat", "caption", "nyaralas.jpg"),
    Eset("ures_felirat", "caption", "ures.jpg"),
    Eset("tobb_cimke", "tags", "nyaralas.jpg"),
    Eset("egy_cimke", "tags", "egy.jpg"),
    Eset("cimke_szokozzel", "tags", "szokoz.jpg"),
    Eset("ures_cimkelista", "tags", "ures.jpg"),
    Eset("ini_cimkek_nyersen", "tags", "nyers.cr2"),
    *(Eset(f"tajolas_{allas}", "resolution", f"tajolas{allas}.jpg") for allas in range(1, 9)),
    Eset("tajolas_0", "resolution", "ures.jpg", (("orientation", 0),)),
    Eset("tajolas_9", "resolution", "ures.jpg", (("orientation", 9),)),
    Eset("hianyzo_meret", "resolution", "nyers.cr2"),
    Eset("hianyzo_szelesseg", "resolution", "tajolas6.jpg", (("width", None),)),
    Eset("hianyzo_magassag", "resolution", "tajolas1.jpg", (("height", None),)),
    Eset("nulla_szelesseg", "resolution", "tajolas1.jpg", (("width", 0),)),
    Eset("nulla_magassag", "resolution", "tajolas6.jpg", (("height", 0),)),
    Eset("ervenytelen_mod", "hibas-tarolt-ertek", "nyaralas.jpg"),
)

DELEGATE_QML = """import QtQuick
import PicasaPy 1.0
ThumbDelegate {
    name: "kezdo.jpg"
    thumbUrl: ""
    star: false
    caption: ""
    isVideo: false
    index: 0
    keywords: ""
    resolution: ""
    width: 120
    height: 120
}
"""

#: A Nézet menü gazdasávjának azok a tulajdonságai, amelyeket a menü kötései olvasnak.
SAV_QML = """import QtQuick
QtObject {
    property var folderViewCtl: null
    property bool editorActive: false
    property bool libraryPhotoActionsEnabled: false
    property bool propertiesPanelOpen: false
    property bool tagsPanelOpen: false
    property bool peoplePanelOpen: false
    property bool placesPanelOpen: false
    property bool searchOptionsOpen: false
    property int thumbSize: 144
}
"""

#: A felirat-almenü minden tételét kiváltja, és rögzíti a beállított módot és a pipát.
MENU_BEJARAS = """(function() {
    for (var i = 0; i < count; ++i) {
        var almenu = menuAt(i)
        if (!almenu || almenu.objectName !== "menuViewThumbnailCaption")
            continue
        var meres = []
        for (var j = 0; j < almenu.count; ++j) {
            var tetel = almenu.itemAt(j)
            tetel.triggered()
            meres.push([tetel.objectName, controllerRef.thumbCaptionMode, tetel.checked].join("="))
        }
        return meres.join(";")
    }
    return ""
})()"""


def _forrasok(picasapy: Path) -> tuple[Path, Path]:
    """A mért források megléte; visszaadja az AST-ből futtatott két vezérlőfájlt."""
    app = picasapy / "src/picasapy/app"
    qml = app / "qml/PicasaPy"
    futtatott = (
        qml / "ThumbDelegate.qml",
        qml / "PicasaViewMenu.qml",
        app / "model_helpers.py",
        app / "photo_grid_access.py",
        app / "photo_grid_navigation.py",
    )
    kiemelt = (app / "controller_initialization.py", app / "controller_folder_view_mixin.py")
    hianyzo = [str(ut) for ut in (*futtatott, *kiemelt) if not ut.is_file()]
    if hianyzo:
        raise FileNotFoundError("Hiányzó PicasaPy-forrás: " + ", ".join(hianyzo))
    return kiemelt


def _qt_alkalmazas(picasapy: Path) -> Any:
    """A kért PicasaPy-fát teszi importálhatóvá, és képernyő nélküli Qt-alkalmazást ad."""
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QML_DISABLE_DISK_CACHE", "1")
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtGui import QGuiApplication

    import picasapy as csomag

    if not Path(csomag.__file__).resolve().is_relative_to(picasapy):
        raise RuntimeError(f"Nem a kért PicasaPy-fa töltődött be: {csomag.__file__}")
    return QGuiApplication.instance() or QGuiApplication([])


def _allapotbetoltes(foras: Path, settings: Any) -> str:
    """A vezérlő valódi, AST-ből kiemelt QSettings-hozzárendelését futtatja."""
    fa = ast.parse(foras.read_text(encoding="utf-8"), filename=str(foras))
    hozzarendeles = next(
        (
            node
            for node in ast.walk(fa)
            if isinstance(node, ast.Assign)
            and any(
                isinstance(cel, ast.Attribute) and cel.attr == "_thumb_caption_mode"
                for cel in node.targets
            )
        ),
        None,
    )
    if hozzarendeles is None:
        raise RuntimeError("Nem található a thumbCaption inicializálása")

    class Probe:
        def _get_settings(self) -> Any:
            return settings

    modul = ast.Module(body=[hozzarendeles], type_ignores=[])
    kod = compile(ast.fix_missing_locations(modul), str(foras), "exec")
    kornyezet: dict[str, Any] = {"self": Probe()}
    exec(kod, {}, kornyezet)
    return str(kornyezet["self"]._thumb_caption_mode)


def _modvalaszto(foras: Path) -> tuple[str, ...]:
    fa = ast.parse(foras.read_text(encoding="utf-8"), filename=str(foras))
    ertek = next(
        (
            ast.literal_eval(node.value)
            for node in fa.body
            if isinstance(node, ast.Assign)
            and any(
                isinstance(cel, ast.Name) and cel.id == "_THUMB_CAPTION_MODES"
                for cel in node.targets
            )
        ),
        None,
    )
    if not isinstance(ertek, tuple):
        raise RuntimeError("Nem található a bélyegfeliratok módlistája")
    return ertek


def _beallit_mod(foras: Path, settings: Any, mod: str) -> None:
    """A tényleges setter AST-ből kiemelt törzsét futtatja a próba-vezérlőn."""
    fa = ast.parse(foras.read_text(encoding="utf-8"), filename=str(foras))
    setter = next(
        (
            node
            for node in ast.walk(fa)
            if isinstance(node, ast.FunctionDef) and node.name == "setThumbCaptionMode"
        ),
        None,
    )
    if setter is None:
        raise RuntimeError("Nem található a setThumbCaptionMode metódus")

    from PySide6.QtCore import Slot

    # A Signal helyett egyszerű, az emit hívást elnyelő próbaobjektum kell.
    class Jelzes:
        def emit(self) -> None:
            return None

    class SettingsProbe:
        statusChanged = Jelzes()

        def _get_settings(self) -> Any:
            return settings

    kornyezet: dict[str, Any] = {"Slot": Slot, "_THUMB_CAPTION_MODES": _modvalaszto(foras)}
    kod = compile(
        ast.fix_missing_locations(ast.Module(body=[setter], type_ignores=[])),
        str(foras),
        "exec",
    )
    exec(kod, kornyezet)
    kornyezet["setThumbCaptionMode"](SettingsProbe(), mod)


def _hibak(komponens: Any) -> str:
    return "; ".join(hiba.toString() for hiba in komponens.errors())


def _qml_elem(komponens: Any, tulajdonsagok: dict[str, Any] | None = None) -> Any:
    """Példányt ad; a hívó a komponenst a példány élettartamáig megtartja."""
    if komponens.isError():
        raise RuntimeError("A QML nem tölthető be: " + _hibak(komponens))
    elem = komponens.createWithInitialProperties(tulajdonsagok or {})
    if elem is None:
        raise RuntimeError("A QML-példány nem hozható létre: " + _hibak(komponens))
    return elem


def _szovegkomponens(engine: Any, qml: str) -> Any:
    from PySide6.QtCore import QUrl
    from PySide6.QtQml import QQmlComponent

    komponens = QQmlComponent(engine)
    komponens.setData(qml.encode("utf-8"), QUrl())
    return komponens


def _menu_minta(app: Any, picasapy: Path) -> tuple[tuple[str, str], ...]:
    """A futó Nézet menü felirat-tételei sorrendben: (objectName, beállított mód)."""
    from PySide6.QtCore import Property, QObject, QUrl, Signal, Slot
    from PySide6.QtQml import QQmlComponent, QQmlEngine, QQmlExpression

    class Vezerlo(QObject):
        valtozott = Signal()

        def __init__(self) -> None:
            super().__init__()
            self._mod = "none"

        @Property(str, notify=valtozott)
        def thumbCaptionMode(self) -> str:
            return self._mod

        @Slot(str)
        def setThumbCaptionMode(self, mod: str) -> None:
            self._mod = mod
            self.valtozott.emit()

    qml_root = picasapy / "src/picasapy/app/qml"
    engine = QQmlEngine()
    engine.addImportPath(str(qml_root))
    sav_komponens = _szovegkomponens(engine, SAV_QML)
    sav = _qml_elem(sav_komponens)
    vezerlo = Vezerlo()
    forras = QUrl.fromLocalFile(str(qml_root / "PicasaPy/PicasaViewMenu.qml"))
    menu_komponens = QQmlComponent(engine, forras)
    menu = _qml_elem(menu_komponens, {"controllerRef": vezerlo, "bar": sav})
    app.processEvents()
    kifejezes = QQmlExpression(engine.rootContext(), menu, MENU_BEJARAS)
    ertek, _ = kifejezes.evaluate()
    if kifejezes.hasError() or not ertek:
        raise RuntimeError("A menü bejárása sikertelen: " + kifejezes.error().toString())
    meres = [tetel.split("=") for tetel in str(ertek).split(";")]
    if any(pipa != "true" for _, _, pipa in meres):
        raise RuntimeError(f"A kiváltott menütétel nem kapott pipát: {meres}")
    menu.deleteLater()
    app.processEvents()
    return tuple((nev, mod) for nev, mod, _ in meres)


def _kepet_ir(mappa: Path, kep: Kep) -> None:
    from PIL import Image

    from picasapy.metadata.iptc_writer import write_iptc_caption, write_iptc_keywords

    ut = mappa / kep.nev
    if kep.tajolas is None:
        ut.write_bytes(b"nem olvashato nyers fajl")
        return
    exif = Image.Exif()
    exif[EXIF_TAJOLAS] = kep.tajolas
    Image.new("RGB", KEPMERET, "gray").save(ut, exif=exif)
    if kep.felirat and not write_iptc_caption(ut, kep.felirat):
        raise RuntimeError(f"Nem írható IPTC-felirat: {kep.nev}")
    if kep.cimkek and not write_iptc_keywords(ut, kep.cimkek):
        raise RuntimeError(f"Nem írhatók IPTC-kulcsszavak: {kep.nev}")


def _ini_szoveg() -> str:
    return "".join(
        f"[{kep.nev}]\ncaption={kep.felirat}\nkeywords={','.join(kep.cimkek)}\n"
        for kep in KEPEK
        if kep.tajolas is None
    )


def _indexelt_rekordok(munka: Path) -> dict[str, Any]:
    """A mintaképeket a PicasaPy saját szinkronja teszi indexbe, onnan olvassa vissza."""
    from picasapy.index import open_index, photos_in_folder
    from picasapy.index.sync import sync_tree

    mappa = munka / "keptar"
    mappa.mkdir()
    for kep in KEPEK:
        _kepet_ir(mappa, kep)
    (mappa / ".picasa.ini").write_text(_ini_szoveg(), encoding="utf-8")
    with open_index(munka / "index.db") as conn:
        sync_tree(conn, mappa)
        rekordok = {rekord.name: rekord for rekord in photos_in_folder(conn, mappa)}
    for kep in KEPEK:
        if kep.nev not in rekordok:
            raise RuntimeError(f"A kép nem került az indexbe: {kep.nev}")
        if kep.tajolas is not None and rekordok[kep.nev].orientation != kep.tajolas:
            raise RuntimeError(f"Az index tájolása eltér a mintától: {kep.nev}")
    return rekordok


def _racsadat(rekord: Any) -> dict[str, Any]:
    """A rácsmodell sora; a feed szótára és a modellszerepek kimenete egyezzen."""
    from picasapy.app.photo_grid_model import PhotoGridModel

    modell = PhotoGridModel()
    modell.set_photos((rekord,))
    adat = modell.itemAt(0)
    szerepek = {bytes(nev).decode(): szerep for szerep, nev in modell.roleNames().items()}
    for kulcs in ("name", "caption", "keywords", "resolution"):
        szerepbol = modell.data(modell.index(0, 0), szerepek[kulcs])
        if szerepbol != adat[kulcs]:
            raise RuntimeError(f"Eltér a feed és a modellszerep: {kulcs}")
    return adat


def _felirat_minta(app: Any, picasapy: Path, munka: Path) -> tuple[Sor, ...]:
    from PySide6.QtQml import QQmlEngine

    rekordok = _indexelt_rekordok(munka)
    cimkek = {kep.nev: kep.cimkek for kep in KEPEK}
    engine = QQmlEngine()
    engine.addImportPath(str(picasapy / "src/picasapy/app/qml"))
    komponens = _szovegkomponens(engine, DELEGATE_QML)
    elem = _qml_elem(komponens)
    sorok = []
    for eset in ESETEK:
        rekord = dataclasses.replace(rekordok[eset.kep], **dict(eset.felulirt))
        adat = _racsadat(rekord)
        for tulajdonsag, ertek in (
            ("captionMode", eset.mod),
            ("name", adat["name"]),
            ("caption", adat["caption"]),
            ("keywords", adat["keywords"]),
            ("resolution", adat["resolution"]),
        ):
            if not elem.setProperty(tulajdonsag, ertek):
                raise RuntimeError(f"A QML-tulajdonság nem állítható: {tulajdonsag}")
        app.processEvents()
        sorok.append(
            Sor(
                eset.nev,
                eset.mod,
                rekord.name,
                rekord.caption or "",
                cimkek[eset.kep],
                rekord.width,
                rekord.height,
                rekord.orientation,
                str(elem.property("captionText")),
                int(elem.property("captionStrip")),
            )
        )
    elem.deleteLater()
    app.processEvents()
    return tuple(sorok)


def _tarolasi_minta(
    init_forras: Path, setter_forras: Path, munka: Path
) -> tuple[tuple[str, str, str, str], ...]:
    from PySide6.QtCore import QSettings

    bemenetek: tuple[tuple[str, str | None, str], ...] = (
        ("alap", None, "tags"),
        ("ervenyes", "filename", "caption"),
        ("ervenytelen", "hibas-tarolt-ertek", "hibas-tarolt-ertek"),
    )
    meresek = []
    for nev, tarolt, uj_mod in bemenetek:
        ut = munka / f"beallitas-{nev}.ini"
        settings = QSettings(str(ut), QSettings.Format.IniFormat)
        if tarolt is not None:
            settings.setValue(BEALLITAS_KULCS, tarolt)
            settings.sync()
        betoltott = _allapotbetoltes(init_forras, settings)
        _beallit_mod(setter_forras, settings, uj_mod)
        settings.sync()
        vegso = settings.value(BEALLITAS_KULCS, "")
        meresek.append((nev, tarolt or "", betoltott, str(vegso)))
    return tuple(meresek)


def _rust_string(ertek: str) -> str:
    return '"' + ertek.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def _rust_lista(elemek: tuple[str, ...]) -> str:
    return "&[" + ", ".join(_rust_string(elem) for elem in elemek) + "]"


def _rust_meret(ertek: int | None) -> str:
    return "None" if ertek is None else f"Some({ertek})"


def _rust_sor(sor: Sor) -> str:
    mezok = (
        ("eset", _rust_string(sor.eset)),
        ("mod_ertek", _rust_string(sor.mod_ertek)),
        ("fajlnev", _rust_string(sor.fajlnev)),
        ("felirat", _rust_string(sor.felirat)),
        ("cimkek", _rust_lista(sor.cimkek)),
        ("szelesseg", _rust_meret(sor.szelesseg)),
        ("magassag", _rust_meret(sor.magassag)),
        ("tajolas", str(sor.tajolas)),
        ("vart_szoveg", _rust_string(sor.vart_szoveg)),
        ("vart_sav", str(sor.vart_sav)),
    )
    return "    MeresSor { " + ", ".join(f"{nev}: {ertek}" for nev, ertek in mezok) + " },"


def _tabla(
    sorok: tuple[Sor, ...],
    menu: tuple[tuple[str, str], ...],
    tarolas: tuple[tuple[str, str, str, str], ...],
) -> str:
    kimenet = [
        "// A belyegfelirat_picasapy_meres.py futtatott PicasaPy-kimenete.",
        "pub struct MeresSor {",
        "    pub eset: &'static str,",
        "    pub mod_ertek: &'static str,",
        "    pub fajlnev: &'static str,",
        "    pub felirat: &'static str,",
        "    pub cimkek: &'static [&'static str],",
        "    pub szelesseg: Option<u32>,",
        "    pub magassag: Option<u32>,",
        "    pub tajolas: u8,",
        "    pub vart_szoveg: &'static str,",
        "    pub vart_sav: u8,",
        "}",
        "",
        "pub const PICASAPY_MERES: &[MeresSor] = &[",
        *(_rust_sor(sor) for sor in sorok),
        "];",
        "",
        "pub const PICASAPY_MENU: &[(&str, &str)] = &[",
        *(f"    ({_rust_string(nev)}, {_rust_string(mod)})," for nev, mod in menu),
        "];",
        "",
        "pub const PICASAPY_TAROLAS: &[(&str, &str, &str, &str)] = &[",
        *("    (" + ", ".join(_rust_string(e) for e in adat) + ")," for adat in tarolas),
        "];",
    ]
    return "\n".join(kimenet) + "\n"


def _meres(picasapy: Path) -> str:
    init_forras, setter_forras = _forrasok(picasapy)
    app = _qt_alkalmazas(picasapy)
    menu = _menu_minta(app, picasapy)
    if tuple(mod for _, mod in menu) != _modvalaszto(setter_forras):
        raise RuntimeError("A PicasaPy menüsorrendje eltér a vezérlő módlistájától")
    ideiglenes_gyoker = GYOKER / ".tmp"
    ideiglenes_gyoker.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="belyegfelirat-", dir=ideiglenes_gyoker) as ide:
        munka = Path(ide).resolve()
        return _tabla(
            _felirat_minta(app, picasapy, munka),
            menu,
            _tarolasi_minta(init_forras, setter_forras, munka),
        )


def _parancssor() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path(os.environ.get("PICASAPY_ROOT", Path.home() / "Documents/PicasaPy")),
        help="a PicasaPy munkafája",
    )
    parser.add_argument("--check", type=Path, help="összevetés a beágyazott Rust-táblával")
    return parser.parse_args()


def main() -> int:
    args = _parancssor()
    kimenet = _meres(args.picasapy.expanduser().resolve())
    if args.check:
        fajl = args.check if args.check.is_absolute() else GYOKER / args.check
        if fajl.read_text(encoding="utf-8") != kimenet:
            print(f"A beágyazott mérés eltér: {fajl}", file=sys.stderr)
            return 1
        print(f"A PicasaPy-mérés egyezik: {fajl}")
        return 0
    sys.stdout.write(kimenet)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
