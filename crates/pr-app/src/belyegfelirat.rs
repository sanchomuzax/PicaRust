//! A rács bélyegképei alatti felirat felülettől és lemeztől független modellje.
//!
//! A modell a kép adataiból maga képezi a szöveget, a PicasaPy futtatásával mért módon: a
//! felbontás a megjelenített (EXIF-tájolás szerint cserélt) méret `SZÉLESSÉGxMAGASSÁG` alakban,
//! a címkék a PicasaPy indexének alakjában, szóköz nélküli vesszővel fűzve.
//!
//! A hibás, tárolt mód a PicasaPy mért viselkedése szerint változtatás nélkül töltődik be. Ilyenkor
//! nincs feliratszöveg, de a 16 képpontos sáv megmarad. Ez nem a megjelenítési módok specjének
//! kifejezett állítása, hanem a PicasaPy futtatásával mért szerződés.

use std::borrow::Cow;
use std::ops::RangeInclusive;

/// A PicasaPy által használt beállításkulcs.
pub const BEALLITAS_KULCS: &str = "view/thumbCaption";
/// A PicasaPy által használt alapértelmezett mód.
pub const ALAPMOD: &str = "none";
/// A menü módjai és a hozzájuk tartozó beállításértékek, a PicasaPy menüjének sorrendjében.
pub const MODOK: &[&str] = &["none", "filename", "caption", "tags", "resolution"];

/// A Nézet menü feliratmód-tételének tárolt értéke.
pub(crate) fn menu_mod(azonosito: &str) -> Option<&'static str> {
    match azonosito {
        "menuViewThumbCaptionNone" => Some("none"),
        "menuViewThumbCaptionFilename" => Some("filename"),
        "menuViewThumbCaptionCaption" => Some("caption"),
        "menuViewThumbCaptionTags" => Some("tags"),
        "menuViewThumbCaptionResolution" => Some("resolution"),
        _ => None,
    }
}

const FELIRAT_SAV_MAGASSAG: u8 = 16;
/// A PicasaPy indexe a kulcsszavakat szóköz nélküli vesszővel fűzi össze, a rács ezt mutatja.
const CIMKE_ELVALASZTO: &str = ",";
/// Azok az EXIF-tájolások, amelyeknél a megjelenített kép oldalai felcserélődnek.
const OLDALCSERES_TAJOLASOK: RangeInclusive<u8> = 5..=8;

/// Egy kép feliratához szükséges, formázás nélküli adatai.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KepFeliratAdat<'a> {
    /// A kép fájlneve, kiterjesztéssel.
    pub fajlnev: &'a str,
    /// A képen tárolt felirat; hiányzó értéknél üres szöveg.
    pub felirat: &'a str,
    /// A kép címkéi a tárolt sorrendben, átalakítás nélkül; címke nélkül üres lista. A
    /// `.picasa.ini` nyers értéke vesszőknél, körülvágás nélkül bontandó.
    pub cimkek: &'a [String],
    /// A fájlban tárolt szélesség képpontban, ha ismert.
    pub szelesseg: Option<u32>,
    /// A fájlban tárolt magasság képpontban, ha ismert.
    pub magassag: Option<u32>,
    /// Az EXIF-tájolás.
    pub tajolas: u8,
}

impl KepFeliratAdat<'_> {
    /// A megjelenített kép felbontása; hiányzó vagy nulla méretnél üres szöveg.
    fn felbontas(&self) -> String {
        match (self.szelesseg, self.magassag) {
            (Some(szelesseg @ 1..), Some(magassag @ 1..)) => {
                if OLDALCSERES_TAJOLASOK.contains(&self.tajolas) {
                    format!("{magassag}x{szelesseg}")
                } else {
                    format!("{szelesseg}x{magassag}")
                }
            }
            _ => String::new(),
        }
    }
}

/// A betöltött mód nyers értéke, a megjelenítés és a menüpipa állapota.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BelyegfeliratAllapot {
    mod_ertek: String,
}

impl BelyegfeliratAllapot {
    /// Betölti a beállítást. Hiányzó értéknél a PicasaPy `none` alapértékét használja.
    pub fn betolt(tarolt_mod: Option<&str>) -> Self {
        Self {
            mod_ertek: tarolt_mod.unwrap_or(ALAPMOD).to_owned(),
        }
    }

    /// A tárolható beállításérték, a hibás értéket is változatlanul megőrizve.
    pub fn mod_ertek(&self) -> &str {
        &self.mod_ertek
    }

    /// A felirat módjához tartozó rácssáv magassága.
    pub fn sav_magassag(&self) -> u8 {
        if self.mod_ertek == ALAPMOD {
            0
        } else {
            FELIRAT_SAV_MAGASSAG
        }
    }

    /// Beállít egy menümódot. Ismeretlen értéket nem ír felül.
    pub fn valaszt(&mut self, mod_ertek: &str) -> bool {
        if !MODOK.contains(&mod_ertek) {
            return false;
        }
        self.mod_ertek = mod_ertek.to_owned();
        true
    }

    /// Igaz, ha a megadott menütétel kapja a pipát.
    pub fn menu_pipa(&self, mod_ertek: &str) -> bool {
        MODOK.contains(&mod_ertek) && self.mod_ertek == mod_ertek
    }

    /// Visszaadja a képen megjelenő szöveget és a feliratnak fenntartott sáv magasságát.
    pub fn megjelenit<'a>(&self, kep: &KepFeliratAdat<'a>) -> BelyegfeliratEredmeny<'a> {
        let szoveg = match self.mod_ertek.as_str() {
            "filename" => Cow::Borrowed(kep.fajlnev),
            "caption" => Cow::Borrowed(kep.felirat),
            "tags" => Cow::Owned(kep.cimkek.join(CIMKE_ELVALASZTO)),
            "resolution" => Cow::Owned(kep.felbontas()),
            _ => Cow::Borrowed(""),
        };
        BelyegfeliratEredmeny {
            szoveg,
            sav_magassag: self.sav_magassag(),
        }
    }
}

/// A bélyegképfelirat megjelenítési eredménye.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BelyegfeliratEredmeny<'a> {
    /// A felirat módjához tartozó szöveg, vagy üres szöveg.
    pub szoveg: Cow<'a, str>,
    /// A kép alatti feliratsáv magassága képpontban.
    pub sav_magassag: u8,
}

#[cfg(test)]
#[path = "belyegfelirat_tesztek.rs"]
mod tesztek;
