"""A mentés-készlet mérőjének bemenetei (#310).

A `@K` a mérés ideiglenes Képek mappáját jelöli; a mérő a kimenetben vissza is cseréli rá.
Készlet: (név, típus, cél, szűrő). A `szerkeszt` lépés előtt a jelenet a megnevezett készletet
választja ki.
"""

from __future__ import annotations

ISO = "@K/Picasa Backup/ISOs"


def lemez(nev: str, cel: str = "/mnt/mentes", szuro: str = "minden"):
    return (nev, "lemez", cel, szuro)


def cddvd(nev: str, cel: str = ISO, szuro: str = "minden"):
    return (nev, "cddvd", cel, szuro)


KEPEK_ALAKOK = ("@K", "@K/", "@T//Kepek", "@T/./Kepek", "/")

#: (jelenet, meglévő készletek nevei, megjegyzett utolsó név vagy None)
MEGNYITASOK = (
    ("ures", (), None),
    ("ures_regi_jegyzettel", (), "Archive"),
    ("egy", ("Archive",), None),
    ("tobb_jegyzet_nelkul", ("b", "A", "á", "Z"), None),
    ("tobb_jegyzettel", ("b", "A", "á", "Z"), "á"),
    ("eltunt_jegyzet", ("b", "A"), "nincs ilyen"),
    ("mas_betus_jegyzet", ("b", "A"), "a"),
    ("vegi_szokozos_jegyzet", ("b", "A"), "b "),
)

#: (jelenet, meglévő készletek, kiválasztott név vagy None, lépések)
JELENETEK = (
    ("uj_alap", (), None, ("uj", "ment")),
    ("uj_nevvel", (), None, ("uj", "nev=Nyaralás", "ment")),
    ("uj_csak_szokoz", (), None, ("uj", "nev=   ", "ment")),
    ("uj_vagott_nev", (), None, ("uj", "nev=  Képek  ", "ment")),
    ("uj_vagott_utkozes", (lemez("Képek"),), None, ("uj", "nev=Képek ", "ment")),
    ("uj_foglalt_ascii", (lemez("Archive"),), None, ("uj", "nev=ARCHIVE", "ment", "nev=Archive2")),
    ("uj_ekezetes_betu", (lemez("Árvíz"),), None, ("uj", "nev=árvíz", "ment")),
    ("uj_lemez", (), None, ("uj", "nev=L", "tipus=lemez", "ment", "cel=/mnt/kulso", "ment")),
    ("uj_lemez_szokoz_cel", (), None, ("uj", "nev=L", "tipus=lemez", "cel=   ", "ment")),
    ("uj_lemez_vagatlan_cel", (), None, ("uj", "nev=L", "tipus=lemez", "cel= /mnt/x ", "ment")),
    (
        "uj_valtas",
        (),
        None,
        ("uj", "nev=V", "tipus=lemez", "cel=/mnt/x", "tipus=cddvd", "tipus=lemez", "tipus=cddvd", "ment"),
    ),
    (
        "uj_valtas_alaphely_cellel",
        (),
        None,
        ("uj", "nev=W", "tipus=lemez", f"cel={ISO}", "tipus=lemez", "tipus=cddvd", "tipus=lemez", "ment"),
    ),
    ("uj_cd_kepek", (), None, ("uj", "nev=K", "szuro=1", "ment")),
    ("uj_cd_exif", (), None, ("uj", "nev=E", "szuro=2", "ment")),
    ("uj_lemez_minden", (), None, ("uj", "nev=M", "tipus=lemez", "cel=/mnt/m", "szuro=0", "ment")),
    ("uj_lemez_kepek", (), None, ("uj", "nev=N", "tipus=lemez", "cel=/mnt/n", "szuro=1", "ment")),
    ("uj_lemez_exif", (), None, ("uj", "nev=O", "tipus=lemez", "cel=/mnt/o", "szuro=2", "ment")),
    (
        "szerk_cd",
        (cddvd("CD", szuro="kepek"), lemez("Z")),
        "CD",
        ("szerkeszt", "tipus=lemez", "nev=CD uj", "ment"),
    ),
    (
        "szerk_lemez",
        (lemez("Lemez", "/mnt/l", "fenykepezogep"),),
        "Lemez",
        ("szerkeszt", "tipus=cddvd", "cel=", "ment", "cel=/mnt/m", "szuro=0", "ment"),
    ),
    ("szerk_sajat_nev", (lemez("Mentés"), lemez("Más")), "Mentés", ("szerkeszt", "ment")),
    ("szerk_sajat_betucsere", (lemez("abc"),), "abc", ("szerkeszt", "nev=ABC", "ment")),
    (
        "szerk_masik_neve",
        (lemez("a"), lemez("b")),
        "b",
        ("szerkeszt", "nev=A", "ment", "nev=a", "ment", "nev=c", "ment"),
    ),
    ("szerk_ures_nev", (lemez("a"),), "a", ("szerkeszt", "nev=", "ment")),
    ("szerk_csak_szokoz", (lemez("a"),), "a", ("szerkeszt", "nev=  ", "ment")),
    ("szerk_vegi_szokoz", (lemez("a"), lemez("b")), "b", ("szerkeszt", "nev=a ", "ment")),
    ("szerk_regi_cd_cel", (cddvd("R", "/regi/hely"),), "R", ("szerkeszt", "ment")),
    ("szerk_lemez_szokoz_cel", (lemez("c"),), "c", ("szerkeszt", "cel=  ", "ment")),
    ("szerk_lemez_iso_cel", (lemez("d", ISO),), "d", ("szerkeszt", "tipus=lemez", "ment")),
)

FOGLALT_KESZLETEK = ("Archive", "Árvíz", "Mentés 1", "x ")
#: (a szerkesztett készlet sorszáma 1-től, -1 = új; a mezőbe írt név)
FOGLALT_ESETEK = tuple(
    (szerkesztett, nev)
    for szerkesztett in (-1, 1)
    for nev in (
        "Archive",
        "archive",
        "ARCHIVE",
        "Archive ",
        " Archive",
        "Árvíz",
        "árvíz",
        "ÁRVÍZ",
        "ÁrvíZ",
        "mentés 1",
        "MENTÉS 1",
        "MENTéS 1",
        "x",
        "X ",
        "",
        " ",
        "uj",
    )
)

#: egyetlen jelből álló mezőszövegek a valódi felületen: a QML `trim` és a Python `strip` határai.
#: A U+FEFF itt nincs: a Python-szöveg elején álló BOM a Qt-átadáskor elvész, ezért csak a
#: teljes BMP-t bejáró, a JavaScript-motoron belül mérő tábla fedi.
FEHER_JELEK = (
    0x20, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x1C, 0x1D, 0x1E, 0x1F, 0x85, 0xA0,
    0x180E, 0x2003, 0x200B, 0x2028, 0x2029, 0x3000,
)

#: (jelenet, készlettípusok, kiválasztott sorszám, mentetlen mappák, pipált mappák, fut, lemezfajta)
SAVOK = (
    ("ures", (), -1, 0, 0, False, 0),
    ("egy_nincs_valasztva", ("cddvd",), -1, 0, 0, False, 0),
    ("egy_cd", ("cddvd",), 0, 0, 0, False, 0),
    ("egy_cd_mentetlen", ("cddvd",), 0, 2, 0, False, 0),
    ("egy_cd_pipalt", ("cddvd",), 0, 2, 1, False, 0),
    ("egy_cd_dvd", ("cddvd",), 0, 2, 2, False, 1),
    ("egy_cd_fut", ("cddvd",), 0, 2, 1, True, 0),
    ("ketto_lemez", ("lemez", "cddvd"), 0, 1, 1, False, 0),
    ("ketto_cd", ("lemez", "cddvd"), 1, 1, 1, False, 0),
    ("ketto_nincs_valasztva", ("lemez", "cddvd"), -1, 0, 0, False, 0),
    ("ketto_lemez_fut", ("lemez", "lemez"), 1, 1, 1, True, 0),
    ("harom_lemez_pipa_nelkul", ("lemez", "lemez", "lemez"), 2, 3, 0, False, 0),
)

#: (jelenet, készletnevek, törlendő név, válaszok)
TORLESEK = (
    ("egyetlen", ("a",), "a", ()),
    ("igen", ("a", "b"), "b", ("igen",)),
    ("nem", ("a", "b"), "b", ("nem",)),
    ("megse", ("a", "b"), "a", ("megse",)),
    ("idezojeles_nev", ('A "B" C', "z"), 'A "B" C', ("nem",)),
    ("helyorzos_nev", ("%1", "z"), "%1", ("nem",)),
    ("szazalekos_nev", ("100%s %2", "z"), "100%s %2", ("megse",)),
    ("ekezetes_nev", ("Őszi képek", "z"), "Őszi képek", ("igen",)),
    ("ne_kerdezze_nem", ("a", "b", "c"), "a", ("jelolt_nem", "nem")),
    ("ne_kerdezze_igen", ("a", "b", "c"), "a", ("jelolt_igen",)),
)

#: (jelenet, lépések); a `forras=` és a `cel=` a mezők tartalma
VISSZAALLITASOK = (
    ("nyitas", ()),
    ("ures", ("indit",)),
    ("csak_forras", ("forras=/mentes", "indit")),
    ("csak_cel", ("cel=/vissza", "indit")),
    ("szokozos", ("forras=   ", "cel=/vissza", "indit")),
    ("vagatlan", ("forras= /mentes ", "cel= /vissza ", "indit")),
    ("hiba_utan_jo", ("indit", "forras=/mentes", "cel=/vissza", "indit")),
    ("futas_kozben_megse", ("forras=/m", "cel=/v", "indit", "megse")),
    ("siker", ("forras=/m", "cel=/v", "indit", "siker=3,2")),
    ("siker_nulla", ("forras=/m", "cel=/v", "indit", "siker=0,0")),
    ("vezerlo_hiba", ("forras=/m", "cel=/v", "indit", "hiba=valami", "ujranyit")),
    ("megse", ("forras=/m", "megse")),
)
