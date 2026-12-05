//! A Címkék panel felület nélküli modellje (#311).
//!
//! A mérce az eredeti Picasa (`docs/specs/jobb-fiok-meretek.md`,
//! `docs/specs/picasa-beviteli-mezok.md`, `docs/specs/paritas-ellenorzes.md`), valamint ahol a
//! specifikáció hallgat, a futó PicasaPy (`app/keywords_controller.py`, `qml/PicasaPy/TagsPanel.qml`,
//! `qml/PicasaPy/QuickTagsConfigDialog.qml`).
//!
//! A specifikáció és a PicasaPy eltéréseinél a specifikáció dönt:
//! - A tíz gyorscímke-gomb elrendezése a `docs/specs/jobb-fiok-meretek.md` 3. szakasza szerint
//!   2-3-2-3 soros (21 px magasság, 128/129 és 85 px szélesség, 242x3-as elválasztó az 1. és 2.
//!   sor között), szemben a `keywords_controller.py` elavult `2x5` / `2x4` megjegyzéseivel.
//! - A gyorscímke-Autofill jelöltlistájának tokenbontása (`0x00437380`, `0x009881d0`,
//!   `paritas-ellenorzes.md` 2. és A4) vesszőnél bont és az üres (`""`) részeket kihagyja, de nem
//!   vágja le a szóközöket; a PicasaPy `_split_keywords`-szel szóközöket is vág.
//! - A gyorscímke-Autofill jelöltlistájából (`0x0063d550`, `paritas-ellenorzes.md` Ghidra-kiegészítés
//!   3) a két legutóbbi címke csak akkor esik ki, ha a legutóbbiak fenntartása be van kapcsolva; a
//!   PicasaPy kikapcsolt kapcsolónál is kizárja őket.
//! - A gyorscímke-Autofill mezőütközési vizsgálata (`0x0083f8f0`, `paritas-ellenorzes.md` 5/b)
//!   csak az aktív kezdőszlottól (`2..9`, illetve `0..9`) nézi a meglévő szövegeket; a PicasaPy a
//!   rejtett `0..1` szlotokat is figyelembe veszi.
//! - A tömeges (> 30 kép) kijelölés megerősítése (`0x0063bb30` -> `0x0063bed0`,
//!   `paritas-ellenorzes.md` A7 és 5. jegytörzs) tokenenként külön fut, míg a PicasaPy fő panelje
//!   egyszeri párbeszéddel felülírja a függő ablakot.
//! - A látható címkelista a specifikáció (`0x0063ae00`) szerint az egyes címkék kijelölésbeli
//!   darabszámát is tárolja (a `TagsPanel.qml` jelenleg csak a `szoveg` mezőt jeleníti meg).
//! - A `panel_allapota` fejlécdöntése a `picasa-beviteli-mezok.md` `0x0063ae00` leírását követi:
//!   az egyelemű kijelölés ága megelőzi a teljes album predikátumát. A PicasaPy `TagsPanel.qml`
//!   sorrendje fordított, ezért egyelemű teljes album kijelölésénél más fejlécet ad.
//! - Az INI és JPEG ág (`CimkeTarolasiTerv`): a PicasaPy `_apply_keywords` szabálya szerint
//!   `.jpg`/`.jpeg` esetén az IPTC Keywords (`2:25`) az elsődleges cél, és siker esetén nincs
//!   `.picasa.ini` `keywords=` módosítás (csak sikertelenség esetén lép életbe az INI-tartalék);
//!   maga a lemezírás és a `backuphash` mentése a későbbi lemezíró feladata.
//! - Tudatos, spec által rögzített eltérés: a tokeneket nem csonkítjuk 128 bájtnál
//!   (`paritas-ellenorzes.md` A4). A PicasaPy `selectionReadOnly` kapuja tiltja a bevitelt és a
//!   hozzáadást, de a címke eltávolító QML jele írásvédett kijelölésnél is lefut; a modell ezt
//!   követi a mért `qml_readonly_remove` mintával.
//! - A specifikáció szerint az eredeti panelen nincs íráskapu, és az eredeti viselkedést mérés
//!   előtt nem bontjuk vissza; ezért a modell a PicasaPy íráskapuját viszi tovább.
//! - A beviteli mező üresség- és `+`-gomb-ellenőrzése (`qml_trim`) a `TagsPanel.qml`
//!   `String.trim()` viselkedését követi (`char::is_whitespace()` + `U+FEFF`), míg a címketisztítás
//!   (`cimke_tisztitas`) a Python `str.split()` szóközszabályát (`U+001C..U+001F` is szóköz,
//!   `U+FEFF` nem).
//! - A mentett kulcsszó-CSV bontása a PicasaPy `_split_keywords` szabályát követi: vessző mentén
//!   bont, csak a címkék széleit vágja, a belső szóközöket változatlanul hagyja. A
//!   `cimke_tisztitas` az A4 szerinti beírt címkére vonatkozik.
//! - Az eredeti hozzáadás `__stricmp` szerint hasonlít, a modell teljes Unicode casefoldot
//!   használ, és az eredeti nem ASCII összehasonlítása mérés nélkül nyitott.
//! - A mért PicasaPy `autofillQuickTagLabels` a `" "` jelöltet visszaadja, de a
//!   `quickTagButtons` tisztítás után üres gombot ad; a modell már a szlotba írás előtt kihagyja.
//! - A kis- és nagybetű-összevonás (`cimke_osszehasonlito_alak`) kizárólag `std`-vel a teljes
//!   Unicode `CaseFolding.txt` C+F táblát valósítja meg a PicasaPy `str.casefold()` szerint.
//!
//! A modell kizárólag memóriában számol, lemezre nem ír és nem olvas.

use std::collections::{HashMap, HashSet};

#[path = "cimkepanel_gyorscimke.rs"]
mod gyorscimke;

pub use gyorscimke::{
    gyorscimke_elrendezes, BeirtHozzaadasEredmeny, GyorscimkeElrendezes, GyorscimkeElvalaszto,
    GyorscimkeGomb, GyorscimkeGombGeometria, GyorscimkeKattintasMuvelet, GyorscimkeKattintasTerv,
    Gyorscimkek, TokenVegrehajtas, TokenVegrehajtasAllapot,
};

/// A gyorscímke-gombok és beállítómezők száma.
pub const GYORSCIMKE_HELYEK: usize = 10;
/// A legutóbb használt címkék számára fenntartható felső helyek száma.
pub const GYORSCIMKE_LEGUTOBBI_HELYEK: usize = 2;
/// A gyorscímke-Autofill forrásának egyedi elemkorlátja a legutóbbiak szűrése előtt.
pub const GYORSCIMKE_AUTOFILL_KORLAT: usize = 100;
/// Ennyi kijelölt kép fölött kér megerősítést a tömeges címkézés.
pub const TOMEGES_MEGEROSITES_KUSZOB: usize = 30;

/// Az üres gyorscímke-gomb alapértelmezett felirata (`TagPanel::empty`).
pub const GYORSCIMKE_URES_FELIRAT: &str = "?";
/// Az üres gyorscímke-gomb buboréksúgója (`TagPanel::emptytip`).
pub const GYORSCIMKE_URES_SUGO: &str = "Click to configure quick tags";
/// A szöveg nélküli bevitel párbeszédének angol szövege (`TagPanel::notify_notext`).
pub const SZOVEG_NELKULI_UZENET_ANGOL: &str = "Type in a tag (word or phrase) in the text box to the left of the button you just pressed.\n\nThen press the button again to add the tag to the selected items.\n\n(TIP: Press <ENTER> after you type in your tag to automatically add the tag without pressing the button)";
/// A tömeges címkézés megerősítő szövege (`CThumbUI::keyword_warning_fmt`).
pub const TOMEGES_MEGEROSITES_ANGOL: &str = "You have a fairly large number of items selected.\n\nAre you sure you want to apply this tag to all %d items?";

/// Egy kijelölt vagy könyvtárbeli kép leírása lemezművelet nélkül.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KepCimkeAdat {
    /// A kép sora a rácsban.
    pub sor: usize,
    /// A fájlnév (egyelemű kijelölés fejlécéhez).
    pub nev: String,
    /// A szülő mappa útvonala (írásvédettségi csoportosításhoz).
    pub mappa: String,
    /// A hatásos kulcsszavak nyers CSV-szövege.
    pub cimkek: Option<String>,
    /// Igaz, ha a kép mappája írható.
    pub irhato: bool,
}

impl KepCimkeAdat {
    /// Új kép-címke leírót hoz létre.
    #[must_use]
    pub fn uj(sor: usize, nev: &str, mappa: &str, cimkek: Option<&str>, irhato: bool) -> Self {
        Self {
            sor,
            nev: nev.to_owned(),
            mappa: mappa.to_owned(),
            cimkek: cimkek.map(str::to_owned),
            irhato,
        }
    }
}

/// A Címkék panel listájában megjelenő egyedi címke és kijelölésbeli előfordulásszáma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LathatoCimke {
    /// A címke első előfordulás szerinti írásmódja.
    pub szoveg: String,
    /// Hány kijelölt képen szerepel a címke.
    pub darab: usize,
}

/// A kijelölés címkefejlécének állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FejlecSzoveg {
    /// Nincs kijelölt kép.
    Ures,
    /// Pontosan egy kép van kijelölve (`TagPanel::tag_info_single`).
    EgyKep {
        /// A kijelölt kép fájlneve.
        fajlnev: String,
    },
    /// Több kép van kijelölve (`TagPanel::tag_info_multiple`).
    TobbKep,
    /// A teljes megjelenített album ki van jelölve (`TagPanel::tag_info_whole_album`).
    TeljesAlbum,
}

impl FejlecSzoveg {
    /// A fejléc angol forrásszövege.
    #[must_use]
    pub fn angol_szoveg(&self) -> String {
        match self {
            Self::Ures => String::new(),
            Self::EgyKep { fajlnev } => format!("Tags in {fajlnev}:"),
            Self::TobbKep => "Tags in the current selection:".to_owned(),
            Self::TeljesAlbum => "Tags in the current selection (whole album):".to_owned(),
        }
    }
}

/// A Címkék panel vezérlőinek láthatósági és engedélyezési állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CimkePanelAllapot {
    /// Van-e legalább egy kijelölt kép.
    pub van_kijeloles: bool,
    /// Van-e a kijelölésben nem írható mappa.
    pub csak_olvashato: bool,
    /// Szerkeszthető-e a kijelölés (`van_kijeloles && !csak_olvashato`).
    pub cimkezheto: bool,
    /// A beviteli mező engedélyezett-e.
    pub beviteli_mezo_engedett: bool,
    /// A `+` gomb engedélyezett-e (`cimkezheto` és nem üres a levágott bevitel).
    pub plusz_gomb_engedett: bool,
    /// A tíz gyorscímke-gomb engedélyezett-e.
    pub gyorscimke_gombok_engedettek: bool,
    /// Látszik-e az írásvédettségi figyelmeztetés.
    pub irasvedett_figyelmeztetes: bool,
    /// Látszik-e a kijelölésre kérő szöveg.
    pub kijeloles_kero_szoveg: bool,
    /// A kiválasztás fejléce.
    pub fejlec: FejlecSzoveg,
    /// A kijelölés látható címkelistája.
    pub lathato_cimkek: Vec<LathatoCimke>,
}

/// A beviteli mező beküldésének (Enter / `+`) döntése.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeviteliMuvelet {
    /// Nincs kijelölés: a beküldés hatástalan.
    NincsKijeloles,
    /// Írásvédett kijelölés: a bevitel tiltott.
    Irasvedett,
    /// Üres vagy csak térközt tartalmazó szöveg: a `TagPanel::notify_notext` párbeszéd nyílik.
    SzovegNelkuliParbeszed,
    /// Tisztított, vesszőnként szétbontott nem üres címkék hozzáadása.
    Hozzaadas {
        /// A feldolgozandó címkék a bevitel sorrendjében.
        cimkek: Vec<String>,
        /// Igaz, ha a kijelölés meghaladja a 30 elemet.
        tomeges_megerosites_kell: bool,
    },
}

/// Egyetlen token hozzáadási lépése a beviteli sorban (`0x0063bb30` -> `0x0063bed0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenHozzaadasLepes {
    /// A tisztított, nem üres token szövege.
    pub cimke: String,
    /// Igaz, ha a kijelölés meghaladja a 30 elemet, és erre a tokenre külön megerősítés kell.
    pub tomeges_megerosites_kell: bool,
    /// A megerősítő párbeszéd angol üzenete (`CThumbUI::keyword_warning_fmt`), ha szükséges.
    pub megerosito_uzenet_angol: Option<String>,
}

/// A címkemódosítás tervezett tárolási célja lemezírás nélkül (`_apply_keywords`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CimkeTarolasiTerv {
    /// Nem JPEG fájl: a `.picasa.ini` `keywords=` kulcsa frissül (vagy törlődik, ha `None`).
    Ini {
        /// A `.picasa.ini` `keywords=` kulcsába kerülő érték, vagy `None`, ha törölni kell.
        ini_ertek: Option<String>,
    },
    /// `.jpg` vagy `.jpeg` fájl: először az IPTC Keywords (`2:25`) írandó; siker esetén nincs
    /// `.picasa.ini` `keywords=` módosítás, sikertelenség esetén az `ini_tartalek` írható.
    JpegIptcElso {
        /// Az IPTC `2:25` mezőbe írandó címkelista.
        iptc_cimkek: Vec<String>,
        /// A `.picasa.ini` `keywords=` tartalék értéke IPTC-hiba esetére (`None` = törlés).
        ini_tartalek: Option<String>,
    },
}

/// Egyetlen kép megváltozott címkeállapota írás nélkül.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KepCimkeValtozas {
    /// A kép sora a rácsban.
    pub sor: usize,
    /// A kép korábbi, szétválasztott címkéi.
    pub elotte: Vec<String>,
    /// A kép új címkelistája.
    pub utana: Vec<String>,
    /// A `.picasa.ini` `keywords=` kulcsába közvetlenül írandó érték (`JpegIptcElso` esetén
    /// `None`, mert sikeres IPTC-írásnál nincs INI `keywords=` módosítás).
    pub ini_ertek: Option<String>,
    /// A fájl kiterjesztése szerinti tárolási terv (IPTC-első JPEG-nél vagy közvetlen INI).
    pub tarolas: CimkeTarolasiTerv,
}

impl KepCimkeValtozas {
    /// Megváltozott kép tárolási tervének összeállítása a fájlnév alapján.
    #[must_use]
    pub fn uj(sor: usize, fajlnev: &str, elotte: Vec<String>, utana: Vec<String>) -> Self {
        let csv = (!utana.is_empty()).then(|| utana.join(","));
        if jpeg_fajl_e(fajlnev) {
            Self {
                sor,
                elotte,
                tarolas: CimkeTarolasiTerv::JpegIptcElso {
                    iptc_cimkek: utana.clone(),
                    ini_tartalek: csv,
                },
                utana,
                ini_ertek: None,
            }
        } else {
            Self {
                sor,
                elotte,
                utana,
                ini_ertek: csv.clone(),
                tarolas: CimkeTarolasiTerv::Ini { ini_ertek: csv },
            }
        }
    }

    /// Visszaadja a `.picasa.ini` `keywords=` műveletet az IPTC-írás kimenete alapján:
    /// `None` = nincs INI `keywords=` módosítás; `Some(Some(s))` = kulcs beállítása;
    /// `Some(None)` = kulcs eltávolítása.
    #[must_use]
    pub fn ini_modositas(&self, iptc_sikerult: bool) -> Option<Option<&str>> {
        match &self.tarolas {
            CimkeTarolasiTerv::Ini { ini_ertek } => Some(ini_ertek.as_deref()),
            CimkeTarolasiTerv::JpegIptcElso { ini_tartalek, .. } => {
                (!iptc_sikerult).then_some(ini_tartalek.as_deref())
            }
        }
    }
}

/// Egy hozzáadási vagy eltávolítási művelet képenkénti terve.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MuveletTerv {
    /// A tisztított címkék, amelyekre a művelet lefutott.
    pub cimkek: Vec<String>,
    /// Csak azoknak a képeknek a változása, amelyek ténylegesen módosulnak.
    pub valtozasok: Vec<KepCimkeValtozas>,
}

/// Igaz, ha a fájlnév `.jpg` vagy `.jpeg` kiterjesztésű (kis- és nagybetűtől függetlenül).
#[must_use]
pub fn jpeg_fajl_e(fajlnev: &str) -> bool {
    let kis = fajlnev.to_ascii_lowercase();
    kis.ends_with(".jpg") || kis.ends_with(".jpeg")
}

/// A tömeges címkézés megerősítő üzenete a kijelölt elemszámmal (`CThumbUI::keyword_warning_fmt`).
#[must_use]
pub fn tomeges_megerosites_szoveg(darab: usize) -> String {
    TOMEGES_MEGEROSITES_ANGOL.replacen("%d", &darab.to_string(), 1)
}

/// Python `str.strip()`-pel egyező térközlevágás (beleértve a 0x0b-0x0c és 0x1c-0x1f jeleket).
fn python_szokoz_e(jel: char) -> bool {
    jel.is_whitespace() || matches!(jel, '\u{000b}' | '\u{000c}' | '\u{001c}'..='\u{001f}')
}

fn python_strip(szoveg: &str) -> &str {
    szoveg.trim_matches(python_szokoz_e)
}

/// A QML `String.trim()` fehér szóközei (`char::is_whitespace()` + `U+FEFF`; a `U+001C..U+001F`
/// vezérlőjelek nem tartoznak ide).
fn qml_szokoz_e(jel: char) -> bool {
    jel.is_whitespace() || jel == '\u{feff}'
}

pub(super) fn qml_trim(szoveg: &str) -> &str {
    szoveg.trim_matches(qml_szokoz_e)
}

/// A hatásos kulcsszó-CSV felbontása szélein tisztított, nem üres címkékre (`_split_keywords`).
#[must_use]
pub fn cimkek_szetvalasztasa(nyers: Option<&str>) -> Vec<String> {
    let Some(szoveg) = nyers else {
        return Vec::new();
    };
    if szoveg.is_empty() {
        return Vec::new();
    }
    szoveg
        .split(',')
        .map(python_strip)
        .filter(|resz| !resz.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Egyetlen címke normalizálása: a vessző és a térközsorok egyetlen ASCII szóközre simulnak
/// (`_clean_keyword`).
#[must_use]
pub fn cimke_tisztitas(szoveg: &str) -> String {
    let vesszo_nelkul = szoveg.replace(',', " ");
    let mut eredmeny = String::new();
    for resz in vesszo_nelkul
        .split(python_szokoz_e)
        .filter(|darab| !darab.is_empty())
    {
        if !eredmeny.is_empty() {
            eredmeny.push(' ');
        }
        eredmeny.push_str(resz);
    }
    eredmeny
}

/// A látható címkelista rendezéséhez és egyedítéséhez használt ASCII-kisbetűsítés
/// (`_ascii_fold_keyword`): csak az `A`..`Z` betűket hajtja kisbetűre, az ékezetes nagybetűket
/// változatlanul hagyja.
#[must_use]
pub fn cimke_ascii_kisbetu(cimke: &str) -> String {
    cimke.to_ascii_lowercase()
}

/// A hozzáadásnál és eltávolításnál használt Unicode `CaseFolding.txt` C+F összehasonlító alak
/// (Python `str.casefold()`): megőrzi az ékezetes különbségeket (`á` != `a`), de teljes körűen
/// összevonja a kis- és nagybetűs, valamint többkarakteres alakokat (`ß`/`ẞ` == `ss`, `ς` == `σ`).
#[must_use]
pub fn cimke_osszehasonlito_alak(cimke: &str) -> String {
    let mut ki = String::with_capacity(cimke.len());
    for jel in cimke.chars() {
        match jel {
            '\u{13A0}'..='\u{13F5}' => ki.push(jel),
            '\u{13F8}'..='\u{13FD}' => {
                if let Some(c) = char::from_u32(jel as u32 - 8) {
                    ki.push(c);
                }
            }
            '\u{AB70}'..='\u{ABBF}' => {
                if let Some(c) = char::from_u32(jel as u32 - 0xAB70 + 0x13A0) {
                    ki.push(c);
                }
            }
            '\u{1F80}'..='\u{1F8F}' => {
                if let Some(c) = char::from_u32(0x1F00 + (jel as u32 & 7)) {
                    ki.push(c);
                    ki.push('\u{03B9}');
                }
            }
            '\u{1F90}'..='\u{1F9F}' => {
                if let Some(c) = char::from_u32(0x1F20 + (jel as u32 & 7)) {
                    ki.push(c);
                    ki.push('\u{03B9}');
                }
            }
            '\u{1FA0}'..='\u{1FAF}' => {
                if let Some(c) = char::from_u32(0x1F60 + (jel as u32 & 7)) {
                    ki.push(c);
                    ki.push('\u{03B9}');
                }
            }
            '\u{00B5}' => ki.push('\u{03BC}'),
            '\u{00DF}' | '\u{1E9E}' => ki.push_str("ss"),
            '\u{0149}' => ki.push_str("\u{02BC}n"),
            '\u{017F}' => ki.push('s'),
            '\u{01F0}' => ki.push_str("j\u{030C}"),
            '\u{0345}' | '\u{1FBE}' => ki.push('\u{03B9}'),
            '\u{0390}' | '\u{1FD3}' => ki.push_str("\u{03B9}\u{0308}\u{0301}"),
            '\u{03B0}' | '\u{1FE3}' => ki.push_str("\u{03C5}\u{0308}\u{0301}"),
            '\u{03C2}' => ki.push('\u{03C3}'),
            '\u{03D0}' => ki.push('\u{03B2}'),
            '\u{03D1}' => ki.push('\u{03B8}'),
            '\u{03D5}' => ki.push('\u{03C6}'),
            '\u{03D6}' => ki.push('\u{03C0}'),
            '\u{03F0}' => ki.push('\u{03BA}'),
            '\u{03F1}' => ki.push('\u{03C1}'),
            '\u{03F5}' => ki.push('\u{03B5}'),
            '\u{0587}' => ki.push_str("\u{0565}\u{0582}"),
            '\u{1C80}' => ki.push('\u{0432}'),
            '\u{1C81}' => ki.push('\u{0434}'),
            '\u{1C82}' => ki.push('\u{043E}'),
            '\u{1C83}' => ki.push('\u{0441}'),
            '\u{1C84}' | '\u{1C85}' => ki.push('\u{0442}'),
            '\u{1C86}' => ki.push('\u{044A}'),
            '\u{1C87}' => ki.push('\u{0463}'),
            '\u{1C88}' => ki.push('\u{A64B}'),
            '\u{1E96}' => ki.push_str("h\u{0331}"),
            '\u{1E97}' => ki.push_str("t\u{0308}"),
            '\u{1E98}' => ki.push_str("w\u{030A}"),
            '\u{1E99}' => ki.push_str("y\u{030A}"),
            '\u{1E9A}' => ki.push_str("a\u{02BE}"),
            '\u{1E9B}' => ki.push('\u{1E61}'),
            '\u{1F50}' => ki.push_str("\u{03C5}\u{0313}"),
            '\u{1F52}' => ki.push_str("\u{03C5}\u{0313}\u{0300}"),
            '\u{1F54}' => ki.push_str("\u{03C5}\u{0313}\u{0301}"),
            '\u{1F56}' => ki.push_str("\u{03C5}\u{0313}\u{0342}"),
            '\u{1FB2}' => ki.push_str("\u{1F70}\u{03B9}"),
            '\u{1FB3}' | '\u{1FBC}' => ki.push_str("\u{03B1}\u{03B9}"),
            '\u{1FB4}' => ki.push_str("\u{03AC}\u{03B9}"),
            '\u{1FB6}' => ki.push_str("\u{03B1}\u{0342}"),
            '\u{1FB7}' => ki.push_str("\u{03B1}\u{0342}\u{03B9}"),
            '\u{1FC2}' => ki.push_str("\u{1F74}\u{03B9}"),
            '\u{1FC3}' | '\u{1FCC}' => ki.push_str("\u{03B7}\u{03B9}"),
            '\u{1FC4}' => ki.push_str("\u{03AE}\u{03B9}"),
            '\u{1FC6}' => ki.push_str("\u{03B7}\u{0342}"),
            '\u{1FC7}' => ki.push_str("\u{03B7}\u{0342}\u{03B9}"),
            '\u{1FD2}' => ki.push_str("\u{03B9}\u{0308}\u{0300}"),
            '\u{1FD6}' => ki.push_str("\u{03B9}\u{0342}"),
            '\u{1FD7}' => ki.push_str("\u{03B9}\u{0308}\u{0342}"),
            '\u{1FE2}' => ki.push_str("\u{03C5}\u{0308}\u{0300}"),
            '\u{1FE4}' => ki.push_str("\u{03C1}\u{0313}"),
            '\u{1FE6}' => ki.push_str("\u{03C5}\u{0342}"),
            '\u{1FE7}' => ki.push_str("\u{03C5}\u{0308}\u{0342}"),
            '\u{1FF2}' => ki.push_str("\u{1F7C}\u{03B9}"),
            '\u{1FF3}' | '\u{1FFC}' => ki.push_str("\u{03C9}\u{03B9}"),
            '\u{1FF4}' => ki.push_str("\u{03CE}\u{03B9}"),
            '\u{1FF6}' => ki.push_str("\u{03C9}\u{0342}"),
            '\u{1FF7}' => ki.push_str("\u{03C9}\u{0342}\u{03B9}"),
            '\u{FB00}' => ki.push_str("ff"),
            '\u{FB01}' => ki.push_str("fi"),
            '\u{FB02}' => ki.push_str("fl"),
            '\u{FB03}' => ki.push_str("ffi"),
            '\u{FB04}' => ki.push_str("ffl"),
            '\u{FB05}' | '\u{FB06}' => ki.push_str("st"),
            '\u{FB13}' => ki.push_str("\u{0574}\u{0576}"),
            '\u{FB14}' => ki.push_str("\u{0574}\u{0565}"),
            '\u{FB15}' => ki.push_str("\u{0574}\u{056B}"),
            '\u{FB16}' => ki.push_str("\u{057E}\u{0576}"),
            '\u{FB17}' => ki.push_str("\u{0574}\u{056D}"),
            _ => {
                for kicsi in jel.to_lowercase() {
                    ki.push(kicsi);
                }
            }
        }
    }
    ki
}

/// Igaz, ha a két címke a hozzáadás/eltávolítás kis- és nagybetű-tűrő összevetése szerint azonos.
#[must_use]
pub fn cimkek_azonosak(a: &str, b: &str) -> bool {
    cimke_osszehasonlito_alak(a) == cimke_osszehasonlito_alak(b)
}

/// A panel beviteli mezőjébe írt szöveg felbontása vesszőnél (`TagsPanel.submit`) és
/// tisztítása (`_clean_keyword`), az üres részek kihagyásával.
#[must_use]
pub fn beirt_cimkek_bontasa(beirt: &str) -> Vec<String> {
    beirt
        .split(',')
        .map(qml_trim)
        .filter(|cimke| !cimke.is_empty())
        .map(cimke_tisztitas)
        .filter(|cimke| !cimke.is_empty())
        .collect()
}

/// A kijelölt képek látható címkéi gyakoriság szerint csökkenő, azon belül az ASCII-kisbetűsített
/// név fordított UTF-8 bájtsorrendjében (`keywordsOfRows` és spec `0x004bd7b0`).
#[must_use]
pub fn lathato_cimkek(kepek: &[KepCimkeAdat]) -> Vec<LathatoCimke> {
    let mut latottak: HashMap<String, (String, usize)> = HashMap::new();
    for kep in kepek {
        let mut kepen_belul: HashSet<String> = HashSet::new();
        for cimke in cimkek_szetvalasztasa(kep.cimkek.as_deref()) {
            let hajtott = cimke_ascii_kisbetu(&cimke);
            if !kepen_belul.insert(hajtott.clone()) {
                continue;
            }
            if let Some((_, darab)) = latottak.get_mut(&hajtott) {
                *darab += 1;
            } else {
                latottak.insert(hajtott, (cimke, 1));
            }
        }
    }

    let mut rendezett: Vec<(String, usize, String)> = latottak
        .into_iter()
        .map(|(hajtott, (elso_irasmod, darab))| (elso_irasmod, darab, hajtott))
        .collect();
    rendezett.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
    rendezett
        .into_iter()
        .map(|(szoveg, darab, _)| LathatoCimke { szoveg, darab })
        .collect()
}

/// Igaz, ha a kijelölésben legalább egy kép mappája nem írható (`selectionReadOnly`).
#[must_use]
pub fn kijeloles_csak_olvashato(kepek: &[KepCimkeAdat]) -> bool {
    let mut ellenorzott_mappak: HashSet<&str> = HashSet::new();
    for kep in kepek {
        if !ellenorzott_mappak.insert(kep.mappa.as_str()) {
            continue;
        }
        if !kep.irhato {
            return true;
        }
    }
    false
}

/// Mappánként legfeljebb egyszer kérdezi a megadott írhatósági függvényt (`selectionReadOnly`).
pub fn kijeloles_csak_olvashato_mappaval(
    kepek: &[KepCimkeAdat],
    mut mappa_irhato: impl FnMut(&str) -> bool,
) -> bool {
    let mut ellenorzott_mappak: HashSet<&str> = HashSet::new();
    for kep in kepek {
        if !ellenorzott_mappak.insert(kep.mappa.as_str()) {
            continue;
        }
        if !mappa_irhato(&kep.mappa) {
            return true;
        }
    }
    false
}

/// A Címkék panel teljes állapotának kiértékelése a kijelölésből és a mező szövegéből.
#[must_use]
pub fn panel_allapota(
    kepek: &[KepCimkeAdat],
    beirt: &str,
    teljes_album: bool,
) -> CimkePanelAllapot {
    let van_kijeloles = !kepek.is_empty();
    let csak_olvashato = kijeloles_csak_olvashato(kepek);
    let cimkezheto = van_kijeloles && !csak_olvashato;
    let fejlec = match kepek {
        [] => FejlecSzoveg::Ures,
        [egyetlen] => FejlecSzoveg::EgyKep {
            fajlnev: egyetlen.nev.clone(),
        },
        _ if teljes_album => FejlecSzoveg::TeljesAlbum,
        _ => FejlecSzoveg::TobbKep,
    };

    CimkePanelAllapot {
        van_kijeloles,
        csak_olvashato,
        cimkezheto,
        beviteli_mezo_engedett: cimkezheto,
        plusz_gomb_engedett: cimkezheto && !qml_trim(beirt).is_empty(),
        gyorscimke_gombok_engedettek: cimkezheto,
        irasvedett_figyelmeztetes: van_kijeloles && csak_olvashato,
        kijeloles_kero_szoveg: !van_kijeloles,
        fejlec,
        lathato_cimkek: lathato_cimkek(kepek),
    }
}

/// A beviteli mező beküldésekor (Enter / `+`) meghozandó paneldöntés (`TagsPanel.submit`).
#[must_use]
pub fn beviteli_muvelet(kepek: &[KepCimkeAdat], beirt: &str) -> BeviteliMuvelet {
    if kepek.is_empty() {
        return BeviteliMuvelet::NincsKijeloles;
    }
    if kijeloles_csak_olvashato(kepek) {
        return BeviteliMuvelet::Irasvedett;
    }
    if qml_trim(beirt).is_empty() {
        return BeviteliMuvelet::SzovegNelkuliParbeszed;
    }
    BeviteliMuvelet::Hozzaadas {
        cimkek: beirt_cimkek_bontasa(beirt),
        tomeges_megerosites_kell: kepek.len() > TOMEGES_MEGEROSITES_KUSZOB,
    }
}

/// A beviteli mező tokenenkénti hozzáadási lépései (`0x0063bb30` -> `0x0063bed0`).
///
/// 30 fölötti kijelölésnél minden nem üres token saját megerősítési lépést kap.
#[must_use]
pub fn beviteli_token_lepesek(kepek: &[KepCimkeAdat], beirt: &str) -> Vec<TokenHozzaadasLepes> {
    if kepek.is_empty() || kijeloles_csak_olvashato(kepek) || qml_trim(beirt).is_empty() {
        return Vec::new();
    }
    let tomeges = kepek.len() > TOMEGES_MEGEROSITES_KUSZOB;
    let uzenet = tomeges.then(|| tomeges_megerosites_szoveg(kepek.len()));
    beirt_cimkek_bontasa(beirt)
        .into_iter()
        .map(|cimke| TokenHozzaadasLepes {
            cimke,
            tomeges_megerosites_kell: tomeges,
            megerosito_uzenet_angol: uzenet.clone(),
        })
        .collect()
}

/// Egyetlen tisztított címke hozzáadásának képenkénti terve (`addKeywordToRows`).
#[must_use]
pub fn hozzaadas_terve(kepek: &[KepCimkeAdat], cimke: &str) -> MuveletTerv {
    if kepek.is_empty() || kijeloles_csak_olvashato(kepek) {
        return MuveletTerv::default();
    }
    let tiszta = cimke_tisztitas(cimke);
    if tiszta.is_empty() {
        return MuveletTerv::default();
    }
    let mut valtozasok = Vec::new();
    for kep in kepek {
        let elotte = cimkek_szetvalasztasa(kep.cimkek.as_deref());
        if elotte
            .iter()
            .any(|meglevo| cimkek_azonosak(meglevo, &tiszta))
        {
            continue;
        }
        let mut utana = elotte.clone();
        utana.push(tiszta.clone());
        valtozasok.push(KepCimkeValtozas::uj(kep.sor, &kep.nev, elotte, utana));
    }
    MuveletTerv {
        cimkek: vec![tiszta],
        valtozasok,
    }
}

/// Vesszővel elválasztott több címke együttes hozzáadási terve képenként.
#[must_use]
pub fn beirt_hozzaadas_terve(kepek: &[KepCimkeAdat], beirt: &str) -> MuveletTerv {
    if kepek.is_empty() || kijeloles_csak_olvashato(kepek) {
        return MuveletTerv::default();
    }
    let tokenek = beirt_cimkek_bontasa(beirt);
    if tokenek.is_empty() {
        return MuveletTerv::default();
    }
    let mut valtozasok = Vec::new();
    for kep in kepek {
        let elotte = cimkek_szetvalasztasa(kep.cimkek.as_deref());
        let mut utana = elotte.clone();
        for token in &tokenek {
            if !utana.iter().any(|meglevo| cimkek_azonosak(meglevo, token)) {
                utana.push(token.clone());
            }
        }
        if utana == elotte {
            continue;
        }
        valtozasok.push(KepCimkeValtozas::uj(kep.sor, &kep.nev, elotte, utana));
    }
    MuveletTerv {
        cimkek: tokenek,
        valtozasok,
    }
}

/// Egy címke eltávolításának képenkénti terve (`removeKeywordFromRows`).
#[must_use]
pub fn eltavolitas_terve(kepek: &[KepCimkeAdat], cimke: &str) -> MuveletTerv {
    if kepek.is_empty() {
        return MuveletTerv::default();
    }
    let tiszta = cimke_tisztitas(cimke);
    if tiszta.is_empty() {
        return MuveletTerv::default();
    }
    let cel = cimke_osszehasonlito_alak(&tiszta);
    let mut valtozasok = Vec::new();
    for kep in kepek {
        let elotte = cimkek_szetvalasztasa(kep.cimkek.as_deref());
        let utana: Vec<String> = elotte
            .iter()
            .filter(|meglevo| cimke_osszehasonlito_alak(meglevo) != cel)
            .cloned()
            .collect();
        if utana == elotte {
            continue;
        }
        valtozasok.push(KepCimkeValtozas::uj(kep.sor, &kep.nev, elotte, utana));
    }
    MuveletTerv {
        cimkek: vec![tiszta],
        valtozasok,
    }
}

#[cfg(test)]
#[path = "cimkepanel_meres_tesztek.rs"]
mod meres_tesztek;
#[cfg(test)]
#[path = "cimkepanel_tesztek.rs"]
mod tesztek;
