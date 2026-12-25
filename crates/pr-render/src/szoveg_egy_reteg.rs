//! Félig átlátszó felirat egyszeri keveréssel (#815), a PicasaPy `render/text_overlay.py`
//! szerint: a kész, teli réteg (körvonal és kitöltés együtt) keveredik az eredeti képpel.
//! A körvonal és a kitöltés külön keverése a kitöltésen átütő körvonalat adna.

use crate::lanc::szoveg::SzovegBlokk;
use crate::szoveg_rajz::{felirat_rajzolas_betukkel, BetuFeloldo};
use image::RgbImage;

/// A blokkok feliratát sorban a képre rajzolja; hibás blokk nem rajzolódik.
pub fn felirat_egy_reteggel(kep: &RgbImage, blokkok: &[SzovegBlokk]) -> RgbImage {
    felirat_egy_reteggel_betukkel(kep, blokkok, 1.0, &|_| None)
}

/// Mint a `felirat_egy_reteggel`, a hívó által feloldott betűkkel és körvonal-nagyítással
/// (#815).
pub fn felirat_egy_reteggel_betukkel(
    kep: &RgbImage,
    blokkok: &[SzovegBlokk],
    korvonal_leptek: f32,
    feloldo: BetuFeloldo,
) -> RgbImage {
    let rajzol = |alap: &RgbImage, blokk: &SzovegBlokk| {
        felirat_rajzolas_betukkel(alap, std::slice::from_ref(blokk), korvonal_leptek, feloldo)
    };
    blokkok.iter().fold(kep.clone(), |alap, blokk| {
        let alfa = blokk.atlatszosag;
        // a teljes fedés, a nulla és a hibás érték a közös rajzoló dolga
        if !(alfa > 0.0 && alfa < 1.0) {
            return rajzol(&alap, blokk);
        }
        let teli = SzovegBlokk {
            atlatszosag: 1.0,
            ..blokk.clone()
        };
        kevert(&alap, &rajzol(&alap, &teli), alfa)
    })
}

/// A kész réteg egyszeri keverése; ahol a réteg nem változtatott, az alap marad.
fn kevert(alap: &RgbImage, reteg: &RgbImage, alfa: f64) -> RgbImage {
    let mut ered = alap.clone();
    for (cel, uj) in ered.pixels_mut().zip(reteg.pixels()) {
        for (csatorna, felso) in cel.0.iter_mut().zip(uj.0) {
            let ertek = f64::from(felso) * alfa + f64::from(*csatorna) * (1.0 - alfa);
            *csatorna = ertek.round_ties_even().clamp(0.0, 255.0) as u8;
        }
    }
    ered
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use image::Rgb;

    #[test]
    fn tdd815_atlatszo_korvonalas_felirat_egyszer_keveredik() {
        let fekete = RgbImage::from_pixel(400, 200, Rgb([0, 0, 0]));
        let mut blokk = SzovegBlokk::uj("III".to_owned(), 0.1, 0.1);
        (blokk.meret, blokk.atlatszosag) = (0.6, 0.5);
        (blokk.korvonal_argb, blokk.korvonal_vastagsag) = (0xffff_0000, 1.0);
        let kep = felirat_egy_reteggel(&fekete, &[blokk]);
        let darab = |jo: fn(&[u8; 3]) -> bool| kep.pixels().filter(|p| jo(&p.0)).count();
        // a fehér kitöltés belseje: a fekete háttér és a fehér fele-fele
        assert!(
            darab(|p| *p == [128, 128, 128]) > 100,
            "nincs félfehér belső"
        );
        // a kitöltés alatt nem üt át a piros körvonal
        assert_eq!(darab(|p| p[0] > 140 && p[1] > 100), 0, "átüt a körvonal");
        // a körvonal maga félig piros
        assert!(
            darab(|p| *p == [128, 0, 0]) > 100,
            "nincs áttetsző piros körvonal"
        );
    }
}
