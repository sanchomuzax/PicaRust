//! A mentett felirat, a tükrözés és a negyedfordulat beégetése: az exportálás és a
//! másolat mentése közös lépései (#814, #886).

use std::path::Path;

use image::{imageops, RgbImage};
use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegBlokk, SzovegErtek};
use pr_render::szoveg_egy_reteg::felirat_egy_reteggel_betukkel;
use pr_render::vagas::{
    alkalmaz_vagassal_folyamban_jelzessel, tenyleges_lepesek, tenyleges_lepesek_kihagyva,
};

/// A szerkesztő előnézetének hosszabb éle (a PicasaPy `_MAX_PREVIEW_EDGE`-e): a felirat körvonala
/// ezen a vásznon legfeljebb 8 képpont, ezért a nagyobb képen arányosan vastagabb.
const SZERKESZTO_ELONEZET_EL: u32 = 2560;

/// A `text=` blokkjai, ha a felirat nincs kikapcsolva (`textactive=0`); az üres tartalmúak nem.
pub(crate) fn bekapcsolt_feliratok(
    text: Option<&str>,
    textactive: Option<&str>,
) -> Vec<SzovegBlokk> {
    match text.map(SzovegErtek::ertelmez) {
        Some(SzovegErtek::Blokkok(blokkok)) if aktiv_ertelmezese(textactive) => blokkok
            .into_iter()
            .filter(|b| !b.tartalom.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// A kép dekódolása EXIF-tájolással, majd a `filters=` lánc és a `crop=` kulcs alkalmazása,
/// utána a mentett felirat, végül a tükrözés és a negyedfordulat beégetése az exportálás és a
/// néző sorrendjében (#886). Visszaadja a kész képet és azt, hogy történt-e tényleges vágás.
pub(crate) fn renderel_szerkesztessel(
    forras: &Path,
    lanc: &str,
    crop: Option<&str>,
    feliratok: &[SzovegBlokk],
    tukrozes: u8,
    forgatas: u32,
    szemcsek: &mut usize,
) -> Result<(RgbImage, bool), String> {
    let lepesek = tenyleges_lepesek(lanc, crop);
    renderel_lepesekkel(forras, &lepesek, feliratok, tukrozes, forgatas, szemcsek)
}

/// Mint a [`renderel_szerkesztessel`], de az ismeretlen vagy hibás lánc-elemek átugrásával
/// (PicasaPy `save_render` a Mentéshez, #872).
pub(crate) fn renderel_szerkesztessel_kihagyva(
    forras: &Path,
    lanc: &str,
    crop: Option<&str>,
    feliratok: &[SzovegBlokk],
    tukrozes: u8,
    forgatas: u32,
    szemcsek: &mut usize,
) -> Result<(RgbImage, bool), String> {
    let lepesek = tenyleges_lepesek_kihagyva(lanc, crop);
    renderel_lepesekkel(forras, &lepesek, feliratok, tukrozes, forgatas, szemcsek)
}

fn renderel_lepesekkel(
    forras: &Path,
    lepesek: &[pr_render::lanc::Lepes],
    feliratok: &[SzovegBlokk],
    tukrozes: u8,
    forgatas: u32,
    szemcsek: &mut usize,
) -> Result<(RgbImage, bool), String> {
    let kep = pr_thumbs::belyegkep::dekodol_tajolva(forras, u16::MAX)?;
    // a körvonal léptéke a forrásé, nem a vágotté: a szerkesztő is a forrást kicsinyíti
    let hosszabb_el = kep.width().max(kep.height());
    let (kep, vagott) = alkalmaz_vagassal_folyamban_jelzessel(lepesek, &kep, 1.0, szemcsek);
    let kep = felirat_raegetese(kep, feliratok, hosszabb_el);
    Ok((tukroz_es_forgat(kep, tukrozes, forgatas), vagott))
}

/// A bekapcsolt feliratok ráégetése a `hosszabb_el` alapú körvonal-léptékkel (#814).
pub(super) fn felirat_raegetese(
    kep: RgbImage,
    feliratok: &[SzovegBlokk],
    hosszabb_el: u32,
) -> RgbImage {
    if feliratok.is_empty() {
        return kep;
    }
    let leptek = (hosszabb_el as f32 / SZERKESZTO_ELONEZET_EL as f32).max(1.0);
    let feloldo = crate::szoveg_betuk::mentett_betu_betoltve;
    felirat_egy_reteggel_betukkel(&kep, feliratok, leptek, &feloldo)
}

/// A tükrözés (vízszintes, majd függőleges) és a negyedfordulat beégetése a Picasa és a
/// PicasaPy exportjának mért sorrendjében.
pub(crate) fn tukroz_es_forgat(mut kep: RgbImage, tukrozes: u8, forgatas: u32) -> RgbImage {
    if tukrozes & 1 != 0 {
        imageops::flip_horizontal_in_place(&mut kep);
    }
    if tukrozes & 2 != 0 {
        imageops::flip_vertical_in_place(&mut kep);
    }
    match forgatas % 4 {
        1 => imageops::rotate90(&kep),
        2 => imageops::rotate180(&kep),
        3 => imageops::rotate270(&kep),
        _ => kep,
    }
}
