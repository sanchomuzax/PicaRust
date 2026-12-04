//! Az importálás paneljének felület nélküli modellje (#309): forrás, előnézet, tipp-sor, gombok
//! és a kártyatörlés figyelmeztetése.
//!
//! A mérce az eredeti Picasa (`docs/specs/picasa-importalas.md`), ahol a spec hallgat, a futtatott
//! PicasaPy (`app/import_source_controller.py`, `app/wipe_card_warning.py`,
//! `qml/PicasaPy/ImportSource*.qml`); a mért táblákat a `tests/importalas_meres.py` állítja elő.
//!
//! Ahol a kettő eltér, a spec dönt:
//!
//! - a bezáró gomb felirata `Cancel` (PicasaPy: `Close`);
//! - a második importgomb felirata `Import Selected`, darabszám nélkül (PicasaPy:
//!   `Import Selected (N)`); a darabszámot a [`Gombok::kijelolt_darab`] adja. A bináris
//!   felmérése (`docs/specs/paritas-ellenorzes-archiv-2.md`) szerint az eredeti futás közben
//!   `Import Selected (%d)` alakot ír ki, ez a spec táblájában nincs benne;
//! - az üres forrás felirata `No photos available` (PicasaPy: `No pictures or videos found in
//!   this folder.`), a forrás nélküli állapoté `Egyik sem` (PicasaPy: `(none selected)`);
//! - a panel feliratai a spec táblája szerintiek ([`PANEL_FELIRATOK`]);
//! - a megerősítés címe `Confirm Remove` (PicasaPy: `Import from Source`);
//! - a WIA eszköz forrásfajta a spec szerint létezik (a PicasaPy nem kínálja); törölni róla nem
//!   lehet.
//!
//! Két helyen a modell a spec táblájával szemben a PicasaPy-t követi:
//!
//! - a szövegekben a program neve `PicasaPy` (a spec idézeteiben `Picasa`);
//! - a megerősítés nem némítható el: a spec felsorolja a `dontwarn` szöveget, de a bináris
//!   felmérése szerint az a nyilvános feltöltés kérdéséhez tartozik, nem a törléshez.
//!
//! A spec négy törlési darabjának nincs leírt összeállítási szabálya, és a PicasaPy sem
//! használja őket: a [`KARTYA_DARABOK`] őrzi őket.
//!
//! A modell nem olvas és nem ír lemezt: a forráslistát és a beolvasás eredményét a hívó adja, a
//! kimenet az [`ImportParancs`]. Beolvasni, másolni, törölni és a választásokat tárolni a hívó
//! dolga.

#[path = "importalas_elonezet.rs"]
mod elonezet;
#[path = "importalas_forras.rs"]
mod forras;
#[path = "importalas_szovegek.rs"]
mod szovegek;

pub use elonezet::{Elonezet, Jelolt, Kep};
pub use forras::{Forras, ForrasLista, Meghajto};
pub use szovegek::{
    torles_figyelmeztetes, Felirat, Folyamat, ImportHiba, KartyaTenyek, Megerosites, Szoveg, Tipp,
    GOMB_IMPORT_ALL, GOMB_IMPORT_SELECTED, GOMB_MEGSE, KAPCSOLO_MASODPELDANYOK, KARTYA_DARABOK,
    MASOLT_TORLES_IGEN, MASOLT_TORLES_KERDES, MEGEROSITES_CIM, MIND_TORLES_IGEN, PANEL_FELIRATOK,
    URES_ALLAPOT,
};

/// A célmappa elnevezése.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Elnevezes {
    /// A felhasználó adja a mappa nevét.
    #[default]
    Kezi,
    /// Külön mappa minden készítési dátumnak.
    Datum,
    /// Egyetlen mappa a mai dátummal.
    Ma,
}

impl Elnevezes {
    pub const MIND: [Self; 3] = [Self::Kezi, Self::Datum, Self::Ma];

    /// A tárolt azonosító.
    #[must_use]
    pub const fn azonosito(self) -> &'static str {
        match self {
            Self::Kezi => "manual",
            Self::Datum => "date",
            Self::Ma => "today",
        }
    }

    #[must_use]
    pub fn azonositobol(azonosito: &str) -> Option<Self> {
        Self::MIND
            .into_iter()
            .find(|ertek| ertek.azonosito() == azonosito)
    }
}

/// Az „After Copying:” választás.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MasolasUtan {
    /// A forrás érintetlen marad.
    #[default]
    Marad,
    /// Az importált fájlok törlése a forrásról.
    MasoltTorlese,
    /// Minden fájl törlése a forrásról.
    MindTorlese,
}

impl MasolasUtan {
    pub const MIND: [Self; 3] = [Self::Marad, Self::MasoltTorlese, Self::MindTorlese];

    /// A tárolt azonosító.
    #[must_use]
    pub const fn azonosito(self) -> &'static str {
        match self {
            Self::Marad => "leave",
            Self::MasoltTorlese => "delete_copied",
            Self::MindTorlese => "delete_all",
        }
    }

    #[must_use]
    pub fn azonositobol(azonosito: &str) -> Option<Self> {
        Self::MIND
            .into_iter()
            .find(|ertek| ertek.azonosito() == azonosito)
    }
}

/// A panel megjegyzett választásai.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TaroltValasztas {
    pub elnevezes: Elnevezes,
    pub masolas_utan: MasolasUtan,
}

impl TaroltValasztas {
    /// A tárolt azonosítókból. A hiányzó vagy ismeretlen érték az alapállás; a „minden törlése”
    /// magától nem tér vissza, helyette a másoltak törlése áll be.
    #[must_use]
    pub fn beolvas(elnevezes: Option<&str>, masolas_utan: Option<&str>) -> Self {
        let masolas_utan = match masolas_utan
            .and_then(MasolasUtan::azonositobol)
            .unwrap_or_default()
        {
            MasolasUtan::MindTorlese => MasolasUtan::MasoltTorlese,
            egyeb => egyeb,
        };
        Self {
            elnevezes: elnevezes
                .and_then(Elnevezes::azonositobol)
                .unwrap_or_default(),
            masolas_utan,
        }
    }
}

/// A két importgomb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMod {
    /// „Import All”: minden ki nem zárt kép.
    Mind,
    /// „Import Selected”: a kijelöltek közül a ki nem zártak.
    Kijelolt,
}

/// Amit a hívónak végre kell hajtania.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportParancs {
    modja: ImportMod,
    cel: String,
    elnevezes: Elnevezes,
    mappanev: String,
    masolas_utan: MasolasUtan,
    tetelek: Vec<Kep>,
}

impl ImportParancs {
    #[must_use]
    pub const fn modja(&self) -> ImportMod {
        self.modja
    }

    #[must_use]
    pub fn cel(&self) -> &str {
        &self.cel
    }

    #[must_use]
    pub const fn elnevezes(&self) -> Elnevezes {
        self.elnevezes
    }

    /// A kézi mappanév, ahogy a mezőben áll.
    #[must_use]
    pub fn mappanev(&self) -> &str {
        &self.mappanev
    }

    #[must_use]
    pub const fn masolas_utan(&self) -> MasolasUtan {
        self.masolas_utan
    }

    /// Az importálandó képek a rács sorrendjében, forgatásukkal és csillagukkal.
    #[must_use]
    pub fn tetelek(&self) -> &[Kep] {
        &self.tetelek
    }
}

/// Egy importgomb megnyomásának eredménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keres {
    /// A gomb tiltott, nem történik semmi.
    Tiltott,
    /// Az importálás kérdés nélkül indul.
    Indul(ImportParancs),
    /// A parancs csak a megerősítés elfogadása után hajtható végre.
    Kerdez {
        kerdes: Megerosites,
        parancs: ImportParancs,
    },
}

/// A panel gombjainak engedélyezése.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gombok {
    pub import_all: bool,
    pub import_selected: bool,
    /// A bezáró gomb mindig él.
    pub megse: bool,
    /// Ennyi képet importálna az „Import Selected”.
    pub kijelolt_darab: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Beolvasas {
    #[default]
    Folyik,
    Kesz {
        idegen: usize,
    },
    Hibas(String),
}

/// A panel állapota. Minden `with_*` hívás új példányt ad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPanel {
    forras: Forras,
    beolvasas: Beolvasas,
    elonezet: Elonezet,
    cel: String,
    elnevezes: Elnevezes,
    mappanev: String,
    masolas_utan: MasolasUtan,
    folyamatban: bool,
}

impl ImportPanel {
    /// Frissen nyitott panel forrás és célmappa nélkül; `auto_kizaras` a tárolt „Exclude
    /// Duplicates” állás.
    #[must_use]
    pub fn uj(auto_kizaras: bool) -> Self {
        Self {
            forras: Forras::default(),
            beolvasas: Beolvasas::default(),
            elonezet: Elonezet::uj(&[], auto_kizaras),
            cel: String::new(),
            elnevezes: Elnevezes::default(),
            mappanev: String::new(),
            masolas_utan: MasolasUtan::default(),
            folyamatban: false,
        }
    }

    /// Új forrás: az előnézet kiürül, és a beolvasás eredményéig tart.
    #[must_use]
    pub fn with_forras(&self, forras: Forras) -> Self {
        Self {
            forras,
            beolvasas: Beolvasas::default(),
            elonezet: Elonezet::uj(&[], self.elonezet.auto_kizaras()),
            ..self.clone()
        }
    }

    /// A beolvasás eredménye: a jelöltek és a fel nem ismert fájlok száma.
    #[must_use]
    pub fn with_beolvasas(&self, jeloltek: &[Jelolt], idegen: usize) -> Self {
        Self {
            beolvasas: Beolvasas::Kesz { idegen },
            elonezet: Elonezet::uj(jeloltek, self.elonezet.auto_kizaras()),
            ..self.clone()
        }
    }

    #[must_use]
    pub fn with_beolvasasi_hiba(&self, uzenet: &str) -> Self {
        Self {
            beolvasas: Beolvasas::Hibas(uzenet.to_string()),
            elonezet: Elonezet::uj(&[], self.elonezet.auto_kizaras()),
            ..self.clone()
        }
    }

    #[must_use]
    pub fn with_elonezet(&self, elonezet: Elonezet) -> Self {
        Self {
            elonezet,
            ..self.clone()
        }
    }

    /// A célmappa; üres szöveg, ha nincs kiválasztva.
    #[must_use]
    pub fn with_cel(&self, cel: &str) -> Self {
        Self {
            cel: cel.to_string(),
            ..self.clone()
        }
    }

    #[must_use]
    pub fn with_elnevezes(&self, elnevezes: Elnevezes) -> Self {
        Self {
            elnevezes,
            ..self.clone()
        }
    }

    #[must_use]
    pub fn with_mappanev(&self, mappanev: &str) -> Self {
        Self {
            mappanev: mappanev.to_string(),
            ..self.clone()
        }
    }

    #[must_use]
    pub fn with_masolas_utan(&self, masolas_utan: MasolasUtan) -> Self {
        Self {
            masolas_utan,
            ..self.clone()
        }
    }

    /// Fut-e éppen importálás.
    #[must_use]
    pub fn with_folyamatban(&self, folyamatban: bool) -> Self {
        Self {
            folyamatban,
            ..self.clone()
        }
    }

    #[must_use]
    pub const fn forras(&self) -> &Forras {
        &self.forras
    }

    #[must_use]
    pub const fn elonezet(&self) -> &Elonezet {
        &self.elonezet
    }

    /// A beolvasás hibaüzenete.
    #[must_use]
    pub fn hiba(&self) -> Option<&str> {
        match &self.beolvasas {
            Beolvasas::Hibas(uzenet) => Some(uzenet),
            Beolvasas::Folyik | Beolvasas::Kesz { .. } => None,
        }
    }

    const fn beolvasott(&self) -> bool {
        matches!(self.beolvasas, Beolvasas::Kesz { .. })
    }

    /// A talált képek száma; beolvasás közben és üres eredménynél nincs.
    #[must_use]
    pub fn talalat_szoveg(&self) -> Option<String> {
        let darab = self.elonezet.kepek().len();
        (self.beolvasott() && darab > 0).then(|| format!("{darab} pictures/videos found"))
    }

    /// Az üres forrás felirata.
    #[must_use]
    pub fn ures_allapot_szoveg(&self) -> Option<&'static str> {
        (self.forras.van() && self.beolvasott() && self.elonezet.kepek().is_empty())
            .then_some(URES_ALLAPOT)
    }

    #[must_use]
    pub fn torolheto_forras(&self) -> bool {
        self.forras.torolheto()
    }

    /// A ténylegesen érvényes „After Copying” állás: nem törölhető forrásnál marad minden.
    #[must_use]
    pub fn ervenyes_masolas_utan(&self) -> MasolasUtan {
        if self.torolheto_forras() {
            self.masolas_utan
        } else {
            MasolasUtan::Marad
        }
    }

    fn indithato(&self) -> bool {
        !self.cel.is_empty()
            && !self.folyamatban
            && (self.elnevezes != Elnevezes::Kezi || ervenyes_mappanev(&self.mappanev))
    }

    #[must_use]
    pub fn gombok(&self) -> Gombok {
        let indithato = self.indithato();
        let kijelolt_darab = self.elonezet.tetelek(true).len();
        Gombok {
            import_all: indithato && !self.elonezet.tetelek(false).is_empty(),
            import_selected: indithato && kijelolt_darab > 0,
            megse: true,
            kijelolt_darab,
        }
    }

    #[must_use]
    pub fn tipp(&self) -> Tipp {
        match self.elnevezes {
            Elnevezes::Kezi if self.gombok().import_all => Tipp::Importalhat,
            Elnevezes::Kezi => Tipp::MappanevKell,
            Elnevezes::Datum => Tipp::Datumonkent,
            Elnevezes::Ma => Tipp::MaiDatum,
        }
    }

    /// Az Enter által megnyomott gomb: egynél több kijelölt képnél az „Import Selected”.
    #[must_use]
    pub fn enter_gomb(&self) -> ImportMod {
        if self.elonezet.kijelolt_darab() > 1 {
            ImportMod::Kijelolt
        } else {
            ImportMod::Mind
        }
    }

    fn kartya_tenyek(&self) -> KartyaTenyek {
        let (pasztazott, ismeretlen) = match self.beolvasas {
            Beolvasas::Kesz { idegen } => (true, idegen),
            Beolvasas::Folyik | Beolvasas::Hibas(_) => (false, 0),
        };
        KartyaTenyek {
            pasztazott,
            osszes: self.elonezet.kepek().len().saturating_add(ismeretlen),
            masodpeldany: self.elonezet.masodpeldany_darab(),
            ismeretlen,
        }
    }

    /// A „minden fájl törlése” figyelmeztetése a panel mostani tényeivel.
    #[must_use]
    pub fn figyelmeztetes(&self) -> Szoveg {
        torles_figyelmeztetes(&self.kartya_tenyek())
    }

    /// Az importgomb megnyomása. Törléssel járó választásnál egyetlen megerősítés előzi meg.
    #[must_use]
    pub fn keres(&self, modja: ImportMod) -> Keres {
        let gombok = self.gombok();
        let engedett = match modja {
            ImportMod::Mind => gombok.import_all,
            ImportMod::Kijelolt => gombok.import_selected,
        };
        if !engedett {
            return Keres::Tiltott;
        }
        let parancs = ImportParancs {
            modja,
            cel: self.cel.clone(),
            elnevezes: self.elnevezes,
            mappanev: self.mappanev.clone(),
            masolas_utan: self.ervenyes_masolas_utan(),
            tetelek: self.elonezet.tetelek(modja == ImportMod::Kijelolt),
        };
        let kerdes = match parancs.masolas_utan {
            MasolasUtan::Marad => return Keres::Indul(parancs),
            MasolasUtan::MasoltTorlese => Megerosites::masolt_torlese(),
            MasolasUtan::MindTorlese => Megerosites::mind_torlese(self.figyelmeztetes()),
        };
        Keres::Kerdez { kerdes, parancs }
    }
}

/// A Windows által lefoglalt eszköznevek.
const FOGLALT_NEVEK: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];
const TILTOTT_JELEK: [char; 9] = ['<', '>', ':', '"', '|', '?', '*', '/', '\\'];

/// A Python `str.strip` térközei: a Unicode térközök és a négy elválasztó vezérlőjel.
fn python_terkoz(jel: char) -> bool {
    jel.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&jel)
}

/// Használható-e a kézi mappanév: a panel üres-vizsgálata (amely az U+FEFF jelet is térköznek
/// veszi) és a PicasaPy `is_valid_folder_name` szabálya együtt.
#[must_use]
pub fn ervenyes_mappanev(nev: &str) -> bool {
    if nev
        .chars()
        .all(|jel| jel.is_whitespace() || jel == '\u{feff}')
    {
        return false;
    }
    let vagott = nev.trim_matches(python_terkoz);
    let torzs = vagott
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_uppercase();
    !vagott.is_empty()
        && !vagott.ends_with(['.', ' '])
        && !FOGLALT_NEVEK.contains(&torzs.as_str())
        && !vagott
            .chars()
            .any(|jel| jel.is_control() || TILTOTT_JELEK.contains(&jel))
}

#[cfg(test)]
#[path = "importalas_tesztek.rs"]
mod importalas_tesztek;

#[cfg(test)]
#[path = "importalas_meres_tesztek.rs"]
mod importalas_meres_tesztek;
