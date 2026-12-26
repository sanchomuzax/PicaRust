//! A képek dátumának és idejének módosítására szolgáló párbeszéd felület nélküli modellje (#304).
//!
//! A mérce a futtatott PicasaPy (`app/timestamp_controller.py`: `adjustTimestampPreview` és
//! `adjustPhotoDates`; `qml/PicasaPy/AdjustTimestampDialog.qml`), a mért táblákat a
//! `tests/idobelyeg_meres.py` állítja elő. Az eredeti Picasa leírt viselkedése
//! (`docs/specs/paritas-ellenorzes.md`, `docs/specs/picasa-menu-parancsok-viselkedes.md`) a
//! modell szintjén ezzel egyezik: a rácsban első kijelölt kép idejéről indul, eltolás módban,
//! nem jegyez meg beállítást, és egy képnél a cím darabszám nélküli.
//!
//! A modell nem olvas és nem ír lemezt: a képek idejét a hívó adja, a kimenet képenként az új
//! idő. A forrásfájl (EXIF `DateTimeOriginal`) és a katalógus írása a hívó dolga.

use std::fmt;

#[path = "idobelyeg_idopont.rs"]
mod idopont;
#[path = "idobelyeg_parbeszed.rs"]
mod parbeszed;

pub use idopont::{Idopont, NaptariNap};
pub use parbeszed::{IdoParbeszed, NaptarCella};

/// Egy kijelölt kép ideje, ahogy a hívó a katalógusból átadja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KepIdo {
    /// A kép sora a rácsban; a kijelölés első képe a legkisebb sorú.
    pub sor: usize,
    /// A hatásos felvételi idő ISO alakban (a kézi dátum elsőbbséget kap az EXIF előtt);
    /// `None` vagy üres szöveg, ha nincs.
    pub felvetel: Option<String>,
    /// Az első beolvasáskor látott fájlidő (annak hiányában a mostani módosítási idő), helyi
    /// időben. Az átváltás a hívóé.
    pub fajlido: Idopont,
}

impl KepIdo {
    /// A kép ideje a PicasaPy `_photo_datetime` szabályával: a felvételi idő, annak híján a
    /// fájlidő. Nem üres, de értelmezhetetlen felvételi időnél nincs visszaesés.
    pub fn ido(&self) -> Result<Idopont, Hiba> {
        match self.felvetel.as_deref().filter(|szoveg| !szoveg.is_empty()) {
            Some(szoveg) => {
                Idopont::elemez(szoveg).ok_or(Hiba::ErvenytelenKepido { sor: self.sor })
            }
            None => Ok(self.fajlido),
        }
    }
}

/// A párbeszéd két módja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mod {
    /// A megjelenített és az új idő különbsége adódik minden kép saját idejéhez.
    Eltolas,
    /// Minden kép ugyanazt az új időt kapja.
    Azonos,
}

impl Mod {
    /// A rádiógomb angol forrásszövege.
    #[must_use]
    pub fn felirat(self) -> &'static str {
        match self {
            Self::Eltolas => "Adjust all photo dates by the amount",
            Self::Azonos => "Set all photos to the same date and time",
        }
    }
}

/// Egy kép kiszámított új ideje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UjIdo {
    /// A kép sora a rácsban.
    pub sor: usize,
    /// Az új idő. A tört másodperc eltoláskor megmarad; az EXIF-be egész másodperc íródik.
    pub ido: Idopont,
}

/// Az elutasítás oka. A PicasaPy mindegyiknél az egész kört elveti, egy kép sem változik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hiba {
    /// Nincs kijelölt kép.
    UresKijeloles,
    /// A megjelenített (jelenlegi) idő szövege érvénytelen.
    ErvenytelenMegjelenitettIdo,
    /// Az új idő szövege érvénytelen.
    ErvenytelenUjIdo,
    /// A kép tárolt felvételi ideje érvénytelen.
    ErvenytelenKepido {
        /// A hibás kép sora.
        sor: usize,
    },
    /// Az eltolt idő kívül esik a 0001-01-01 és 9999-12-31 közti tartományon.
    Tulcsordulas {
        /// A túlcsorduló kép sora.
        sor: usize,
    },
}

impl fmt::Display for Hiba {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UresKijeloles => formatter.write_str("nincs kijelölt kép"),
            Self::ErvenytelenMegjelenitettIdo => {
                formatter.write_str("a megjelenített dátum érvénytelen")
            }
            Self::ErvenytelenUjIdo => formatter.write_str("az új dátum érvénytelen"),
            Self::ErvenytelenKepido { sor } => {
                write!(formatter, "a(z) {sor}. sorú kép ideje érvénytelen")
            }
            Self::Tulcsordulas { sor } => write!(
                formatter,
                "a(z) {sor}. sorú kép új ideje kívül esik a dátumtartományon"
            ),
        }
    }
}

impl std::error::Error for Hiba {}

/// Az előnézet ideje (`adjustTimestampPreview`): a kép ideje egész másodpercre vágva.
pub fn elonezet(kep: &KepIdo) -> Result<String, Hiba> {
    kep.ido().map(Idopont::elonezet)
}

/// Az elfogadás számítása (`adjustPhotoDates`): képenként az új idő, a képek sorrendjében.
///
/// A `megjelenitett` a párbeszédben jelenlegiként mutatott, az `uj` a beállított idő szövege;
/// mindkettőnek eltolás nélküli módban is érvényesnek kell lennie. Eltolás módban a két szöveg
/// különbsége adódik minden kép saját idejéhez.
pub fn uj_idok(
    kepek: &[KepIdo],
    megjelenitett: &str,
    uj: &str,
    modja: Mod,
) -> Result<Vec<UjIdo>, Hiba> {
    if kepek.is_empty() {
        return Err(Hiba::UresKijeloles);
    }
    let alap = mezo_ideje(megjelenitett).ok_or(Hiba::ErvenytelenMegjelenitettIdo)?;
    let cel = mezo_ideje(uj).ok_or(Hiba::ErvenytelenUjIdo)?;
    kepek
        .iter()
        .map(|kep| {
            let ido = match modja {
                Mod::Azonos => cel,
                Mod::Eltolas => kep
                    .ido()?
                    .eltolva(alap, cel)
                    .ok_or(Hiba::Tulcsordulas { sor: kep.sor })?,
            };
            Ok(UjIdo { sor: kep.sor, ido })
        })
        .collect()
}

/// Igaz, ha a szöveg egy `óó:pp:mm` idő eleje (az üres is). A PicasaPy időmezője
/// (`RegularExpressionValidator`) csak az ilyen eredményű szerkesztést engedi meg.
#[must_use]
pub fn ido_eleje(szoveg: &str) -> bool {
    szoveg.len() <= 8
        && szoveg.chars().enumerate().all(|(hely, jel)| match hely {
            0 => matches!(jel, '0'..='2'),
            1 if szoveg.starts_with('2') => matches!(jel, '0'..='3'),
            2 | 5 => jel == ':',
            3 | 6 => matches!(jel, '0'..='5'),
            _ => jel.is_ascii_digit(),
        })
}

/// Egy mező ideje a Python `str.strip()` után: ott a 0x1C-0x1F elválasztó jelek is térközök.
fn mezo_ideje(szoveg: &str) -> Option<Idopont> {
    Idopont::elemez(
        szoveg
            .trim_matches(|jel: char| jel.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&jel)),
    )
}

#[cfg(test)]
#[path = "idobelyeg_meres_tesztek.rs"]
mod meres_tesztek;
#[cfg(test)]
#[path = "idobelyeg_tesztek.rs"]
mod tesztek;
