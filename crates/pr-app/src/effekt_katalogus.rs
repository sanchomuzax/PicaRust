//! A négy effektfül csempéi a PicasaPy sorrendjében (#547).
//!
//! Az adatokat a `tests/effektfulek_kep_picasapy.py` olvassa ki az élő
//! PicasaPy-felületről; a teszt a katalógust a
//! `referencia/picasapy-effektfulek/katalogus.tsv` listájával veti össze.

/// A fülsáv indexe (0-tól), ahol az első effektfül áll.
pub(crate) const ELSO_FUL: i32 = 2;

/// A PicasaPy kék jelvényt kapó, egykattintásos szűrői közül a csempék között előfordulók.
const JELVENYES: [&str; 5] = ["bw", "grain", "invert", "sepia", "warm"];

/// Egy csempe egyik változata: a belső kulcs, a felirat sorai, a súgó és a
/// lánc végére kerülő bejegyzés az effekt alapértékeivel.
pub(crate) struct Valtozat {
    pub(crate) kulcs: &'static str,
    pub(crate) sorok: [&'static str; 2],
    pub(crate) sugo: &'static str,
    pub(crate) bejegyzes: &'static str,
}

impl Valtozat {
    /// A PicasaPy-ban a jelvény a szűrő fajtáját jelzi, nem azt, hogy a képen van.
    pub(crate) fn jelveny(&self) -> bool {
        JELVENYES.contains(&self.kulcs)
    }
}

/// Egy csempe; a `shift` a Shift alatt látszó és alkalmazott másodlagos változat.
pub(crate) struct Csempe {
    pub(crate) alap: Valtozat,
    pub(crate) shift: Option<Valtozat>,
}

impl Csempe {
    pub(crate) fn valtozat(&self, shift: bool) -> &Valtozat {
        match &self.shift {
            Some(masodlagos) if shift => masodlagos,
            _ => &self.alap,
        }
    }
}

/// A fülsáv indexéhez tartozó csempék; nem effektfülnél üres.
pub(crate) fn ful_csempei(ful: i32) -> &'static [Csempe] {
    match ful {
        2 => ALAP,
        3 => KREATIV,
        4 => MUVESZI,
        5 => OSSZEVONT,
        _ => &[],
    }
}

/// A PicasaPy régi effektjeinek nevei; a halott
/// `focalpixelate` is köztük van, csempéje nincs.
const REGI_NEVEK: [&str; 21] = [
    "radtint",
    "autobacklight",
    "fill",
    "linblur",
    "dir_sat",
    "dir_brite",
    "dir_sharp",
    "triple",
    "triple2",
    "triple3",
    "colorfix",
    "shadow",
    "whitept",
    "gamma",
    "contrast",
    "colortemp",
    "blur",
    "backlight",
    "rainbow",
    "autocontrast",
    "focalpixelate",
];

/// Van-e régi effekt a láncban; ettől kap zöld pontot a hatodik fül.
pub(crate) fn regi_effekt_a_lancban(lanc: &str) -> bool {
    lanc.split(';').any(|bejegyzes| {
        let nev = bejegyzes.split('=').next().unwrap_or("").trim();
        REGI_NEVEK
            .iter()
            .any(|regi| regi.eq_ignore_ascii_case(nev))
    })
}

/// Az effekt neve a csempéje feliratából; a Visszavonás gomb ezt írja ki.
pub(crate) fn csempe_neve(kulcs: &str) -> Option<String> {
    [ALAP, KREATIV, MUVESZI, OSSZEVONT]
        .into_iter()
        .flatten()
        .flat_map(|csempe| std::iter::once(&csempe.alap).chain(csempe.shift.as_ref()))
        .find(|valtozat| valtozat.kulcs.eq_ignore_ascii_case(kulcs))
        .map(|valtozat| valtozat.sorok.join(" ").trim_end().to_owned())
}

const fn v(
    kulcs: &'static str,
    sorok: [&'static str; 2],
    sugo: &'static str,
    bejegyzes: &'static str,
) -> Valtozat {
    Valtozat {
        kulcs,
        sorok,
        sugo,
        bejegyzes,
    }
}

const fn egy(
    kulcs: &'static str,
    sorok: [&'static str; 2],
    sugo: &'static str,
    bejegyzes: &'static str,
) -> Csempe {
    Csempe {
        alap: v(kulcs, sorok, sugo, bejegyzes),
        shift: None,
    }
}

const fn ketfele(alap: Valtozat, shift: Valtozat) -> Csempe {
    Csempe {
        alap,
        shift: Some(shift),
    }
}

/// Harmadik fül: a klasszikus effektek.
const ALAP: &[Csempe] = &[
    ketfele(
        v(
            "unsharp2",
            ["Élesítés", ""],
            "A fotó széleinek élesítése",
            "unsharp2=1,0.600000;",
        ),
        v(
            "unsharp",
            ["Élesítés (régi)", ""],
            "A fotó széleinek élesítése",
            "unsharp=1,0.600000;",
        ),
    ),
    egy(
        "sepia",
        ["Szépia", ""],
        "Átalakítja a fotót szépia tónusúvá",
        "sepia=1;",
    ),
    egy(
        "bw",
        ["Fekete-fehér", ""],
        "Fekete-fehérré változtatja a fotót",
        "bw=1;",
    ),
    egy(
        "warm",
        ["Melegítés", ""],
        "A meleg tónusok erősítésével javítja a bőr tónusait",
        "warm=1;",
    ),
    ketfele(
        v(
            "picnikgrain",
            ["Filmszemcse", ""],
            "Filmszemcse szimulálása",
            "PicnikGrain=1,10.000000,0;",
        ),
        v(
            "grain",
            ["Régi filmszemcse", ""],
            "Filmszemcse hozzáadása",
            "grain=1;",
        ),
    ),
    ketfele(
        v(
            "picniktint",
            ["Árnyalás", ""],
            "A fotó színének megváltoztatása",
            "PicnikTint=1,0.000000,0080cfff;",
        ),
        v(
            "tint",
            ["Árnyalás (régi)", ""],
            "Árnyalt megjelenést ad",
            "tint=1,0.500000,ffffffff;",
        ),
    ),
    egy(
        "sat",
        ["Telítettség", ""],
        "Telítettség növelése vagy csökkentése",
        "sat=1,0.161800;",
    ),
    egy(
        "radblur",
        ["Lágy fókusz", ""],
        "Lágyítja a fókuszt egy középpont körül",
        "radblur=1,0.500000,0.500000,0.000000,0.000000;",
    ),
    ketfele(
        v(
            "glow2",
            ["Ragyogás", ""],
            "Áttetsző ragyogást ad a fotónak",
            "glow2=1,0.650000,3.000000;",
        ),
        v(
            "glow",
            ["Ragyogás (régi)", ""],
            "Áttetsző ragyogást ad a fotónak",
            "glow=1,0.650000,3.000000;",
        ),
    ),
    egy(
        "ansel",
        ["Szűrt FF", ""],
        "Olyan képet készít, amely úgy néz ki, mintha fekete-fehér filmmel és színes szűrővel készült volna",
        "ansel=1,ffffffff;",
    ),
    egy(
        "radsat",
        ["Fókuszos FF", ""],
        "Telítetlen egy középpont körül",
        "radsat=1,0.500000,0.500000,0.000000,0.500000;",
    ),
    ketfele(
        v(
            "dir_tint",
            ["Színátmenet", ""],
            "Fokozatos szűrő, hasznos az egeknél",
            "dir_tint=1,0.500000,0.500000,0.250000,0.250000,ffffffff;",
        ),
        v(
            "radtint",
            ["Sugaras", "árnyalás"],
            "Árnyalás egy középpont körül",
            "radtint=1,0.500000,0.500000,0.250000,ffffffff;",
        ),
    ),
];

/// Negyedik fül: a kreatív effektek.
const KREATIV: &[Csempe] = &[
    egy(
        "ir",
        ["Infravörös film", ""],
        "A fekete-fehér infravörös filmet szimulálja",
        "IR=1,0.000000;",
    ),
    egy(
        "lomo",
        ["Lomo-szerű", ""],
        "A Lomo játék fényképezőgépet imitálja",
        "Lomo=1,50.000000,0.000000;",
    ),
    egy(
        "holga",
        ["Holga-szerű", ""],
        "Olyanná alakítja a fotót, mintha műanyag fényképezőgéppel készítették volna",
        "Holga=1,70.000000,30.000000,0.000000;",
    ),
    egy(
        "hdr",
        ["HDR-szerű", ""],
        "\"Nagy dinamikatartományú\" hatás emulálása",
        "HDR=1,20.000000,3.000000,0.000000;",
    ),
    egy(
        "cinemascope",
        ["Kinemaszkóp", ""],
        "A klasszikus filmekhez hasonlóvá teszi a fotót",
        "Cinemascope=1;",
    ),
    egy(
        "orton",
        ["Orton-szerű", ""],
        "A Michael Orton-féle hatás utánzása",
        "Orton=1,25.000000,50.000000,0.000000;",
    ),
    egy(
        "sixties",
        ["60-as évek", ""],
        "Lekerekített sarkok és meleg, régies ragyogás",
        "Sixties=1,20.000000,00ffffff,1;",
    ),
    egy(
        "invert",
        ["Színinvertálás", ""],
        "Negatívhoz hasonlóvá alakítja a fotót",
        "Invert=1;",
    ),
    ketfele(
        v(
            "heatmap",
            ["Hőtérkép", ""],
            "A hőtérképszerű megjelenítést szimulálja",
            "HeatMap=1,0.000000,0.000000;",
        ),
        v(
            "nightvision",
            ["Éjjellátó", ""],
            "Az infravörös éjjellátó kamerák képét utánzó hatás",
            "NightVision=1,0.000000,0.000000,0.000000;",
        ),
    ),
    egy(
        "crossprocess",
        ["Áttűnés", ""],
        "Film keresztfeldolgozásának utánzása",
        "CrossProcess=1,0.000000;",
    ),
    egy(
        "quantizepalette",
        ["Poszterizálás", ""],
        "A színek számának csökkentése a fotón",
        "QuantizePalette=1,8.000000,80.000000,0.000000;",
    ),
    egy(
        "twotone",
        ["Kéttónusú", ""],
        "Kétszínűvé konvertálja a fotót",
        "TwoTone=1,0.000000,20.000000,0.000000,00004488,00ffff00;",
    ),
];

/// Ötödik fül: a művészi effektek.
const MUVESZI: &[Csempe] = &[
    egy(
        "boost",
        ["Felpörgetés", ""],
        "Színek kiemelése és a kontraszt növelése",
        "Boost=1,50.000000;",
    ),
    egy(
        "soften",
        ["Lágyítás", ""],
        "Lággyá és ragyogóvá alakítja a fotót",
        "Soften=1,50.000000,50.000000;",
    ),
    ketfele(
        v(
            "vignette",
            ["Vignetta", ""],
            "Besötétíti a fotó széleit",
            "Vignette=1,35.000000,1.400000,0.000000,00000000;",
        ),
        v(
            "matte",
            ["Matt", ""],
            "A fotó széleinek világosítása",
            "Matte=1,40.000000,1.200000,0.000000,00ffffff;",
        ),
    ),
    ketfele(
        v(
            "pixelate",
            ["Képpontnagyítás", ""],
            "A fotót \"kockássá\" és alacsony felbontásúvá alakítja",
            "Pixelate=1,20.000000,9.000000,0.000000;",
        ),
        v(
            "picnikfocalpixelate",
            ["Képpontnövelés", ""],
            "Egy központi területen kívüli vagy belüli részek képpontnövelése",
            "PicnikFocalPixelate=1,0.500000,0.500000,20.000000,50.000000,50.000000,0.000000,0;",
        ),
    ),
    egy(
        "focalzoom",
        ["Fókusznagyítás", ""],
        "Egy központi területen kívül eső részek nagyítása",
        "FocalZoom=1,0.500000,0.500000,50.000000,50.000000,50.000000,0.000000;",
    ),
    egy(
        "pencilsketch",
        ["Ceruzarajz", ""],
        "Ceruzarajzhoz hasonlóvá teszi a fotót",
        "PencilSketch=1,2.000000,100.000000,0.000000;",
    ),
    egy(
        "neon",
        ["Neon", ""],
        "Neonhoz hasonlóvá alakítja a fotót",
        "Neon=1,0.000000,00ff0000;",
    ),
    egy(
        "comicize",
        ["Képregény", ""],
        "Képregényszerű stílus féltónussal",
        "Comicize=1,20.000000,50.000000,50.000000;",
    ),
    ketfele(
        v(
            "border",
            ["Szegély", ""],
            "Keret hozzáadása a fotóhoz",
            "Border=1,20.000000,5.000000,0.000000,00000000,00ffffff,0.000000;",
        ),
        v(
            "roundededges",
            ["Kerekített élek", ""],
            "A fotó sarkainak lekerekítése",
            "RoundedEdges=1,20.000000,00ffffff;",
        ),
    ),
    egy(
        "dropshadow",
        ["Árnyékvetés", ""],
        "A fotó megjelenítése úgy, mintha a háttér előtt lebegne",
        "DropShadow=1,4.000000,90.000000,10.000000,00000000,00ffffff,30.000000;",
    ),
    egy(
        "museummatte",
        ["Múzeumi matt", ""],
        "Árnyékos matt keretet ad a fotónak",
        "MuseumMatte=1,25.000000,40.000000,001a0e03,00f0eae4;",
    ),
    egy(
        "polaroid",
        ["Polaroid", ""],
        "A fotót az azonnali előhívásúakhoz hasonló kinézetűvé alakítja",
        "Polaroid=1,5.000000,00e2e2e2;",
    ),
];

/// Hatodik fül: a Glimmer és az örökölt effektek.
const OSSZEVONT: &[Csempe] = &[
    egy(
        "matte",
        ["Matt", ""],
        "A fotó széleinek világosítása",
        "Matte=1,40.000000,1.200000,0.000000,00ffffff;",
    ),
    egy(
        "nightvision",
        ["Éjjellátó", ""],
        "Az infravörös éjjellátó kamerák képét utánzó hatás",
        "NightVision=1,0.000000,0.000000,0.000000;",
    ),
    egy(
        "localcontrast",
        ["Helyi kontraszt", ""],
        "A képrészletek kiemelése",
        "LocalContrast=1,15.000000,1.500000;",
    ),
    egy(
        "roundededges",
        ["Kerekített élek", ""],
        "A fotó sarkainak lekerekítése",
        "RoundedEdges=1,20.000000,00ffffff;",
    ),
    ketfele(
        v(
            "picnikgrain",
            ["Filmszemcse", ""],
            "Filmszemcse szimulálása",
            "PicnikGrain=1,10.000000,0;",
        ),
        v(
            "grain",
            ["Régi filmszemcse", ""],
            "Filmszemcse hozzáadása",
            "grain=1;",
        ),
    ),
    egy(
        "radtint",
        ["Sugaras", "árnyalás"],
        "",
        "radtint=1,0.500000,0.500000,0.250000,ffffffff;",
    ),
    egy(
        "autobacklight",
        ["Derítőfény", "(egykattintásos)"],
        "",
        "autobacklight=1;",
    ),
    egy("fill", ["Derítőfény", "(csúszka)"], "", "fill=1,0.250000;"),
    egy(
        "linblur",
        ["Lineáris", "homályosítás"],
        "",
        "linblur=1,0.500000,0.500000,2.000000;",
    ),
    egy(
        "dir_sat",
        ["Irányított", "telítettség"],
        "",
        "dir_sat=1,0.000000,0.000000;",
    ),
    egy(
        "dir_brite",
        ["Irányított", "fényesség"],
        "",
        "dir_brite=1,0.000000,0.000000;",
    ),
    egy(
        "dir_sharp",
        ["Irányított", "élesítés"],
        "",
        "dir_sharp=1,0.000000,0.000000;",
    ),
    egy(
        "triple",
        ["Megvilágítási", "javítások (v1)"],
        "",
        "triple=1,0.000000,0.000000,0.000000;",
    ),
    egy(
        "triple2",
        ["Megvilágítási", "javítások (v2)"],
        "",
        "triple2=1,0.000000,0.000000,1.000000;",
    ),
    egy(
        "triple3",
        ["Megvilágítási", "javítások (v3)"],
        "",
        "triple3=1,0.000000,0.000000,0.000000;",
    ),
    egy(
        "colorfix",
        ["Színjavítások", ""],
        "",
        "colorfix=1,0.125000,ffffffff;",
    ),
    egy(
        "shadow",
        ["Árnyék és", "kiemelés"],
        "",
        "shadow=1,0.000000,0.000000,0.000000;",
    ),
    egy("whitept", ["Fehérpont", ""], "", "whitept=1,ffffffff;"),
    egy("gamma", ["Gammakorrekció", ""], "", "gamma=1,0.161800;"),
    egy("contrast", ["Kontraszt", ""], "", "contrast=1,0.100000;"),
    egy(
        "colortemp",
        ["Színhőmérséklet", ""],
        "",
        "colortemp=1,0.125000,0.000000;",
    ),
    egy("blur", ["Elhomályosítás", ""], "", "blur=1,0.100000;"),
    egy(
        "backlight",
        ["Háttérfényjavítás", ""],
        "",
        "backlight=1,0.250000;",
    ),
    egy("rainbow", ["Szivárvány", ""], "", "rainbow=1,0.000000;"),
    egy(
        "autocontrast",
        ["Automatikus", "kontraszt"],
        "",
        "autocontrast=1;",
    ),
];

#[cfg(test)]
#[path = "effekt_katalogus_tesztek.rs"]
mod tesztek;
