//! A mentett `text=` felirat a rács bélyegképén (#813). Szándékos eltérés a PicasaPy-tól: annak a
//! rácsa a feliratot nem rajzolja a bélyegképre, az eredeti Picasa igen, és itt az eredeti a mérce.

use image::RgbImage;
use pr_ini::IniSection;
use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegBlokk, SzovegErtek};
use pr_render::szoveg_rajz::felirat_rajzolas_betukkel;

/// Egy kép látható felirata. Üres: nincs felirat, rejtett (`textactive=0`) vagy hibás a sora.
#[derive(Default)]
pub(crate) struct Felirat {
    blokkok: Vec<SzovegBlokk>,
    kulcs: String,
}

impl Felirat {
    pub(crate) fn olvas(szakasz: IniSection<'_>) -> Self {
        let Some(ertek) = szakasz.get("text") else {
            return Self::default();
        };
        match SzovegErtek::ertelmez(ertek) {
            SzovegErtek::Blokkok(blokkok)
                if !blokkok.is_empty() && aktiv_ertelmezese(szakasz.get("textactive")) =>
            {
                Self {
                    blokkok,
                    // a jelölő a beépített betűvel (#815) és a régi helyre (#843) rajzolt
                    // gyorstárat érvényteleníti
                    kulcs: format!("text={ertek};betu=sajat;hely=sarok;"),
                }
            }
            _ => Self::default(),
        }
    }

    /// A gyorstár- és figyelőkulcs része; látható felirat nélkül üres, így a kulcs nem változik.
    pub(crate) fn kulcs(&self) -> &str {
        &self.kulcs
    }

    /// A felirat a nagy bázisképre kerül, és a képpel együtt kicsinyül. A helye a forgatás előtti
    /// képhez tartozik, ezért a képpel együtt fordul: az eredeti Picasában a már elforgatott
    /// képre írt felirat ellentétes szöget kap a `text=` sorban, hogy állva látszódjon.
    pub(crate) fn rajzol(&self, kep: RgbImage) -> RgbImage {
        if self.blokkok.is_empty() {
            return kep;
        }
        let feloldo = crate::szoveg_betuk::mentett_betu_betoltve;
        felirat_rajzolas_betukkel(&kep, &self.blokkok, 1.0, &feloldo)
    }
}
