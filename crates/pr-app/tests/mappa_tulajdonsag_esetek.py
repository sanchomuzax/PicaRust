"""A mappatulajdonság-mérés bemenő esetei (#279); a `mappa_tulajdonsag_meres.py` futtatja."""

TELJES_INI = (
    "[Picasa]\ndescription=Balatoni nyaralás\nlocation=Vízpart\ndate=2019-07-04\n"
    "usemusic=1\nmusic=/zene/nyar.mp3\nname=Elavult név\n"
)

# (név, területi beállítás, mappanév vagy teljes út, ini vagy None[, próba-dátumalak])
# A próba-dátumalak a párbeszéd `_dateFormat` függvényében a területi rövid alak helyére lép.
NYITASOK = (
    ("ini_nelkul", "hu_HU", "regi", None),
    ("teljes_ini", "hu_HU", "regi", TELJES_INI),
    ("variant_datum", "hu_HU", "regi", "[Picasa]\ndate=46269.390486\n"),
    ("hibas_ini_datum", "hu_HU", "regi", "[Picasa]\ndate=2019-13-45\n"),
    ("zene_kikapcsolva_utvonallal", "hu_HU", "regi",
     "[Picasa]\nusemusic=0\nmusic=/zene/regi.mp3\n"),
    ("teljes_ini_en_us", "en_US", "regi", TELJES_INI),
    ("teljes_ini_de_de", "de_DE", "regi", TELJES_INI),
    ("teljes_ini_en_gb", "en_GB", "regi", TELJES_INI),
    ("teljes_ini_bg_bg", "bg_BG", "regi", TELJES_INI),
    ("szokozos_leiras", "hu_HU", "Nyár 2026",
     "[Picasa]\ndescription=  keretes  \nlocation=Part \n"),
    ("windows_ut", "hu_HU", "C:\\Kepek\\Nyar", None),
    ("vegzaro_perjel", "hu_HU", "regi/", None),
    ("honapneves_magyar_rovid", "hu_HU", "regi", TELJES_INI, "yyyy. MMM d."),
    ("honapneves_angol_rovid", "en_US", "regi", TELJES_INI, "d MMM yyyy"),
    ("honapneves_angol_hosszu", "en_US", "regi", TELJES_INI, "dddd, MMMM d, yyyy"),
)

# (név, ini, környezet, műveletek, gomb)
OK_ESETEK = (
    ("valtozatlan_teljes", TELJES_INI, {}, (), "ok"),
    ("valtozatlan_ures", None, {}, (), "ok"),
    ("variant_datum_valtozatlan", "[Picasa]\ndate=46269.390486\n", {}, (), "ok"),
    ("automatikus_datum", TELJES_INI, {}, (("auto", None),), "ok"),
    ("kezzel_torolt_datum", TELJES_INI, {}, (("datum", "   "),), "ok"),
    ("naptarbol_valasztott", TELJES_INI, {}, (("naptar", "2021-03-15"),), "ok"),
    ("naptar_utan_automatikus", None, {},
     (("naptar", "2021-03-15"), ("auto", None)), "ok"),
    ("automatikus_utan_naptar", TELJES_INI, {},
     (("auto", None), ("naptar", "2021-03-15")), "ok"),
    ("beirt_helyi_datum", None, {}, (("datum", "2022. 05. 06."),), "ok"),
    ("hibas_datum", TELJES_INI, {}, (("datum", "nem-datum"),), "ok"),
    ("hibas_datum_es_uj_nev", TELJES_INI, {},
     (("nev", "uj"), ("datum", "2019-02-30")), "ok"),
    ("szazas_ev", TELJES_INI, {}, (("datum", "0100-01-01"),), "ok"),
    ("atnevezes", TELJES_INI, {}, (("nev", "uj-nev"),), "ok"),
    ("atnevezes_perjellel", None, {}, (("nev", "A/B"),), "ok"),
    ("atnevezes_con", None, {}, (("nev", "con"),), "ok"),
    ("nev_csak_zaro_pont", TELJES_INI, {}, (("nev", "regi."),), "ok"),
    ("ures_nev", TELJES_INI, {}, (("nev", ""),), "ok"),
    ("csupa_tiltott_jel", None, {}, (("nev", "/\\:*?\"<>|"),), "ok"),
    ("windows_eszkoznev", None, {}, (("nev", "com1"),), "ok"),
    ("foglalt_nev", TELJES_INI, {"foglalt": ("masik",)},
     (("nev", "masik"), ("leiras", "új")), "ok"),
    ("csak_kisnagybetu", None, {}, (("nev", "REGI"),), "ok"),
    ("kisnagybetu_foglalt", None, {"foglalt": ("REGI",)}, (("nev", "REGI"),), "ok"),
    ("rendszermappa", TELJES_INI, {"rendszer": True}, (("nev", "mas"),), "ok"),
    ("rendszermappa_ures_nev", None, {"rendszer": True}, (("nev", ""),), "ok"),
    ("rendszermappa_valtozatlan", None, {"rendszer": True}, (), "ok"),
    ("szerkesztes_alatt", None, {"szerkesztes": True}, (("nev", "mas"),), "ok"),
    ("szerkesztes_es_rendszer", None, {"szerkesztes": True, "rendszer": True},
     (("nev", "mas"),), "ok"),
    ("nem_letezo_mappa", None, {"letezik": False}, (("nev", "mas"),), "ok"),
    ("nem_letezo_ures_nev", None, {"letezik": False}, (("nev", ""),), "ok"),
    ("eszkoznev_foglalt", None, {"foglalt": ("com1",)}, (("nev", "com1"),), "ok"),
    ("helyszin_uj", TELJES_INI, {}, (("hely", "  Siófok  "),), "ok"),
    ("helyszin_torles", TELJES_INI, {}, (("hely", ""),), "ok"),
    ("helyszin_csak_szokoz", None, {}, (("hely", "   "),), "ok"),
    ("helyszin_vegso_szokoz_valtozatlan", "[Picasa]\nlocation=Part \n", {}, (), "ok"),
    ("leiras_szelek", TELJES_INI, {}, (("leiras", "  Új leírás \n"),), "ok"),
    ("leiras_torles", TELJES_INI, {}, (("leiras", " "),), "ok"),
    ("zene_kikapcsolas", TELJES_INI, {}, (("zene", False),), "ok"),
    ("zene_bekapcsolas", None, {},
     (("zene", True), ("zenefajl", "  /m//a/./b.mp3 ")), "ok"),
    ("zene_ures_fajl", TELJES_INI, {}, (("zenefajl", "   "),), "ok"),
    ("zene_url_beirva", None, {},
     (("zene", True), ("zenefajl", "file:///tmp/ny%C3%A1r%20x.mp3")), "ok"),
    # a `$` az eset gyökere: a fájlválasztó csak létező fájlt vesz át
    ("zene_tallozas", None, {},
     (("zene", True), ("tallozas", "file://$/zene/%C3%BAj%20dal%231.mp3")), "ok"),
    ("megse_minden_valtozassal", TELJES_INI, {},
     (("nev", "uj"), ("auto", None), ("hely", "x"), ("leiras", "y"),
      ("zene", False)), "megse"),
    ("megse_hibas_datummal", TELJES_INI, {}, (("datum", "x"),), "megse"),
    ("megse_foglalt_nevvel", None, {"foglalt": ("masik",)},
     (("nev", "masik"),), "megse"),
    ("gyoker_mappa", None, {"ut": "/"}, (), "ok"),
    # hónapneves dátumalakok: "datumalak" a próba-dátumalak, a "terulet" alapértéke hu_HU
    ("honapneves_beirt_magyar", None, {"datumalak": "yyyy. MMM d."},
     (("datum", "2022. máj. 6."),), "ok"),
    ("honapneves_tarolt_magyar", TELJES_INI, {"datumalak": "yyyy. MMM d."}, (), "ok"),
    ("honapneves_naptar_magyar", None, {"datumalak": "yyyy. MMM d."},
     (("naptar", "2021-03-15"),), "ok"),
    ("honapneves_tarolt_angol", TELJES_INI,
     {"terulet": "en_US", "datumalak": "d MMM yyyy"}, (), "ok"),
    ("honapneves_naptar_angol", None,
     {"terulet": "en_US", "datumalak": "d MMM yyyy"}, (("naptar", "2021-03-15"),), "ok"),
    ("honapneves_tarolt_angol_hosszu", TELJES_INI,
     {"terulet": "en_US", "datumalak": "dddd, MMMM d, yyyy"}, (), "ok"),
    # a PicasaPy Windows-ága: a "windows" kapcsolóval a `to_local_path` Windows szerint fut
    ("windows_zene_url_beirva", None, {"windows": True},
     (("zene", True), ("zenefajl", "file:///C:/Zene/%C3%BAj%20dal%231.mp3")), "ok"),
)

# (beírt név, foglalt testvérnevek)
NEVEK = (
    "A/B", "..Balaton..", "con", "CON", "Con", "nul", "aux", "prn", "con_", "con.txt",
    "com1", "COM9", "com0", "lpt1.x", "LPT10", "Prn.jpg", "nul .x", "A\t  B",
    "a\tb\u3000c", "a\x1cb", "a\x01b", "a\x7fb", "a\u00a0b", "x\u200b", "a\nb",
    "  . A/B .  ", "Nyár  2026", "", "   ", ".", "..", "...", "/\\:*?\"<>|", " .con. ",
    "regi", " regi ", "regi.", "Regi", "új név", "a:b*c?d\"e<f>g|h\\i",
)

DATUM_TERULETEK = ("hu_HU", "en_US", "de_DE", "en_GB", "bg_BG")
DATUM_NAPOK = ("2019-07-04", "2026-01-01", "2021-12-31")
DATUM_SZOVEGEK = (
    "", "   ", "2019-07-04", "2019-7-4", " 2019-07-04 ", "2019. 07. 04.", "2019. 7. 4",
    "7/4/2019", "07/04/2019", "7/4/19", "04.07.2019", "4.7.2019", "04/07/2019",
    "4.07.2019 \u0433.", "31.02.2019", "2019-02-29", "2020-02-29", "2019-13-01",
    "2019-00-10", "2019-01-00", "19-07-04", "nem-datum", "2019/07/04", "20190704",
    "2019 07", "2019 07 04 05", "0100-01-01", "0099-01-01", "9999-12-31",
    "10000-01-01", "2019-007-04", "x 2019 y 07 z 04",
)

ZENE_UTAK = (
    "", "   ", "/zene/a.mp3", "  /zene/a.mp3  ", "/m//a/./b.mp3", "/m/a/", "a.mp3",
    "./a.mp3", ".", "/m/../a.mp3", "~/a.mp3", "//gep/m/a.mp3", "///m/a.mp3",
    "file:///zene/a.mp3", "file:///zene/ny%C3%A1r%20x.mp3", "file:///zene/a%231.mp3",
    "file:///zene/a#1.mp3", "file:///zene/a?1.mp3", "file://localhost/zene/a.mp3",
    "file://gep/zene/a.mp3", "file:/zene/a.mp3", "file:///zene/100%.mp3",
    "file:///zene/a b.mp3",
)

# (beírt zeneútvonal vagy URL), a PicasaPy Windows-ágával mérve
ZENE_UTAK_WINDOWS = (
    "file:///C:/Zene/a.mp3", "file:///C:/Zene/%C3%BAj%20dal%231.mp3",
    "file:///c:/Zene//./b.mp3", "file:///C:/", "file:/C:/Zene/a.mp3",
    "file:///C:/Zene/a#1.mp3", "file:///zene/a.mp3", "file://gep/megosztas/a.mp3",
    r"C:\Zene\a.mp3", "  C:/Zene/../a.mp3  ", "C:a.mp3", r"\\gep\m\a.mp3", r"\\gep\m",
    "//gep", r"\\?\UNC\gep\m\a.mp3", r"\Zene\a.mp3", "a.mp3", r".\a.mp3", "./C:x", ".",
    "", "   ",
)

# (terület, próba-dátumalak): a beolvasás a terület hónapneveivel, a kiírás a Qt C területével
HONAPNEVES_ALAKOK = (
    ("en_US", "dddd, MMMM d, yyyy"),  # az en_US hosszú alakja
    ("en_US", "d MMM yyyy"),
    ("hu_HU", "yyyy. MMM d."),  # magyar rövid hónapnevek
    ("hu_HU", "yyyy. MMMM d."),
    ("ru_RU", "d MMMM yyyy"),  # a dátumbeli és az önálló hónapnév eltér
    ("ja_JP", "yyyy年MMM d日"),  # az "1月" a "11月" része
)
# minden hónapra és a hét minden napjára jut egy
HONAPNEVES_NAPOK = (
    "2026-01-01", "2000-02-29", "2024-03-10", "2024-04-01", "2025-05-03", "2023-06-14",
    "2019-07-04", "2023-08-21", "2023-09-30", "2023-10-23", "2023-11-11", "2021-12-31",
)
HONAPNEVES_SZOVEGEK = (
    "", "2019-07-04", "4 July 2019", "4 Jul 2019", "july 4 2019", "JULY 4, 2019",
    "Thursday, July 4, 2019", "4 4 July 2019", "4 7 2019", "3 May 2025", "4 July August 2019",
    "2019. júl. 4.", "2019. JÚL. 4.", "2019. július 4.", "2019. jul. 4.", "2019. Jul 4.",
    "2019. máj 3.", "2019. 7. 4.", "2019. szept. 30.", "4 июля 2019", "4 ИЮЛЯ 2019",
    "4 июль 2019", "4 июл. 2019", "2019年7月4日", "2019年11月4日", "2019年Jul 4日",
    "31 June 2019", "July 2019", "4 July 19", "4 July2019", "May", "2019 júl. 4. 5",
)
