//! Az Időrend kártyáinak és kezelőműveleteinek felülettől független modellje.
//!
//! A mérce az eredeti Picasa: `docs/specs/picasa-idorend-viselkedes.md` zárókör-táblázata és
//! `picasa-idorend-bemutato-kutatas.md` 38.2.210, 38.2.220, 38.2.230 és 38.2.250 szakasza.
//!
//! # Rendezés (22. sor, 38.2.210 §4)
//!
//! A kártyák kizárólag dátum szerint, növekvően és stabilan rendeződnek. Azonos dátumnál a
//! hívótól kapott sorrend marad: a gyűjteményeket az eredeti listasorrendben kell átadni
//! (kategória-prioritás, kategórianév, besorolás, név).
//!
//! A felület (`idorend_kartyak.rs`, #380) a PicasaPy sorrendjében, név majd azonosító szerint
//! adja át a jelölteket (`timeline_controller.py`, `_collections_to_qml`), a modell ezt őrzi.
//!
//! # Mely gyűjteményből lesz kártya (20-21. sor)
//!
//! - Üres gyűjteményből nem lesz kártya. Az eredeti hibaútját, amelyen az üres felhasználói
//!   albumnál a kártyaépítés megszakad és a későbbi kártyák elvesznek, a modell szándékosan nem
//!   követi (38.2.210 §3 és §7).
//! - A virtuális album, például a „Recently Updated”, nem üres tagsággal kártya. Dátuma a sor
//!   létrehozásának bélyege, nem a tagok képideje (38.2.250 §4). A mérőpillanatkép PicasaPy-ja
//!   ehelyett az Időrend megnyitásának idejét adja neki (`_album_card_date`).
//! - A `Név~Alnév` alakú kategória sorai nem kártyák, ha a `Név` szupercsoport lecsukott, vagyis
//!   a `repository.dat`-ban nincs nem üres értékű `super:Név` kulcs. Keresési módban nincs
//!   rejtés (38.2.210 §1). A kulcs jelentésének irányát a kód és az adat adja, élő felvétel
//!   nincs róla.
//!
//! # A modell hatókörén kívül
//!
//! - A virtuális album tagsága és darabszáma: a hívó adja, a teljes eredeti tagsági szabály
//!   nyitott (38.2.113-122).
//! - A virtuális sor bélyegének előállítása és megőrzése, valamint a `repository.dat`
//!   olvasása: lemez- és katalógusművelet, a hívóé.
//! - A `super:` kulcs kis- és nagybetűkezelése nincs mérve; a modell betű szerint hasonlít.
//! - A 3-as nézetmód rejtésmentessége: ennek a módnak nincs menüparancsa (38.2.210 §2).
//!
//! A meg nem valósított, nem dönthető el sorok: a lecsukott kategória és a fa nézet hatása
//! (21. sor); a kártyaképek lapjainak száma és elrendezése (23. sor); a lapelrendezés
//! megnyitások közti azonossága és az `_srand` használata (27. sor); az eredeti gombképek alakja
//! és mérete (35. sor); az első és utolsó mozgó képkocka (42. sor); az átfedő háttér
//! képpontegyezése (45. sor).

use std::collections::BTreeSet;
use std::fmt;

use pr_index::casefold;

/// A kártya napra pontos dátuma.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct IdorendDatum {
    ev: i32,
    honap: u8,
    nap: u8,
    nap_mikroszekundum: u64,
}

/// A dátum nélküli kártya dátuma az eredetiben: `949998,0` OLE-változatidő, vagyis 4501-01-01.
/// A kártya ezzel kerül a lista végére, és ezzel vesz részt a dátumsáv kumulálásában
/// (38.2.210 §6, a valódi `0x007fc4c0` mérése).
const DATUM_NELKUL: IdorendDatum = IdorendDatum {
    ev: 4501,
    honap: 1,
    nap: 1,
    nap_mikroszekundum: 0,
};

impl IdorendDatum {
    /// Érvényes Gergely-naptári dátumot készít.
    pub fn uj(ev: i32, honap: u8, nap: u8) -> Option<Self> {
        let honap_napjai = match honap {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if szokoev(ev) => 29,
            2 => 28,
            _ => return None,
        };
        ((1..10_000).contains(&ev) && (1..=honap_napjai).contains(&nap)).then_some(Self {
            ev,
            honap,
            nap,
            nap_mikroszekundum: 0,
        })
    }

    /// Érvényes dátumot és napszakot készít mikroszekundum-pontossággal.
    pub fn uj_idovel(
        ev: i32,
        honap: u8,
        nap: u8,
        ora: u8,
        perc: u8,
        masodperc: u8,
        mikroszekundum: u32,
    ) -> Option<Self> {
        if ora >= 24 || perc >= 60 || masodperc >= 60 || mikroszekundum >= 1_000_000 {
            return None;
        }
        let datum = Self::uj(ev, honap, nap)?;
        Some(Self {
            nap_mikroszekundum: u64::from(ora) * 3_600_000_000
                + u64::from(perc) * 60_000_000
                + u64::from(masodperc) * 1_000_000
                + u64::from(mikroszekundum),
            ..datum
        })
    }

    /// A dátum éve.
    pub fn ev(self) -> i32 {
        self.ev
    }

    /// A dátum hónapja (1..=12).
    pub fn ho(self) -> u8 {
        self.honap
    }

    /// A dátum napja a hónapon belül.
    pub fn nap(self) -> u8 {
        self.nap
    }

    /// A hónap első napjára kerekített dátum.
    pub fn honap_elso_napja(self) -> Self {
        Self {
            nap: 1,
            nap_mikroszekundum: 0,
            ..self
        }
    }
}

fn nap_sorszam(datum: IdorendDatum) -> i64 {
    let elozo_evek = i64::from(datum.ev) - 1;
    let ev_napjai = elozo_evek * 365 + elozo_evek / 4 - elozo_evek / 100 + elozo_evek / 400;
    let honap_elotti_napok = match datum.honap {
        1 => 0,
        2 => 31,
        3 => 59,
        4 => 90,
        5 => 120,
        6 => 151,
        7 => 181,
        8 => 212,
        9 => 243,
        10 => 273,
        11 => 304,
        12 => 334,
        _ => 0,
    };
    ev_napjai
        + i64::from(honap_elotti_napok)
        + i64::from(datum.honap > 2 && szokoev(datum.ev))
        + i64::from(datum.nap)
        - 1
}

fn szokoev(ev: i32) -> bool {
    ev % 4 == 0 && (ev % 100 != 0 || ev % 400 == 0)
}

/// A rendezett dátumok "A tömbje" (38.2.210 §6): a hónap első napjára kerekített dátumok közti
/// napi eltérések `ln(1 + eltérés)` kumulált összege, `A[0] = 0`.
fn a_tomb(datumok: &[IdorendDatum]) -> Vec<f64> {
    datumok
        .iter()
        .map(|datum| nap_sorszam(datum.honap_elso_napja()))
        .scan((None::<i64>, 0.0_f64), |(elozo, osszeg), nap| {
            let elteres = nap - elozo.unwrap_or(nap);
            *elozo = Some(nap);
            *osszeg += (elteres as f64).ln_1p();
            Some(*osszeg)
        })
        .collect()
}

/// A dátumsáv pontjai: `A[i] / A[n-1]`. Ha `A[n-1] = 0` (egy hónap, egy kártya vagy csupa
/// dátum nélküli kártya), az eredeti nem rajzol pontot (38.2.230).
fn sav_pontok(a_tomb: &[f64]) -> Vec<f64> {
    match a_tomb.last() {
        Some(&vege) if vege > 0.0 => a_tomb.iter().map(|ertek| ertek / vege).collect(),
        _ => Vec::new(),
    }
}

/// A kártyalista egy mappa-, album- vagy virtuálisalbum-forrása.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdorendForras {
    azonosito: String,
    nev: String,
    tipus: KartyaTipus,
    datum: Option<IdorendDatum>,
    foto_db: usize,
    kategoria: Option<String>,
}

impl IdorendForras {
    /// Mappakártya-jelöltet készít.
    pub fn mappa(
        azonosito: impl Into<String>,
        nev: impl Into<String>,
        datum: Option<IdorendDatum>,
        foto_db: usize,
    ) -> Self {
        Self::uj(
            KartyaTipus::Mappa,
            azonosito.into(),
            nev.into(),
            datum,
            foto_db,
        )
    }

    /// Albumkártya-jelöltet készít.
    pub fn album(
        azonosito: impl Into<String>,
        nev: impl Into<String>,
        datum: Option<IdorendDatum>,
        foto_db: usize,
    ) -> Self {
        Self::uj(
            KartyaTipus::Album,
            azonosito.into(),
            nev.into(),
            datum,
            foto_db,
        )
    }

    /// Virtuális albumból (például „Recently Updated”) készít kártyajelöltet. A `datum` a sor
    /// tárolt bélyege, nem a tagok képideje.
    pub fn virtualis_album(
        azonosito: impl Into<String>,
        nev: impl Into<String>,
        datum: Option<IdorendDatum>,
        foto_db: usize,
    ) -> Self {
        let tipus = KartyaTipus::VirtualisAlbum;
        Self::uj(tipus, azonosito.into(), nev.into(), datum, foto_db)
    }

    /// Azonos dátumnál a PicasaPy rendezési kulcsa: név, majd azonosító Unicode casefold szerint.
    pub(crate) fn nev_kulcs(&self) -> (String, String) {
        (casefold(&self.nev), casefold(&self.azonosito))
    }

    /// A gyűjteménysor kategórianevével kiegészített jelölt.
    pub fn kategoriaban(self, kategoria: impl Into<String>) -> Self {
        Self {
            kategoria: Some(kategoria.into()),
            ..self
        }
    }

    /// Kategória nélküli jelölt.
    fn uj(
        tipus: KartyaTipus,
        azonosito: String,
        nev: String,
        datum: Option<IdorendDatum>,
        foto_db: usize,
    ) -> Self {
        Self {
            azonosito,
            nev,
            tipus,
            datum,
            foto_db,
            kategoria: None,
        }
    }

    /// Igaz, ha a jelöltből kártya lesz: van tagja, és nem rejti lecsukott szupercsoport.
    fn kartya_lesz(&self, szupercsoportok: &Szupercsoportok) -> bool {
        let rejtett = self
            .kategoria
            .as_deref()
            .is_some_and(|kategoria| szupercsoportok.rejti(kategoria));
        self.foto_db > 0 && !rejtett
    }

    /// A rendezés és a dátumsáv dátuma; dátum nélkül az eredeti `949998,0` értéke.
    fn sav_datum(&self) -> IdorendDatum {
        self.datum.unwrap_or(DATUM_NELKUL)
    }
}

/// A kártya forrásának típusa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KartyaTipus {
    Mappa,
    Album,
    VirtualisAlbum,
}

/// A `repository.dat` szupercsoport-kulcsainak előtagja.
const SZUPERCSOPORT_KULCS: &str = "super:";

/// A `Név~Alnév` alakú kategóriák szupercsoportjainak állapota (38.2.210 §1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Szupercsoportok {
    /// A kibontott szupercsoportok nevei; ami nincs köztük, az lecsukott.
    Kibontott(BTreeSet<String>),
    /// Keresési módban egyik szupercsoport sem rejt.
    Kereses,
}

impl Szupercsoportok {
    /// A `repository.dat` kulcs-érték párjaiból: kibontott az a szupercsoport, amelynek
    /// `super:<név>` kulcsához nem üres érték tartozik.
    pub fn repository_bol<'a>(bejegyzesek: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        Self::Kibontott(
            bejegyzesek
                .into_iter()
                .filter(|(_, ertek)| !ertek.is_empty())
                .filter_map(|(kulcs, _)| kulcs.strip_prefix(SZUPERCSOPORT_KULCS))
                .map(str::to_owned)
                .collect(),
        )
    }

    /// Igaz, ha a kategória sorai lecsukott szupercsoport miatt nem lesznek kártyák. A
    /// szupercsoport neve az első `~` előtti rész.
    fn rejti(&self, kategoria: &str) -> bool {
        match (self, kategoria.split_once('~')) {
            (Self::Kibontott(nevek), Some((szupercsoport, _))) => !nevek.contains(szupercsoport),
            (Self::Kibontott(_), None) | (Self::Kereses, _) => false,
        }
    }
}

/// Egy dátumrendi kártya és a sávon elfoglalt helye.
#[derive(Debug, Clone, PartialEq)]
pub struct IdorendKartya {
    azonosito: String,
    nev: String,
    tipus: KartyaTipus,
    datum: Option<IdorendDatum>,
    honap: Option<IdorendDatum>,
    sav_pont: f64,
}

impl IdorendKartya {
    fn uj(forras: IdorendForras, sav_pont: Option<f64>) -> Self {
        Self {
            azonosito: forras.azonosito,
            nev: forras.nev,
            tipus: forras.tipus,
            datum: forras.datum,
            honap: forras.datum.map(IdorendDatum::honap_elso_napja),
            sav_pont: sav_pont.unwrap_or(0.0),
        }
    }

    /// A forrás egyedi azonosítója.
    pub fn azonosito(&self) -> &str {
        &self.azonosito
    }

    /// A kártya neve.
    pub fn nev(&self) -> &str {
        &self.nev
    }

    /// A forrás fajtája: mappa, album vagy virtuális album.
    pub fn tipus(&self) -> KartyaTipus {
        self.tipus
    }

    /// A pontos kártyadátum; dátum nélküli kártyánál nincs.
    pub fn datum(&self) -> Option<IdorendDatum> {
        self.datum
    }

    /// A hónap első napjára kerekített kártyadátum; dátum nélküli kártyánál nincs.
    pub fn honap(&self) -> Option<IdorendDatum> {
        self.honap
    }

    /// A dátumsáv normalizált helye; ha a sávon nincs pont, 0.
    pub fn sav_pont(&self) -> f64 {
        self.sav_pont
    }
}

/// A kezelőgombok műveletei.
///
/// A lejátszás gomb ugyanazt a sorrendet járja, mint a szóköz: a PicasaPy-ban mindkettő
/// ugyanazt a szünetelve nyitó vetítésindítást hívja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gomb {
    Kilepes,
    Elozo,
    Kovetkezo,
    Lejatszas,
}

/// Az Időrend által kezelt billentyűk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Billentyu {
    Escape,
    Balra,
    Fel,
    Jobbra,
    Le,
    Szokoz,
}

/// A vetítőfelület nyilakkal kért képváltásának iránya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VetitesIrany {
    Elozo,
    Kovetkezo,
}

/// Külső művelet, amelyet az Időrend modellje kér a hívótól.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdorendKimenet {
    Nincs,
    VetitesLepes(VetitesIrany),
}

/// Az eredeti `IDS_MUST_SELECT` üzenete.
const NINCS_KEP_UZENET: &str = "You must have images in the Picture Tray to do this.";

/// Miért nem nyitható meg az Időrend. A szöveges alakja a felhasználónak szóló üzenet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdorendHiba {
    NincsKep,
}

impl fmt::Display for IdorendHiba {
    fn fmt(&self, formazo: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NincsKep => formazo.write_str(NINCS_KEP_UZENET),
        }
    }
}

/// A kijelölt kártya gyűjteményéből nyitott vetítés állapota (38.2.220 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vetites {
    /// Csak az Időrend látszik.
    Zarva,
    /// A vetítőfelület a gyűjtemény első fotójával megnyitva, szünetel.
    Szunetel,
    /// A lejátszás fut.
    Lejatszik,
}

impl Vetites {
    /// A szóköz hatása: először szünetelve megnyit, aztán elindít, aztán megállít.
    fn lejatszas_utan(self) -> Self {
        match self {
            Self::Zarva | Self::Lejatszik => Self::Szunetel,
            Self::Szunetel => Self::Lejatszik,
        }
    }
}

/// A kártyák rendezett listája, sávpontjai és kezelőállapota.
#[derive(Debug)]
pub struct IdorendModell {
    kartyak: Vec<IdorendKartya>,
    pontok: Vec<f64>,
    kijelolt: Option<usize>,
    nyitva: bool,
    vetites: Vetites,
    huzas_aktiv: bool,
}

impl IdorendModell {
    /// Megnyitja az Időrendet a gyűjteménylistából.
    ///
    /// Az `allapotkep_db` az eredeti `0x005d2a70` által számolt állapotképek száma, a
    /// `forrasok` az a gyűjteménylista, amelynek kódolt darabszáma a `(CThumbUI+0x2c0)+0x154`
    /// mező, az eredeti listasorrendben. Az eredeti nem nyit, ha bármelyik nulla, vagy ha a
    /// szűrés után nem marad kártya (38.2.127 §1).
    pub fn uj(
        allapotkep_db: usize,
        forrasok: Vec<IdorendForras>,
        szupercsoportok: &Szupercsoportok,
    ) -> Result<Self, IdorendHiba> {
        let mut jeloltek: Vec<IdorendForras> = forrasok
            .into_iter()
            .filter(|forras| forras.kartya_lesz(szupercsoportok))
            .collect();
        // Az üres gyűjteménylista a szűrés után is üres, ezért külön feltétel nem kell.
        if allapotkep_db == 0 || jeloltek.is_empty() {
            return Err(IdorendHiba::NincsKep);
        }

        // A `sort_by_key` stabil: azonos dátumnál a hívó sorrendje marad.
        jeloltek.sort_by_key(IdorendForras::sav_datum);
        let datumok: Vec<IdorendDatum> = jeloltek.iter().map(IdorendForras::sav_datum).collect();
        let pontok = sav_pontok(&a_tomb(&datumok));
        let kartyak = jeloltek
            .into_iter()
            .enumerate()
            .map(|(index, forras)| IdorendKartya::uj(forras, pontok.get(index).copied()))
            .collect();

        Ok(Self {
            kartyak,
            pontok,
            kijelolt: Some(0),
            nyitva: true,
            vetites: Vetites::Zarva,
            huzas_aktiv: false,
        })
    }

    /// A rendezett kártyák.
    pub fn kartyak(&self) -> &[IdorendKartya] {
        &self.kartyak
    }

    /// A megrajzolható sávpontok.
    pub fn pontok(&self) -> &[f64] {
        &self.pontok
    }

    /// A kiválasztott kártya indexe.
    pub fn kijelolt_index(&self) -> Option<usize> {
        self.kijelolt
    }

    /// Jelzi, hogy nyitva van-e a bemutató.
    pub fn nyitva(&self) -> bool {
        self.nyitva
    }

    /// A kártyából nyitott vetítés állapota.
    pub fn vetites(&self) -> Vetites {
        self.vetites
    }

    /// Jelzi, hogy aktív-e a lejátszás.
    pub fn lejatszik(&self) -> bool {
        self.vetites == Vetites::Lejatszik
    }

    /// A körhinta megállásakor érvényes kijelölés.
    pub fn kijelol(&mut self, index: usize) {
        if self.nyitva && self.vetites == Vetites::Zarva && index < self.kartyak.len() {
            self.kijelolt = Some(index);
        }
    }

    /// Gombműveletet hajt végre.
    pub fn gomb(&mut self, gomb: Gomb) {
        if !self.nyitva {
            return;
        }
        match gomb {
            Gomb::Kilepes => {
                self.nyitva = false;
                self.vetites = Vetites::Zarva;
                self.huzas_aktiv = false;
            }
            Gomb::Elozo => self.leptet(-1),
            Gomb::Kovetkezo => self.leptet(1),
            Gomb::Lejatszas => {
                self.huzas_aktiv = false;
                self.vetites = self.vetites.lejatszas_utan();
            }
        }
    }

    /// Kezeli a támogatott billentyűt; a `ctrl` a lenyomott Ctrl módosító. A Ctrl+szóköz az
    /// eredetiben külön ágra fut, látható hatás nélkül (38.2.220 §3).
    pub fn billentyu(&mut self, billentyu: Billentyu, ctrl: bool) -> IdorendKimenet {
        match billentyu {
            Billentyu::Szokoz if ctrl => IdorendKimenet::Nincs,
            Billentyu::Szokoz => {
                self.gomb(Gomb::Lejatszas);
                IdorendKimenet::Nincs
            }
            Billentyu::Escape => {
                self.gomb(Gomb::Kilepes);
                IdorendKimenet::Nincs
            }
            Billentyu::Balra | Billentyu::Fel if self.nyitva && self.vetites != Vetites::Zarva => {
                IdorendKimenet::VetitesLepes(VetitesIrany::Elozo)
            }
            Billentyu::Jobbra | Billentyu::Le if self.nyitva && self.vetites != Vetites::Zarva => {
                IdorendKimenet::VetitesLepes(VetitesIrany::Kovetkezo)
            }
            Billentyu::Balra | Billentyu::Fel => {
                self.gomb(Gomb::Elozo);
                IdorendKimenet::Nincs
            }
            Billentyu::Jobbra | Billentyu::Le => {
                self.gomb(Gomb::Kovetkezo);
                IdorendKimenet::Nincs
            }
        }
    }

    /// A sávra szorított arány alapján kiválasztja a legközelebbi pontot.
    pub fn huzas(&mut self, arany: f64) -> bool {
        if !self.nyitva || self.vetites != Vetites::Zarva {
            return false;
        }
        self.huzas_aktiv = true;
        let Some(legkozelebbi) = self.legkozelebbi_pont(arany) else {
            return false;
        };
        self.kijelolt = Some(legkozelebbi);
        true
    }

    /// A sávra szorított arányhoz legközelebbi pont indexe, a kijelölés módosítása nélkül;
    /// egyenlő távolságnál az első. Pont nélküli sávon nincs ilyen.
    pub fn legkozelebbi_pont(&self, arany: f64) -> Option<usize> {
        let arany = if arany.is_nan() {
            0.0
        } else {
            arany.clamp(0.0, 1.0)
        };
        self.pontok
            .iter()
            .map(|pont| (arany - pont).abs())
            .enumerate()
            .min_by(|bal, jobb| bal.1.total_cmp(&jobb.1))
            .map(|(index, _)| index)
    }

    /// A húzás felengedésekor érvényesíti a kijelölést.
    pub fn felengedes(&mut self) {
        let huzas_aktiv = std::mem::take(&mut self.huzas_aktiv);
        if self.nyitva && self.vetites == Vetites::Zarva && huzas_aktiv && self.pontok.is_empty() {
            self.kijelolt = Some(0);
        }
    }

    fn leptet(&mut self, irany: isize) {
        if self.vetites != Vetites::Zarva {
            return;
        }
        let Some(kijelolt) = self.kijelolt else {
            return;
        };
        if irany < 0 {
            self.kijelolt = Some(kijelolt.saturating_sub(1));
        } else if kijelolt + 1 < self.kartyak.len() {
            self.kijelolt = Some(kijelolt + 1);
        }
    }
}
