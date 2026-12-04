#!/usr/bin/env python3
"""A pr-meta XMP-olvasójának mérőszkriptje (PicaRust #244).

A PicasaPy olvasóját (`read_exif_details`, `xmp_person_names`, `_xmp_aux_lens`) LEFUTTATJA a saját
maga által előállított tesztképeken és XMP-csomagokon (Pillow-val és kézzel épített szegmensekkel,
ideiglenes mappában), és a kimenetéből állítja elő a Rust-forrásokat. Elvárt érték kézzel nem
kerül a fájlokba: minden érték futtatott PicasaPy-kimenet.

A mérce környezete a PicasaPy saját `.venv`-je: Python 3.12.12, expat 2.6.3, Pillow 12.3.0. Más
környezetben a szkript megáll. Futtatás a munkafa gyökeréből (a PYTHONPATH a PicasaPy `src`
könyvtára, csak olvassuk; a PICASAPY_SRC változó is megadhatja):

    PYTHONPATH=<PicasaPy src> <PicasaPy .venv>/bin/python -B crates/pr-meta/tests/generate_xmp_fixtures.py <mód>
    PYTHONPATH=<PicasaPy src> <PicasaPy .venv>/bin/python -B crates/pr-meta/tests/generate_xmp_fixtures.py --ir
    PYTHONPATH=<PicasaPy src> <PicasaPy .venv>/bin/python -B crates/pr-meta/tests/generate_xmp_fixtures.py --ellenoriz

Módok (a kimenet a szabványos kimenetre megy): regiok, xml, mutaciok, kodolasok, kepek, tablak,
kodlapok. Az `--ir` a hét fájlt a helyére írja, az `--ellenoriz` bájtra összeveti őket a lemezen
levőkkel (eltérésnél nem nulla kilépési kóddal áll meg). A `tablak` mód a teljes Unicode-tartományt
végigméri, ezért kb. fél percig tart; a többi mód másodpercek alatt kész.

A `--ir-pillow-kepek` előállítja és leméri a #263 képformátum-mintáit, az
`--ellenoriz-pillow-kepek` bájtra ellenőrzi a mintákat és a mért Rust-táblát.

A szkript nem hagy ideiglenes fájlt (a mappa a munkafa `.tmp/` alatt jön létre, és a végén törlődik),
és `__pycache__`-t sem (a bájtkód írása ki van kapcsolva); a PicasaPy forrásfáját nem módosítja.
Ha a PicasaPy egy mintára kivételt dob, a minta a táblában marad, a `kivetel` oszlopban a kivétel
nevével (a Rust ilyenkor üres eredményt ad); a lista a hibakimenetre is megy.
A tesztadatok a következő fájlokba kerülnek: tests/data/xmp_csomagok_regiok.rs,
tests/data/xmp_csomagok_xml.rs, tests/data/xmp_csomagok_mutaciok.rs,
tests/data/xmp_csomagok_kodolasok.rs, tests/data/xmp_kepek.rs, src/xmp/tablak.rs és
src/xmp/kodlap_tablak.rs. A részek az `xmp_meres_*.py` modulokban vannak.
"""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True  # a segédmodulok importja ELŐTT: nem keletkezik `__pycache__`

import tempfile
from pathlib import Path

import xmp_meres_csomagok as csomagok
import xmp_meres_getexif as getexif
import xmp_meres_kepek as kepek
import xmp_meres_kodolasok as kodolasok
import xmp_meres_kozos as kozos
import xmp_meres_pillow_kepek as pillow_kepek
import xmp_meres_tablak as tablak
import xmp_meres_xml as xml

FAJLOK = {
    "regiok": "crates/pr-meta/tests/data/xmp_csomagok_regiok.rs",
    "xml": "crates/pr-meta/tests/data/xmp_csomagok_xml.rs",
    "mutaciok": "crates/pr-meta/tests/data/xmp_csomagok_mutaciok.rs",
    "kodolasok": "crates/pr-meta/tests/data/xmp_csomagok_kodolasok.rs",
    "kepek": "crates/pr-meta/tests/data/xmp_kepek.rs",
    "tablak": "crates/pr-meta/src/xmp/tablak.rs",
    "kodlapok": "crates/pr-meta/src/xmp/kodlap_tablak.rs",
}
FEJLEC = (
    "// A generate_xmp_fixtures.py mért PicasaPy-kimenete ({mod}). Ne szerkeszd kézzel.\n"
    f"// Mérve a PicasaPy `.venv`-jében: {kozos.MERCE_KORNYEZET}.\n"
    "// Újramérés: PYTHONPATH=<PicasaPy src> <PicasaPy .venv>/bin/python -B \\\n"
    "//     crates/pr-meta/tests/generate_xmp_fixtures.py --ir\n"
)
PILLOW_ADAT = Path("crates/pr-meta/tests/data")
PILLOW_TABLA = PILLOW_ADAT / "xmp_pillow.rs"


def _kompakt(tartalom: csomagok.Tartalom) -> csomagok.Tartalom:
    """A hosszú egybájtos ismétlődést `Ismetelt` alakra tömöríti (a bájtok nem változnak)."""
    if not isinstance(tartalom, bytes):
        return tartalom
    ismetles = kozos.leghosszabb_ismetles(tartalom)
    if ismetles is None:
        return tartalom
    kezdet, veg, hossz = ismetles
    tomor = csomagok.Ismetelt(tartalom[:kezdet], tartalom[kezdet : kezdet + 1], hossz, tartalom[veg:])
    if tomor.bajtok() != tartalom:
        raise SystemExit("a tömörítés nem bájtazonos")
    return tomor


def _rust_tartalom(tartalom: csomagok.Tartalom) -> str:
    tartalom = _kompakt(tartalom)
    if isinstance(tartalom, bytes):
        return f"Tartalom::Bajtok({kozos.rust_bajtok(tartalom)})"
    return (
        f"Tartalom::Ismetelt {{ eleje: {kozos.rust_bajtok(tartalom.eleje)}, kozep: "
        f"{kozos.rust_bajtok(tartalom.kozep)}, db: {tartalom.db}, vege: {kozos.rust_bajtok(tartalom.vege)} }}"
    )


def csomag_tabla(tabla_nev: str, esetek: list[csomagok.Eset], picasapy: kozos.PicasaPy, mappa: Path,
                 kivetelek: list[str]) -> list[str]:
    """Egy `Csomag`-tábla sorai: a nyers csomag, valamint a JPEG- és PNG-ágyazás mérése."""
    sorok = [f"pub(crate) const {tabla_nev}: &[Csomag] = &["]
    for eset_nev, tartalom in esetek:
        bajtok = tartalom if isinstance(tartalom, bytes) else tartalom.bajtok()
        kozvetlen = kozos.meres_csomagbol(picasapy, bajtok)
        jpeg = (kozos.meres_kepbol(picasapy, kozos.jpeg_xmp(bajtok), "jpg", mappa)
                if len(bajtok) <= kozos.JPEG_APP1_MAX else None)
        png = kozos.meres_kepbol(picasapy, kozos.png_xmp(bajtok), "png", mappa)
        if kozvetlen.kivetel:
            kivetelek.append(f"{eset_nev}: {kozvetlen.kivetel}")
        jpeg_egyezik = jpeg is not None and jpeg == kozvetlen
        png_egyezik = png == kozvetlen
        for tarolo, meres, egyezik in (("JPEG", jpeg, jpeg_egyezik), ("PNG", png, png_egyezik)):
            if meres is not None and not egyezik:
                sys.stderr.write(f"FIGYELEM {eset_nev}: a {tarolo}-ba ágyazott mérés eltér a közvetlentől: "
                                 f"{meres} / {kozvetlen}\n")
        sorok.append(
            f"    Csomag {{ nev: {kozos.rust_szoveg(eset_nev)}, xmp: {_rust_tartalom(tartalom)}, "
            f"szemelyek: {kozos.rust_szemelyek(kozvetlen.szemelyek)}, "
            f"objektiv: {kozos.rust_objektiv(kozvetlen.objektiv)}, "
            f"kivetel: {kozos.rust_kivetel(kozvetlen.kivetel)}, "
            f"jpeg: {str(jpeg_egyezik).lower()}, png: {str(png_egyezik).lower()} }},"
        )
    sorok.append("];\n")
    return sorok


def csomag_fajl(nev: str, esetek: list[csomagok.Eset], picasapy: kozos.PicasaPy, mappa: Path,
                kivetelek: list[str]) -> str:
    sorok = [FEJLEC.format(mod=nev), "use crate::{Csomag, Tartalom};\n"]
    sorok += csomag_tabla("CSOMAGOK", esetek, picasapy, mappa, kivetelek)
    return "\n".join(sorok)


def kep_tabla(tabla_nev: str, esetek: list[kepek.KepEset], picasapy: kozos.PicasaPy, mappa: Path,
              kivetelek: list[str]) -> list[str]:
    """Egy `Kep`-tábla sorai: a PicasaPy `read_exif_details` mérése a kész képeken."""
    sorok = [f"pub(crate) const {tabla_nev}: &[Kep] = &["]
    for eset in esetek:
        bajtok = eset.kep if isinstance(eset.kep, bytes) else eset.kep.bajtok()
        meres = kozos.meres_kepbol(picasapy, bajtok, eset.kiterjesztes, mappa)
        if meres.kivetel:
            kivetelek.append(f"{eset.nev}: {meres.kivetel}")
        kep = _kompakt(eset.kep)
        if isinstance(kep, bytes):
            tartalom = f'KepTartalom::Hex("{kozos.hex_szoveg(kep)}")'
        else:
            tartalom = (
                f'KepTartalom::Ismetelt {{ eleje: "{kozos.hex_szoveg(kep.eleje)}", '
                f'kozep: "{kozos.hex_szoveg(kep.kozep)}", db: {kep.db}, '
                f'vege: "{kozos.hex_szoveg(kep.vege)}" }}'
            )
        sorok.append(
            f"    Kep {{ nev: {kozos.rust_szoveg(eset.nev)}, kep: {tartalom}, "
            f"szemelyek: {kozos.rust_szemelyek(meres.szemelyek)}, objektiv: {kozos.rust_objektiv(meres.objektiv)}, "
            f"kivetel: {kozos.rust_kivetel(meres.kivetel)} }},"
        )
    sorok.append("];\n")
    return sorok


def kep_fajl(esetek: list[kepek.KepEset], picasapy: kozos.PicasaPy, mappa: Path, kivetelek: list[str]) -> str:
    sorok = [
        FEJLEC.format(mod="kepek"),
        "use crate::{Kep, KepTartalom};\n",
        f'pub(crate) const ALAP_JPEG: &str = "{kozos.hex_szoveg(kozos.alap_jpeg())}";',
        f'pub(crate) const ALAP_PNG: &str = "{kozos.hex_szoveg(kozos.alap_png())}";\n',
    ]
    sorok += kep_tabla("KEPEK", esetek, picasapy, mappa, kivetelek)
    return "\n".join(sorok)


def kodolas_fajl(picasapy: kozos.PicasaPy, mappa: Path, kivetelek: list[str]) -> str:
    """Az egybájtos kódlapok mintái, majd a kimondott eltérések (a PicasaPy és a Rust mást ad)."""
    sorok = [FEJLEC.format(mod="kodolasok"), "use crate::{Csomag, Kep, KepTartalom, Tartalom};\n"]
    sorok += csomag_tabla("CSOMAGOK", _egyedi(kodolasok.esetek()), picasapy, mappa, kivetelek)
    sorok.append("/// A PicasaPy ezeket a kódlapokat olvassa, a Rust üres eredményt ad (kimondott eltérés).")
    sorok += csomag_tabla("ELTERESEK", _egyedi(kodolasok.elteresek()), picasapy, mappa, kivetelek)
    sorok.append("/// Sérült képadat: a PicasaPy nem ad XMP-adatot, a Rust igen (kimondott eltérés).")
    sorok += kep_tabla("KEP_ELTERESEK", kodolasok.kep_elteresek(), picasapy, mappa, kivetelek)
    return "\n".join(sorok)


def eloallit(mod: str, picasapy: kozos.PicasaPy, mappa: Path, kivetelek: list[str]) -> str:
    if mod == "regiok":
        esetek = (csomagok.alak_esetek() + csomagok.nev_esetek() + csomagok.nyers_nev_esetek()
                  + csomagok.tipus_esetek() + csomagok.terulet_esetek() + csomagok.kiszoritas_esetek()
                  + csomagok.szerkezet_esetek())
        return csomag_fajl("regiok", _egyedi(esetek), picasapy, mappa, kivetelek)
    if mod == "xml":
        esetek = (xml.nevter_esetek() + xml.objektiv_esetek() + xml.xml_alak_esetek() + xml.kodolas_esetek()
                  + xml.merev_esetek())
        return csomag_fajl("xml", _egyedi(esetek), picasapy, mappa, kivetelek)
    if mod == "mutaciok":
        return csomag_fajl("mutaciok", _egyedi(xml.mutacio_esetek()), picasapy, mappa, kivetelek)
    if mod == "kodolasok":
        return kodolas_fajl(picasapy, mappa, kivetelek)
    if mod == "kepek":
        esetek = kepek.jpeg_esetek() + kepek.png_esetek() + getexif.esetek()
        return kep_fajl(esetek, picasapy, mappa, kivetelek)
    if mod == "kodlapok":
        return tablak.kodlap_forras(kozos.MERCE_KORNYEZET)
    return tablak.rust_forras(tablak.meres(), kozos.MERCE_KORNYEZET)


def _egyedi(esetek: list[csomagok.Eset]) -> list[csomagok.Eset]:
    """Egyező nevű esetek közül az első marad (a nevek a Rust-teszt hibaüzenetében azonosítanak)."""
    latott: set[str] = set()
    egyedi = []
    for nev, tartalom in esetek:
        if nev not in latott:
            latott.add(nev)
            egyedi.append((nev, tartalom))
    return egyedi


def fo(argv: list[str]) -> int:
    pillow_modok = ("pillow-kepek", "--ir-pillow-kepek", "--ellenoriz-pillow-kepek")
    if len(argv) != 2 or (argv[1] not in FAJLOK and argv[1] not in ("--ir", "--ellenoriz", *pillow_modok)):
        sys.stderr.write(__doc__ or "")
        return 2
    kozos.IDEIGLENES.mkdir(parents=True, exist_ok=True)
    picasapy = kozos.betolt()
    if argv[1] in pillow_modok:
        kivetelek: list[str] = []
        with tempfile.TemporaryDirectory(dir=kozos.IDEIGLENES) as mappa_szoveg:
            fajlok, tabla, kivetelek = pillow_kepek.tablazat(picasapy, Path(mappa_szoveg))
        if kivetelek:
            sys.stderr.write("A PicasaPy kivételt dobott (a táblában a `kivetel` oszlop mondja ki):\n  "
                             + "\n  ".join(kivetelek) + "\n")
        if argv[1] == "--ir-pillow-kepek":
            for nev, tartalom in fajlok.items():
                (kozos.GYOKER / PILLOW_ADAT / nev).write_bytes(tartalom)
            (kozos.GYOKER / PILLOW_TABLA).write_text(tabla, encoding="utf-8", newline="\n")
            return 0
        if argv[1] == "--ellenoriz-pillow-kepek":
            eltero = [
                str(PILLOW_ADAT / nev)
                for nev, tartalom in fajlok.items()
                if not (kozos.GYOKER / PILLOW_ADAT / nev).is_file()
                or (kozos.GYOKER / PILLOW_ADAT / nev).read_bytes() != tartalom
            ]
            if not (kozos.GYOKER / PILLOW_TABLA).is_file() or (
                (kozos.GYOKER / PILLOW_TABLA).read_bytes() != tabla.encode("utf-8")
            ):
                eltero.append(str(PILLOW_TABLA))
            if eltero:
                sys.stderr.write("Nem egyezik a generátor kimenetével: " + ", ".join(eltero) + "\n")
                return 1
            return 0
        sys.stdout.write(tabla)
        return 0
    modok = list(FAJLOK) if argv[1] in ("--ir", "--ellenoriz") else [argv[1]]
    kivetelek: list[str] = []
    with tempfile.TemporaryDirectory(dir=kozos.IDEIGLENES) as mappa_szoveg:
        szovegek = {mod: eloallit(mod, picasapy, Path(mappa_szoveg), kivetelek) for mod in modok}
    if kivetelek:
        sys.stderr.write("A PicasaPy kivételt dobott (a táblában a `kivetel` oszlop mondja ki):\n  "
                         + "\n  ".join(kivetelek) + "\n")
    if argv[1] == "--ir":
        for mod, szoveg in szovegek.items():
            (kozos.GYOKER / FAJLOK[mod]).write_text(szoveg, encoding="utf-8", newline="\n")
        return 0
    if argv[1] == "--ellenoriz":
        eltero = [
            FAJLOK[mod] for mod, szoveg in szovegek.items()
            if not (kozos.GYOKER / FAJLOK[mod]).is_file()
            or (kozos.GYOKER / FAJLOK[mod]).read_bytes() != szoveg.encode("utf-8")
        ]
        if eltero:
            sys.stderr.write("Nem egyezik a generátor kimenetével: " + ", ".join(eltero) + "\n")
            return 1
        return 0
    sys.stdout.write(szovegek[argv[1]])
    return 0


if __name__ == "__main__":
    sys.exit(fo(sys.argv))
