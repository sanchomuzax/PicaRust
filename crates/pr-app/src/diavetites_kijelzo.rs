//! A diavetítés kirajzolt képe a réteg fizikai méretében (#638).
//!
//! A néző mintája (`nezo_kijelzo.rs`, #627): a Slint szoftveres rajzolója simítás
//! nélkül méretez, ezért a dia háromszögszűrővel pontosan akkorára készül, amekkora
//! helyet a képernyőn kap, és a rajzoló 1:1-ben másolja. A kép kötés eredménye: csak
//! képváltáskor, ablakméret- és méretarány-váltáskor készül újra, az átúsztatás
//! képkockái alatt nem.

use std::path::{Path, PathBuf};

use image::{RgbImage, RgbaImage};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use crate::nezo_kijelzo::{elkeszit, fizikai_doboz, illesztett};
use crate::DiavetitesAllapot;

const RGB: usize = 3;
const RGBA: usize = 4;

/// A dia bal felső sarka a rétegen, ahogy a PicasaPy (Qt) a középre illesztett képet
/// rajzolja: a kerekítetlen illesztett méretből számolt eltolás lefelé kerekítve.
/// Mérve a PicasaPy 1000x680-as vetítőjén: a 750x1024-es fotó 498,05 képpont széles,
/// és a 250. oszlopban kezdődik (nem a 251.-ben), az 1024x683-as a 6. sorban.
pub(crate) fn kezdopont(kep: (u32, u32), doboz: (u32, u32)) -> (u32, u32) {
    let (kep_szel, kep_mag) = (f64::from(kep.0.max(1)), f64::from(kep.1.max(1)));
    let skala = (f64::from(doboz.0) / kep_szel).min(f64::from(doboz.1) / kep_mag);
    let (szel, mag) = illesztett(kep, doboz);
    let kezdet = |hossz: f64, hatar: u32, kesz: u32| {
        // a tűrés a lebegőpontos hibát nyeli el: a 250,9999999 az 251
        let pontos = (f64::from(hatar) - hossz * skala) / 2.0 + 1e-6;
        (pontos.floor().max(0.0) as u32).min(hatar.saturating_sub(kesz))
    };
    (
        kezdet(kep_szel, doboz.0, szel),
        kezdet(kep_mag, doboz.1, mag),
    )
}

fn vaszonra_masol(kesz: &RgbImage, szel: u32, mag: u32) -> RgbaImage {
    let mut vaszon = RgbaImage::new(szel, mag);
    let sorok = vaszon
        .chunks_exact_mut(szel as usize * RGBA)
        .zip(kesz.chunks_exact(kesz.width() as usize * RGB));
    for (ki, be) in sorok {
        let (celok, pontok) = (ki.as_chunks_mut::<RGBA>().0, be.as_chunks::<RGB>().0);
        for (cel, pont) in celok.iter_mut().zip(pontok) {
            *cel = [pont[0], pont[1], pont[2], u8::MAX];
        }
    }
    vaszon
}

/// A kirajzolandó dia: a simított kép a bal felső sarokban, jobbra és lent legfeljebb
/// két átlátszó képponttal. A vászon a dobozhoz képest középre kerül, ezért akkora,
/// hogy a kép pontosan a `kezdopont` helyén álljon, és ne a rajzoló kerekítése döntsön.
pub(crate) fn vaszonra(forras: &RgbImage, doboz: (u32, u32)) -> RgbaImage {
    let kesz = elkeszit(forras, doboz);
    let (x0, y0) = kezdopont(forras.dimensions(), doboz);
    let szel = doboz.0.saturating_sub(2 * x0).max(kesz.width());
    let mag = doboz.1.saturating_sub(2 * y0).max(kesz.height());
    vaszonra_masol(&kesz, szel, mag)
}

/// Egy tengely látható tartománya a skálázott képen: `(forras_kezdet, kivag_hossz, vaszon_hossz)`.
fn tengely_kivagas(pontos_hossz: f64, kep_hossz: u32, ablak_hossz: u32) -> (u32, u32, u32) {
    if kep_hossz <= ablak_hossz {
        let kezdet = ((f64::from(ablak_hossz) - pontos_hossz) / 2.0 + 1e-6)
            .floor()
            .max(0.0) as u32;
        let kezdet = kezdet.min(ablak_hossz.saturating_sub(kep_hossz));
        let vaszon = ablak_hossz.saturating_sub(2 * kezdet).max(kep_hossz);
        (0, kep_hossz, vaszon)
    } else {
        let kezdet = ((pontos_hossz - f64::from(ablak_hossz)) / 2.0 + 1e-6)
            .floor()
            .max(0.0) as u32;
        let kezdet = kezdet.min(kep_hossz.saturating_sub(ablak_hossz));
        (kezdet, ablak_hossz, ablak_hossz)
    }
}

/// Nagyított dia az ablak látható részére vágva (#666): a teljes skálázott méretű kép
/// közepe háromszögszűrővel készül, a képernyőn kívüli részek előállítása nélkül.
pub(crate) fn nagyitott_vaszonra(
    forras: &RgbImage,
    ablak_doboz: (u32, u32),
    skala: f32,
) -> RgbaImage {
    let teljes_doboz = (
        (f64::from(ablak_doboz.0) * f64::from(skala))
            .round()
            .max(1.0) as u32,
        (f64::from(ablak_doboz.1) * f64::from(skala))
            .round()
            .max(1.0) as u32,
    );
    let (forras_szel, forras_mag) = forras.dimensions();
    let arany = (f64::from(teljes_doboz.0) / f64::from(forras_szel.max(1)))
        .min(f64::from(teljes_doboz.1) / f64::from(forras_mag.max(1)));
    let (kep_szel, kep_mag) = illesztett((forras_szel, forras_mag), teljes_doboz);
    let (x0, kivag_szel, vaszon_szel) = tengely_kivagas(
        f64::from(forras_szel.max(1)) * arany,
        kep_szel,
        ablak_doboz.0,
    );
    let (y0, kivag_mag, vaszon_mag) =
        tengely_kivagas(f64::from(forras_mag.max(1)) * arany, kep_mag, ablak_doboz.1);
    let kesz = pr_render::kepernyo_meret::kicsinyit_triangle_resz(
        forras, kep_szel, kep_mag, x0, y0, kivag_szel, kivag_mag,
    );
    vaszonra_masol(&kesz, vaszon_szel, vaszon_mag)
}

fn rgba_slintbe(vaszon: RgbaImage) -> Image {
    let (szel, mag) = vaszon.dimensions();
    let puffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(vaszon.as_raw(), szel, mag);
    Image::from_rgba8(puffer)
}

/// A kirajzolt dia, vagy semmi, ha nincs kép vagy nincs hely neki.
pub(crate) fn kijelzo_kep(kep: &Image, doboz: (u32, u32)) -> Option<Image> {
    let meret = kep.size();
    if [doboz.0, doboz.1, meret.width, meret.height].contains(&0) {
        return None;
    }
    let kep = kep.to_rgb8()?;
    let forras = RgbImage::from_raw(kep.width(), kep.height(), kep.as_bytes().to_vec())?;
    Some(rgba_slintbe(vaszonra(&forras, doboz)))
}

/// A nagyított dia látható része, vagy semmi, ha nincs kép vagy érvénytelen a skála.
pub(crate) fn nagyitott_kijelzo_kep(
    kep: &Image,
    ablak_doboz: (u32, u32),
    skala: f32,
) -> Option<Image> {
    let meret = kep.size();
    if [ablak_doboz.0, ablak_doboz.1, meret.width, meret.height].contains(&0)
        || !skala.is_finite()
        || skala <= 0.0
    {
        return None;
    }
    let kep = kep.to_rgb8()?;
    let forras = RgbImage::from_raw(kep.width(), kep.height(), kep.as_bytes().to_vec())?;
    Some(rgba_slintbe(nagyitott_vaszonra(
        &forras,
        ablak_doboz,
        skala,
    )))
}

/// A felület a rajzoláskor innen kapja a dia és a kimenő dia kirajzolt képét.
pub(crate) fn bekot(felulet: &DiavetitesAllapot<'_>) {
    felulet.on_kijelzo_keszit(|kep, szel, mag, scale_factor| {
        kijelzo_kep(&kep, fizikai_doboz(szel, mag, scale_factor)).unwrap_or_default()
    });
    felulet.on_kijelzo_nagyitva(|kep, szel, mag, skala, scale_factor| {
        nagyitott_kijelzo_kep(&kep, fizikai_doboz(szel, mag, scale_factor), skala)
            .unwrap_or_default()
    });
}

/// Az aktuális dia felületnek kiadott képe. Ugyanahhoz a diához ugyanaz a képobjektum
/// megy ki újra: a Slint a képet a pufferéről ismeri fel, új puffernél a kötés
/// újraszámolná a simított képet (csillag, felirat, diaidő váltásakor is).
#[derive(Default)]
pub(crate) struct KiadottKep {
    kulcs: Option<(PathBuf, u8)>,
    kep: Image,
}

impl KiadottKep {
    /// A dia képe; csak más diánál vagy más forgatásnál készül újra.
    pub(crate) fn kep(&mut self, ut: &Path, forgatas: u8, keszit: impl FnOnce() -> Image) -> Image {
        let ugyanaz = self
            .kulcs
            .as_ref()
            .is_some_and(|(regi, lepes)| regi == ut && *lepes == forgatas);
        if !ugyanaz {
            self.kep = keszit();
            self.kulcs = Some((ut.to_path_buf(), forgatas));
        }
        self.kep.clone()
    }

    /// Új pixelek érkeztek ehhez az úthoz: a kiadott kép már nem érvényes.
    pub(crate) fn elavult(&mut self, ut: &Path) {
        if self.kulcs.as_ref().is_some_and(|(regi, _)| regi == ut) {
            self.torol();
        }
    }

    pub(crate) fn torol(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
#[path = "diavetites_kijelzo_tesztek.rs"]
mod tesztek;
