#!/usr/bin/env python3
"""Az alsó állapotsor futtatott PicasaPy-mérése (#377, #391).

A `formatting_status.status_text` fut, ugyanazzal a hívással, mint a PicasaPy vezérlőjében: a
névtelen kontextus fordítója (`formatting.fordit`), a többes szám az `AppController`
kontextusából, a magyar fordítás (a `picasapy_hu.ts` frissen fordítva) és a magyar területi beállítás. A rekordok
csak a formázó által olvasott mezőket hordozzák. A fájlidőt a PicasaPy `photo_date`
függvénye adja, UTC időzónában; a PicaRust oldalán ezt az index adja.

Egy kijelölt képnél a `formatting_info.photo_info_text` fut (a vezérlő `photoInfo` slotjának
hívása); nyitott nézőnél a vezérlő `viewerInfo` slotja adja a sáv szövegét. A háttérmunka
feliratát a `busy_activity.munka_neve` és `aktivitas_szoveg` adja.

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből:

    PICASAPY_ROOT=<PicasaPy gyökér> python -B crates/pr-app/tests/allapotsor_meres.py \\
        > crates/pr-app/tests/data/allapotsor_picasapy_meres.rs

Bájtra összevetés a beágyazott táblával:

    PICASAPY_ROOT=<PicasaPy gyökér> python -B crates/pr-app/tests/allapotsor_meres.py \\
        --check crates/pr-app/tests/data/allapotsor_picasapy_meres.rs
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from types import SimpleNamespace
from typing import NamedTuple

sys.dont_write_bytecode = True

#: A PicasaPy docstringje szerinti romlott indexsor: a `datetime.fromtimestamp` kivételt ad rá.
ROMLOTT_NS = 10**26


class Kep(NamedTuple):
    """Egy vagy `db` darab egyforma rekord. A `fajlido` UTC időpont vagy `romlott`."""

    meret: int
    felvetel: str | None = None
    fajlido: str | None = "2020-06-15T12:00:00"
    cimkek: str | None = None
    db: int = 1


class Rekord(NamedTuple):
    size: int
    taken_at: str | None
    sort_mtime_ns: int
    keywords: str | None


def _nap(datum: str, meret: int = 2048) -> Kep:
    return Kep(meret, f"{datum}T10:00:00")


#: A felületteszt két mappája (`allapotsor_felulet_tesztek.rs`), képenként ebben a sorrendben.
ALBUM = (
    Kep(1_572_864, "2026-01-02T10:00:00"),
    Kep(2_000_000, "2026-01-02T18:00:00"),
    Kep(3_000_000, "2026-05-18T09:00:00"),
    Kep(4_000_000, "2026-03-15T09:00:00"),
    Kep(500),
    Kep(700_000, "2026-02-15T09:00:00"),
)
MASODIK = (
    Kep(2048, fajlido="2025-03-15T12:00:00"),
    Kep(4096, fajlido="2025-03-20T12:00:00"),
)


def _felulet_esetek() -> list[tuple[str, list[Kep]]]:
    return [
        ("felulet_album", list(ALBUM)),
        ("felulet_masodik", list(MASODIK)),
        ("felulet_keptar", [*ALBUM, *MASODIK]),
        ("felulet_keptar_4_torolve", [*ALBUM[:4], *ALBUM[5:], *MASODIK]),
        ("felulet_0", [ALBUM[0]]),
        ("felulet_1", [ALBUM[1]]),
        ("felulet_0_1", [ALBUM[0], ALBUM[1]]),
        ("felulet_0_2", [ALBUM[0], ALBUM[2]]),
        ("felulet_0_1_2", [ALBUM[0], ALBUM[1], ALBUM[2]]),
    ]


def _nezo_esetek() -> list[tuple[str, list[NezoRekord], int]]:
    """A néző képlistája és a mutatott sora a futtatott PicasaPy slothoz."""
    keptar = [
        NezoRekord(
            f"{sorszam}.jpg", mappa, kep.meret, kep.felvetel, _nanosec(kep.fajlido),
            None, None, kep.cimkek,
        )
        for mappa, kepek in (("album", ALBUM), ("masodik", MASODIK))
        for sorszam, kep in enumerate(kepek)
    ]
    esetek = [(f"keptar_{sor}", keptar, sor) for sor in range(len(keptar))]
    esetek.append(("torolt_utolso", keptar[:-1], len(keptar) - 1))
    esetek.append(("torolt_utolso_utan_balra", keptar[:-1], len(keptar) - 2))
    szurt = [keptar[1], keptar[3], keptar[6]]
    esetek += [(f"szurt_{sor}", szurt, sor) for sor in range(len(szurt))]
    metadatos = list(keptar)
    metadatos[0] = metadatos[0]._replace(width=320, height=240, keywords="csalad, nyar")
    esetek.append(("keptar_0_meta", metadatos, 0))
    esetek.append(("torles_utani_keptar_4", [*keptar[:4], *keptar[5:]], 4))
    behelyezett = NezoRekord(
        "00.jpg", "album", 1, None, _nanosec("2020-06-15T12:00:00"), None, None, None
    )
    esetek.append(("sorszam_elotet_utan", [behelyezett, *keptar], 2))
    esetek.append(("sorszam_elotet_utan_horgony", [behelyezett, *keptar], 3))
    cimkes = NezoRekord(
        "kep.jpg", "/foto/Nyaralás 2026", 826_368, "2026-01-02T10:11:12",
        _nanosec("2020-06-15T12:00:00"), 896, 1344, "AI image, tó",
    )
    esetek.append(("cimkek_a_szamlalo_utan", [keptar[0], cimkes, keptar[1]], 1))
    return esetek


def _esetek() -> list[tuple[str, list[Kep]]]:
    egy_nap = "2026-01-02T10:11:12"
    esetek: list[tuple[str, list[Kep]]] = [
        ("nincs_kep", []),
        ("egy_kep", [Kep(1_572_864, egy_nap)]),
        ("egy_nap_ket_idopont", [Kep(100, "2026-01-02T00:01:00"), Kep(200, "2026-01-02T23:59:59")]),
        ("tartomany", [Kep(20_000_000, "2026-05-18T09:00:00"), Kep(19_322_000, "2026-01-02T08:00:00")]),
        ("tartomany_25_kep", [Kep(1_500_000, egy_nap, db=24), Kep(3_320_000, "2026-05-18T07:00:00")]),
        ("datum_nelkul_kb", [Kep(180_000, fajlido="romlott")]),
        ("datum_nelkul_bajt", [Kep(300, fajlido="romlott")]),
        ("datum_nelkul_mb", [Kep(2_000_000, fajlido="romlott", db=3)]),
        ("datum_nelkul_gb", [Kep(1_610_612_736, fajlido="romlott")]),
        ("fajlido_egy_nap", [Kep(2048, fajlido="2025-03-15T08:00:00", db=2)]),
        ("fajlido_tartomany", [Kep(4096, fajlido="2025-03-20T12:00:00"), Kep(2048, fajlido="2025-03-15T12:00:00")]),
        ("felveteli_ido_elnyomja_a_fajlidot", [Kep(1, "2026-06-01T10:00:00", "2001-01-01T12:00:00"), Kep(1, fajlido="1999-01-01T12:00:00")]),
        ("romlott_fajlido_kimarad", [Kep(1, fajlido="romlott"), Kep(1, fajlido="2024-02-29T12:00:00")]),
        ("ures_felveteli_ido", [Kep(1, "", "2023-08-20T12:00:00")]),
        ("ervenytelen_felveteli_ido", [Kep(1, "0000-00-00T00:00:00")]),
        ("ervenytelen_es_ervenyes", [Kep(1, "0000-00-00T00:00:00"), Kep(1, egy_nap)]),
        ("sok_kep_tagolas_nelkul", [Kep(1000, egy_nap, db=1234)]),
        (
            "cimkek",
            [
                Kep(1, egy_nap, cimkek="AI image"),
                Kep(1, egy_nap, cimkek="nyaralás, AI image"),
                Kep(1, egy_nap, cimkek="Zebra,alma , "),
                Kep(1, egy_nap, cimkek=""),
                Kep(1, egy_nap),
            ],
        ),
        ("cimke_egy_kepen_ketszer", [Kep(1, egy_nap, cimkek="tó,tó, Élet,zaj")]),
        ("cimke_datum_nelkul", [Kep(1, fajlido="romlott", cimkek="tópart")]),
        ("csak_ures_cimke", [Kep(1, egy_nap, cimkek=" , ,")]),
    ]
    # méretfokozatok és a kerekítés feles esetei
    for meret in (
        0, 1, 1023, 1024, 1536, 2560, 3584, 1_048_575, 1_048_576, 1_310_720, 1_835_008,
        39_322_000, 1_073_741_823, 1_073_741_824, 1_099_511_627_775, 1_099_511_627_776,
        5_000_000_000_000,
    ):
        esetek.append((f"meret_{meret}", [Kep(meret, egy_nap)]))
    # a hét minden napja, minden hónap, és néhány szélső év
    datumok = [f"2026-01-{nap:02d}" for nap in range(5, 12)]
    datumok += [f"2026-{honap:02d}-15" for honap in range(1, 13)]
    datumok += ["0999-12-31", "1900-01-01", "1969-12-31", "2000-02-29", "2100-03-01"]
    esetek += [(f"nap_{datum}", [_nap(datum)]) for datum in datumok]
    return esetek + _felulet_esetek()


class Egy(NamedTuple):
    """Egy kijelölt kép. A `fajlido` UTC időpont, `romlott` vagy `nulla` (a korszak kezdete)."""

    eset: str
    nev: str = "IMG_0001.jpg"
    meret: int = 1_572_864
    felvetel: str | None = "2026-01-02T10:11:12"
    fajlido: str = "2020-06-15T12:00:00"
    szelesseg: int | None = 4000
    magassag: int | None = 3000
    cimkek: str | None = None


class KepRekord(NamedTuple):
    name: str
    size: int
    taken_at: str | None
    sort_mtime_ns: int
    width: int | None
    height: int | None
    keywords: str | None


class NezoRekord(NamedTuple):
    name: str
    folder_path: str
    size: int
    taken_at: str | None
    sort_mtime_ns: int
    width: int | None
    height: int | None
    keywords: str | None


def _egy_kep_esetek() -> list[Egy]:
    esetek = [
        Egy("teljes"),
        Egy("egyjegyu_ora", felvetel="2026-03-05T09:05:03"),
        Egy("ejfel", felvetel="2026-12-31T00:00:00"),
        Egy("regi_ev", felvetel="0999-12-31T23:59:59"),
        Egy("allo_kep_bajtban", meret=300, szelesseg=3000, magassag=4000),
        Egy("fajlido", felvetel=None, fajlido="2025-03-15T08:07:06"),
        Egy("ures_felveteli_ido", felvetel="", fajlido="2025-03-15T08:07:06"),
        Egy("nulla_fajlido", felvetel=None, fajlido="nulla"),
        Egy("video_meret_nelkul", nev="film.mp4", felvetel=None, szelesseg=None, magassag=None),
        Egy("csak_szelesseg", magassag=None),
        Egy("nulla_magassag", magassag=0),
        Egy("cimkek", cimkek="nyaralás, tó ,,nyaralás"),
        Egy("ures_cimkek", cimkek=" , "),
        Egy("szokozos_nev", nev="Nyári kép (2).JPG", meret=2_500_000_000),
    ]
    # alakilag hibás felvételi idők: kérdés, marad-e dátum
    hibas = (
        "0000-00-00T00:00:00", "2026-02-30T10:00:00", "2026-01-02T24:00:00",
        "2026-01-02T10:60:00", "2026-01-02 10:11:12", "2026-01-02T10:11",
        "2026-01-02T10:11:12.500", "2026-01-02T10:11:12Z", "2026-01-02T10:11:12+02:00",
        "2026-01-02",
    )
    esetek += [Egy(f"hibas_{sorszam}", felvetel=ido) for sorszam, ido in enumerate(hibas)]
    # a felületteszt képei (`ALBUM` 0. és 4. eleme)
    esetek.append(Egy("felulet_0", "0.jpg", ALBUM[0].meret, ALBUM[0].felvetel, szelesseg=None, magassag=None))
    esetek.append(
        Egy(
            "felulet_0_meta",
            "0.jpg",
            ALBUM[0].meret,
            ALBUM[0].felvetel,
            ALBUM[0].fajlido,
            szelesseg=320,
            magassag=240,
            cimkek="csalad, nyar",
        )
    )
    esetek.append(Egy("felulet_1", "1.jpg", ALBUM[1].meret, ALBUM[1].felvetel, szelesseg=None, magassag=None))
    esetek.append(Egy("felulet_4", "4.jpg", ALBUM[4].meret, None, ALBUM[4].fajlido, szelesseg=None, magassag=None))
    return esetek


#: A háttérmunka szálnevei és a PicaRust megfelelőik; a sorrend a felsorolás sorrendje.
MUNKAK = (
    ("MappakBetoltese", "picasapy-initial-library-feed"),
    ("ModositottMappak", "picasapy-sync-dirty"),
    ("Belyegkepek", "picasapy-thumbnails"),
    ("Arckereses", "picasapy-face-scan"),
)


def _nanosec(fajlido: str | None) -> int:
    if fajlido == "romlott" or fajlido is None:
        return ROMLOTT_NS
    pillanat = datetime.fromisoformat(fajlido).replace(tzinfo=timezone.utc)
    return int(pillanat.timestamp()) * 1_000_000_000


def _rust_szoveg(ertek: str) -> str:
    jelek = []
    for jel in ertek:
        if jel in ('"', "\\"):
            jelek.append("\\" + jel)
        elif jel == " " or (jel.isprintable() and not jel.isspace()):
            jelek.append(jel)
        else:
            jelek.append(f"\\u{{{ord(jel):x}}}")
    return '"' + "".join(jelek) + '"'


def _rust_opcio(ertek: str | None) -> str:
    return "None" if ertek is None else f"Some({_rust_szoveg(ertek)})"


def _rust_szam(ertek: int | None) -> str:
    return "None" if ertek is None else f"Some({ertek})"


def _magyar_forditas(forras: Path, mappa: Path) -> Path:
    """A mért fa `.ts` fájljából fordított `.qm`, hogy a mérés ne régi bináris fordításból menjen."""
    kimenet = mappa / "picasapy_hu.qm"
    subprocess.run(
        [
            str(Path(sys.executable).parent / "pyside6-lrelease"),
            str(forras / "picasapy" / "app" / "i18n" / "picasapy_hu.ts"),
            "-qm",
            str(kimenet),
        ],
        check=True,
        capture_output=True,
    )
    return kimenet


class NezoKepRekord(NamedTuple):
    folder_path: str
    name: str
    size: int
    taken_at: str | None
    sort_mtime_ns: int
    width: int | None
    height: int | None
    keywords: str | None


class NezoRovid(NamedTuple):
    """A képnéző rövid sávjának mérési esete (`viewerInfoShort=True`)."""

    eset: str
    mappa: str
    nev: str
    sorszam: int
    osszes: int
    meret: int
    felvetel: str | None = "2026-01-02T10:11:12"
    fajlido: str = "2020-06-15T12:00:00"
    szelesseg: int | None = 4000
    magassag: int | None = 3000
    cimkek: str | None = None


def _nezo_rovid_esetek() -> list[NezoRovid]:
    return [
        NezoRovid("teljes_tobb_kepen_belul", "Nyaralás", "IMG_0001.jpg", sorszam=2, osszes=5, meret=1_572_864),
        NezoRovid(
            "cimkekkel_mappaban",
            "AI",
            "JonasBen.png",
            sorszam=3,
            osszes=82,
            meret=826_368,
            felvetel="2023-05-10T16:30:05",
            szelesseg=896,
            magassag=1344,
            cimkek="AI image, portrait",
        ),
        NezoRovid(
            "datum_es_meret_nelkul",
            "Videok",
            "film.mp4",
            sorszam=1,
            osszes=2,
            meret=1_572_864,
            felvetel=None,
            fajlido="nulla",
            szelesseg=None,
            magassag=None,
        ),
        NezoRovid(
            "fajlido_bajtban",
            "album",
            "4.jpg",
            sorszam=5,
            osszes=8,
            meret=500,
            felvetel=None,
            fajlido="2020-06-15T12:00:00",
            szelesseg=None,
            magassag=None,
        ),
        NezoRovid(
            "felulet_0",
            "album",
            "0.jpg",
            sorszam=1,
            osszes=8,
            meret=ALBUM[0].meret,
            felvetel=ALBUM[0].felvetel,
            szelesseg=None,
            magassag=None,
        ),
        NezoRovid(
            "felulet_4",
            "album",
            "4.jpg",
            sorszam=5,
            osszes=8,
            meret=ALBUM[4].meret,
            felvetel=None,
            fajlido=ALBUM[4].fajlido,
            szelesseg=None,
            magassag=None,
        ),
    ]


class _PhotosStub:
    def __init__(self) -> None:
        self.photos: list[NezoKepRekord] = []


def _merj(picasapy_root: Path | None = None) -> str:
    gyoker = str(picasapy_root) if picasapy_root is not None else os.environ.get("PICASAPY_ROOT")
    if not gyoker:
        raise SystemExit("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.")
    forras = Path(gyoker).expanduser() / "src"
    sys.path.insert(0, str(forras))
    os.environ["TZ"] = "UTC"
    time.tzset()

    from picasapy.app import (
        busy_activity,
        formatting,
        formatting_info,
        formatting_status,
    )
    from picasapy.app.controller import AppController
    from picasapy.app.controller_content_info_mixin import ContentInfoMixin
    from picasapy.index.photo_date import photo_date
    from PySide6.QtCore import QCoreApplication, QLocale, QObject, QTranslator

    app = QCoreApplication.instance() or QCoreApplication([])
    terulet = QLocale(QLocale.Language.Hungarian, QLocale.Country.Hungary)
    QLocale.setDefault(terulet)
    fordito = QTranslator()
    with tempfile.TemporaryDirectory() as mappa:
        if not fordito.load(str(_magyar_forditas(forras, Path(mappa)))):
            raise SystemExit("A magyar fordítás nem tölthető be.")
    app.installTranslator(fordito)

    def tobbes(szoveg: str, megjegyzes: str, darab: int) -> str:
        return QCoreApplication.translate("AppController", szoveg, megjegyzes, darab)

    sorok = [
        "// Az allapotsor_meres.py futtatott PicasaPy-kimenete (formatting_status.status_text,",
        "// magyar fordítás és magyar területi beállítás). Kézzel ne szerkeszd.",
        "pub struct MeresKep {",
        "    pub db: usize,",
        "    pub meret: u64,",
        "    pub felvetel: Option<&'static str>,",
        "    pub fajlnap: Option<&'static str>,",
        "    pub kulcsszavak: Option<&'static str>,",
        "}",
        "",
        "pub struct MeresSor {",
        "    pub eset: &'static str,",
        "    pub kepek: &'static [MeresKep],",
        "    pub vart: &'static str,",
        "}",
        "",
        "pub const PICASAPY_MERES: &[MeresSor] = &[",
    ]
    for nev, kepek in _esetek():
        rekordok: list[Rekord] = []
        tetelek: list[str] = []
        for kep in kepek:
            rekord = Rekord(kep.meret, kep.felvetel, _nanosec(kep.fajlido), kep.cimkek)
            rekordok += [rekord] * kep.db
            try:
                fajlnap = photo_date(rekord._replace(taken_at=None))[:10]
            except (OSError, ValueError, OverflowError):
                fajlnap = None
            tetelek.append(
                f"MeresKep {{ db: {kep.db}, meret: {kep.meret}, "
                f"felvetel: {_rust_opcio(kep.felvetel)}, fajlnap: {_rust_opcio(fajlnap)}, "
                f"kulcsszavak: {_rust_opcio(kep.cimkek)} }}"
            )
        vart = formatting_status.status_text(rekordok, terulet, formatting.fordit, tobbes)
        sorok.append(
            f"    MeresSor {{ eset: {_rust_szoveg(nev)}, kepek: &[{', '.join(tetelek)}], "
            f"vart: {_rust_szoveg(vart)} }},"
        )
    sorok.append("];")
    sorok += _egy_kep_tabla(terulet, formatting, formatting_info, photo_date)
    sorok += _nezo_tabla()
    sorok += _nezo_rovid_tabla(forras, QCoreApplication, QObject, AppController, ContentInfoMixin, photo_date)
    sorok += _kollazs_tabla(forras, QCoreApplication)
    sorok += _munka_tabla(busy_activity)
    sorok += _index_cimke_tabla(
        forras, terulet, formatting, formatting_info, formatting_status, tobbes
    )
    return "\n".join(sorok) + "\n"


def _egy_kep_tabla(terulet, formatting, formatting_info, photo_date) -> list[str]:
    sorok = [
        "",
        "pub struct EgyKepSor {",
        "    pub eset: &'static str,",
        "    pub nev: &'static str,",
        "    pub meret: u64,",
        "    pub felvetel: Option<&'static str>,",
        "    pub fajlido: Option<&'static str>,",
        "    pub fajlido_pozitiv: bool,",
        "    pub szelesseg: Option<u32>,",
        "    pub magassag: Option<u32>,",
        "    pub kulcsszavak: Option<&'static str>,",
        "    pub vart: &'static str,",
        "}",
        "",
        "pub const PICASAPY_EGY_KEP: &[EgyKepSor] = &[",
    ]
    for kep in _egy_kep_esetek():
        ns = 0 if kep.fajlido == "nulla" else _nanosec(kep.fajlido)
        rekord = KepRekord(
            kep.nev, kep.meret, kep.felvetel, ns, kep.szelesseg, kep.magassag, kep.cimkek
        )
        fajlido = photo_date(rekord._replace(taken_at=None))[:19]
        vart = formatting_info.photo_info_text(rekord, terulet, formatting.fordit)
        sorok.append(
            f"    EgyKepSor {{ eset: {_rust_szoveg(kep.eset)}, nev: {_rust_szoveg(kep.nev)}, "
            f"meret: {kep.meret}, felvetel: {_rust_opcio(kep.felvetel)}, "
            f"fajlido: {_rust_opcio(fajlido)}, fajlido_pozitiv: {str(ns > 0).lower()}, "
            f"szelesseg: {_rust_szam(kep.szelesseg)}, magassag: {_rust_szam(kep.magassag)}, "
            f"kulcsszavak: {_rust_opcio(kep.cimkek)}, vart: {_rust_szoveg(vart)} }},"
        )
    sorok.append("];")
    return sorok


def _nezo_tabla() -> list[str]:
    from picasapy.app.controller import AppController
    from picasapy.app.controller_content_info_mixin import ContentInfoMixin

    sorok = ["", "pub const PICASAPY_NEZO: &[(&str, &str)] = &["]
    for eset, rekordok, sor in _nezo_esetek():
        vezerlo = SimpleNamespace(
            _photos=SimpleNamespace(photos=rekordok),
            szamlalo_szoveg=AppController.szamlalo_szoveg,
        )
        vart = ContentInfoMixin.viewerInfo(vezerlo, sor)
        sorok.append(f"    ({_rust_szoveg(eset)}, {_rust_szoveg(vart)}),")
    sorok.append("];")
    return sorok


def _nezo_rovid_tabla(
    forras: Path, QCoreApplication, QObject, AppController, ContentInfoMixin, photo_date
) -> list[str]:
    class _NezoVezerlo(ContentInfoMixin, QObject):
        def __init__(self) -> None:
            super().__init__()
            self._photos = _PhotosStub()

        szamlalo_szoveg = staticmethod(AppController.szamlalo_szoveg)

    vezerlo = _NezoVezerlo()
    sorok = [
        "",
        "pub struct NezoRovidSor {",
        "    pub eset: &'static str,",
        "    pub mappa: &'static str,",
        "    pub nev: &'static str,",
        "    pub sorszam: usize,",
        "    pub osszes: usize,",
        "    pub meret: u64,",
        "    pub felvetel: Option<&'static str>,",
        "    pub fajlido: Option<&'static str>,",
        "    pub fajlido_pozitiv: bool,",
        "    pub szelesseg: Option<u32>,",
        "    pub magassag: Option<u32>,",
        "    pub kulcsszavak: Option<&'static str>,",
        "    pub vart: &'static str,",
        "}",
        "",
        "pub const PICASAPY_NEZO_ROVID: &[NezoRovidSor] = &[",
    ]
    for eset in _nezo_rovid_esetek():
        ns = 0 if eset.fajlido == "nulla" else _nanosec(eset.fajlido)
        rekord = NezoKepRekord(
            f"/keptar/{eset.mappa}",
            eset.nev,
            eset.meret,
            eset.felvetel,
            ns,
            eset.szelesseg,
            eset.magassag,
            eset.cimkek,
        )
        masik = NezoKepRekord(f"/keptar/{eset.mappa}", "masik.jpg", 100, None, 0, None, None, None)
        vezerlo._photos.photos = [masik] * eset.osszes
        vezerlo._photos.photos[eset.sorszam - 1] = rekord
        vezerlo.setViewerInfoShort(False)
        hosszu = vezerlo.viewerInfo(eset.sorszam - 1)
        if not hosszu.startswith(f"{eset.mappa} > ") or f"({eset.osszes} / {eset.sorszam})" not in hosszu:
            raise AssertionError(f"A hosszú néző-alak hibás ({eset.eset}): {hosszu!r}")
        vezerlo.setViewerInfoShort(True)
        vart = vezerlo.viewerInfo(eset.sorszam - 1)
        if f"{eset.mappa} > " in vart or f"({eset.osszes} / {eset.sorszam})" in vart:
            raise AssertionError(f"A rövid néző-alakban maradt előtag/számláló ({eset.eset}): {vart!r}")
        fajlido = photo_date(rekord._replace(taken_at=None))[:19]
        sorok.append(
            f"    NezoRovidSor {{ eset: {_rust_szoveg(eset.eset)}, mappa: {_rust_szoveg(eset.mappa)}, "
            f"nev: {_rust_szoveg(eset.nev)}, sorszam: {eset.sorszam}, osszes: {eset.osszes}, "
            f"meret: {eset.meret}, felvetel: {_rust_opcio(eset.felvetel)}, "
            f"fajlido: {_rust_opcio(fajlido)}, fajlido_pozitiv: {str(ns > 0).lower()}, "
            f"szelesseg: {_rust_szam(eset.szelesseg)}, magassag: {_rust_szam(eset.magassag)}, "
            f"kulcsszavak: {_rust_opcio(eset.cimkek)}, vart: {_rust_szoveg(vart)} }},"
        )
    sorok.append("];")
    return sorok


def _kollazs_tabla(forras: Path, QCoreApplication) -> list[str]:
    tray_bar_qml = (forras / "picasapy" / "app" / "qml" / "PicasaPy" / "TrayBar.qml").read_text(
        encoding="utf-8"
    )
    kulcs = "Waiting for the collage to be created…"
    if f'qsTr("{kulcs}")' not in tray_bar_qml:
        raise AssertionError("A TrayBar.qml-ben nem található a collageWaitText kulcsa.")
    vart = QCoreApplication.translate("TrayBar", kulcs)
    return ["", f"pub const PICASAPY_KOLLAZS_VARAKOZAS: &str = {_rust_szoveg(vart)};"]


def _munka_tabla(busy_activity) -> list[str]:
    """A munkanevek, és a felirat egy, két és négy futó munkánál (a legfrissebb az utolsó)."""
    nevek = [(nev, busy_activity.munka_neve(szal)) for nev, szal in MUNKAK]
    sorok = ["", "pub const PICASAPY_MUNKANEVEK: &[(&str, &str)] = &["]
    sorok += [f"    ({_rust_szoveg(nev)}, {_rust_szoveg(felirat)})," for nev, felirat in nevek]
    sorok += ["];", "", "pub const PICASAPY_MUNKAFELIRATOK: &[(usize, &str)] = &["]
    for db in (1, 2, 4):
        felirat = busy_activity.aktivitas_szoveg([felirat for _, felirat in nevek[:db]])
        sorok.append(f"    ({db}, {_rust_szoveg(felirat)}),")
    sorok.append("];")
    return sorok


def _referencia_sav_keszit(picasapy: Path, kimenet: Path) -> None:
    """A PicasaPy offscreen kollázs-várakozó állapotsorának sávképe."""
    import shutil

    src = str(picasapy.expanduser().resolve() / "src")
    if src not in sys.path:
        sys.path.insert(0, src)
    kimenet.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="allapotsor-ref-") as munka_str:
        munka = Path(munka_str)
        os.environ["QT_QPA_PLATFORM"] = "offscreen"
        os.environ["QT_QUICK_BACKEND"] = "software"
        os.environ["QML_DISABLE_DISK_CACHE"] = "1"
        os.environ["QT_QPA_PLATFORMTHEME"] = ""
        for kulcs, nev in (
            ("HOME", "home"),
            ("XDG_DATA_HOME", "xdg_data"),
            ("XDG_CACHE_HOME", "xdg_cache"),
            ("XDG_CONFIG_HOME", "xdg_config"),
        ):
            mappa = munka / nev
            mappa.mkdir(parents=True, exist_ok=True)
            os.environ[kulcs] = str(mappa)
        keptar = munka / "keptar"
        (keptar / "album").mkdir(parents=True)
        from PIL import Image

        Image.new("RGB", (120, 90), (70, 110, 160)).save(keptar / "album" / "0.jpg", "JPEG", quality=92)
        (munka / "xdg_config" / "picasapy").mkdir(parents=True, exist_ok=True)
        (munka / "xdg_config" / "picasapy" / "WatchedFolders.txt").write_text(str(keptar) + "\n", encoding="utf-8")

        from picasapy.app import application as app_mod
        from picasapy.app.application_services import _indulasi_idovonal
        from picasapy.app.application_startup_state import _startup_step_read_arguments
        from picasapy.app.quick_view import parse_launch_arguments
        from picasapy.index import open_index
        from picasapy.index.sync import sync_tree
        from PySide6.QtCore import QObject, QPointF, QSettings, Qt
        from PySide6.QtGui import QGuiApplication

        QGuiApplication.setAttribute(Qt.ApplicationAttribute.AA_DontUseNativeDialogs)
        app_mod.allitsd_be_a_stilust()
        qt_app = QGuiApplication.instance() or QGuiApplication(["picasapy", str(keptar)])
        qt_app.setApplicationName("PicasaPy")
        qt_app.setOrganizationName("PicasaPy")
        app_mod._install_ui_font(qt_app)
        if app_mod._install_translator(qt_app, "hu") is None:
            raise RuntimeError("a magyar fordítás nem tölthető be")
        settings = QSettings("PicasaPy", "PicasaPy")
        settings.setValue("general/language", "hu")
        settings.setValue("general/language_asked", True)
        settings.sync()

        argv = ["picasapy", str(keptar)]
        elso = _startup_step_read_arguments(argv, None)
        timeline, argv = _indulasi_idovonal(elso.argv)
        launch_arguments = parse_launch_arguments(argv)
        state = app_mod._startup_step_prepare_state(elso, argv, timeline, launch_arguments, argv)
        state.app = qt_app
        state.early_error_log = munka / "early.log"
        app_mod._startup_step_prepare_storage(state, bootstrap_storage=lambda: app_mod._bootstrap_storage())
        state.startup_status.finish()
        state.roots = (str(keptar),)
        app_mod._startup_step_prepare_index_and_main_controller(state)
        app_mod._startup_step_create_edit_and_file_controllers(state)
        app_mod._startup_step_create_library_controllers(state)
        app_mod._startup_step_create_qml_engine(state)
        app_mod._startup_step_register_qml_context(state)
        if app_mod._startup_step_load_qml(state) is not None:
            raise RuntimeError("a Main.qml betöltése sikertelen")
        ablak = state.engine.rootObjects()[0]
        ablak.resize(1000, 680)
        ablak.show()
        with open_index(state.data_dir / "index.db") as conn:
            sync_tree(conn, keptar)
        kesz = [False]
        state.controller.syncFinished.connect(lambda: kesz.__setitem__(0, True))
        state.controller.start()
        hatarido = time.monotonic() + 20.0
        while not kesz[0] and time.monotonic() < hatarido:
            qt_app.processEvents()
            time.sleep(0.02)
        try:
            state.controller.setStatusActivityEnabled(False)
            state.controller._set_rendering(True)
            for _ in range(10):
                qt_app.processEvents()
                time.sleep(0.02)
            bar = ablak.findChild(QObject, "trayInfoBar")
            bar_pos = bar.mapToScene(QPointF(0, 0))
            kep = ablak.grabWindow()
            kep.copy(0, int(bar_pos.y()), 1000, int(bar.property("height"))).save(
                str(kimenet / "picasapy-kollazs-varakozas-sav.png")
            )
        finally:
            state.controller.shutdown()
            state.screen_capture_controller.shutdown()
            state.edit_controller.cancelPendingPreview()
            state.edit_controller.waitForBackgroundWorkers(2.0)
            app_mod._shutdown_application_qml(state, 0)
            shutil.rmtree(munka, ignore_errors=True)


def _index_cimke_tabla(
    _forras: Path, terulet, formatting, formatting_info, formatting_status, tobbes
) -> list[str]:
    """Valódi JPEG és `.picasa.ini` szinkronból mért PicasaPy rács- és nézőszövegek (#500)."""
    from picasapy.index import open_index, photos_in_folder
    from picasapy.index.sync import sync_tree
    from picasapy.metadata.iptc_writer import write_iptc_keywords
    from PIL import Image

    kepek: tuple[tuple[str, tuple[str, ...]], ...] = (
        ("csak_iptc.jpg", ("család", "nyár")),
        ("csak_ini.jpg", ()),
        ("iptc_es_ini.jpg", ("iptc_egy", "iptc_kettő")),
    )
    ini_szoveg = "[csak_ini.jpg]\nkeywords=ősz, tél\n[iptc_es_ini.jpg]\nkeywords=ini_felulirando\n"
    esetek: tuple[tuple[str, tuple[str, ...], bool], ...] = (
        ("csak_iptc", ("csak_iptc.jpg",), True),
        ("csak_ini", ("csak_ini.jpg",), True),
        ("iptc_es_ini", ("iptc_es_ini.jpg",), True),
        ("mindharom", ("csak_iptc.jpg", "csak_ini.jpg", "iptc_es_ini.jpg"), False),
    )

    with tempfile.TemporaryDirectory() as ide:
        gyoker = Path(ide).resolve()
        album = gyoker / "album"
        album.mkdir()
        exif = Image.Exif()
        exif.get_ifd(0x8769)[0x9003] = "2025:03:15 12:00:00"

        mintak: list[tuple[str, str]] = []
        for nev, iptc in kepek:
            ut = album / nev
            Image.new("RGB", (8, 8), (80, 120, 160)).save(ut, "JPEG", quality=90, exif=exif)
            if iptc and not write_iptc_keywords(ut, iptc):
                raise RuntimeError(f"Nem írhatók az IPTC-kulcsszavak: {nev}")
            os.utime(ut, (1_742_040_000, 1_742_040_000))
            mintak.append((nev, ut.read_bytes().hex()))
        (album / ".picasa.ini").write_text(ini_szoveg, encoding="utf-8")

        with open_index(gyoker / "index.sqlite") as conn:
            sync_tree(conn, gyoker)
            rekordok = {r.name: r for r in photos_in_folder(conn, album)}

    sorok = [
        "",
        "pub struct IndexKepMinta {",
        "    pub nev: &'static str,",
        "    pub hexa: &'static str,",
        "}",
        "",
        "pub struct IndexCimkeSor {",
        "    pub eset: &'static str,",
        "    pub kepek: &'static [&'static str],",
        "    pub vart_racs: &'static str,",
        "    pub vart_nezo: Option<&'static str>,",
        "}",
        "",
        f"pub const PICASAPY_INDEX_INI: &str = {_rust_szoveg(ini_szoveg)};",
        "",
        "pub const PICASAPY_INDEX_KEPEK: &[IndexKepMinta] = &[",
    ]
    for nev, hexa in mintak:
        sorok.append(f"    IndexKepMinta {{ nev: {_rust_szoveg(nev)}, hexa: {_rust_szoveg(hexa)} }},")
    sorok += ["];", "", "pub const PICASAPY_INDEX_CIMKEK: &[IndexCimkeSor] = &["]
    for eset, nevek, egy_kep in esetek:
        kivalasztott = [rekordok[nev] for nev in nevek]
        vart_racs = formatting_status.status_text(kivalasztott, terulet, formatting.fordit, tobbes)
        vart_nezo = (
            formatting_info.photo_info_text(kivalasztott[0], terulet, formatting.fordit)
            if egy_kep
            else None
        )
        nevek_rust = ", ".join(_rust_szoveg(nev) for nev in nevek)
        sorok.append(
            f"    IndexCimkeSor {{ eset: {_rust_szoveg(eset)}, kepek: &[{nevek_rust}], "
            f"vart_racs: {_rust_szoveg(vart_racs)}, vart_nezo: {_rust_opcio(vart_nezo)} }},"
        )
    sorok.append("];")
    return sorok


def main() -> int:
    elemzo = argparse.ArgumentParser(description=__doc__)
    elemzo.add_argument("--check", type=Path, help="a beágyazott tábla, amellyel össze kell vetni")
    elemzo.add_argument("--picasapy", type=Path, help="a PicasaPy munkafa gyökere (alapból PICASAPY_ROOT)")
    elemzo.add_argument("--kep-kimenet", type=Path, help="a PicasaPy offscreen állapotsor-referenciák mappája")
    kapcsolok = elemzo.parse_args()
    if kapcsolok.kep_kimenet is not None:
        gyoker = kapcsolok.picasapy or Path(os.environ.get("PICASAPY_ROOT", ""))
        if not str(gyoker):
            raise SystemExit("Állítsd be a PICASAPY_ROOT változót vagy a --picasapy kapcsolót.")
        _referencia_sav_keszit(gyoker, kapcsolok.kep_kimenet)
        return 0
    tabla = _merj(kapcsolok.picasapy)
    if kapcsolok.check is None:
        sys.stdout.write(tabla)
        return 0
    if kapcsolok.check.read_text(encoding="utf-8") != tabla:
        print("A beágyazott tábla eltér a futtatott PicasaPy kimenetétől.", file=sys.stderr)
        return 1
    print("A tábla egyezik a futtatott PicasaPy kimenetével.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
