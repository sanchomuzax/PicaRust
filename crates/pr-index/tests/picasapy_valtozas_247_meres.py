"""A PicasaPy indexfrissítésének versenyhelyzeteit méri és ellenőrzi."""

from __future__ import annotations

import argparse
import os
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

REGI_IDO = 1_700_000_000_000_000_000
UJ_IDO = 1_700_000_018_000_000_000
KOZTES_IDO = 1_700_000_009_000_000_000
REGI_DATUM = b"2024:05:06 07:08:09"
UJ_DATUM = b"2025:05:06 07:08:09"
FEJLEC = (
    "eset fazis meret mtime_ns taken_at width height masik_meret masik_mtime_ns"
)


def picasapy_modulok(forras: Path):
    sys.path.insert(0, str(forras))
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from generate_metadata_225 import generate
    from picasapy.index import open_index, sync_tree
    from picasapy.index import sync_photos

    return generate, open_index, sync_tree, sync_photos


def sor_adatok(kapcsolat, nev: str):
    return kapcsolat.execute(
        "SELECT size, mtime_ns, taken_at, width, height "
        "FROM photos WHERE name = ?",
        (nev,),
    ).fetchone()


def sor_szoveg(eset: str, fazis: str, kep, masik) -> str:
    ertekek = [eset, fazis]
    ertekek.extend("NULL" if ertek is None else str(ertek) for ertek in (kep or (None,) * 5))
    ertekek.extend(
        "NULL" if ertek is None else str(ertek)
        for ertek in (masik or (None,) * 2)[:2]
    )
    return "\t".join(ertekek)


def adatbazis_kornyezet(gyoker: Path, generate):
    mintak = gyoker / "mintak"
    generate(mintak)
    album = gyoker / "konyvtar" / "album"
    album.mkdir(parents=True)
    valtozo = album / "changed.jpg"
    valtozo.write_bytes((mintak / "dated.jpg").read_bytes())
    masik = album / "other.jpg"
    masik.write_bytes((mintak / "plain.jpg").read_bytes())
    os.utime(valtozo, ns=(REGI_IDO, REGI_IDO))
    os.utime(masik, ns=(REGI_IDO, REGI_IDO))
    return album, valtozo


def valtoztatas(fajl: Path) -> None:
    tartalom = fajl.read_bytes()
    if REGI_DATUM not in tartalom:
        raise RuntimeError("hiányzik a várt EXIF-dátum")
    fajl.write_bytes(tartalom.replace(REGI_DATUM, UJ_DATUM, 1) + b"\0\0\0\0")
    os.utime(fajl, ns=(UJ_IDO, UJ_IDO))


def indito_valtozas(fajl: Path) -> None:
    with fajl.open("ab") as adat:
        adat.write(b"\0")
    os.utime(fajl, ns=(KOZTES_IDO, KOZTES_IDO))


def valtozasi_meres(gyoker: Path, eset: str, mod: str, generate, open_index, sync_tree, sync_photos):
    album, valtozo = adatbazis_kornyezet(gyoker, generate)
    eredeti_upsert = sync_photos._photo_upsert_values
    megvaltozott = False
    sorok = []

    def upsert(mappa_id, bejaras, kep, ini_mezok):
        nonlocal megvaltozott
        if kep.name != "changed.jpg" or megvaltozott:
            return eredeti_upsert(mappa_id, bejaras, kep, ini_mezok)
        if mod == "metaadat_utan":
            ertekek = eredeti_upsert(mappa_id, bejaras, kep, ini_mezok)
            valtoztatas(valtozo)
        else:
            valtoztatas(valtozo)
            ertekek = eredeti_upsert(mappa_id, bejaras, kep, ini_mezok)
        megvaltozott = True
        return ertekek

    try:
        with open_index(gyoker / "picasapy.sqlite") as kapcsolat:
            sync_tree(kapcsolat, album.parent, incremental=False)
            indito_valtozas(valtozo)
            sync_photos._photo_upsert_values = upsert
            sync_tree(kapcsolat, album.parent, incremental=False)
            elso = sor_adatok(kapcsolat, "changed.jpg")
            masik = sor_adatok(kapcsolat, "other.jpg")
            sorok.append(sor_szoveg(eset, "elso", elso, masik))
            sync_photos._photo_upsert_values = eredeti_upsert
            sync_tree(kapcsolat, album.parent, incremental=False)
            kovetkezo = sor_adatok(kapcsolat, "changed.jpg")
            masik = sor_adatok(kapcsolat, "other.jpg")
            sorok.append(sor_szoveg(eset, "kovetkezo", kovetkezo, masik))
    finally:
        sync_photos._photo_upsert_values = eredeti_upsert
    if not megvaltozott:
        raise RuntimeError("a mérés közben nem változott meg a célkép")
    return sorok


def torlesi_meres(gyoker: Path, generate, open_index, sync_tree, sync_photos):
    album, valtozo = adatbazis_kornyezet(gyoker, generate)
    eredeti_upsert = sync_photos._photo_upsert_values
    torolt = False
    sorok = []

    def upsert(mappa_id, bejaras, kep, ini_mezok):
        nonlocal torolt
        if kep.name == "changed.jpg" and not torolt:
            valtozo.unlink()
            torolt = True
        return eredeti_upsert(mappa_id, bejaras, kep, ini_mezok)

    try:
        with open_index(gyoker / "picasapy.sqlite") as kapcsolat:
            sync_tree(kapcsolat, album.parent, incremental=False)
            indito_valtozas(valtozo)
            sync_photos._photo_upsert_values = upsert
            sync_tree(kapcsolat, album.parent, incremental=False)
            sorok.append(
                sor_szoveg(
                    "bejaras_utan_torles",
                    "elso",
                    sor_adatok(kapcsolat, "changed.jpg"),
                    sor_adatok(kapcsolat, "other.jpg"),
                )
            )
            sync_photos._photo_upsert_values = eredeti_upsert
            sync_tree(kapcsolat, album.parent, incremental=False)
            sorok.append(
                sor_szoveg(
                    "bejaras_utan_torles",
                    "kovetkezo",
                    sor_adatok(kapcsolat, "changed.jpg"),
                    sor_adatok(kapcsolat, "other.jpg"),
                )
            )
    finally:
        sync_photos._photo_upsert_values = eredeti_upsert
    if not torolt:
        raise RuntimeError("a mérés közben nem törlődött a célkép")
    return sorok


def bombahatar_meres(gyoker: Path, open_index, sync_tree):
    album = gyoker / "bomba-konyvtar" / "album"
    album.mkdir(parents=True)
    alatti = album / "boundary.jpg"
    feletti = album / "over.jpg"
    alatti.write_bytes(bytes.fromhex("ffd8ffc0000b086aa90ccd01011100ffda0008010100003f0000ffd9"))
    feletti.write_bytes(bytes.fromhex("ffd8ffc0000b086aaa0ccd01011100ffda0008010100003f0000ffd9"))
    os.utime(alatti, ns=(REGI_IDO, REGI_IDO))
    os.utime(feletti, ns=(REGI_IDO, REGI_IDO))
    sorok = []
    with open_index(gyoker / "bomba.sqlite") as kapcsolat:
        sync_tree(kapcsolat, album.parent, incremental=False)
        for nev, fajlnev in (("pixelhatar_alatt", "boundary.jpg"), ("pixelhatar_felett", "over.jpg")):
            sorok.append(sor_szoveg(nev, "index", sor_adatok(kapcsolat, fajlnev), None))
    return sorok


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--picasapy-src", default=os.environ.get("PICASAPY_SRC"))
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    if not args.picasapy_src:
        raise SystemExit("A --picasapy-src vagy a PICASAPY_SRC a PicasaPy src könyvtárára mutasson.")
    generate, open_index, sync_tree, sync_photos = picasapy_modulok(Path(args.picasapy_src))

    munkafa = Path(__file__).resolve().parents[3]
    ideiglenes_gyoker = munkafa / ".tmp"
    ideiglenes_gyoker.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="picasapy-247-meres-", dir=ideiglenes_gyoker) as ideiglenes:
        gyoker = Path(ideiglenes)
        sorok = [FEJLEC.replace(" ", "\t")]
        sorok.extend(valtozasi_meres(gyoker / "scan-meta", "bejaras_metaadat_elott", "bejaras_elott", generate, open_index, sync_tree, sync_photos))
        sorok.extend(valtozasi_meres(gyoker / "meta-scan", "metaadat_utan", "metaadat_utan", generate, open_index, sync_tree, sync_photos))
        sorok.extend(torlesi_meres(gyoker / "torles", generate, open_index, sync_tree, sync_photos))
        sorok.extend(bombahatar_meres(gyoker, open_index, sync_tree))
    aktualis = ("\n".join(sorok) + "\n").encode("utf-8")
    if args.check:
        vart = Path(__file__).resolve().parents[1].joinpath(
            "src", "valtozo_fajlok_247_meres.tsv"
        ).read_bytes()
        if aktualis != vart:
            sys.stderr.write("A futtatott PicasaPy-mérés eltér a rögzített TSV-től.\n")
            sys.stderr.write(aktualis.decode("utf-8"))
            raise SystemExit(1)
        print("A futtatott PicasaPy-mérés bájtra egyezik a rögzített TSV-vel.")
    else:
        sys.stdout.buffer.write(aktualis)


if __name__ == "__main__":
    main()
