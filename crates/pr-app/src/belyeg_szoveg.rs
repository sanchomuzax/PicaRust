//! A mentett `text=` felirat a rács bélyegképén (#813). Szándékos eltérés a PicasaPy-tól: annak a
//! rácsa a feliratot nem rajzolja a bélyegképre, az eredeti Picasa igen, és itt az eredeti a mérce.

use crate::belyeg_szerkesztes::forgat_es_tukroz;
use image::RgbImage;
use pr_ini::IniSection;
use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegBlokk, SzovegErtek};
use pr_render::szoveg_rajz::felirat_rajzolas;
use pr_thumbs::belyegkep::Pixelek;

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
                    kulcs: format!("text={ertek};"),
                }
            }
            _ => Self::default(),
        }
    }

    /// A gyorstár- és figyelőkulcs része; látható felirat nélkül üres, így a kulcs nem változik.
    pub(crate) fn kulcs(&self) -> &str {
        &self.kulcs
    }

    /// A felirat a nagy bázisképre kerül, és a képpel együtt kicsinyül. A helye a látott
    /// (forgatott) képhez mérődik, mint a szerkesztőben; a kép ezután visszafordul, mert a
    /// forgatást és a tükrözést a hívó a kész bélyegképen végzi el.
    pub(crate) fn rajzol(&self, kep: RgbImage, forgatas: u32, tukrozes: u8) -> Option<RgbImage> {
        if self.blokkok.is_empty() {
            return Some(kep);
        }
        let latott = kepre(forgat_es_tukroz(kep.into(), forgatas, tukrozes))?;
        let feliratos: Pixelek = felirat_rajzolas(&latott, &self.blokkok).into();
        // visszafelé: előbb a tükrözés (önmaga fordítottja), utána a maradék negyedfordulat
        let tukrozetlen = forgat_es_tukroz(feliratos, 0, tukrozes);
        kepre(forgat_es_tukroz(tukrozetlen, 4 - forgatas % 4, 0))
    }
}

fn kepre(kep: Pixelek) -> Option<RgbImage> {
    RgbImage::from_raw(kep.szel, kep.mag, kep.rgb)
}
