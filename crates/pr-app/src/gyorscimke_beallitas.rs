//! A gyorscímkék felület és lemezművelet nélküli modellje (#331).
//!
//! A tárolt gyorscímkékből, a legutóbbiakból és a könyvtár címkéiből adja a tíz hely tartalmát
//! ([`Gyorscimkek::gombok`]), a beállító párbeszéd piszkozatát ([`Beallito`]) és a címkelista
//! párbeszéd változásait ([`Cimkelista`]). Lemezre nem ír: a kiírandót [`Iras`] és
//! [`KepValtozas`] értékként adja vissza, a könyvtár címkéit a hívó adja át.
//!
//! Mérce a Picasa-specifikáció; ahol hallgat, a PicasaPy futtatott viselkedése
//! (`tests/gyorscimke_meres.py`). A spec az alábbiakban felülírja a PicasaPy-t:
//!
//! - bekapcsolt Legutóbbiak mellett a két felső hely a `recent0/1`, előzmény nélkül üres
//!   (`picasa-menu-parancsok-viselkedes.md` 43.2.2, `0x0063c7d0`);
//! - a kitöltés jelöltjeiből a legutóbbiak csak bekapcsolt foglalásnál esnek ki
//!   (`paritas-ellenorzes.md`, Autofill 5. pont);
//! - a kitöltés a "már szerepel" vizsgálatot csak a kitölthető mezőkön végzi (ugyanott 4. pont);
//! - a jelöltforrás vesszőnél bont, szóközt nem vág (ugyanott 2. pont);
//! - a jelölteket a kitöltés eseménye kérdezi le, nem a megnyitás (ugyanott 2. pont,
//!   `0x0083f580`);
//! - a kitöltő gomb állása a megnyitáskor a forrás első tíz tokenjéből dől el (ugyanott
//!   6. pont, `0x0083ea00`);
//! - a Legutóbbiak jelölőnégyzet a kattintáskor íródik, és a Mégse csak a mezőket veti el
//!   (ugyanott 1. pont és Zárókör 2, A6; a PicasaPy `onRejected`-je a kapcsolót is
//!   visszaállítja). Ez statikus olvasat: a spec a PicasaPy átfordítását a B4 mérésig
//!   halasztja, és a mérés ezt még felülírhatja.
//!
//! Tudatos eltérések a spectől:
//!
//! - a jelölttokenek 128 bájtos levágása (Autofill 2. pont, `0x009881d0`) hiányzik, ahogy a
//!   PicasaPy-ban is: a zárókör döntése szerint nem másoljuk, mert többbájtos betűt vághatna
//!   félbe (Zárókör 2, A4, és a "Nem nyílik jegy" felsorolás);
//! - a régi tartós `quickTags/autoFillFrequent` kapcsolót a betöltés a PicasaPy szerint
//!   áttelepíti (`_migrate_legacy_quick_tag_autofill`, annak gyakorisági sorrendjével). Az
//!   eredeti Picasában ilyen kulcs nincs; a modell a PicasaPy beállításkulcsait használja,
//!   ezért az onnan megmaradt régi kapcsoló hatása sem vész el.
//!
//! A könyvtár bejárási sorrendjét a hívó adja, a modell nem rendez rajta. Az eredeti sorrend
//! alapja `NINCS MEG` (Autofill 3. pont, B1 mérés); a mért minták a PicasaPy `all_photos`
//! sorrendjét (mappa útvonala, fájlnév) rögzítik.

#[path = "gyorscimke_cimkelista.rs"]
mod cimkelista;
#[path = "gyorscimke_parbeszed.rs"]
mod parbeszed;
#[path = "gyorscimke_szoveg.rs"]
mod szoveg;

pub(super) use szoveg::casefold;

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

pub use cimkelista::{Cimkelista, KepValtozas, Kimenet};
pub use parbeszed::{Beallito, Lezaras};

/// A gyorscímke-helyek száma (`0x0083efa2`).
pub const MEZOK_SZAMA: usize = 10;
/// A legutóbbiaknak foglalható felső helyek száma, egyben az előzmény hossza.
pub const FOGLALT_HELYEK: usize = 2;
/// A kitöltés a jelöltforrás első ennyi egyedi tokenjéből dolgozik (`0x0083f580`,
/// `0x0063d260`).
pub const JELOLT_KORLAT: usize = 100;
/// A kitöltő gomb állásához a `0x0083ea00` ugyanazt a lekérdezést ennyi tokennel hívja.
pub const GOMB_KORLAT: usize = 10;

pub const KULCS_MEZOK: &str = "quickTags/labels";
pub const KULCS_FOGLALAS: &str = "quickTags/reserveRecentForTop2";
pub const KULCS_LEGUTOBBI: &str = "quickTags/recentKeywords";
/// A megszűnt tartós kitöltő kapcsoló; betöltéskor áttelepül és törlendő.
pub const KULCS_REGI_KITOLTES: &str = "quickTags/autoFillFrequent";

/// A beállítástárból olvasott nyers értékek. A hiányzó listát üres szelet jelöli.
#[derive(Debug, Clone, Copy)]
pub struct TaroltGyorscimkek<'a> {
    pub mezok: &'a [String],
    pub foglalas: Option<&'a str>,
    pub legutobbi: &'a [String],
    pub regi_kitoltes: Option<&'a str>,
}

/// Egy beállításba kiírandó érték; a kiírás a hívó dolga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Iras {
    Mezok(Vec<String>),
    Foglalas(bool),
    Legutobbi(Vec<String>),
    RegiKitoltesTorlese,
}

impl Iras {
    /// Az érintett beállításkulcs.
    pub fn kulcs(&self) -> &'static str {
        match self {
            Self::Mezok(_) => KULCS_MEZOK,
            Self::Foglalas(_) => KULCS_FOGLALAS,
            Self::Legutobbi(_) => KULCS_LEGUTOBBI,
            Self::RegiKitoltesTorlese => KULCS_REGI_KITOLTES,
        }
    }
}

/// A betöltött gyorscímke-állapot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gyorscimkek {
    mezok: [String; MEZOK_SZAMA],
    foglalt: bool,
    /// A teljes tárolt előzmény; a régi, hosszabb lista az első ismételt címkénél rövidül le.
    legutobbi: Vec<String>,
}

impl Gyorscimkek {
    /// Betölti a tárolt értékeket. A `konyvtar` képenkénti címkelistákat ad a könyvtár
    /// bejárási sorrendjében; csak a régi tartós kitöltő kapcsoló áttelepítése olvassa.
    pub fn betolt<'a>(
        tarolt: &TaroltGyorscimkek<'_>,
        konyvtar: impl IntoIterator<Item = &'a [String]>,
    ) -> (Self, Vec<Iras>) {
        let allapot = Self {
            mezok: tiz_mezo(tarolt.mezok),
            foglalt: tarolt.foglalas.is_none_or(igaz_e),
            legutobbi: tarolt.legutobbi.to_vec(),
        };
        match tarolt.regi_kitoltes {
            None => (allapot, Vec::new()),
            Some(regi) if !igaz_e(regi) => (allapot, vec![Iras::RegiKitoltesTorlese]),
            Some(_) => allapot.attelepitve(konyvtar),
        }
    }

    /// A tíz kézzel beállított mező.
    pub fn mezok(&self) -> &[String; MEZOK_SZAMA] {
        &self.mezok
    }

    /// A két felső hely a legutóbbiaknak van-e fenntartva.
    pub fn foglalt(&self) -> bool {
        self.foglalt
    }

    /// A legfeljebb két legutóbbi címke, a legfrissebb elöl.
    pub fn legutobbi(&self) -> &[String] {
        &self.legutobbi[..self.legutobbi.len().min(FOGLALT_HELYEK)]
    }

    /// A tíz gyorscímke-gomb tartalma; az üres szöveg az üres hely.
    pub fn gombok(&self) -> [String; MEZOK_SZAMA] {
        std::array::from_fn(|hely| {
            if self.foglalt && hely < FOGLALT_HELYEK {
                self.legutobbi.get(hely).cloned().unwrap_or_default()
            } else {
                self.mezok[hely].clone()
            }
        })
    }

    /// Egy címke hozzáadása utáni állapot. Bekapcsolt foglalás mellett az új címke az első
    /// legutóbbi lesz; a két hely egyikén már (bájtra) szereplő címke nem rendez át.
    pub fn hozzaadas_utan(&self, cimke: &str) -> (Self, Option<Iras>) {
        let cimke = szoveg::tisztitott(cimke);
        if cimke.is_empty() || !self.foglalt {
            return (self.clone(), None);
        }
        let eddigi = self.legutobbi();
        let uj: Vec<String> = if eddigi.contains(&cimke) {
            eddigi.to_vec()
        } else {
            [cimke]
                .into_iter()
                .chain(eddigi.iter().cloned())
                .take(FOGLALT_HELYEK)
                .collect()
        };
        if uj == self.legutobbi {
            return (self.clone(), None);
        }
        let allapot = Self {
            legutobbi: uj.clone(),
            ..self.clone()
        };
        (allapot, Some(Iras::Legutobbi(uj)))
    }

    /// A régi tartós kitöltő kapcsoló egyszeri áttelepítése: az addig mutatott gombok mentett
    /// mezővé válnak (`_migrate_legacy_quick_tag_autofill`).
    fn attelepitve<'a>(
        &self,
        konyvtar: impl IntoIterator<Item = &'a [String]>,
    ) -> (Self, Vec<Iras>) {
        let mutatott: [String; MEZOK_SZAMA] = std::array::from_fn(|hely| {
            let elozmeny = self.legutobbi().get(hely).filter(|_| self.foglalt);
            elozmeny.unwrap_or(&self.mezok[hely]).clone()
        });
        let mentett = gyakoriakkal(mutatott, konyvtar).to_vec();
        let allapot = Self {
            mezok: tiz_mezo(&mentett),
            ..self.clone()
        };
        (
            allapot,
            vec![Iras::Mezok(mentett), Iras::RegiKitoltesTorlese],
        )
    }
}

/// A tárolt logikai érték olvasata (`_as_bool`): csak a `true` és az `1` igaz.
fn igaz_e(tarolt: &str) -> bool {
    matches!(tarolt, "true" | "1")
}

/// A tárolt lista a tízhelyes alakban: tisztítva, a hiányzó helyek üresen.
fn tiz_mezo(tarolt: &[String]) -> [String; MEZOK_SZAMA] {
    std::array::from_fn(|hely| {
        tarolt
            .get(hely)
            .map(|mezo| szoveg::tisztitott(mezo))
            .unwrap_or_default()
    })
}

/// Az üres helyekre a könyvtár leggyakoribb, a mezők közt még nem szereplő címkéi kerülnek.
fn gyakoriakkal<'a>(
    mezok: [String; MEZOK_SZAMA],
    konyvtar: impl IntoIterator<Item = &'a [String]>,
) -> [String; MEZOK_SZAMA] {
    if !mezok.iter().any(String::is_empty) {
        return mezok;
    }
    let mut szerepel: HashSet<String> = mezok
        .iter()
        .filter(|mezo| !mezo.is_empty())
        .map(|mezo| szoveg::casefold(mezo))
        .collect();
    let mut jeloltek = gyakori_cimkek(konyvtar)
        .into_iter()
        .filter(|cimke| szerepel.insert(szoveg::casefold(cimke)));
    mezok.map(|mezo| {
        if mezo.is_empty() {
            jeloltek.next().unwrap_or_default()
        } else {
            mezo
        }
    })
}

/// A könyvtár címkéi csökkenő előfordulásszám, holtversenyben hajtott névsor szerint; a kis-
/// és nagybetűs alakok egybe számítanak, az először talált alak látszik.
fn gyakori_cimkek<'a>(konyvtar: impl IntoIterator<Item = &'a [String]>) -> Vec<String> {
    let mut szamlalo: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for cimke in konyvtar.into_iter().flat_map(szoveg::kep_cimkei) {
        szamlalo
            .entry(szoveg::casefold(cimke))
            .or_insert_with(|| (cimke.to_owned(), 0))
            .1 += 1;
    }
    // a térkép a hajtott kulcs sorrendjében ad, a stabil rendezés ezt holtversenyben megtartja
    let mut rendezett: Vec<(String, usize)> = szamlalo.into_values().collect();
    rendezett.sort_by_key(|egyik| Reverse(egyik.1));
    rendezett.into_iter().map(|(cimke, _)| cimke).collect()
}

#[cfg(test)]
#[path = "gyorscimke_tesztek.rs"]
mod tesztek;
