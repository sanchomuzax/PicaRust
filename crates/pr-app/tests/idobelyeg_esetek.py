"""Az `idobelyeg_meres.py` mintaképtára, esetei és jelenetei (#304)."""

from __future__ import annotations

_ALAP_EXIF = "2001:01:01 01:01:01"

# (fájlnév, EXIF DateTimeOriginal, kézi dátum a katalógusban, helyi fájlidő); a None hiányt jelent
KEPEK: tuple[tuple[str, str | None, str | None, str], ...] = (
    ("a.jpg", "2020:02:28 23:59:59", None, "2015-05-05T05:00:00"),
    ("b.jpg", "2021:02:28 12:00:00", None, "2015-05-05T05:01:00"),
    ("c.jpg", "2020:01:31 08:00:00", None, "2015-05-05T05:02:00"),
    ("d.jpg", "2019:12:31 23:30:00", None, "2015-05-05T05:03:00"),
    # idő nélküli kép, a nyári időszámítás kezdete előtti másodpercben
    ("e.jpg", None, None, "2020-03-29T01:59:59.250000"),
    ("f.mp4", None, None, "2018-06-15T14:30:45.500000"),
    ("g.jpg", _ALAP_EXIF, "2020-02-29T10:00:00", "2015-05-05T05:06:00"),
    ("h.jpg", _ALAP_EXIF, "nem datum", "2015-05-05T05:07:00"),
    ("i.jpg", "9999:12:31 12:00:00", None, "2015-05-05T05:08:00"),
    ("j.jpg", "0001:01:01 00:00:00", None, "2015-05-05T05:09:00"),
    ("k.jpg", _ALAP_EXIF, "0099-05-05T05:05:05", "2015-05-05T05:10:00"),
    ("l.jpg", _ALAP_EXIF, "2020-06-01T10:11:12.750000", "2015-05-05T05:11:00"),
    ("m.jpg", _ALAP_EXIF, "2020-06-01", "2015-05-05T05:12:00"),
    # második idő nélküli kép, tört másodperces fájlidővel
    ("o.jpg", None, None, "2017-08-09T10:11:12.125000"),
)

# (név, képek, megjelenített idő ("@": az első kép előnézete), új idő, relatív mód)
ESETEK: tuple[tuple[str, str, str, str, bool], ...] = (
    ("szokonap_eltolas", "abc", "@", "2020-02-29 23:59:59", True),
    ("szokonap_azonos", "ab", "@", "2020-02-29 12:00:00", False),
    ("honap_vege_eltolas", "bc", "@", "2021-03-31 12:00:00", True),
    ("evathaladas_elore", "ad", "@", "2020-02-29 00:29:59", True),
    ("evathaladas_vissza", "ac", "@", "2019-12-31 23:59:59", True),
    ("tobb_ev_eltolas", "abcd", "@", "2025-07-15 06:07:08", True),
    ("tobb_ev_azonos", "abcd", "@", "2025-07-15 06:07:08", False),
    ("idonelkuli_eltolas", "ef", "@", "2020-03-29 03:30:00", True),
    ("idonelkuli_azonos", "efo", "@", "2022-01-01 00:00:00", False),
    ("idonelkuli_masodik", "aef", "@", "2020-03-01 00:00:00", True),
    ("kezi_datum", "ag", "@", "2020-03-01 23:59:59", True),
    ("mikromasodperc", "l", "@", "2020-06-02 10:11:12", True),
    ("mikromasodperc_azonos", "l", "@", "2020-06-02 10:11:12", False),
    ("csak_datum", "lm", "@", "2020-06-02 00:00:00", True),
    ("ket_idonelkuli", "oe", "@", "2017-08-10 10:11:12", True),
    ("hibas_masodik_eltolas", "ah", "@", "2020-03-01 00:00:00", True),
    ("hibas_masodik_azonos", "ah", "@", "2020-03-01 00:00:00", False),
    ("tulcsordul_elore", "ai", "@", "2020-03-01 00:00:00", True),
    ("tulcsordul_elore_azonos", "ai", "@", "2020-03-01 00:00:00", False),
    ("hataron_belul_elore", "ai", "@", "2020-02-29 11:59:58", True),
    ("hataron_tul_elore", "ai", "@", "2020-02-29 11:59:59", True),
    ("tulcsordul_vissza", "aj", "@", "2020-02-28 23:59:58", True),
    ("hataron_belul_vissza", "aj", "@", "2020-02-28 23:59:59", True),
    ("valtozatlan", "ab", "@", "2020-02-28 23:59:59", True),
    ("ures_kijeloles", "", "2020-01-01 00:00:00", "2020-01-02 00:00:00", True),
    ("ervenytelen_nap_eltolas", "a", "@", "2021-02-29 10:00:00", True),
    ("ervenytelen_nap_azonos", "a", "@", "2021-02-29 10:00:00", False),
    ("ervenytelen_ora", "a", "@", "2021-03-01 24:00:00", False),
    ("haromjegyu_uj_ev", "a", "@", "999-01-01 10:00:00", False),
    ("otjegyu_uj_ev", "a", "@", "10000-01-01 00:00:00", False),
    ("ures_uj", "a", "@", "", False),
    ("ervenytelen_megjelenitett_eltolas", "a", "999-01-01 00:00:00", "2020-01-01 00:00:00", True),
    ("ervenytelen_megjelenitett_azonos", "a", "999-01-01 00:00:00", "2020-01-01 00:00:00", False),
    (
        "korulvett_szoveg",
        "a",
        "  2020-02-28 23:59:59 \x1c",
        "\xa0 2020-03-01 00:00:00\t",
        True,
    ),
    ("mas_megjelenitett", "ab", "2000-01-01 00:00:00", "2000-01-02 00:00:00", True),
    ("hosszu_tartomany", "j", "@", "9999-12-31 23:59:59", True),
)

# az új idő mezőjébe kerülő szövegek; a PicasaPy és a modell ugyanazt adja
ALAKOK: tuple[str, ...] = (
    "2020-01-01", "2020-02-29", "2000-02-29", "2020-01-01T10", "2020-01-01 10:20",
    "2020-01-01 10:20:30", "2020-01-01x10:20:30", "2020-01-01é10:20:30",
    "2020-01-01510:20:30", "2020-01-01_00:00:00", "2020-01-01\n10:20:30",
    "2020-01-01 10:20:30.5", "2020-01-01 10:20:30,5", "2020-01-01 10:20:30.1234567",
    "2020-01-01 10:20:30.0000001", "2020-01-01 10:20:30.123456789012",
    "2020-01-01 10.5", "2020-01-01 10:20.5", "  2020-01-01 10:20:30\t",
    "\x1c2020-01-01 10:20:30　", "0001-01-01 00:00:00", "9999-12-31 23:59:59.999999",
    "1900-02-29", "2021-02-29", "0000-01-01", "10000-01-01", "999-01-01", "2020-1-01",
    "2020-01-1", "2020/01/01", "2020-13-01", "2020-00-10", "2020-04-31", "2020-01-00",
    "2020-01-01  10:20:30", "2020-01-01T", "2020-01-01 24:00:00", "2020-01-01 23:60:00",
    "2020-01-01 23:59:60", "2020-01-01 1:20:30", "2020-01-01 10:2", "2020-01-01 10:20:3",
    "2020-01-01 10-20-30", "2020-01-01 10:20:30.", "2020-01-01 10:20:30.12a",
    "2020-01-01 10:20:", "2020-01-01 10::30", "2020-01-01 :20:30", "+2020-01-01",
    "-020-01-01", "2020-01-01 10:2０:30", "2020-01-0110:20:30", "", "   ", "abc",
    "​2020-01-01", "2020-01-01 10:20:30Z", "2020-01-01 10:20:30+02:00",
)

# a PicasaPy (a Python `fromisoformat`) ezeket elfogadja, a modell nem; egyik író sem állít elő ilyet
ELTERO_ALAKOK: tuple[str, ...] = (
    "20200101", "2020-W01-1", "2020-01-01 1020", "2020-01-01 102030",
)

# (név, képek a kijelölés sorrendjében, a párbeszédben végzett lépések)
JELENETEK: tuple[tuple[str, str, str], ...] = (
    ("egy_kep", "a", ""),
    ("tobb_kep_forditott_sorrendben", "cba", ""),
    ("idonelkuli", "e", ""),
    ("mikromasodpercnel", "l", ""),
    ("kezi_datum", "g", ""),
    ("ketjegyu_ev", "k", ""),
    ("egyes_ev", "j", ""),
    ("utolso_ev", "i", ""),
    ("hibas_elso", "hl", ""),
    ("egyetlen_hibas", "h", ""),
    ("ures_kijeloles", "", ""),
    ("hibas_masodik_megnyilik", "ah", ""),
    ("naptar_evathaladas_elore", "d", "honap:+1"),
    ("naptar_oda_vissza", "d", "honap:+1 honap:+1 honap:-1"),
    ("naptar_evathaladas_vissza", "c", "honap:-1"),
    ("naptar_szokonap_nelkul", "b", ""),
    ("naptar_nap_valasztas", "a", "honap:+1 nap:2020-03-31"),
    ("naptar_tiltott_nap", "a", "nap:2020-01-27"),
    ("naptar_ketjegyu_ev_lepes", "k", "honap:+1"),
    ("naptar_ketjegyu_ev_valasztas", "k", "nap:1999-05-10 elfogad"),
    ("naptar_ketjegyu_ev_vissza", "k", "honap:-1"),
    ("naptar_tizezres_ev", "i", "honap:+1 nap:10000-01-15 elfogad"),
    ("ido_lepes_fel_hatar", "a", "lep:+1"),
    ("ido_lepes_le", "a", "lep:-1"),
    ("ido_lepes_le_hatar", "j", "lep:-1"),
    ("ido_lepes_fel", "c", "lep:+1 lep:+1"),
    ("ido_beiras", "a", "ido:08:30:00"),
    ("ido_beiras_ejfel", "a", "ido:00:00:00"),
    ("ido_beiras_hibas_ora", "c", "ido:25:00:00"),
    ("ido_beiras_hibas_perc", "c", "ido:12:60:00"),
    ("ido_beiras_betu", "c", "ido:abc"),
    ("mod_valtas", "a", "mod:abs"),
    ("mod_vissza", "a", "mod:abs mod:rel"),
    ("ujranyitas_nem_emlekezik", "a", "mod:abs ido:01:02:03 honap:+1 ujranyit"),
    ("elfogad_valtozatlan", "ef", "elfogad"),
    ("elfogad_szokonap", "abc", "nap:2020-02-29 elfogad"),
    ("elfogad_forditott_sorrend", "cba", "nap:2020-02-29 elfogad"),
    ("elfogad_evathaladas", "de", "honap:+1 nap:2020-01-01 ido:00:10:00 elfogad"),
    ("elfogad_azonos", "ab", "mod:abs ido:12:00:00 elfogad"),
    ("elfogad_egy_kep_eltolas", "g", "nap:2020-02-01 elfogad"),
    ("elfogad_haromjegyu_ev", "k", "elfogad"),
    ("elfogad_tulcsordulas", "ai", "honap:+1 nap:2020-03-01 elfogad"),
    ("elfogad_hibas_masodik_eltolas", "ah", "elfogad"),
    ("elfogad_hibas_masodik_azonos", "ah", "mod:abs elfogad"),
)

# a `_photo_datetime` üres és hiányzó felvételi idő esetén (a katalógus üres kézi dátumot nem
# tart meg: a mappa újraolvasása hiányzóra cseréli, ezért ez a két eset közvetlen hívással mért)
URES_FELVETELEK: tuple[str | None, ...] = (None, "")
