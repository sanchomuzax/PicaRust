"""A mappalista Albumok szakaszának futtatott mérése a PicasaPy indexén.

A kimenet a Rust-teszt (`src/albumlista_tesztek.rs`) gépi táblája: a minta
bemenete (a PicasaPy katalógusának rekordsorrendjében) és a PicasaPy által adott
sorok. A mérő valódi JPEG-eket ír EXIF-dátummal és anélkül, a kézi dátumot a
PicasaPy saját átvételi útján (`atvett_datumokat_beir`) teszi az indexbe, és
rögzített „most” időponttal, UTC zónában dolgozik, ezért a kimenet bájtra
megismételhető. Linux szükséges (`time.tzset`).

Futtatás a PicasaPy saját Python-környezetével, a repó gyökeréből:

    python -B crates/pr-app/tests/albumlista_picasapy_meres.py \\
        --picasapy <PicasaPy gyökér> > crates/pr-app/tests/data/albumlista_picasapy_meres.rs

Bájtra összevetés a beágyazott táblával:

    python -B crates/pr-app/tests/albumlista_picasapy_meres.py \\
        --picasapy <PicasaPy gyökér> \\
        --check crates/pr-app/tests/data/albumlista_picasapy_meres.rs
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import NamedTuple

sys.dont_write_bytecode = True

NS_PER_MP = 1_000_000_000
NAP_MP = 86_400
#: Rögzített „most”, egész másodpercben (UTC).
MOST_MP = 1_780_000_000
KUSZOB_MP = MOST_MP - 7 * NAP_MP
KUSZOB_NS = KUSZOB_MP * NS_PER_MP
#: 1960-05-02 10:00:00 UTC: az 1970 előtti dátum negatív Unix-idő.
RETRO_MP = -305_042_400

#: Alacsony entrópiájú mintatokenek, hogy a titokkereső ne nézze őket kulcsnak.
#: Szövegként BETA < ALPHA < GAMMA, vagyis a token szerinti sorrend eltér a név szerintitől.
TOKEN_ALPHA = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb02"
TOKEN_BETA = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa01"
TOKEN_GAMMA = "cccccccccccccccccccccccccccccc03"
#: A token szövegként mindenkinél kisebb: a név nélküli album nem ettől kerül a végére.
TOKEN_NEVTELEN = "00000000000000000000000000000001"
TOKEN_URES = "ffffffffffffffffffffffffffffff01"

PLAFON_BEMENET_DB = 255


class Kep(NamedTuple):
    """Egy mintakép leírása; az útvonal a mintagyökérhez képest, `/` elválasztóval."""

    ut: str
    fajlido_ns: int
    felvetel_mp: int | None = None
    kezi_mp: int | None = None
    csillag: bool = False
    albumok: tuple[str, ...] = ()
    albumorder: str | None = None


def _napja(napok: int) -> int:
    return MOST_MP - napok * NAP_MP


def _ido_ns(napok: int) -> int:
    return _napja(napok) * NS_PER_MP


def _alap_kepek() -> tuple[Kep, ...]:
    """Beágyazott `a/b` mappa az `a-b` mellett, dátumforrások és albumorder-esetek."""
    kozos = (TOKEN_ALPHA, TOKEN_BETA)
    return (
        Kep("keptar/a/z.jpg", _ido_ns(1), csillag=True, albumok=kozos),
        Kep("keptar/a/b/c.jpg", _ido_ns(2), csillag=True, albumok=kozos,
            albumorder=f"{TOKEN_BETA}:1.0"),
        Kep("keptar/a-b/d.jpg", _ido_ns(3), csillag=True, albumok=kozos),
        Kep("keptar/m/exif-friss.jpg", _ido_ns(30), felvetel_mp=_napja(2)),
        Kep("keptar/m/exif-regi.jpg", _ido_ns(1), felvetel_mp=_napja(400)),
        Kep("keptar/m/kezi-friss.jpg", _ido_ns(30), felvetel_mp=_napja(400),
            kezi_mp=_napja(1)),
        Kep("keptar/m/kezi-regi.jpg", _ido_ns(1), felvetel_mp=_napja(1),
            kezi_mp=_napja(400)),
        Kep("keptar/m/kezi-regi-exif-nelkul.jpg", _ido_ns(1), kezi_mp=_napja(400)),
        Kep("keptar/m/kezi-1960.jpg", _ido_ns(1), kezi_mp=RETRO_MP),
        Kep("keptar/m/regi.jpg", _ido_ns(30), csillag=True),
        Kep("keptar/m/nevtelen.jpg", _ido_ns(20), albumok=(TOKEN_NEVTELEN,)),
        Kep("keptar/m/sorrend-1.jpg", _ido_ns(20), albumok=(TOKEN_GAMMA,),
            albumorder=f"{TOKEN_ALPHA}:0.1,{TOKEN_GAMMA}:2.0"),
        Kep("keptar/m/sorrend-2.jpg", _ido_ns(20), albumok=(TOKEN_GAMMA,),
            albumorder=f"{TOKEN_GAMMA}:1.0"),
        Kep("keptar/m/sorrend-nelkuli-tagsag.jpg", _ido_ns(20),
            albumorder=f"{TOKEN_ALPHA}:0.0"),
    )


def _alap_albumok() -> dict[str, tuple[tuple[str, str | None], ...]]:
    """Mappánként a `[.album:<token>]` szakaszok (token, név)."""
    kozos = ((TOKEN_BETA, "Beta album"), (TOKEN_ALPHA, "alpha Album"))
    return {
        "keptar/a": kozos,
        "keptar/a/b": kozos,
        "keptar/a-b": kozos,
        "keptar/m": (
            (TOKEN_NEVTELEN, None),
            (TOKEN_GAMMA, "gamma album"),
            (TOKEN_URES, "Zeta ures"),
        ),
    }


def _hatar_kepek() -> tuple[Kep, ...]:
    """Pontosan hétnapos és egy lépéssel frissebb kép mindhárom dátumforrásra."""
    regi = _ido_ns(400)
    return (
        Kep("keptar/h/exif-hatar.jpg", regi, felvetel_mp=KUSZOB_MP),
        Kep("keptar/h/exif-hatar-utan.jpg", regi, felvetel_mp=KUSZOB_MP + 1),
        Kep("keptar/h/fajlido-hatar.jpg", KUSZOB_NS),
        Kep("keptar/h/fajlido-hatar-utan.jpg", KUSZOB_NS + 1),
        Kep("keptar/h/kezi-hatar.jpg", regi, kezi_mp=KUSZOB_MP),
        Kep("keptar/h/kezi-hatar-utan.jpg", regi, kezi_mp=KUSZOB_MP + 1),
    )


def _plafon_kepek() -> tuple[Kep, ...]:
    return tuple(
        Kep(f"keptar/p/{sorszam:03}.jpg", _ido_ns(1))
        for sorszam in range(PLAFON_BEMENET_DB)
    )


def _utc_iso(mp: int) -> str:
    pillanat = datetime.fromtimestamp(mp, tz=timezone.utc)
    return pillanat.replace(tzinfo=None).isoformat()


def _kep_ir(cel: Path, kep: Kep) -> None:
    from PIL import Image

    kiegeszito = {}
    if kep.felvetel_mp is not None:
        exif = Image.Exif()
        # 0x8769: Exif IFD, 0x9003: DateTimeOriginal
        exif[0x8769] = {0x9003: _utc_iso(kep.felvetel_mp).replace("-", ":").replace("T", " ")}
        kiegeszito["exif"] = exif.tobytes()
    Image.new("RGB", (2, 2), "red").save(cel, "JPEG", **kiegeszito)


def _ini_szoveg(
    albumok: tuple[tuple[str, str | None], ...], kepek: tuple[Kep, ...]
) -> str:
    sorok: list[str] = []
    for token, nev in albumok:
        sorok.append(f"[.album:{token}]")
        if nev is not None:
            sorok.append(f"name={nev}")
        sorok.append(f"token={token}")
    for kep in kepek:
        sorok.append(f"[{Path(kep.ut).name}]")
        if kep.csillag:
            sorok.append("star=yes")
        if kep.albumok:
            sorok.append(f"albums={','.join(kep.albumok)}")
        if kep.albumorder is not None:
            sorok.append(f"albumorder={kep.albumorder}")
    return "\n".join(sorok) + "\n"


def _konyvtar_ir(
    gyoker: Path,
    kepek: tuple[Kep, ...],
    albumok: dict[str, tuple[tuple[str, str | None], ...]],
) -> None:
    mappak = sorted({str(Path(kep.ut).parent.as_posix()) for kep in kepek})
    for mappa in mappak:
        cel = gyoker / mappa
        cel.mkdir(parents=True, exist_ok=True)
        sajat = tuple(kep for kep in kepek if Path(kep.ut).parent.as_posix() == mappa)
        for kep in sajat:
            _kep_ir(gyoker / kep.ut, kep)
        (cel / ".picasa.ini").write_text(
            _ini_szoveg(albumok.get(mappa, ()), sajat), encoding="utf-8"
        )
    for kep in kepek:
        os.utime(gyoker / kep.ut, ns=(kep.fajlido_ns, kep.fajlido_ns))


def _masodperc(conn, iso: str | None) -> int | None:
    """A hívó átalakítása: ugyanaz a `strftime`, mint a PicasaPy dátumkulcsában."""
    if iso is None:
        return None
    return int(conn.execute("SELECT strftime('%s', ?, 'utc')", (iso,)).fetchone()[0])


def _bemenet(conn, gyoker: Path, kepek: tuple[Kep, ...]) -> list[tuple]:
    """A Rust-modell bemenete a PicasaPy rekordsorrendjében, mappánként."""
    from picasapy.ini.albums import albums_of, parse_album_refs
    from picasapy.ini.io import load_or_empty

    rekordok = conn.execute(
        "SELECT f.path, p.name, p.mtime_ns, p.taken_at, p.taken_at_override, p.star"
        " FROM photos p JOIN folders f ON f.id = p.folder_id ORDER BY p.id"
    ).fetchall()
    leiras = {kep.ut: kep for kep in kepek}
    mappak: list[tuple] = []
    latott: set[str] = set()
    for mappa_ut, nev, mtime_ns, felvetel, kezi, csillag in rekordok:
        ut = (Path(mappa_ut) / nev).relative_to(gyoker).as_posix()
        kep = leiras[ut]
        mert = (mtime_ns, _masodperc(conn, felvetel), _masodperc(conn, kezi), bool(csillag))
        vart = (kep.fajlido_ns, kep.felvetel_mp, kep.kezi_mp, kep.csillag)
        if mert != vart:
            raise RuntimeError(f"a minta nem a leírás szerint került az indexbe: {ut}: {mert}")
        dokumentum = load_or_empty(Path(mappa_ut) / ".picasa.ini")
        if not mappak or mappak[-1][0] != mappa_ut:
            if mappa_ut in latott:
                raise RuntimeError(f"a mappa rekordjai nem összefüggők: {ut}")
            latott.add(mappa_ut)
            albumok = tuple((album.token, album.name) for album in albums_of(dokumentum))
            mappak.append((mappa_ut, albumok, []))
        szakasz = dokumentum.section(nev)
        hivatkozasok = parse_album_refs(szakasz.get("albums") or "") if szakasz else ()
        sorrend = szakasz.get("albumorder") if szakasz else None
        mappak[-1][2].append((ut, *mert, hivatkozasok, sorrend))
    if sum(len(mappa[2]) for mappa in mappak) != len(kepek):
        raise RuntimeError("nem minden mintakép került az indexbe")
    return [(albumok, fotok) for _, albumok, fotok in mappak]


def _sorok(conn, gyoker: Path) -> list[tuple[str, str | None, list[str]]]:
    """A hasáb sorai az `AlbumsSection.qml` sorrendjében, a PicasaPy lekérdezéseivel."""
    from picasapy.index.albums import album_photos, albums_in_index
    from picasapy.index.queries import recently_updated_photos, starred_photos

    def utak(rekordok) -> list[str]:
        return [
            (Path(rekord.folder_path) / rekord.name).relative_to(gyoker).as_posix()
            for rekord in rekordok
        ]

    sorok: list[tuple[str, str | None, list[str]]] = []
    friss = recently_updated_photos(conn, cutoff_ns=KUSZOB_NS)
    if friss:  # AlbumsSection.qml: `recentlyUpdatedCount > 0`
        sorok.append(("]updated", "Recently Updated", utak(friss)))
    sorok.append(("]star", "Starred photos", utak(starred_photos(conn))))
    for album in albums_in_index(conn):
        tagok = utak(album_photos(conn, album.token))
        if album.photo_count != len(tagok):
            raise RuntimeError(f"a darabszám eltér a tagoktól: {album.token}")
        sorok.append((album.token, album.name, tagok))
    return sorok


def _meres(
    temp_gyoker: Path,
    nev: str,
    kepek: tuple[Kep, ...],
    albumok: dict[str, tuple[tuple[str, str | None], ...]],
) -> tuple[list[tuple], list[tuple[str, str | None, list[str]]]]:
    from picasapy.index import open_index, sync_tree
    from picasapy.index.atvett_datum import atvett_datumokat_beir

    gyoker = temp_gyoker / nev
    _konyvtar_ir(gyoker, kepek, albumok)
    with open_index(temp_gyoker / f"{nev}.db") as conn:
        sync_tree(conn, gyoker / "keptar")
        kezi = [
            (str(gyoker / Path(kep.ut).parent), Path(kep.ut).name, _utc_iso(kep.kezi_mp))
            for kep in kepek
            if kep.kezi_mp is not None
        ]
        if atvett_datumokat_beir(conn, kezi) != len(kezi):
            raise RuntimeError("nem minden kézi dátum került be")
        return _bemenet(conn, gyoker, kepek), _sorok(conn, gyoker)


def _felulet_ellenorzes(picasapy: Path) -> None:
    """A sornevek és a sorkészlet forrása a PicasaPy hasábja."""
    qml = (picasapy / "src/picasapy/app/qml/PicasaPy/AlbumsSection.qml").read_text(
        encoding="utf-8"
    )
    for elvart in ('qsTr("Recently Updated")', 'qsTr("Starred photos")',
                   "section.recentlyUpdatedCount > 0"):
        if elvart not in qml:
            raise RuntimeError(f"az AlbumsSection.qml nem tartalmazza: {elvart}")
    if "screensaver" in qml.lower():
        raise RuntimeError("az AlbumsSection.qml már mutat képernyővédő sort, a modell elavult")


def _szoveg(ertek: str) -> str:
    return json.dumps(ertek, ensure_ascii=False)


def _opcio(ertek, atalakit=str) -> str:
    return "None" if ertek is None else f"Some({atalakit(ertek)})"


def _lista(elemek) -> str:
    return f"&[{', '.join(_szoveg(elem) for elem in elemek)}]"


def _minta_forras(nev: str, mappak: list[tuple], sorok: list[tuple]) -> list[str]:
    ki = [f"const {nev}: MeresMinta = MeresMinta {{", "    mappak: &["]
    for albumok, fotok in mappak:
        definiciok = ", ".join(
            f"({_szoveg(token)}, {_opcio(album_nev, _szoveg)})" for token, album_nev in albumok
        )
        ki += ["        MeresMappa {", f"            albumok: &[{definiciok}],",
               "            fotok: &["]
        for ut, mtime_ns, felvetel, kezi, csillag, hivatkozasok, sorrend in fotok:
            ki += [
                "                MeresFoto {",
                f"                    ut: {_szoveg(ut)},",
                f"                    modositva_ns: {mtime_ns},",
                f"                    felvetel_mp: {_opcio(felvetel)},",
                f"                    kezi_datum_mp: {_opcio(kezi)},",
                f"                    csillagos: {'true' if csillag else 'false'},",
                f"                    albumok: {_lista(hivatkozasok)},",
                f"                    albumorder: {_opcio(sorrend, _szoveg)},",
                "                },",
            ]
        ki += ["            ],", "        },"]
    ki += ["    ],", "    sorok: &["]
    for token, album_nev, tagok in sorok:
        ki += [
            "        MeresSor {",
            f"            token: {_szoveg(token)},",
            f"            nev: {_opcio(album_nev, _szoveg)},",
            f"            tagok: {_lista(tagok)},",
            "        },",
        ]
    ki += ["    ],", "};"]
    return ki


def tabla_forras(picasapy: Path, temp_gyoker: Path) -> bytes:
    _felulet_ellenorzes(picasapy)
    alap = _meres(temp_gyoker, "alap", _alap_kepek(), _alap_albumok())
    hatar = _meres(temp_gyoker, "hatar", _hatar_kepek(), {})
    _, plafon_sorok = _meres(temp_gyoker, "plafon", _plafon_kepek(), {})
    token, _, plafon_tagok = plafon_sorok[0]
    if token != "]updated":
        raise RuntimeError("a plafonmintában nincs Recently Updated sor")
    sorok = [
        "// A táblát az albumlista_picasapy_meres.py futtatott PicasaPy-kimenetből írta.",
        "// Kézzel nem szerkesztendő; a mérő `--check` kapcsolója bájtra veti össze.",
        f"const MERES_MOST_NS: u128 = {MOST_MP * NS_PER_MP};",
        *_minta_forras("ALAP_MINTA", *alap),
        *_minta_forras("HATAR_MINTA", *hatar),
        f"const PLAFON_BEMENET_DB: usize = {PLAFON_BEMENET_DB};",
        f"const PLAFON_DB: usize = {len(plafon_tagok)};",
        f"const PLAFON_ELSO: &str = {_szoveg(plafon_tagok[0])};",
        f"const PLAFON_UTOLSO: &str = {_szoveg(plafon_tagok[-1])};",
        "",
    ]
    return "\n".join(sorok).encode("utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy", required=True, type=Path)
    parser.add_argument("--check", type=Path)
    args = parser.parse_args()
    picasapy = args.picasapy.resolve()
    if not (picasapy / "src" / "picasapy").is_dir():
        parser.error("a --picasapy nem PicasaPy forrásgyökér")
    if not hasattr(time, "tzset"):
        parser.error("a mérés rögzített UTC zónát kíván, ehhez Linux kell")
    os.environ["TZ"] = "UTC0"
    time.tzset()
    sys.path.insert(0, str(picasapy / "src"))
    ideiglenes = Path(__file__).resolve().parents[3] / ".tmp"
    ideiglenes.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="albumlista-280-", dir=ideiglenes) as temp:
        eredmeny = tabla_forras(picasapy, Path(temp).resolve())
    if args.check is not None:
        if eredmeny != args.check.read_bytes():
            sys.stderr.write("A futtatott PicasaPy-kimenet eltér a beágyazott táblától.\n")
            return 1
        sys.stdout.write("A futtatott PicasaPy-kimenet bájtra egyezik a beágyazott táblával.\n")
        return 0
    sys.stdout.buffer.write(eredmeny)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
