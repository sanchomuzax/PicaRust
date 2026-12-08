"""A Mappakezelő-mérés bemenő esetei (#335); a `mappakezelo_megerosites_meres.py` futtatja."""

FIGYELT = "/m335/figyelt"
KIZART = "/m335/kizart"
HALOZAT = "/halo/"
MAPPAK = frozenset(
    {"/", FIGYELT, f"{FIGYELT}/al", KIZART, f"{KIZART}/al", "/m335/uj", "/m335/uj2",
     "/halo/x", "/halo/figyelt"}
)
KULCSOK = ("watchWholeDrive", "removeWatchedFolder", "removeFacesFromExcludedFolder")
# A visszajátszás bemeneti arcadata; a döntésteszt nem a modell kimenetéből állítja elő.
ARCOS_MAPPÁK = (FIGYELT, KIZART, "/m335/uj", "/m335/uj2")
MEGHAJTOK = (
    "", "/", "//", "/home", "/home/", "C:", "C:\\", "C:/", "c:\\", "z:", "Z:/", "C:\\\\",
    "C://", "C:\\Users", "C:\\Users\\", "C:Users", "\\", "\\\\szerver\\megosztas", "CD:",
    "1:", "C", ":", " C:", "C: ", "ő:", "/media/KARTYA",
)

# név -> (figyelt, arckizárt, tárolt állapotok, függő állapotok, függő arckapcsolók, útvonalak)
HELYZETEK = (
    ("alap", (FIGYELT,), (f"{FIGYELT}/titok",),
     ((f"{FIGYELT}/ki", "none"), ("/m335/egyszer", "once"), ("/m335/mindig", "always")), (), (),
     ("", "/m335", FIGYELT, f"{FIGYELT}/al", f"{FIGYELT}/titok", f"{FIGYELT}/titok/mely",
      f"{FIGYELT}/titokzatos", f"{FIGYELT}/ki", f"{FIGYELT}/ki/al", "/m335/egyszer",
      "/m335/egyszer/al", "/m335/mindig", "/m335/nincs", "/m335/figyeltek")),
    ("fuggo", (FIGYELT,), (f"{FIGYELT}/titok",), (),
     ((f"{FIGYELT}/al", "none"), (f"{FIGYELT}/al/vissza", "always"), ("/m335/uj", "once"),
      ("/m335/uj/al", "none")),
     ((f"{FIGYELT}/titok", True), (f"{FIGYELT}/titok/mely", False), ("/m335/uj", False)),
     (FIGYELT, f"{FIGYELT}/al", f"{FIGYELT}/al/mas", f"{FIGYELT}/al/vissza",
      f"{FIGYELT}/al/vissza/mely", f"{FIGYELT}/titok", f"{FIGYELT}/titok/mely",
      f"{FIGYELT}/titok/mely/alatt", "/m335/uj", "/m335/uj/al", "/m335/uj/mas")),
    ("windows", ("C:\\Kepek",), ("C:\\Kepek\\Titok",), (), (), (),
     ("C:\\Kepek", "C:\\Kepek\\Titok", "C:\\Kepek\\Titok\\a", "C:\\Kepek\\a", "C:\\Mas")),
    # külön figyelt almappa a figyelt szülő alatt: függő, majd tárolt szülői eltávolítással
    ("alfigyelt", (FIGYELT, f"{FIGYELT}/al"), (), (), ((FIGYELT, "none"),), (),
     (FIGYELT, f"{FIGYELT}/al", f"{FIGYELT}/al/mely", f"{FIGYELT}/mas")),
    ("alfigyelt_tarolt", (f"{FIGYELT}/al",), (), ((FIGYELT, "none"),), (), (),
     (FIGYELT, f"{FIGYELT}/al", f"{FIGYELT}/al/mely", f"{FIGYELT}/mas")),
    # ugyanazon a mappán figyelt bejegyzés és tárolt „Keresés egyszer”: melyik látszik
    ("figyelt_tarolt", (FIGYELT,), (), ((FIGYELT, "once"),), (), (), (FIGYELT, f"{FIGYELT}/al")),
    # tárolt almappa-kizárás a figyelt szülő függő „Keresés mindig” választása alatt
    ("tarolt_alatta", (FIGYELT,), (), ((f"{FIGYELT}/ki", "none"),), ((FIGYELT, "always"),), (),
     (FIGYELT, f"{FIGYELT}/ki", f"{FIGYELT}/ki/al", f"{FIGYELT}/mas")),
    # külön kizárt almappa a kizárt, majd függőben visszakapcsolt szülő alatt
    ("arc_beagyazott", (FIGYELT,), (f"{FIGYELT}/titok", f"{FIGYELT}/titok/mely"), (), (),
     ((f"{FIGYELT}/titok", True),),
     (f"{FIGYELT}/titok", f"{FIGYELT}/titok/mely", f"{FIGYELT}/titok/mely/alatt",
      f"{FIGYELT}/titok/mas")),
    ("gyoker", ("/",), ("/",), (), (), (), ("/", "/m335", "/m335/a")),
    ("meghajtogyoker", ("C:\\",), ("C:\\",), (), (), (), ("C:\\", "C:\\a", "C:\\a\\b")),
)

# név -> (figyelt, arckizárt, elnémított kulcsok, lépések)
_ALAP = ((FIGYELT, KIZART), (KIZART,), ())
JELENETEK = (
    ("meghajto_igen", *_ALAP, ("nyit", "valaszt always /", "igen", "ok")),
    ("meghajto_nem", *_ALAP, ("nyit", "valaszt always /", "nem", "ok")),
    ("meghajto_elvet", *_ALAP,
     ("nyit", "valaszt always C:\\", "elvet", "valaszt always C:", "esc",
      "valaszt once C:\\", "valaszt none C:\\", "valaszt always D:/", "nem", "megse")),
    ("meghajto_figyelt_nem", ("/",), (), (),
     ("nyit", "valaszt always /", "nem", "ok")),
    ("meghajto_ures", *_ALAP, ("nyit", "valaszt always ", "valaszt none ", "ok")),
    ("eltavolitas_igen", *_ALAP, ("nyit", f"valaszt none {FIGYELT}", "igen", "ok")),
    ("eltavolitas_nem", *_ALAP,
     ("nyit", f"valaszt none {FIGYELT}", "nem", f"valaszt none {FIGYELT}", "elvet",
      f"valaszt none {FIGYELT}", "esc", "ok")),
    ("eltavolitas_nem_figyelt", *_ALAP,
     ("nyit", f"valaszt none {FIGYELT}/al", "valaszt none /m335/uj", "valaszt always /m335/uj2",
      "valaszt none /m335/uj2", "ok")),
    ("eltavolitas_ujra", *_ALAP,
     ("nyit", f"valaszt none {FIGYELT}", "igen", f"valaszt none {FIGYELT}", "igen",
      f"valaszt always {FIGYELT}", "ok")),
    ("egyszeri", *_ALAP,
     ("nyit", "valaszt once /m335/uj", f"valaszt once {FIGYELT}", "ok")),
    ("orokolt_mindig", *_ALAP,
     ("nyit", f"valaszt always {FIGYELT}/al", "valaszt always /m335/uj",
      "valaszt always /m335/uj/al", "valaszt always /m335/uj", "ok")),
    ("sorrend", *_ALAP,
     ("nyit", "valaszt once /m335/uj", "valaszt always /m335/uj2", "valaszt none /m335/uj",
      "arc /m335/uj2", f"arc {FIGYELT}", "arc /m335/uj2", "arc /m335/uj2", "ok", "igen")),
    ("arc_igen", *_ALAP, ("nyit", f"arc {FIGYELT}", "ok", "igen")),
    ("arc_nem", *_ALAP,
     ("nyit", f"arc {FIGYELT}", "ok", "nem", "ok", "elvet", "ok", "esc", "megse")),
    ("arc_oda_vissza", *_ALAP, ("nyit", f"arc {FIGYELT}", f"arc {FIGYELT}", "ok")),
    ("arc_visszaengedes", *_ALAP, ("nyit", f"arc {KIZART}", "ok")),
    ("arc_tiltott", *_ALAP,
     ("nyit", "arc /m335/uj", "valaszt once /m335/uj", "arc /m335/uj", f"arc {KIZART}/al",
      "arc ", "ok", "igen")),
    ("megse", *_ALAP,
     ("nyit", "valaszt always /m335/uj", f"arc {FIGYELT}", "megse", "nyit", "ok")),
    ("cimsor", *_ALAP, ("nyit", "valaszt always /m335/uj", "x", "nyit", "megse")),
    ("esc", *_ALAP, ("nyit", "valaszt always /m335/uj", "esc", "nyit", "esc")),
    ("sugo", *_ALAP,
     ("nyit", "valaszt always /m335/uj", "sugo", "bezar", "sugo", "sugoesc", "bezar", "nyit",
      "ok")),
    ("nemitas_meghajto", *_ALAP,
     ("nyit", "valaszt always /", "igen!", "valaszt none /", "valaszt always /", "megse",
      "nyit", "valaszt always C:\\")),
    ("nemitas_nem", *_ALAP,
     ("nyit", "valaszt always /", "nem!", "valaszt always /", "elvet!", "valaszt always /")),
    ("nemitas_eltavolitas", *_ALAP,
     ("nyit", f"valaszt none {FIGYELT}", "igen!", "megse", "nyit", f"valaszt none {FIGYELT}",
      "valaszt always /", "igen")),
    ("nemitas_arc", *_ALAP,
     ("nyit", f"arc {FIGYELT}", "ok", "igen!", "nyit", "valaszt always /m335/uj",
      "arc /m335/uj", "ok")),
    ("elore_nemitott", (FIGYELT, KIZART), (KIZART,), KULCSOK,
     ("nyit", "valaszt always /", f"valaszt none {FIGYELT}", f"arc {KIZART}", "valaszt once /m335/uj",
      "arc /m335/uj", "ok")),
    ("elutasitas", *_ALAP,
     ("nyit", "ertesites mar-figyelt /m335/uj", "esc", "ertesites nem-mappa /m335/uj", "ertok",
      "ertesites ures-utvonal x", "ertok", "ertesites mas-ok /m335/uj", "ertok", "megse",
      "ertesites nem-mappa /m335/y", "nyit")),
    ("elutasitas_mentes", *_ALAP,
     ("nyit", "valaszt always /m335/rossz", "ok", "nyit", "ertok", "megse", "nyit")),
    ("elutasitas_ketto", *_ALAP,
     ("nyit", "valaszt always /m335/rossz", "valaszt once /m335/rossz2", "ok", "nyit", "esc",
      "esc")),
    ("elutasitas_kerdes", *_ALAP,
     ("nyit", "valaszt always /", "ertesites nem-mappa /m335/uj", "ertok", "igen")),
    ("halozat", *_ALAP, ("nyit", "valaszt always /halo/x", "ok", "nyit")),
    ("eltavolitas_alfigyelt", (FIGYELT, f"{FIGYELT}/al"), (), (),
     ("nyit", f"valaszt none {FIGYELT}", "igen", "ok", "nyit")),
    # az elutasító ablak OK-n kívüli látható elemei: felirat nélküli Nem, Mégse, jelölő
    ("elutasito_gombok", *_ALAP,
     ("nyit", "ertesites nem-mappa /m335/uj", "ertnem", "ertesites nem-mappa /m335/uj",
      "ertmegse", "ertesites nem-mappa /m335/uj", "ertok!", "megse", "nyit")),
)
