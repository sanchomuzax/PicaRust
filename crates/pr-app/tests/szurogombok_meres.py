#!/usr/bin/env python3
"""A PicasaPy csillag-, arc- és filmgombjának fej nélküli mérése (#268).

A mérés parancsa a PicasaPy saját `.venv`-jével:

    PICASAPY_ROOT=/ut/a/PicasaPy /ut/a/PicasaPy/.venv/bin/python -B \
        crates/pr-app/tests/szurogombok_meres.py

A kimenet első sora a mért PicasaPy-fa commitja. A szkript ideiglenes mappába mintaképtárat ír, az
indexet a PicasaPy `sync_tree`-jével építi, majd a valódi `AppController`-en játssza le a
jeleneteket. A gombnyomás a `ToolbarFilterControls.qml` kapcsoló-szabályát követi (a bekapcsolt
gomb újabb nyomása `clearButtonFilter`, különben a gomb saját `show...` hívása); a szkript
ellenőrzi, hogy a QML még ezt a szabályt tartalmazza.

Három tábla készül: a képek jellemzői, a kereső találatai (`search_photos`, a vezérlőtől és a
gomboktól függetlenül; ez a Rust-modell bemenete) és a jelenetek várt kimenete.

A mérce az eredeti Picasa. A PicasaPy egy ponton eltér tőle: a névjegy nélküli mappa arcait az
arcgomb kihagyja. A szkript ezért a jeleneteket kétszer játssza le: a változatlan PicasaPy-n, és
úgy, hogy ez az egy kivétel ki van kapcsolva. A várt kimenet a második; ahol a kettő eltér, a sor
megjegyzést kap.

A táblákat és a műveletsorokat a `src/szurogombok_tesztek.rs` tartalmával veti össze, eltérésnél
1-gyel lép ki. A `--kiir` kapcsoló csak kiírja a mért táblákat, összevetés nélkül.
A PicasaPy munkafájába nem ír.
"""

from __future__ import annotations

import contextlib
import os
import re
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path

sys.dont_write_bytecode = True

ELSO_IDO = 1_600_000_000
NAP_MP = 86_400
ARC_TEGLALAP = "rect64(3f845bcb59418507)"
MASIK_TEGLALAP = "rect64(1000200030004000)"
NEVTELEN_ARC = "ffffffffffffffff"
ISMERT_NEV = "1111111111111111"
MASIK_NEV = "2222222222222222"
ISMERETLEN_ID = "9999999999999999"
ELTERES = "eltér a PicasaPy-tól, az eredeti szerint"


def _arc(*azonositok: str) -> str:
    teglalapok = (ARC_TEGLALAP, MASIK_TEGLALAP)
    return "faces=" + ";".join(f"{t},{a}" for t, a in zip(teglalapok, azonositok))


# mappa -> (névjegyek [Contacts2], fájlnév -> ini-sorok)
KEPTAR: dict[str, tuple[dict[str, str], dict[str, tuple[str, ...]]]] = {
    "Zeta": (
        {ISMERT_NEV: "Teszt Elek"},
        {"z.jpg": ("star=yes", "caption=zqkeres", _arc(ISMERT_NEV))},
    ),
    "alma": (
        {MASIK_NEV: "Minta Anna"},
        {
            # a nagybetűs név a kisbetűs elé kerül: a rendezés bájtonkénti
            "B.jpg": ("star=yes", "caption=zqkeres", _arc(MASIK_NEV)),
            "a.jpg": ("caption=zqkeres", _arc(NEVTELEN_ARC)),
            "c.jpg": ("star=yes", "caption=zqmasik", _arc(NEVTELEN_ARC)),
            "d.jpg": ("caption=zqkeres",),
            "e.jpg": (_arc(MASIK_NEV, NEVTELEN_ARC),),
            "f.mp4": ("caption=zqkeres",),
            "g.avi": ("star=yes",),
            "k.jpg": (_arc(ISMERETLEN_ID),),
            "á.jpg": ("star=yes",),
        },
    ),
    "alma-2": ({}, {"h.jpg": ("star=yes", "caption=zqmasik"), "v.mov": ()}),
    "alma/belso": ({}, {"i.jpg": ("star=yes",)}),
    "nevtelen": (
        {},
        {
            "m.jpg": ("star=yes", _arc(NEVTELEN_ARC)),
            "n.jpg": ("caption=zqkeres", _arc(NEVTELEN_ARC)),
            "o.jpg": (_arc(ISMERETLEN_ID),),
        },
    ),
}

SZOVEGEK = {
    "zqkeres": "zqkeres",
    "zqmasik": "zqmasik",
    "nincs": "zqnincsilyen",
    "ures": "",
    "szokozok": "   ",
    "python_szokozok": "\x1c\xa0　\x1f",
    "korulvett": "  zqkeres \xa0",
    "pontok": "...",
}

JELENETEK: tuple[tuple[str, str], ...] = (
    ("kezdet", ""),
    ("csillag_onallo", "nyom:starred"),
    ("arc_onallo", "nyom:faces"),
    ("video_onallo", "nyom:videos"),
    ("csillag_ki_kereses_nelkul", "nyom:starred nyom:starred"),
    ("arc_ki_kereses_nelkul", "nyom:faces nyom:faces"),
    ("video_ki_kereses_nelkul", "nyom:videos nyom:videos"),
    ("csillagbol_arcra", "nyom:starred nyom:faces"),
    ("arcbol_videora", "nyom:faces nyom:videos"),
    ("videobol_csillagra", "nyom:videos nyom:starred"),
    ("csere_utan_ki", "nyom:starred nyom:faces nyom:faces"),
    ("gombki_kereses_nelkul", "nyom:starred gombki"),
    ("gombki_gomb_nelkul", "gombki"),
    ("kereses", "keres:zqkeres"),
    ("masik_kereses", "keres:zqmasik"),
    ("nincs_talalat", "keres:nincs"),
    ("csak_irasjelek", "keres:pontok"),
    ("kereses_csillag", "keres:zqkeres nyom:starred"),
    ("kereses_arc", "keres:zqkeres nyom:faces"),
    ("kereses_video", "keres:zqkeres nyom:videos"),
    ("kereses_gombcsere", "keres:zqkeres nyom:starred nyom:faces"),
    ("kereses_gomb_ki", "keres:zqkeres nyom:starred nyom:starred"),
    ("kereses_gombki", "keres:zqkeres nyom:faces gombki"),
    ("kereses_gombki_gomb_nelkul", "keres:zqkeres gombki"),
    ("kereses_gomb_ki_majd_vissza", "keres:zqkeres nyom:videos nyom:videos nyom:videos"),
    ("gomb_utan_kereses", "nyom:starred keres:zqkeres"),
    ("gomb_utan_kereses_gombki", "nyom:videos keres:zqkeres gombki"),
    ("gomb_kereses_torles", "nyom:starred keres:zqkeres keres:ures"),
    ("kereses_gomb_torles", "keres:zqkeres nyom:faces keres:ures"),
    ("kereses_torles_gomb_nelkul", "keres:zqkeres keres:ures"),
    ("gomb_ures_kereses", "nyom:starred keres:ures"),
    ("gomb_szokoz_kereses", "nyom:videos keres:szokozok"),
    ("gomb_python_szokoz_kereses", "nyom:faces keres:python_szokozok"),
    ("szokoz_kereses_gomb_nelkul", "keres:szokozok"),
    ("korulvett_szoveg_gombbal", "keres:korulvett nyom:starred"),
    ("szovegcsere_gombbal", "keres:zqkeres nyom:starred keres:zqmasik"),
    ("gomb_nincs_talalat", "nyom:starred keres:nincs"),
    ("gomb_csak_irasjelek", "nyom:starred keres:pontok"),
    ("mindent_torol_keresesbol", "keres:zqkeres nyom:starred mindki"),
    ("mindent_torol_gombbol", "nyom:faces mindki"),
    ("mindent_torol_utan_kereses", "nyom:starred mindki keres:zqkeres"),
    ("gomb_ki_utan_kereses", "nyom:starred nyom:starred keres:zqkeres"),
    ("keresben_gomb_ki_utan_torles", "keres:zqkeres nyom:starred nyom:starred keres:ures"),
)


def _git(gyoker: Path, *parameterek: str) -> str:
    parancs = ["git", "--no-optional-locks", "-C", str(gyoker), *parameterek]
    return subprocess.run(parancs, check=True, capture_output=True, text=True).stdout.strip()


def _commit(gyoker: Path) -> str:
    """A mért PicasaPy-fa commitja; a módosított forrásfát külön jelzi."""
    commit = _git(gyoker, "rev-parse", "HEAD")
    if _git(gyoker, "status", "--porcelain", "--", "src"):
        return f"{commit} (módosított forrásfa)"
    return commit


def _ellenoriz_qml(gyoker: Path) -> None:
    qml = (gyoker / "src/picasapy/app/qml/PicasaPy/ToolbarFilterControls.qml").read_text(
        encoding="utf-8"
    )
    for gomb, hivas in (
        ("starred", "showStarred"),
        ("faces", "showFacesOnly"),
        ("videos", "showVideosOnly"),
    ):
        allapot = re.search(rf'buttonFilterName === "{gomb}"', qml)
        kapcsolo = re.search(
            rf"\?\s*controller\.clearButtonFilter\(\)\s*:\s*controller\.{hivas}\(\)", qml
        )
        if allapot is None or kapcsolo is None:
            raise RuntimeError(f"A QML kapcsoló-szabálya megváltozott: {gomb}")


def _kepeket_ir(keptar: Path) -> None:
    from PIL import Image

    for mappa, (nevjegyek, fajlok) in KEPTAR.items():
        cel = keptar / mappa
        cel.mkdir(parents=True, exist_ok=True)
        sorok: list[str] = []
        if nevjegyek:
            sorok.append("[Contacts2]")
            sorok.extend(f"{azon}={nev};;" for azon, nev in nevjegyek.items())
        for nev, ini in fajlok.items():
            if Path(nev).suffix == ".jpg":
                # a PicasaPy alapból csak a nagy képeket mutatja (60000 px² fölött)
                Image.new("RGB", (320, 240), (90, 120, 150)).save(cel / nev, "JPEG")
            else:
                (cel / nev).write_bytes(b"video")
            if ini:
                sorok.append(f"[{nev}]")
                sorok.extend(ini)
        if sorok:
            (cel / ".picasa.ini").write_text("\n".join(sorok) + "\n", encoding="utf-8")
    _idoket_rogzit(keptar)


def _idoket_rogzit(keptar: Path) -> None:
    """A könyvtárnézet mappasorrendje dátumfüggő: minden mappa saját, rögzített napot kap."""
    for sorszam, (mappa, (_, fajlok)) in enumerate(KEPTAR.items()):
        ido = ELSO_IDO + sorszam * NAP_MP
        for nev in fajlok:
            os.utime(keptar / mappa / nev, (ido, ido))
    for sorszam, mappa in enumerate(KEPTAR):
        ido = ELSO_IDO + sorszam * NAP_MP
        os.utime(keptar / mappa, (ido, ido))


def _relativ(keptar: Path, foto) -> str:
    return (Path(foto.folder_path) / foto.name).relative_to(keptar).as_posix()


def _jellemzo_tabla(keptar: Path, rekordok: dict, sorrend: list[str]) -> str:
    from picasapy.ini import ContactNameResolver, load_document, parse_faces

    feloldo = ContactNameResolver(None)
    sorok = []
    for ut in sorrend:
        rekord = rekordok[ut]
        ini = Path(rekord.folder_path) / ".picasa.ini"
        megnevezett = megnevezetlen = 0
        nevek: dict[str, str] = {}
        if ini.is_file():
            dokumentum = load_document(ini)
            nevek = feloldo.names_by_id(dokumentum)
            szakasz = dokumentum.section(rekord.name)
            for arc in parse_faces((szakasz.get("faces") if szakasz else None) or ""):
                if arc.is_identified and arc.contact_id.casefold() in nevek:
                    megnevezett += 1
                else:
                    megnevezetlen += 1
        sorok.append(
            f"{ut}|{'igen' if rekord.star else 'nem'}|{rekord.kind}|{megnevezett}|"
            f"{megnevezetlen}|{'igen' if nevek else 'nem'}"
        )
    return "".join(sor + "\n" for sor in sorok)


def _lep(vezerlo, lepes: str) -> None:
    if lepes.startswith("nyom:"):
        gomb = lepes.removeprefix("nyom:")
        if vezerlo.buttonFilterName == gomb:
            vezerlo.clearButtonFilter()
            return
        {
            "starred": vezerlo.showStarred,
            "faces": vezerlo.showFacesOnly,
            "videos": vezerlo.showVideosOnly,
        }[gomb]()
    elif lepes.startswith("keres:"):
        vezerlo.search(SZOVEGEK[lepes.removeprefix("keres:")])
    elif lepes == "gombki":
        vezerlo.clearButtonFilter()
    elif lepes == "mindki":
        vezerlo.clearFilter()
    else:
        raise RuntimeError(f"Ismeretlen lépés: {lepes}")


def _indexet_epit(ideiglenes: Path) -> tuple[Path, Path, dict]:
    from picasapy.index import all_photos, open_index, sync_tree

    keptar = ideiglenes / "keptar"
    _kepeket_ir(keptar)
    adatbazis = ideiglenes / "index.db"
    with open_index(adatbazis) as kapcsolat:
        sync_tree(kapcsolat, keptar)
        rekordok = {_relativ(keptar, r): r for r in all_photos(kapcsolat)}
    return keptar, adatbazis, rekordok


def _keresoszovegek() -> tuple[str, ...]:
    """A jelenetek nem üres keresőszövegei a vezérlő levágásával, előfordulási sorrendben."""
    beirt = (
        SZOVEGEK[lepes.removeprefix("keres:")].strip()
        for _, lepesek in JELENETEK
        for lepes in lepesek.split()
        if lepes.startswith("keres:")
    )
    return tuple(dict.fromkeys(szoveg for szoveg in beirt if szoveg))


def _talalat_tabla(keptar: Path, adatbazis: Path) -> str:
    """A kereső saját találatai, a vezérlő nézetét és a gombokat megkerülve."""
    from picasapy.index import open_index, search_photos

    sorok = []
    with open_index(adatbazis) as kapcsolat:
        for szoveg in _keresoszovegek():
            utak = (_relativ(keptar, foto) for foto in search_photos(kapcsolat, szoveg))
            sorok.append(f"{szoveg}|{','.join(utak)}")
    return "".join(sor + "\n" for sor in sorok)


def _jatssz(keptar: Path, adatbazis: Path, munkamappa: Path) -> dict[str, str]:
    """Minden jelenet új vezérlőn fut; jelenet -> `nézet|gomb|keresőszöveg|látott képek`."""
    from PySide6.QtCore import QCoreApplication, QSettings, QThreadPool

    from picasapy.app.controller import AppController
    from picasapy.app.thumbnail_provider import ThumbnailProvider
    from picasapy.app.worker_thread import wait_for_all_background_workers
    from picasapy.thumbs import ThumbnailCache

    munkamappa.mkdir()
    kimenetek: dict[str, str] = {}
    elok = []
    for nev, lepesek in JELENETEK:
        szolgaltato = ThumbnailProvider(ThumbnailCache(munkamappa / "belyeg", size=32))
        beallitas = QSettings(str(munkamappa / f"{nev}.ini"), QSettings.Format.IniFormat)
        vezerlo = AppController(adatbazis, (str(keptar),), szolgaltato, settings=beallitas)
        # a futó programban mindig van kiválasztott mappa, ide tér vissza a szűrés kikapcsolása
        vezerlo.selectFolder(str(keptar / "alma"))
        for lepes in lepesek.split():
            _lep(vezerlo, lepes)
            QCoreApplication.processEvents()
        latott = ",".join(_relativ(keptar, foto) for foto in vezerlo.photos.photos)
        kimenetek[nev] = (
            f"{vezerlo.viewModeName}|{vezerlo.buttonFilterName}|{vezerlo.searchQuery}|{latott}"
        )
        elok.append((vezerlo, szolgaltato))
    wait_for_all_background_workers()
    QThreadPool.globalInstance().waitForDone()
    QCoreApplication.processEvents()
    return kimenetek


@contextlib.contextmanager
def _nevjegy_kivetel_nelkul() -> Iterator[None]:
    """A PicasaPy arcsöprése a névjegy nélküli mappa kivétele nélkül.

    Az `index/people.py` `FaceDataCollector` visszatér, ha a mappa ini-je egyetlen nevet sem old
    fel. Itt csak ez a visszatérés marad el: üres névlista helyett egy senkire nem illő bejegyzést
    kap, minden más a PicasaPy saját kódja.
    """
    from picasapy.index import people

    eredeti = people.ContactNameResolver

    class SosemUres(eredeti):
        def names_by_id(self, document):
            return super().names_by_id(document) or {"": ""}

    people.ContactNameResolver = SosemUres
    try:
        yield
    finally:
        people.ContactNameResolver = eredeti


def _jelenet_tabla(valtozatlan: dict[str, str], eredeti_szerint: dict[str, str]) -> str:
    """A várt kimenet az eredeti szerint; megjegyzés ott, ahol a változatlan PicasaPy mást ad."""
    return "".join(
        f"{nev}|{kimenet}|{ELTERES if kimenet != valtozatlan[nev] else ''}\n"
        for nev, kimenet in eredeti_szerint.items()
    )


def _mer(gyoker: Path, ideiglenes: Path) -> dict[str, str]:
    """A három mért tábla, a Rust teszt állandóinak nevén."""
    sys.path.insert(0, str(gyoker / "src"))
    from PySide6.QtGui import QGuiApplication

    alkalmazas = QGuiApplication.instance() or QGuiApplication([])
    keptar, adatbazis, rekordok = _indexet_epit(ideiglenes)
    valtozatlan = _jatssz(keptar, adatbazis, ideiglenes / "valtozatlan")
    with _nevjegy_kivetel_nelkul():
        eredeti_szerint = _jatssz(keptar, adatbazis, ideiglenes / "eredeti")
    feed_sorrend = eredeti_szerint["kezdet"].rsplit("|", 1)[1].split(",")
    if sorted(feed_sorrend) != sorted(rekordok):
        raise RuntimeError(
            "A kezdeti feed nem a teljes mintaképtárat mutatja: "
            f"feed={sorted(feed_sorrend)} index={sorted(rekordok)}"
        )
    tablak = {
        "PICASAPY_KEPEK": _jellemzo_tabla(keptar, rekordok, feed_sorrend),
        "PICASAPY_TALALATOK": _talalat_tabla(keptar, adatbazis),
        "PICASAPY_MERES": _jelenet_tabla(valtozatlan, eredeti_szerint),
    }
    del alkalmazas
    return tablak


def _vart(forras: str, nev: str) -> str:
    talalat = re.search(rf'pub const {nev}: &str = r###"(.*?)"###;', forras, re.DOTALL)
    if talalat is None:
        raise RuntimeError(f"A Rust tesztben nem található a mérési tábla: {nev}")
    return talalat.group(1)


def _rust_muveletek(forras: str) -> tuple[tuple[str, str], ...]:
    """A Rust teszt `mert_sorok!` hívásának (jelenet, műveletsor) párjai."""
    hivas = re.search(r"^mert_sorok!\(\n(.*?)^\);", forras, re.DOTALL | re.MULTILINE)
    if hivas is None:
        raise RuntimeError("A Rust tesztben nem található a mert_sorok! hívás")
    return tuple(re.findall(r'^\s*(\w+) => "([^"]*)",$', hivas.group(1), re.MULTILINE))


def _elteresek(tablak: dict[str, str], forras: str) -> list[str]:
    hibak = [nev for nev, tabla in tablak.items() if tabla != _vart(forras, nev)]
    if _rust_muveletek(forras) != JELENETEK:
        hibak.append("a mert_sorok! műveletsorai")
    return hibak


def main() -> int:
    gyoker_ertek = os.environ.get("PICASAPY_ROOT")
    if not gyoker_ertek:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    gyoker = Path(gyoker_ertek).resolve()
    _ellenoriz_qml(gyoker)
    commit = _commit(gyoker)
    with tempfile.TemporaryDirectory(prefix="picarust-szurogombok-") as mappa:
        ideiglenes = Path(mappa)
        # a mérés ne olvassa és ne írja a felhasználó beállításait
        for valtozo in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
            os.environ[valtozo] = str(ideiglenes / valtozo.lower())
        os.environ["QT_QPA_PLATFORM"] = "offscreen"
        tablak = _mer(gyoker, ideiglenes)
    print(f"PicasaPy commit: {commit}")
    for nev, tabla in tablak.items():
        print(f"\n{nev}:\n{tabla}", end="")
    if "--kiir" in sys.argv[1:]:
        return 0
    forras = (Path(__file__).resolve().parents[1] / "src/szurogombok_tesztek.rs").read_text(
        encoding="utf-8"
    )
    hibak = _elteresek(tablak, forras)
    if hibak:
        print(f"A PicasaPy-mérés eltér a Rust tesztétől: {', '.join(hibak)}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
