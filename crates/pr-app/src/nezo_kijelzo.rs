//! A nézőben kirajzolt kép a képterület fizikai méretében (#627).
//!
//! A Slint szoftveres rajzolója a képet simítás nélkül, a legközelebbi képpont
//! szerint méretezi: az `image-rendering: smooth` beállítást nem követi (Slint
//! 1.14.1, `software_renderer/draw_functions.rs`, slint-ui/slint#12799). Ha a
//! kép mérete eltér a kirajzolt mérettől, az élek recések lesznek. Ezért a
//! kirajzolt kép háromszögszűrővel pontosan akkorára készül, amekkora helyet a
//! képterületen kap, és a rajzoló 1:1-ben másolja.

use image::RgbImage;
use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Image};

use crate::belyeg_szerkesztes::forgat_es_tukroz;
use crate::felulet_generalt::NezoNagyitasAllapot;
use crate::racsmodell::kep_slintbe;
use crate::AppWindow;

/// A képterület fizikai mérete a logikai méretből, lefelé kerekítve. A tört
/// logikai ablakméretből (például 1001 képpont 1,5-ös aránynál) visszaszorzott
/// érték lebegőpontos hibája miatt 538,99997 is lehet: a tűrés ezt 539-nek veszi.
pub(crate) fn fizikai_doboz(szel: f32, mag: f32, scale_factor: f32) -> (u32, u32) {
    let arany = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    // a képterület 1 képpontnál kisebb nem lehet
    let fizikai = |hossz: f32| ((hossz.max(0.0) * arany + 0.01).floor() as u32).max(1);
    (fizikai(szel), fizikai(mag))
}

/// A kép mérete arányosan a dobozba illesztve, kicsinyítve vagy nagyítva,
/// ahogy a felület `image-fit: contain` beállítása is illeszti.
pub(crate) fn illesztett(kep: (u32, u32), doboz: (u32, u32)) -> (u32, u32) {
    let (kep_szel, kep_mag) = (f64::from(kep.0.max(1)), f64::from(kep.1.max(1)));
    let skala = (f64::from(doboz.0) / kep_szel).min(f64::from(doboz.1) / kep_mag);
    let oldal = |hossz: f64, hatar: u32| ((hossz * skala).round() as u32).clamp(1, hatar.max(1));
    (oldal(kep_szel, doboz.0), oldal(kep_mag, doboz.1))
}

/// A kirajzolandó kép: a forrás a dobozba illesztve, háromszögszűrővel.
pub(crate) fn elkeszit(forras: &RgbImage, doboz: (u32, u32)) -> RgbImage {
    let (szel, mag) = illesztett(forras.dimensions(), doboz);
    pr_render::kepernyo_meret::kicsinyit_triangle(forras, szel, mag)
}

/// A felület a rajzoláskor innen kapja a kirajzolt képet. Kötésként hívja, ezért új
/// képnél, ablakméretnél és méretaránynál magától újraszámol, és a képernyőn soha nem
/// marad a szerkesztés előtti vagy az előző fotóhoz tartozó kép. A `rotate=` negyedfordulat
/// a megjelenítés utolsó lépése: a `nezo-kep` a forgatás előtti képet tartja (#683).
pub(crate) fn bekot(app: &AppWindow) {
    app.on_nezo_kijelzo_keszit(|kep, szel, mag, scale_factor, forgatas, _felirat_verzio| {
        let doboz = fizikai_doboz(szel, mag, scale_factor);
        kijelzo_kep(&kep, doboz, forgatas.rem_euclid(4).unsigned_abs()).unwrap_or_default()
    });
    app.global::<NezoNagyitasAllapot>()
        .on_navigator_kep_keszit(|kep, szel, mag, scale_factor| {
            navigator_kep(&kep, szel, mag, scale_factor).unwrap_or_default()
        });
}

fn navigator_kep(kep: &Image, szel: f32, mag: f32, scale_factor: f32) -> Option<Image> {
    let meret = kep.size();
    if [meret.width, meret.height].contains(&0) || szel <= 0.0 || mag <= 0.0 {
        return None;
    }
    let doboz = fizikai_doboz(szel, mag, scale_factor);
    let kep = kep.to_rgb8()?;
    let forras = RgbImage::from_raw(kep.width(), kep.height(), kep.as_bytes().to_vec())?;
    let kicsi = pr_render::kepernyo_meret::kicsinyit_triangle(&forras, doboz.0, doboz.1);
    Some(kep_slintbe(&Pixelek::from(kicsi)))
}

/// A kirajzolt kép, vagy semmi, ha nincs kép vagy nincs hely neki.
fn kijelzo_kep(kep: &Image, doboz: (u32, u32), forgatas: u32) -> Option<Image> {
    let meret = kep.size();
    if [doboz.0, doboz.1, meret.width, meret.height].contains(&0) {
        return None;
    }
    let kep = kep.to_rgb8()?;
    let nyers = RgbImage::from_raw(kep.width(), kep.height(), kep.as_bytes().to_vec())?;
    // a mentett felirat a forgatás előtti képre kerül, a képpel együtt fordul (#815)
    let pixelek = Pixelek::from(crate::nezo_felirat::raeget(nyers));
    let allo = forgat_es_tukroz(pixelek, forgatas, 0);
    let forras = RgbImage::from_raw(allo.szel, allo.mag, allo.rgb)?;
    Some(kep_slintbe(&Pixelek::from(elkeszit(&forras, doboz))))
}

#[cfg(test)]
#[path = "nezo_kijelzo_tesztek.rs"]
pub(crate) mod tesztek;

#[cfg(test)]
#[path = "nezo_kijelzo_felulet_tesztek.rs"]
mod felulet_tesztek;
