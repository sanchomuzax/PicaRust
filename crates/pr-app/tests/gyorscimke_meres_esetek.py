"""A gyorscímke-mérés bemenetei (#331); az elvárt értékeket a futtatott PicasaPy adja."""

from __future__ import annotations

from typing import Any, NamedTuple

Konyvtar = tuple[tuple[str, Any], ...]


class Betoltes(NamedTuple):
    nev: str
    tarolt: dict[str, Any]


class Elozmeny(NamedTuple):
    nev: str
    legutobbi: list[str] | None
    foglalas: str | None
    cimke: str


class Jeloltek(NamedTuple):
    nev: str
    konyvtar: Konyvtar
    tarolt: dict[str, Any]


class Parbeszed(NamedTuple):
    """`lepesek`: ("beir", hely, szöveg) Enterrel zárva, ("gepel", hely, betűk) Enter nélkül,
    ("pipa",), ("kitolt",). `lezaras`: "ok" vagy "megse"."""

    nev: str
    konyvtar: Konyvtar
    tarolt: dict[str, Any]
    lepesek: tuple[tuple[Any, ...], ...]
    lezaras: str


class Cimkelista(NamedTuple):
    """`lepesek`: ("beir", szöveg), ("add",), ("enter",), ("kijelol", sor), ("remove",),
    ("done",). `sorok`: a kijelölt képek fájlnevei."""

    nev: str
    konyvtar: Konyvtar
    tarolt: dict[str, Any]
    sorok: tuple[str, ...]
    lepesek: tuple[tuple[Any, ...], ...]
    irasvedett: bool = False


SZOVEG_MINTAK = (
    "",
    "   ",
    ",",
    " , ,, ",
    "nyár",
    "  két   szó  ",
    "vesszős,szöveg",
    "a , b,",
    "fül\tszöveg\nsor",
    "nem törő",
    "elem\u001cválasztó\u001fjel",
    "új\u0085sor",
    "nulla​széles",
    "﻿jelölt",
    "　széles　",
    "Árvíztűrő  Tükörfúrógép",
)

#: Az Add gomb engedélyezése a QML `trim()`-jével; a PicasaPy tisztítása ettől eltérhet.
GOMB_MINTAK = ("", " ", "\t", " ", "\u0085", "\u001c", "﻿", "　", ",", " a ", "​")

_NYOLC = [f"regi{i}" for i in range(8)]

BETOLTES_ESETEK = (
    Betoltes("ures", {}),
    Betoltes("nyolc_regi", {"mezok": _NYOLC}),
    Betoltes("tizenketto", {"mezok": [f"c{i}" for i in range(12)]}),
    Betoltes("egyetlen_szoveg", {"mezok": "magában"}),
    Betoltes("tisztitando", {"mezok": ["  két  szó ", "a,b", "   ", "", "x"]}),
    Betoltes("foglalas_false", {"mezok": ["m0", "m1", "m2"], "foglalas": "false",
                                "legutobbi": ["r0", "r1"]}),
    Betoltes("foglalas_true", {"mezok": ["m0", "m1", "m2"], "foglalas": "true",
                               "legutobbi": ["r0", "r1"]}),
    Betoltes("foglalas_egy", {"mezok": ["m0"], "foglalas": "1", "legutobbi": ["r0", "r1"]}),
    Betoltes("foglalas_nulla", {"mezok": ["m0"], "foglalas": "0", "legutobbi": ["r0", "r1"]}),
    Betoltes("foglalas_ismeretlen", {"mezok": ["m0"], "foglalas": "yes", "legutobbi": ["r0"]}),
    Betoltes("foglalas_nagybetus", {"mezok": ["m0"], "foglalas": "True", "legutobbi": ["r0"]}),
    Betoltes("egy_elozmeny", {"mezok": ["m0", "m1", "m2"], "legutobbi": ["r0"]}),
    Betoltes("nincs_elozmeny", {"mezok": ["m0", "m1", "m2"]}),
    Betoltes("egyetlen_elozmeny_szovegkent", {"mezok": ["m0", "m1"], "legutobbi": "r0"}),
    Betoltes("nyolc_elozmeny", {"legutobbi": [f"r{i}" for i in range(8)]}),
    Betoltes("elozmeny_nyersen", {"legutobbi": ["  két  szó ", "a,b"]}),
)

ELOZMENY_ESETEK = (
    Elozmeny("ures_elozmeny", None, None, "elso"),
    Elozmeny("masodik_uj", ["elso"], None, "masodik"),
    Elozmeny("harmadik_kiszorit", ["masodik", "elso"], None, "harmadik"),
    Elozmeny("ismetelt_elso", ["masodik", "elso"], None, "masodik"),
    Elozmeny("ismetelt_masodik", ["masodik", "elso"], None, "elso"),
    Elozmeny("mas_kis_nagybetu", ["elso", "masodik"], None, "ELSO"),
    Elozmeny("hosszu_ismetles_vag", [f"r{i}" for i in range(8)], None, "r1"),
    Elozmeny("hosszu_uj", [f"r{i}" for i in range(8)], None, "uj"),
    Elozmeny("hosszu_harmadik_ismetles", [f"r{i}" for i in range(8)], None, "r2"),
    Elozmeny("kikapcsolt", ["masodik", "elso"], "false", "uj"),
    Elozmeny("ures_cimke", ["masodik", "elso"], None, "  , "),
    Elozmeny("tisztitott_cimke", ["masodik", "elso"], None, "  két,  szó "),
    Elozmeny("tisztitott_ismetles", ["két szó", "elso"], None, " két,szó "),
)

_SOK = [f"c{i:03}" for i in range(110)]
#: 201 bájt; a 128. bájt egy kétbájtos betű közepére esik.
_HOSSZU = "a" + "á" * 100
_KEVERT: Konyvtar = (
    ("b/2.jpg", ["delta", "Nap"]),
    ("a/9.jpg", ["zeta", "nap", "Nap"]),
    ("a/1.jpg", ["alfa", "zeta"]),
    ("a/5.cr2", " beta,,alfa , Gamma,beta "),
)

JELOLT_ESETEK = (
    Jeloltek("ures_konyvtar", (("a.jpg", []),), {}),
    Jeloltek("elso_elofordulas", _KEVERT, {}),
    Jeloltek("recent_kiesik", _KEVERT, {"legutobbi": ["alfa", "nap"]}),
    Jeloltek("recent_harmadik_marad", _KEVERT, {"legutobbi": ["alfa", "nap", "delta"]}),
    Jeloltek("szaz_a_szures_elott", (("a.cr2", ",".join(_SOK)),), {"legutobbi": _SOK[:2]}),
    Jeloltek("recent_a_szazon_tul", (("a.cr2", ",".join(_SOK)),), {"legutobbi": _SOK[105:107]}),
    Jeloltek("kikapcsolt_foglalas", _KEVERT,
             {"legutobbi": ["alfa", "nap"], "foglalas": "false"}),
    Jeloltek("csak_recent", (("a.jpg", ["x", "y"]),), {"legutobbi": ["x", "y"]}),
    Jeloltek("csak_recent_kikapcsolva", (("a.jpg", ["x", "y"]),),
             {"legutobbi": ["x", "y"], "foglalas": "false"}),
    Jeloltek("hosszu_token", (("a.cr2", _HOSSZU),), {}),
)

_TIZENKETTO: Konyvtar = (("a.cr2", ",".join(f"j{i:02}" for i in range(12))),)
_KETTO: Konyvtar = (
    ("a.jpg", ["legutobbi", "Nap", "nap"]),
    ("b.jpg", ["alpha", "beta"]),
)
_ALFA: Konyvtar = (("a.jpg", ["alfa", "beta", "gamma"]),)

PARBESZED_ESETEK = (
    Parbeszed("ures_konyvtar", (("a.jpg", []),), {}, (("kitolt",),), "ok"),
    Parbeszed(
        "foglalt_reszben", _KETTO,
        {"mezok": ["kézi nulla", "kézi egy", "", "már kitöltött"], "legutobbi": ["legutobbi"]},
        (("kitolt",),), "ok",
    ),
    Parbeszed(
        "szabad_urit_es_elfogy", _TIZENKETTO, {"foglalas": "false"},
        (("kitolt",), ("beir", 0, ""), ("kitolt",), ("beir", 0, ""), ("kitolt",),
         ("beir", 0, ""), ("kitolt",)),
        "ok",
    ),
    Parbeszed(
        "megse_mindent_visszaallit", _KETTO,
        {"mezok": ["m0", "m1", "m2"], "legutobbi": ["legutobbi"]},
        (("kitolt",), ("beir", 2, "átírt"), ("pipa",), ("beir", 0, "nulladik")), "megse",
    ),
    Parbeszed(
        "pipa_be_megse", _KETTO,
        {"mezok": ["m0", "m1"], "foglalas": "false", "legutobbi": ["r0"]},
        (("pipa",), ("kitolt",)), "megse",
    ),
    Parbeszed(
        "pipa_ki_es_ir", _KETTO,
        {"mezok": ["m0", "m1"], "legutobbi": ["legutobbi"]},
        (("pipa",), ("beir", 0, "új"), ("beir", 1, "  két,  szó "), ("beir", 9, "utolsó"),
         ("kitolt",)),
        "ok",
    ),
    Parbeszed(
        "pipa_be_utan_a_harmadiktol", _KETTO, {"foglalas": "false"},
        (("pipa",), ("kitolt",)), "ok",
    ),
    Parbeszed(
        "szokozos_mezok", _ALFA,
        {"foglalas": "false"},
        (("beir", 0, "   "), ("beir", 1, " alfa "), ("beir", 2, " "),
         ("beir", 3, "beta"), ("kitolt",)),
        "ok",
    ),
    Parbeszed(
        "csak_recent_a_gomb_tiltott", (("a.jpg", ["x", "y"]),), {"legutobbi": ["x", "y"]},
        (("kitolt",), ("pipa",), ("kitolt",)), "ok",
    ),
    Parbeszed(
        "ures_megse", (("a.jpg", []),), {}, (("beir", 4, "negyedik"),), "megse",
    ),
    Parbeszed(
        "ures_ok", _KETTO, {"mezok": ["m0"]}, (), "ok",
    ),
    Parbeszed(
        "pipa_ketszer", _KETTO, {"mezok": ["m0", "m1"]}, (("pipa",), ("pipa",)), "ok",
    ),
    Parbeszed(
        "gepeles_enter_nelkul_ok", _KETTO, {"mezok": ["m0", "m1", "m2"]},
        (("gepel", 5, "abc"),), "ok",
    ),
    Parbeszed(
        "elteres_szabad_recent", _ALFA, {"foglalas": "false", "legutobbi": ["alfa"]},
        (("kitolt",),), "ok",
    ),
    Parbeszed(
        "elteres_rejtett_mezo", _ALFA, {"mezok": ["alfa", "kézi"]},
        (("kitolt",),), "ok",
    ),
)

_RENDEZES: Konyvtar = (
    ("a.jpg", ["alma", "Körte", "zeller", "Árvíz"]),
    ("b.jpg", ["körte", "ALMA", "árvíz", "Zeller"]),
    ("c.jpg", ["Banán", "alma", "_jel", "10"]),
)
_BETUK: Konyvtar = (
    ("a.jpg", ["árvíz", "straße", "ΣΟΦΟΣ", "megmarad"]),
    ("b.jpg", ["ÁRVÍZ", "STRASSE", "σοφος"]),
    ("c.jpg", ["más", "ıj", "ǅ"]),
)

CIMKELISTA_ESETEK = (
    Cimkelista("rendezes", _RENDEZES, {}, ("a.jpg", "b.jpg", "c.jpg"), ()),
    Cimkelista("rendezes_forditott_kijeloles", _RENDEZES, {}, ("c.jpg", "b.jpg", "a.jpg"), ()),
    Cimkelista("egy_kep", _RENDEZES, {}, ("a.jpg",), ()),
    Cimkelista(
        "hozzaadas", _RENDEZES, {"legutobbi": ["r0", "r1"]}, ("a.jpg", "b.jpg", "c.jpg"),
        (("beir", "uj cimke"), ("add",), ("beir", "ALMA"), ("add",),
         ("beir", " vesszős, szöveg "), ("add",), ("beir", "enterrel"), ("enter",),
         ("done",)),
    ),
    Cimkelista(
        "ures_bevitel", _RENDEZES, {"legutobbi": ["r0", "r1"]}, ("a.jpg",),
        (("kijelol", 1), ("beir", "   "), ("add",), ("enter",), ("kijelol", 0), ("beir", ","),
         ("add",), ("done",)),
    ),
    Cimkelista(
        "eltavolitas", _BETUK, {"legutobbi": ["r0"]}, ("a.jpg", "b.jpg"),
        (("remove",), ("kijelol", 0), ("remove",), ("kijelol", 0), ("remove",), ("kijelol", 0),
         ("remove",), ("done",)),
    ),
    Cimkelista(
        "hozzaadas_betuhajtas", _BETUK, {}, ("a.jpg", "b.jpg", "c.jpg"),
        (("beir", "Árvíz"), ("add",), ("beir", "Strasse"), ("add",), ("beir", "σοφοσ"),
         ("add",), ("beir", "IJ"), ("add",), ("beir", "ǆ"), ("add",)),
    ),
    Cimkelista(
        "dupla_szokoz_nem_tavolithato",
        (("a.cr2", "a  b,c"),), {}, ("a.cr2",),
        (("kijelol", 1), ("remove",), ("kijelol", 0), ("remove",)),
    ),
    Cimkelista(
        "ini_nyers_ertek", (("a.cr2", " x ,,y, x"), ("b.cr2", "y")), {}, ("a.cr2", "b.cr2"),
        (("beir", "x"), ("add",)),
    ),
    Cimkelista(
        "kikapcsolt_foglalas", _RENDEZES, {"foglalas": "false", "legutobbi": ["r0", "r1"]},
        ("a.jpg",), (("beir", "uj"), ("add",)),
    ),
    Cimkelista(
        "irasvedett", _RENDEZES, {"legutobbi": ["r0"]}, ("a.jpg",),
        (("beir", "uj"), ("add",), ("kijelol", 0), ("remove",), ("done",)), True,
    ),
    Cimkelista(
        "ures_kijeloles", _RENDEZES, {"legutobbi": ["r0"]}, (),
        (("beir", "uj"), ("add",), ("enter",), ("done",)),
    ),
    Cimkelista(
        "ujranyitas_ures_mezo", _RENDEZES, {}, ("a.jpg",),
        (("beir", "félbehagyott"), ("kijelol", 0), ("done",), ("ujra",)),
    ),
)

_GYAKORI: Konyvtar = (
    ("a.jpg", ["ritka", "gyakori", "Zebra"]),
    ("b.jpg", ["gyakori", "masik", "zebra", "alma"]),
    ("c.jpg", ["GYAKORI", "áfonya", "ZEBRA"]),
    ("d.cr2", "dupla,dupla,dupla,dupla,straße,STRASSE"),
)

MIGRACIO_ESETEK = (
    Betoltes("foglalt_egy_elozmeny", {"regi": "true", "legutobbi": ["legutobbi"]}),
    Betoltes("foglalt_nincs_elozmeny", {"regi": "true"}),
    Betoltes("foglalt_ket_elozmeny", {"regi": "1", "mezok": ["m0", "m1", "m2"],
                                      "legutobbi": ["Gyakori", "alma"]}),
    Betoltes("szabad", {"regi": "true", "foglalas": "false",
                        "mezok": ["GYAKORI", "", "kézi", "  "], "legutobbi": ["r0"]}),
    Betoltes("teli", {"regi": "true", "mezok": [f"t{i}" for i in range(10)],
                      "legutobbi": ["r0"]}),
    Betoltes("kikapcsolt_regi", {"regi": "false", "mezok": ["  nyers  érték "]}),
    Betoltes("ismeretlen_regi", {"regi": "yes", "mezok": ["m0"]}),
    Betoltes("nincs_regi", {"mezok": ["m0"]}),
)
MIGRACIO_KONYVTAR = _GYAKORI
