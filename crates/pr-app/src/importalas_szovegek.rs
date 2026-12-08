//! Az importálás szövegei: a tipp-sor, a kártyatörlés figyelmeztetése, a megerősítés, a panel
//! feliratai, a folyamat és a hibák (`docs/specs/picasa-importalas.md`). A tippek, a gombok és a
//! figyelmeztetés magyar alakja a PicasaPy fordításával egyezik; a folyamat és a hibák magyar
//! szövege a specé, angol alakjuk nincs leírva.

/// Rögzített felirat angol és magyar alakban.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Felirat {
    pub angol: &'static str,
    pub magyar: &'static str,
}

const fn felirat(angol: &'static str, magyar: &'static str) -> Felirat {
    Felirat { angol, magyar }
}

/// Összeállított szöveg angol és magyar alakban.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Szoveg {
    pub angol: String,
    pub magyar: String,
}

/// A tipp-sor (`importtiptext`) négy állapota, a spec sorrendjében.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipp {
    /// Kézi elnevezésnél még hiányzik valami az importáláshoz.
    MappanevKell,
    /// Kézi elnevezésnél indítható az importálás.
    Importalhat,
    /// Külön mappa minden készítési dátumnak.
    Datumonkent,
    /// Egyetlen mappa a mai dátummal.
    MaiDatum,
}

impl Tipp {
    pub const MIND: [Self; 4] = [
        Self::MappanevKell,
        Self::Importalhat,
        Self::Datumonkent,
        Self::MaiDatum,
    ];

    const fn felirat(self) -> Felirat {
        match self {
            Self::MappanevKell => felirat(
                "Enter new folder title or choose existing folder to continue",
                "A folytatáshoz írjon be egy új mappanevet, vagy válasszon egy létező mappát",
            ),
            Self::Importalhat => felirat(
                "Click Import All or Import Selected",
                "Válassza az összes album vagy a kijelölt albumok importálását",
            ),
            Self::Datumonkent => felirat(
                "Import into separate folders for each date taken",
                "Importálás külön mappákba a készítési időpontok szerint",
            ),
            Self::MaiDatum => felirat(
                "Import into folder with today's date",
                "Importálás mappába, mai dátummal",
            ),
        }
    }

    #[must_use]
    pub const fn angol(self) -> &'static str {
        self.felirat().angol
    }

    #[must_use]
    pub const fn magyar(self) -> &'static str {
        self.felirat().magyar
    }
}

pub const GOMB_IMPORT_ALL: Felirat = felirat("Import All", "Az összes importálása");
pub const GOMB_IMPORT_SELECTED: Felirat = felirat("Import Selected", "Kijelöltek importálása");
pub const GOMB_MEGSE: Felirat = felirat("Cancel", "Mégse");
pub const KAPCSOLO_MASODPELDANYOK: Felirat = felirat("Exclude Duplicates", "Duplikátumok kizárása");

/// Az üres forrás felirata (`acquirepanel/nothing`).
pub const URES_ALLAPOT: &str = "No photos available";

/// A panel elemei és angol feliratuk, illetve súgójuk a spec táblája szerint.
pub const PANEL_FELIRATOK: [(&str, &str); 18] = [
    ("acquirepanel/import_from_label", "Import from:"),
    ("acquirepanel/import_to_label", "Import to:"),
    ("acquirepanel/subfolder_label", "Folder title:"),
    (
        "acquirepanel/excludedupesbutton",
        "Exclude photos that are already imported into PicasaPy",
    ),
    (
        "acquirepanel/excludedupes_label",
        KAPCSOLO_MASODPELDANYOK.angol,
    ),
    ("previewlabel", "Preview"),
    ("importtraylabel", "Import Tray"),
    ("acquirepanel/nothing", URES_ALLAPOT),
    ("acquirepanel/rotate1button", "Rotate the Photo clockwise"),
    (
        "acquirepanel/rotate2button",
        "Rotate the Photo counter-clockwise",
    ),
    ("acquirepanel/previousbutton", "View the previous Photo"),
    ("acquirepanel/nextbutton", "View the next Photo"),
    ("acquirepanel/startoggle", "Add/Remove Star"),
    ("acquirepanel/excludetoggle", "Exclude/Include"),
    ("acquirepanel/delete_label", "After Copying:"),
    ("acquirepanel/anowbutton", GOMB_IMPORT_ALL.angol),
    ("acquirepanel/import_selected", GOMB_IMPORT_SELECTED.angol),
    ("acquirepanel/acancelbutton", GOMB_MEGSE.angol),
];

pub const MEGEROSITES_CIM: Felirat = felirat("Confirm Remove", "Eltávolítás jóváhagyása");
pub const MASOLT_TORLES_KERDES: Felirat = felirat(
    "Are you sure you want to remove the imported files from your card? This cannot be undone.",
    "Biztosan eltávolítja az importált fájlokat a kártyáról? A művelet nem vonható vissza.",
);
pub const MASOLT_TORLES_IGEN: Felirat =
    felirat("Remove Imported Files", "Importált fájlok eltávolítása");
pub const MIND_TORLES_IGEN: Felirat = felirat("Remove All Files", "Az összes fájl eltávolítása");

/// A forrásról törlés megerősítő kérdése.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Megerosites {
    pub cim: Felirat,
    pub uzenet: Szoveg,
    pub igen: Felirat,
    pub megse: Felirat,
    /// Van-e „ne jelenjen meg többet” jelölő; törlésnél nincs.
    pub elnyomhato: bool,
}

impl Megerosites {
    fn uj(uzenet: Szoveg, igen: Felirat) -> Self {
        Self {
            cim: MEGEROSITES_CIM,
            uzenet,
            igen,
            megse: GOMB_MEGSE,
            elnyomhato: false,
        }
    }

    pub(super) fn masolt_torlese() -> Self {
        Self::uj(kitoltve(MASOLT_TORLES_KERDES, 0), MASOLT_TORLES_IGEN)
    }

    pub(super) fn mind_torlese(figyelmeztetes: Szoveg) -> Self {
        Self::uj(figyelmeztetes, MIND_TORLES_IGEN)
    }
}

const KARTYA_BEVEZETO: Felirat = felirat(
    "WARNING\n\nYou have chosen to delete ALL FILES from the source media.\n\n",
    "FIGYELMEZTETÉS\n\nAzt választotta, hogy az ÖSSZES FÁJLT törli a forrás adathordozóról.\n\n",
);
const KARTYA_TOROLT: Felirat = felirat(
    "After importing, %d file(s) will be deleted.\n",
    "Importálás után a program %d fájlt töröl.\n",
);
const KARTYA_ISMERETLEN_SZAM: Felirat = felirat(
    "An unknown number of files will be deleted after importing.\n",
    "A program ismeretlen számú fájlt fog törölni az importálás után.\n",
);
/// Elé a darabszám kerül (`1 file ` / `1 fájl `).
const KARTYA_EGY_MASODPELDANY: Felirat = felirat(
    "will not be imported because it is already a duplicate in PicasaPy.\n",
    "nem lesz importálva, mert már másodpéldány a PicasaPy-ban.\n",
);
const KARTYA_TOBB_MASODPELDANY: Felirat = felirat(
    "will not be imported because they are already duplicates in PicasaPy.\n",
    "nem lesz importálva, mert már másodpéldányok a PicasaPy-ban.\n",
);
const KARTYA_EGY_IDEGEN: Felirat = felirat(
    "\nPicasaPy does not recognize 1 of the files to be deleted.\n",
    "\nA PicasaPy 1 fájlt nem ismer fel a törlendő fájlok közül.\n",
);
const KARTYA_TOBB_IDEGEN: Felirat = felirat(
    "\nPicasaPy does not recognize %d of the files to be deleted.\n",
    "\nA PicasaPy %d fájlt nem ismer fel a törlendő fájlok közül.\n",
);
const KARTYA_ZARAS: Felirat = felirat(
    "\nAre you sure you want to remove ALL FILES?\n\nTHIS CANNOT BE UNDONE.\n",
    "\nBiztosan eltávolítja az ÖSSZES FÁJLT?\n\nA MŰVELET NEM VONHATÓ VISSZA.\n",
);

/// A spec törlési darabjai erőforrás-kulccsal, magyarul. A `Selected`, a `NotImported` és a két
/// `Excluded` darabot a modell nem fűzi össze: nincs leírt szabályuk.
pub const KARTYA_DARABOK: [(&str, &str); 12] = [
    ("WipeCardIntro", KARTYA_BEVEZETO.magyar),
    ("WipeCardDupesNotDone", KARTYA_TOROLT.magyar),
    ("WipeCardScanNotDone", KARTYA_ISMERETLEN_SZAM.magyar),
    (
        "WipeCardScanNotDoneSelected",
        "A program ismeretlen számú fájlt fog törölni a forrás adathordozóról, ha csak ennyi \
         fájlt importál:",
    ),
    ("WipeCardNotImported", "nem lesz importálva."),
    ("WipeCardSingleDupe", KARTYA_EGY_MASODPELDANY.magyar),
    ("WipeCardMultiDupes", KARTYA_TOBB_MASODPELDANY.magyar),
    (
        "WipeCardSingleExlcuded",
        "Ezek egyike már másodpéldány a PicasaPy-ban.\n",
    ),
    (
        "WipeCardMultiExcluded",
        "%d már másodpéldány a PicasaPy-ban.\n",
    ),
    ("WipeCard1OtherFile", KARTYA_EGY_IDEGEN.magyar),
    ("WipeCardOtherFiles", KARTYA_TOBB_IDEGEN.magyar),
    ("WipeCardFinalWarning", KARTYA_ZARAS.magyar),
];

/// Amit a forrásról a figyelmeztetés megírásakor tudunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KartyaTenyek {
    /// Lefutott-e a beolvasás; amíg nem, a darabszám ismeretlen.
    pub pasztazott: bool,
    /// A törlendő fájlok száma.
    pub osszes: usize,
    /// Ennyi nem lesz importálva, mert már másodpéldány.
    pub masodpeldany: usize,
    /// Ennyit nem ismer fel a program.
    pub ismeretlen: usize,
}

fn kitoltve(minta: Felirat, darab: usize) -> Szoveg {
    let darab = darab.to_string();
    Szoveg {
        angol: minta.angol.replace("%d", &darab),
        magyar: minta.magyar.replace("%d", &darab),
    }
}

fn masodpeldany_mondat(darab: usize) -> Option<Szoveg> {
    let (fajl, minta) = match darab {
        0 => return None,
        1 => ("file", KARTYA_EGY_MASODPELDANY),
        _ => ("files", KARTYA_TOBB_MASODPELDANY),
    };
    Some(Szoveg {
        angol: format!("{darab} {fajl} {}", minta.angol),
        magyar: format!("{darab} fájl {}", minta.magyar),
    })
}

fn idegen_mondat(darab: usize) -> Option<Szoveg> {
    match darab {
        0 => None,
        1 => Some(kitoltve(KARTYA_EGY_IDEGEN, darab)),
        _ => Some(kitoltve(KARTYA_TOBB_IDEGEN, darab)),
    }
}

/// A „minden fájl törlése” figyelmeztetése a spec darabjaiból, a PicasaPy
/// `wipe_card_warning` szabályai szerint.
#[must_use]
pub fn torles_figyelmeztetes(tenyek: &KartyaTenyek) -> Szoveg {
    let darabszam = if tenyek.pasztazott {
        kitoltve(KARTYA_TOROLT, tenyek.osszes)
    } else {
        kitoltve(KARTYA_ISMERETLEN_SZAM, 0)
    };
    let darabok: Vec<Szoveg> = [
        Some(kitoltve(KARTYA_BEVEZETO, 0)),
        Some(darabszam),
        masodpeldany_mondat(tenyek.masodpeldany),
        idegen_mondat(tenyek.ismeretlen),
        Some(kitoltve(KARTYA_ZARAS, 0)),
    ]
    .into_iter()
    .flatten()
    .collect();
    Szoveg {
        angol: darabok.iter().map(|darab| darab.angol.as_str()).collect(),
        magyar: darabok.iter().map(|darab| darab.magyar.as_str()).collect(),
    }
}

/// Az importálás menetének feliratai (magyarul).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folyamat {
    Betoltes { db: usize },
    Masolas { kesz: usize, osszes: usize },
    Befejezes,
    Karbantartas,
    Beolvasva { db: usize },
    Elkeszult,
    HibaTortent,
}

impl Folyamat {
    #[must_use]
    pub fn magyar(self) -> String {
        match self {
            Self::Betoltes { db } => format!("{db} fájl betöltése"),
            // a magyar szöveg a két számot az angolhoz képest felcserélve írja ki
            Self::Masolas { kesz, osszes } => format!("{osszes} / {kesz} fájl másolása"),
            Self::Befejezes => "Befejezés".to_string(),
            Self::Karbantartas => "Karbantartás".to_string(),
            Self::Beolvasva { db } => format!("{db} fájl beolvasva"),
            Self::Elkeszult => "Az importálás elkészült".to_string(),
            Self::HibaTortent => "Hiba történt az importálás során".to_string(),
        }
    }
}

/// Az importálás hibái.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportHiba {
    NincsKapcsolat,
    FoglaltEszkoz,
    Fajl,
    Ismeretlen,
}

impl ImportHiba {
    pub const MIND: [Self; 4] = [
        Self::NincsKapcsolat,
        Self::FoglaltEszkoz,
        Self::Fajl,
        Self::Ismeretlen,
    ];

    /// Az eredeti erőforrás kulcsa.
    #[must_use]
    pub const fn eroforras(self) -> &'static str {
        match self {
            Self::NincsKapcsolat => "eNoConnection",
            Self::FoglaltEszkoz => "eAuthenticationErr",
            Self::Fajl => "eFileErr",
            Self::Ismeretlen => "eAllErr",
        }
    }

    #[must_use]
    pub const fn magyar(self) -> &'static str {
        match self {
            Self::NincsKapcsolat => {
                "Nem sikerült az eszközhöz csatlakozni. Ellenőrizze a kapcsolatot."
            }
            Self::FoglaltEszkoz => "A kijelölt eszköz foglalt. Próbálkozzon újra",
            Self::Fajl => {
                "Hiba történt az importálási kísérlet során. Nem érhető el a forrás, illetve \
                 megtelt vagy írásvédett a cél."
            }
            Self::Ismeretlen => "Ismeretlen hiba történt az importálási kísérlet során.",
        }
    }
}
