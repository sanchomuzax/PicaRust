"""A tálca parancsainak célpontja a futó PicasaPy-n mérve (#278).

A `keptalca_meres.py` tölti be, önállóan nem fut. A csillag és a forgatás gombját a
valódi QML váltja ki; a rácsos segédfüggvényeket a QML-forrásból emeljük a
mérőbefoglalóba; a műveletsor képeit a PicasaPy Python-függvényei oldják fel.
"""

from __future__ import annotations

import json
from collections.abc import Callable, Sequence
from pathlib import Path
from types import SimpleNamespace
from typing import Any

#: (QML-fájl a `qml/` mappa alatt, függvénynév): a befoglaló elemébe kerülnek.
_BEFOGLALO_FUGGVENYEK = (
    ("Main.qml", "printTargetRows"),
    ("PicasaPy/MainLibrarySelectionState.qml", "selectedRows"),
    ("PicasaPy/MainLibrarySelectionState.qml", "photoActionRows"),
    ("PicasaPy/MainWindowCommands.qml", "rotateTargetsAllVideo"),
    ("PicasaPy/MainWindowLibraryActions.qml", "nezdEsSzerkeszd"),
    ("PicasaPy/MainProjectTabs.qml", "collageSourceRows"),
)
#: Ezek a tálca elemének hatókörében futnak (`ctl`, `traySelectedIndexes`).
_TALCA_FUGGVENYEK = (("PicasaPy/MainTrayBar.qml", "locatePaths"),)


def _qml_fuggveny(fajl: Path, nev: str) -> str:
    """Egy QML-fájl névvel megadott függvényének teljes szövege."""
    szoveg = fajl.read_text(encoding="utf-8")
    kezdet = szoveg.index(f"function {nev}(")
    melyseg = 0
    for hely in range(szoveg.index("{", kezdet), len(szoveg)):
        melyseg += {"{": 1, "}": -1}.get(szoveg[hely], 0)
        if melyseg == 0:
            return szoveg[kezdet : hely + 1]
    raise RuntimeError(f"Lezáratlan QML-függvény: {nev}")


def befoglalo_kiegeszitese(sablon: str, qml_root: Path) -> str:
    """A PicasaPy valódi QML-függvényeit a mérőbefoglaló jelölt helyeire teszi."""
    for jelolo, lista in (
        ("//@BEFOGLALO@", _BEFOGLALO_FUGGVENYEK),
        ("//@TALCA@", _TALCA_FUGGVENYEK),
    ):
        if jelolo not in sablon:
            raise RuntimeError(f"Hiányzó jelölő a mérőbefoglalóban: {jelolo}")
        torzsek = "\n".join(_qml_fuggveny(qml_root / f, n) for f, n in lista)
        sablon = sablon.replace(jelolo, torzsek)
    return sablon


def _nevek(ctl: Any, sorok: Sequence[object]) -> list[str]:
    return [ctl.photos.photos[int(sor)].name for sor in sorok]


def _cella(nevek: Sequence[str]) -> str:
    return ",".join(nevek) if nevek else "ø"


def _forgatas_cel(ctl: Any, sorok: Sequence[object]) -> list[str]:
    """A valódi `_rotate_many` szűrése: mely képekre indulna írás."""
    from picasapy.app.photo_ops_transform_mixin import PhotoOpsTransformMixin

    irt: list[str] = []
    jelzes = SimpleNamespace(emit=lambda *_: None)
    nezet = SimpleNamespace(
        _photos=ctl.photos,
        rotationNeedsSelection=jelzes,
        rotationTypeFailed=jelzes,
        _apply_batch=lambda valid, _mutate: irt.extend(p.name for p in valid),
    )
    PhotoOpsTransformMixin._rotate_many(nezet, sorok, 1)
    return irt


class _Celpontok:
    """Egy mérési helyzet parancsonkénti célpontjai."""

    def __init__(self, meres: Any, kifejez: Callable[[Any, str], Any]) -> None:
        self.m = meres
        self.kifejez = kifejez

    def _elem(self, object_name: str) -> Any:
        elem = self.m.host.findChild(self.m.ctl.qobject_tipus, object_name)
        if elem is None:
            raise RuntimeError(f"Hiányzó QML-elem: {object_name}")
        return elem

    def _tiltott(self, object_name: str) -> bool:
        return not bool(self._elem(object_name).property("enabled"))

    def felso_gomb(self, object_name: str) -> str:
        """A csillag vagy forgatás gombja: a vezérlőhöz érkező sorok."""
        if self._tiltott(object_name):
            return "-"
        self.m.ctl.hivasok.clear()
        self._elem(object_name).clicked.emit()
        if len(self.m.ctl.hivasok) != 1:
            raise RuntimeError(f"{object_name}: {self.m.ctl.hivasok!r} hívás")
        muvelet, sorok = self.m.ctl.hivasok[0]
        if muvelet == "csillag":
            return _cella(_nevek(self.m.ctl, sorok))
        return _cella(_forgatas_cel(self.m.ctl, sorok))

    def nyomtatas(self) -> str:
        from picasapy.app.print_controller_source_mixin import (
            PrintControllerSourceMixin,
        )

        if self._tiltott("trayPrintButton"):
            return "-"
        nezet = SimpleNamespace(
            _utlevel=None,
            _tray_source=self.m.ctl._tray_records,
            _photo_source=lambda: self.m.ctl.photos.photos,
            _review_excluded_ids=set(),
        )
        sorok = self.kifejez(self.m.host, "printTargetRows()")
        rekordok = PrintControllerSourceMixin._resolve_records(nezet, sorok)
        return _cella([r.name for r in rekordok])

    def email(self) -> str:
        from picasapy.app.email_controller import EmailController

        if self._tiltott("trayEmailButton"):
            return "-"
        sorok = self.kifejez(self.m.host, "photoActionRows()")
        if not sorok:
            return "ø"
        nezet = SimpleNamespace(
            _tray_source=self.m.ctl._tray_records,
            _photo_source=lambda: self.m.ctl.photos.photos,
        )
        rekordok = EmailController._resolve_records(nezet, sorok)
        return _cella([r.name for r in rekordok])

    def export(self) -> str:
        """Az `ExportDialogs.qml` elágazása: tartott elemmel a tálca, különben a lista."""
        from picasapy.app.export_controller import ExportMixin

        if self._tiltott("trayExportButton"):
            return "-"
        if self.m.ctl.heldCount > 0:
            tetelek = ExportMixin._held_export_items(self.m.ctl)
            return _cella([t.source.name for t in tetelek]) if tetelek else "hiba"
        return _cella(_nevek(self.m.ctl, self.kifejez(self.m.host, "selectedIndexes")))

    def kollazs(self) -> str:
        if self._tiltott("trayCollageButton"):
            return "-"
        return _cella(_nevek(self.m.ctl, self.kifejez(self.m.host, "collageSourceRows()")))

    def film(self) -> str:
        from picasapy.app.create_collage_operations import CollageCreationOperations

        if self._tiltott("trayMovieButton"):
            return "-"
        ctl = self.m.ctl

        class _Forras(CollageCreationOperations):
            _photos = ctl.photos
            heldPaths = ctl.heldPaths

        sorok = self.kifejez(self.m.host, "selectedIndexes")
        return _cella([ut.name for ut in _Forras()._sources_for(sorok)])

    def feltoltes(self) -> str:
        """Nem üres tálcánál a hálózati indítást elfogjuk, üresnél a valódi hibaág fut."""
        if self._tiltott("trayUploadButton"):
            return "-"
        ctl = self.m.ctl
        eredeti = ctl._start_photos_upload
        kuldott: list[str] = []

        def figyelo(utak, *, empty_error="empty_tray"):
            if not utak:
                return eredeti(utak, empty_error=empty_error)
            kuldott.extend(Path(ut).name for ut in utak)
            return True

        ctl._start_photos_upload = figyelo
        try:
            sikeres = ctl.uploadGooglePhotosTray()
        finally:
            del ctl._start_photos_upload
        if sikeres:
            return _cella(kuldott)
        if ctl.photosUploadError != "empty_tray":
            raise RuntimeError(f"Váratlan feltöltési hiba: {ctl.photosUploadError!r}")
        return "hiba"

    def kereses(self) -> str:
        talca = self._elem("trayBar")
        utak = self.kifejez(talca, "locatePaths()")
        return _cella([Path(ut).name for ut in utak])

    def megjelenites(self) -> str:
        host = self.m.host
        host.setProperty("megnyitottSor", -1)
        ures = not host.property("viewerOpen") and not self.kifejez(host, "selectedRows()")
        self.kifejez(host, "nezdEsSzerkeszd()")
        sor = int(host.property("megnyitottSor"))
        if sor < 0:
            return "ø"
        # Kijelölés nélkül a PicasaPy a rács első képét nyitja meg.
        return "racs-eleje" if ures else self.m.ctl.photos.photos[sor].name

    def sor(self, cimke: str) -> str:
        elemek = ",".join(
            f"{e['name']}:{'H' if e['held'] else 'S'}" for e in self.m.ctl.trayItems
        )
        cellak = [
            cimke,
            elemek,
            str(self.m.ctl.heldCount),
            self.felso_gomb("trayStarButton"),
            self.felso_gomb("trayRotateLeft"),
            self.felso_gomb("trayRotateRight"),
            self.nyomtatas(),
            self.email(),
            self.export(),
            self.kollazs(),
            self.film(),
            self.feltoltes(),
            self.kereses(),
            self.megjelenites(),
        ]
        return "|".join(cellak)


def _beallit(host: Any, sorok: list[int], kurzor: int, nezo: int = -1) -> None:
    host.setProperty("viewerOpen", nezo >= 0)
    host.setProperty("viewerIndex", nezo)
    host.setProperty("selectedIndexes", sorok)
    host.setProperty("selectedIndex", kurzor)


def _alaphelyzet(m: Any) -> None:
    """Üres tálca, üres tálca-kijelölés, friss a, b, v rekordok, könyvtárnézet."""
    _beallit(m.host, [], -1)
    m.uj_konyvtar()
    # A `Clear` a tálca saját kijelölését nem törli, az eltávolítás viszont igen.
    m.ctl.holdRows([0])
    m.ctl.selectTrayIndex(0, False, False)
    m.ctl.removeTraySelected()
    if m.ctl.heldCount != 0 or list(m.ctl.traySelectedIndexes):
        raise RuntimeError("A célpontmérés nem tiszta alaphelyzetből indul")


def _helyzetek(m: Any) -> list[tuple[str, Callable[[], None]]]:
    host, ctl = m.host, m.ctl

    def tartva(sorok: list[int], racs: list[int], kurzor: int, nezo: int = -1):
        def lepes() -> None:
            ctl.holdRows(sorok)
            _beallit(host, racs, kurzor, nezo)

        return lepes

    def racs(sorok: list[int], kurzor: int, nezo: int = -1):
        return lambda: _beallit(host, sorok, kurzor, nezo)

    def urites_utan() -> None:
        _beallit(host, [0], 0)
        ctl.clearHeld()

    def csak_szellem() -> None:
        _beallit(host, [0], 0)
        m.torol("a.jpg")

    def szellem_es_tukor() -> None:
        tartva([1], [0], 0)()
        m.torol("b.jpg")

    def talca_sajat_kijelolese() -> None:
        tartva([1], [0], 0)()
        ctl.selectTrayIndex(0, False, False)

    return [
        ("c01_egy_kijelolt", racs([0], 0)),
        ("c02_tartott_es_mas_kijeloles", tartva([0], [1], 1)),
        ("c03_tartott_kijeloles_nelkul", tartva([0], [], -1)),
        ("c04_kurzor_ures_listaval", racs([], 0)),
        ("c05_video_kurzor_ures_listaval", racs([], 2)),
        ("c06_ket_kijelolt", racs([0, 1], 1)),
        ("c07_egy_kijelolt_mas_kurzor", racs([0], 1)),
        ("c08_kep_kijelolt_video_kurzor", racs([0], 2)),
        ("c09_video_kijelolt_kep_kurzor", racs([2], 0)),
        ("c10_kep_es_video", racs([0, 2], 2)),
        ("c11_urites_utan_kijelolessel", urites_utan),
        ("c12_csak_szellem_kijelolessel", csak_szellem),
        ("c13_szellem_es_tukrozott", szellem_es_tukor),
        ("c14_nezo_tartott_elemmel", tartva([0], [], -1, 1)),
        ("c15_nezo_ures_talcaval", racs([], -1, 1)),
        ("c16_nezo_video", racs([], -1, 2)),
        ("c17_nezo_konyvtari_kijelolessel", racs([0], 0, 1)),
        ("c18_talca_sajat_kijelolese", talca_sajat_kijelolese),
    ]


def celpont_tabla(meres: Any, kifejez: Callable[[Any, str], Any]) -> str:
    """A célpontok táblája a Rust tesztbe ágyazott alakban."""
    celpontok = _Celpontok(meres, kifejez)
    sorok = []
    for cimke, lepes in _helyzetek(meres):
        _alaphelyzet(meres)
        lepes()
        sorok.append(celpontok.sor(cimke))
    _beallit(meres.host, [], -1)
    return (
        'pub const PICASAPY_CELPONT_MERES: &str = r###"' + "\n".join(sorok) + '\n"###;\n'
    )


def qml_kifejezes(obj: Any, kifejezes: str) -> Any:
    """QML-kifejezés értéke az elem hatókörében, JSON-on át."""
    from PySide6.QtQml import QQmlEngine, QQmlExpression

    kif = QQmlExpression(
        QQmlEngine.contextForObject(obj), obj, f"JSON.stringify({kifejezes})"
    )
    eredmeny = kif.evaluate()
    if kif.hasError():
        raise RuntimeError(kif.error().toString())
    ertek = eredmeny[0] if isinstance(eredmeny, tuple) else eredmeny
    return json.loads(ertek) if ertek else None
