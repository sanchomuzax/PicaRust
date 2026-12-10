#!/usr/bin/env python3
"""A db3-atvetel PicasaPy-kimenetebol keszit Rust merotablat.

Futtatas a munkafa gyokerebol:

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=~/.local/share/picarust-merce/picasapy/src \
      ~/Documents/PicasaPy/.venv/bin/python \
      crates/pr-ini/tests/generate_db3_atvetel_expectations.py \
      > crates/pr-ini/tests/data/db3_atvetel_expected.rs

A kontaktazonositokat a mero determinisztikus sorszamozora cereli (a1, a2, ...).
"""

from __future__ import annotations

import itertools
from dataclasses import dataclass

from picasapy.ini.document import parse_document
from picasapy.ini.rect64 import decode_rect64
from picasapy.pmpimport import arcatvetel, db3_atvetel
from picasapy.pmpimport.deferredregion import DeferredFace
from picasapy.pmpimport.importer import PhotoRecord


@dataclass(frozen=True)
class Foto:
    nev: str
    tags: tuple[str, ...] = ()
    lat: float | None = None
    lon: float | None = None
    arcok: tuple[tuple[str, str], ...] = ()
    prioritas: float | None = None
    albumok: tuple[tuple[str, float], ...] = ()


@dataclass(frozen=True)
class Eset:
    nev: str
    bemenet: str
    fotok: tuple[Foto, ...]
    jogosult: tuple[str, ...] | None = None


def rekord(foto: Foto) -> PhotoRecord:
    return PhotoRecord(
        local_path=f"/mappa/{foto.nev}",
        windows_path=f"C:\\mappa\\{foto.nev}",
        row=1,
        caption=None,
        rotate=None,
        star=False,
        filters=None,
        crop64=None,
        tags=foto.tags,
        latitude=foto.lat,
        longitude=foto.lon,
        faces=tuple(
            DeferredFace(rect=decode_rect64(f"rect64({rect})"), name=nev)
            for rect, nev in foto.arcok
        ),
        manual_priority=foto.prioritas,
        manual_album_places=foto.albumok,
    )


R1 = "1234567890abcdef"
R2 = "0000000000000002"
R3 = "00000000000000ff"

ESETEK = (
    Eset("ures_ini_minden", "", (
        Foto("a.jpg", ("tópart", "nyaralás"), 47.4979, 19.0402, ((R1, "Kiss Anna"),)),
        Foto("b.jpg", (), None, None, ((R2, "Kiss Anna"), (R3, "Nagy Béla"))),
    )),
    Eset("kulcsszo_es_hely_vedett", "[a.jpg]\nkeywords=regi\ngeotag=1.000000,2.000000\n", (
        Foto("a.jpg", ("uj",), 47.4979, 19.0402),
    )),
    Eset("ures_kulcs_potolhato", "[a.jpg]\nkeywords=\ngeotag= \nstar=yes\n", (
        Foto("a.jpg", ("uj",), 47.4979, 19.0402),
    )),
    Eset("kulcsszo_szetvalogatva", "", (
        Foto("a.jpg", (" egy ", "ketto", "egy", "", "  "), None, None),
        Foto("b.jpg", ("",), None, None),
    )),
    Eset("ervenytelen_hely_es_kerekites", "", (
        Foto("a.jpg", (), 91.0, 10.0),
        Foto("b.jpg", (), 0.0, 0.0),
        Foto("c.jpg", (), -33.8688197, 151.2092955),
        Foto("d.jpg", (), 12.0, None),
    )),
    Eset("meglevo_arc_ugyanaz_a_rect", "[a.jpg]\nfaces=rect64(1234567890abcdef),1f\n[Contacts2]\n1f=Kiss Anna;;\n", (
        Foto("a.jpg", (), None, None, ((R1, "Kiss Anna"),)),
    )),
    Eset("meglevo_arc_mas_rect_hozzaadodik", "[a.jpg]\nfaces=rect64(1234567890abcdef),1f;\n[Contacts2]\n1f=Kiss Anna;;\n", (
        Foto("a.jpg", (), None, None, ((R2, "Kiss Anna"), (R1, "Kiss Anna"))),
    )),
    Eset("meglevo_arc_szeparator_nelkul", "[a.jpg]\nfaces=rect64(abc),1f\n", (
        Foto("a.jpg", (), None, None, ((R2, "Pista"),)),
    )),
    Eset("ismeretlen_es_ures_nev_kimarad", "", (
        Foto("a.jpg", (), None, None, ((R1, "ffffffffffffffff"), (R2, "  "), (R3, "FFFFFFFFFFFFFFFF"))),
    )),
    Eset("kontakt_ujrahasznositva", "[Contacts2]\n5=Kiss Anna;;\n6=Rossz;x\n", (
        Foto("a.jpg", (), None, None, ((R1, "Kiss Anna"), (R2, "Rossz"))),
    )),
    Eset("crlf_sorvegek", "[a.jpg]\r\nstar=yes\r\n", (
        Foto("a.jpg", ("k",), 1.5, 2.5, ((R1, "Anna"),)),
    )),
    Eset("kezi_sorrend", "", (
        Foto("a.jpg", prioritas=1.0),
        Foto("b.jpg", prioritas=2.5),
        Foto("a.jpg", prioritas=7.0),
        Foto("c.jpg", prioritas=1234567.0),
        Foto("d.jpg", prioritas=0.00001),
    )),
    Eset("meglevo_mappasorrend_vedett", "[z.jpg]\npriority=3.0\n", (
        Foto("a.jpg", prioritas=1.0),
    )),
    Eset("albumsorrend", "[a.jpg]\nalbums=t1,t2\n[b.jpg]\nalbums=t1\n[c.jpg]\nalbums=t3\n", (
        Foto("a.jpg", albumok=(("t1", 1.0), ("t2", 2.0), ("t3", 9.0))),
        Foto("b.jpg", albumok=(("t1", 2.0),)),
        Foto("c.jpg", albumok=(("t3", 1.0),)),
        Foto("nincs.jpg", albumok=(("t1", 3.0),)),
    ), ("t1", "t2")),
    Eset("albumsorrend_meglevo_token_vedett", "[a.jpg]\nalbums=t1,t2\nalbumorder=t1:5.0\n[b.jpg]\nalbums=t1,t2\n", (
        Foto("a.jpg", albumok=(("t1", 1.0), ("t2", 4.0))),
        Foto("b.jpg", albumok=(("t1", 2.0), ("t2", 6.0))),
    ), ("t1", "t2")),
    Eset("albumorder_nyers_parok_megmaradnak", "[a.jpg]\nalbums=t1,t2\nalbumorder=elarvult:1.0,rossz,t2:3.0\n", (
        Foto("a.jpg", albumok=(("t1", 1.25),)),
    ), ("t1",)),
)

_szamlalo = itertools.count(1)
arcatvetel.generate_contact_id = lambda: f"a{next(_szamlalo)}"


def hexa(szoveg: str) -> str:
    return szoveg.encode("utf-8").hex()


def rust_f64(ertek: float | None) -> str:
    return "None" if ertek is None else f"Some({ertek!r}_f64)"


def rust_foto(foto: Foto) -> str:
    tags = ", ".join(f'"{t}"' for t in foto.tags)
    arcok = ", ".join(f'("{r}", "{n}")' for r, n in foto.arcok)
    albumok = ", ".join(f'("{t}", {h!r}_f64)' for t, h in foto.albumok)
    return (
        f'Foto {{ nev: "{foto.nev}", kulcsszavak: &[{tags}], szelesseg: {rust_f64(foto.lat)}, '
        f"hosszusag: {rust_f64(foto.lon)}, arcok: &[{arcok}], "
        f"prioritas: {rust_f64(foto.prioritas)}, albumok: &[{albumok}] }}"
    )


def main() -> None:
    print("// Futtatott PicasaPy-kimenet; a mérőszkript újragenerálja.")
    print("const ESETEK: &[Eset] = &[")
    for eset in ESETEK:
        global _szamlalo
        _szamlalo = itertools.count(1)
        dokumentum = parse_document(eset.bemenet)
        jogosult = frozenset(eset.jogosult) if eset.jogosult is not None else None
        kimenet, jelentes = db3_atvetel.mappa_atvetel(
            dokumentum,
            tuple(rekord(f) for f in eset.fotok),
            eligible_album_tokens=jogosult,
        )
        jogosult_rs = (
            "None"
            if eset.jogosult is None
            else "Some(&[" + ", ".join(f'"{t}"' for t in eset.jogosult) + "])"
        )
        fotok = ", ".join(rust_foto(f) for f in eset.fotok)
        print(
            f'    Eset {{ nev: "{eset.nev}", bemenet: "{hexa(eset.bemenet)}", '
            f"fotok: &[{fotok}], jogosult: {jogosult_rs}, "
            f'vart: "{hexa(kimenet.serialize())}", '
            f"jelentes: [{jelentes.sorrend}, {jelentes.kulcsszo}, {jelentes.hely}, "
            f"{jelentes.arc}, {jelentes.kihagyott}] }},"
        )
    print("];")


main()
