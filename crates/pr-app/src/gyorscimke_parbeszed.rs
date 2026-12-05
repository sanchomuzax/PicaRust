//! A gyorscímkék beállító párbeszéde: a mezők piszkozata OK-ra mentődik, a Legutóbbiak
//! jelölőnégyzet a kattintáskor íródik, a kitöltés egyszeri.

use std::collections::HashSet;

use super::{szoveg, Gyorscimkek, Iras, FOGLALT_HELYEK, GOMB_KORLAT, JELOLT_KORLAT, MEZOK_SZAMA};

/// A párbeszéd lezárásának módja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lezaras {
    Ok,
    Megse,
}

/// A nyitott beállító párbeszéd állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beallito {
    kiindulas: Gyorscimkek,
    mezok: [String; MEZOK_SZAMA],
    foglalt: bool,
    /// A kitöltő gomb állása; a megnyitáskor dől el.
    kitoltheto: bool,
    /// Az ebben az ablakban már beírt jelöltek; az újabb kitöltés a következőt veszi.
    betoltott: Vec<String>,
}

impl Beallito {
    pub const CIM: &'static str = "Configure quick tags";
    pub const UTMUTATO: &'static str = "You can use Quick Tags to apply a tag with a single click.  Type in tags below that you want to have one-click access to.  By default, the top two Quick Tags are used to track recently applied tags.  Uncheck the checkbox below to manually set the top two tags.";
    pub const FOGLALAS_FELIRAT: &'static str = "Reserve the top two buttons for recently used tags";
    pub const KITOLTES_FELIRAT: &'static str = "Autofill empty boxes above with commonly used tags";
    pub const HELYORZO_CIMKE: &'static str = "Tag";
    pub const HELYORZO_AUTOMATIKUS: &'static str = "(automatic)";

    /// Megnyitás. A kitöltő gomb a `konyvtar` (képenkénti címkeelemek, bejárási sorrendben)
    /// első [`GOMB_KORLAT`] egyedi tokenje alapján engedélyezett; a könyvtárat addig olvassa.
    pub fn megnyit<'a>(
        allapot: &Gyorscimkek,
        konyvtar: impl IntoIterator<Item = &'a [String]>,
    ) -> Self {
        let elso_jeloltek = forras_jeloltjei(konyvtar, szurendo(allapot), GOMB_KORLAT);
        Self {
            kiindulas: allapot.clone(),
            mezok: allapot.mezok().clone(),
            foglalt: allapot.foglalt(),
            kitoltheto: !elso_jeloltek.is_empty(),
            betoltott: Vec::new(),
        }
    }

    pub fn mezok(&self) -> &[String; MEZOK_SZAMA] {
        &self.mezok
    }

    /// A Legutóbbiak jelölőnégyzet állása.
    pub fn foglalt(&self) -> bool {
        self.foglalt
    }

    /// A kitöltés jelöltjei a `konyvtar` pillanatnyi tartalmából. A legutóbbiak szűrése a
    /// megnyitáskori foglalást követi, nem a jelölőnégyzet későbbi állását.
    pub fn jeloltek<'a>(&self, konyvtar: impl IntoIterator<Item = &'a [String]>) -> Vec<String> {
        forras_jeloltjei(konyvtar, szurendo(&self.kiindulas), JELOLT_KORLAT)
    }

    /// A fenntartott két felső mező nem szerkeszthető.
    pub fn mezo_engedelyezett(&self, hely: usize) -> bool {
        hely < MEZOK_SZAMA && !(self.foglalt && hely < FOGLALT_HELYEK)
    }

    pub fn helyorzo(&self, hely: usize) -> &'static str {
        if self.mezo_engedelyezett(hely) {
            Self::HELYORZO_CIMKE
        } else {
            Self::HELYORZO_AUTOMATIKUS
        }
    }

    /// A kitöltő gomb tiltott, ha a megnyitáskor nem volt jelölt.
    pub fn kitoltes_engedelyezett(&self) -> bool {
        self.kitoltheto
    }

    /// Beírás egy mezőbe; a tiltott vagy nem létező mező nem változik. A szöveg a lezárásig
    /// nyersen marad.
    pub fn mezo_beirasa(&self, hely: usize, ertek: &str) -> Self {
        let mut uj = self.clone();
        if self.mezo_engedelyezett(hely) {
            ertek.clone_into(&mut uj.mezok[hely]);
        }
        uj
    }

    /// A Legutóbbiak jelölőnégyzet átváltása. Az új állás azonnal kiírandó, a mezőktől és a
    /// lezárás módjától függetlenül.
    pub fn foglalas_valtas(&self) -> (Self, Iras) {
        let uj = Self {
            foglalt: !self.foglalt,
            ..self.clone()
        };
        let iras = Iras::Foglalas(uj.foglalt);
        (uj, iras)
    }

    /// A nyitott ablak alatt tárolt állapot: a megnyitáskori mezők és a jelölőnégyzet
    /// pillanatnyi, már kiírt állása.
    pub fn tarolt_allapot(&self) -> Gyorscimkek {
        Gyorscimkek {
            foglalt: self.foglalt,
            ..self.kiindulas.clone()
        }
    }

    /// Egyszeri kitöltés: a jelölteket most kérdezi le a `konyvtar`-ból, és az üres mezőkbe
    /// sorban a következő olyan kerül, amely a kitölthető mezőkben nem szerepel, és ebben az
    /// ablakban még nem lett beírva. Bekapcsolt Legutóbbiak mellett a harmadik helytől indul.
    /// Tiltott gombnál hatástalan.
    pub fn kitoltes<'a>(&self, konyvtar: impl IntoIterator<Item = &'a [String]>) -> Self {
        if !self.kitoltheto {
            return self.clone();
        }
        let jeloltek = self.jeloltek(konyvtar);
        let elso = if self.foglalt { FOGLALT_HELYEK } else { 0 };
        let szereplo: HashSet<&str> = self.mezok[elso..].iter().map(String::as_str).collect();
        let mut szabadok = jeloltek.iter().filter(|jelolt| {
            !szereplo.contains(jelolt.as_str()) && !self.betoltott.contains(jelolt)
        });
        let mut uj = self.clone();
        for mezo in uj.mezok.iter_mut().skip(elso) {
            if !szoveg::vagott(mezo).is_empty() {
                continue;
            }
            let Some(jelolt) = szabadok.next() else {
                break;
            };
            mezo.clone_from(jelolt);
            uj.betoltott.push(jelolt.clone());
        }
        uj
    }

    /// Lezárás: OK-ra a tisztított mezők érvényesülnek, és csak a változásuk íródik; a Mégse
    /// elveti őket. A jelölőnégyzet mindkét esetben a már kiírt állásában marad.
    pub fn lezar(&self, lezaras: Lezaras) -> (Gyorscimkek, Vec<Iras>) {
        let tarolt = self.tarolt_allapot();
        if lezaras == Lezaras::Megse {
            return (tarolt, Vec::new());
        }
        let mezok = self.mezok.each_ref().map(|mezo| szoveg::tisztitott(mezo));
        if mezok == tarolt.mezok {
            return (tarolt, Vec::new());
        }
        let iras = Iras::Mezok(mezok.to_vec());
        (Gyorscimkek { mezok, ..tarolt }, vec![iras])
    }
}

/// A jelöltekből kiszűrendő legutóbbiak: csak bekapcsolt foglalásnál van ilyen.
fn szurendo(allapot: &Gyorscimkek) -> &[String] {
    if allapot.foglalt() {
        allapot.legutobbi()
    } else {
        &[]
    }
}

/// A jelöltforrás első `korlat` egyedi tokenje bejárási sorrendben (bájtra pontos egyedítés),
/// a kizártak nélkül; a korlát a kizárás előtt érvényes. A forrást csak a korlátig olvassa.
fn forras_jeloltjei<'a>(
    konyvtar: impl IntoIterator<Item = &'a [String]>,
    kizart: &[String],
    korlat: usize,
) -> Vec<String> {
    let mut latott = HashSet::new();
    konyvtar
        .into_iter()
        .flat_map(szoveg::jelolt_tokenek)
        .filter(|token| latott.insert(*token))
        .take(korlat)
        .filter(|token| !kizart.iter().any(|kizarando| kizarando == token))
        .map(str::to_owned)
        .collect()
}
