//! A színkeresés besorolásának rasztere (#444) a PicasaPy `compute_photo_color` útja
//! (`dekodolj_forrast`, `goal=128`) szerint: tartalom szerinti dekódolás, a hosszabb él
//! alapján fele, negyed vagy nyolcad méret, nyers fájlnál a beágyazott előnézet.

use std::path::Path;

use image::metadata::Orientation;
use image::{Rgb, RgbImage};

use crate::belyegkep::{dekodol_bajtokbol, dekodol_bajtokbol_tajolva};

/// A PicasaPy akkor kicsinyít, ha az eredmény hosszabb éle még legalább kétszerese a célnak.
const KERESO_CEL: u32 = 128;
/// A választható kicsinyítések, a legerősebbtől.
const OSZTOK: [u32; 3] = [8, 4, 2];
/// A bilineáris súly törtrészének felbontása (a `cv2` 8 bites fixpontja).
const EGESZ: u32 = 256;
const JPEG_KEZDET: [u8; 3] = [0xff, 0xd8, 0xff];

/// Miért nincs raszter: a kettő mást jelent a gyorsítótárnak.
#[derive(Debug)]
pub enum RaszterHiba {
    /// A fájl most nem olvasható (jogosultság, lecsatolt meghajtó): érdemes újrapróbálni.
    Olvasas(std::io::Error),
    /// A bájtok megvannak, de nem képként dekódolhatók: a fájl változásáig nincs mit tenni.
    Tartalom(String),
}

/// A nem nyers kép besorolási rasztere. Az EXIF-tájolást nem alkalmazza: a színhisztogram
/// a forgatásra érzéketlen.
pub fn kep_rasztere(ut: &Path) -> Result<RgbImage, RaszterHiba> {
    let bajtok = std::fs::read(ut).map_err(RaszterHiba::Olvasas)?;
    let kep = dekodol_bajtokbol(&bajtok).map_err(|hiba| RaszterHiba::Tartalom(hiba.to_string()))?;
    Ok(kicsinyit_celra(kep, &bajtok, KERESO_CEL))
}

/// A `reduced_color_flag` csökkentése tetszőleges `cel` hosszabb élhez.
pub(crate) fn kicsinyit_celra(kep: RgbImage, bajtok: &[u8], cel: u32) -> RgbImage {
    let hanyad = oszto(kep.width().max(kep.height()), cel);
    if hanyad == 1 {
        return kep;
    }
    if bajtok.starts_with(&JPEG_KEZDET) {
        return blokkatlag(&kep, hanyad);
    }
    let kicsi = |oldal: u32| (oldal / hanyad).max(1);
    bilinearis_kicsinyites(&kep, kicsi(kep.width()), kicsi(kep.height()))
}

/// A nyers fájl besorolási rasztere: a legnagyobb beágyazott JPEG teljes méretben. A PicasaPy
/// `compute_photo_color` útja is a beágyazott előnézetet veszi, kicsinyítés nélkül; ha az
/// hiányzik vagy 128 képpontnál kisebb, demozaikol, amire itt nincs dekóder (a kis előnézet
/// ilyenkor is számít). A PicasaPy háttérben futó visszatöltése nyers fájlt nem sorol be, a
/// PicaRust a #444 kérése szerint besorolja.
pub fn nyers_rasztere(ut: &Path) -> Result<RgbImage, RaszterHiba> {
    let bajtok = std::fs::read(ut).map_err(RaszterHiba::Olvasas)?;
    beagyazott_elonezet(&bajtok)
        .ok_or_else(|| RaszterHiba::Tartalom("nincs beágyazott előnézet".to_string()))
}

/// A tárolók formátumonként eltérnek, ezért nem a szerkezetüket olvassuk, hanem a
/// JPEG-kezdeteket keressük; a LibRaw is a legnagyobb előnézetet adja.
fn beagyazott_elonezet(bajtok: &[u8]) -> Option<RgbImage> {
    beagyazott_elonezet_tajolva(bajtok).map(|(kep, _)| kep)
}

/// A nyers fájl legnagyobb beágyazott előnézete az EXIF-tájolásával.
pub(crate) fn beagyazott_elonezet_tajolva(bajtok: &[u8]) -> Option<(RgbImage, Orientation)> {
    let mut jeloltek: Vec<(u32, usize)> = bajtok
        .windows(JPEG_KEZDET.len())
        .enumerate()
        .filter(|(_, ablak)| *ablak == JPEG_KEZDET)
        .filter_map(|(hely, _)| Some((keppontok(bajtok.get(hely..)?)?, hely)))
        .collect();
    jeloltek.sort_unstable();
    jeloltek
        .into_iter()
        .rev()
        .find_map(|(_, hely)| dekodol_bajtokbol_tajolva(bajtok.get(hely..)?).ok())
}

/// A JPEG képpontszáma a fejlécéből; `None`, ha a fejléc nem értelmezhető.
fn keppontok(jpeg: &[u8]) -> Option<u32> {
    let mut dekoder = jpeg_decoder::Decoder::new(jpeg);
    dekoder.read_info().ok()?;
    let info = dekoder.info()?;
    Some(u32::from(info.width) * u32::from(info.height))
}

/// A `reduced_color_flag` szabálya: a legerősebb kicsinyítés, amely után a hosszabb él még
/// elég nagy.
pub(crate) fn oszto(hosszabb_el: u32, cel: u32) -> u32 {
    OSZTOK
        .into_iter()
        .find(|oszto| hosszabb_el / oszto >= 2 * cel)
        .unwrap_or(1)
}

/// A `cv2` a JPEG-et a libjpeg kicsinyített IDCT-jével dekódolja: ez a teljes dekódolás
/// blokkonkénti átlaga, felfelé kerekített mérettel. A `jpeg-decoder` léptékezése fele és
/// negyed méretnél eltér ettől (csíkos mintán más színt ad).
fn blokkatlag(kep: &RgbImage, hanyad: u32) -> RgbImage {
    let (szel, mag) = kep.dimensions();
    RgbImage::from_fn(szel.div_ceil(hanyad), mag.div_ceil(hanyad), |x, y| {
        let oszlopok = x * hanyad..((x + 1) * hanyad).min(szel);
        let mut osszeg = [0_u32; 3];
        let mut darab = 0_u32;
        for sy in y * hanyad..((y + 1) * hanyad).min(mag) {
            for sx in oszlopok.clone() {
                let keppont = kep.get_pixel(sx, sy).0;
                osszeg = std::array::from_fn(|c| osszeg[c] + u32::from(keppont[c]));
                darab += 1;
            }
        }
        Rgb(osszeg.map(|ertek| ((ertek + darab / 2) / darab.max(1)) as u8))
    })
}

/// Egy célképpont forrásai egy tengelyen: a két szomszéd és a második súlya (`/ EGESZ`).
fn tengely(forras: u32, cel: u32) -> Vec<(u32, u32, u32)> {
    let leptek = f64::from(forras) / f64::from(cel);
    let utolso = forras.saturating_sub(1);
    (0..cel)
        .map(|i| {
            let hely = ((f64::from(i) + 0.5) * leptek - 0.5).max(0.0);
            let elso = (hely.floor() as u32).min(utolso);
            let suly = ((hely - hely.floor()) * f64::from(EGESZ)).round_ties_even() as u32;
            (elso, (elso + 1).min(utolso), suly)
        })
        .collect()
}

/// A `cv2.resize(..., INTER_LINEAR_EXACT)` mása: így kicsinyíti a `cv2` a nem JPEG képeket.
pub(crate) fn bilinearis_kicsinyites(kep: &RgbImage, szel: u32, mag: u32) -> RgbImage {
    let oszlopok = tengely(kep.width(), szel);
    let sorok = tengely(kep.height(), mag);
    let kever = |a: u32, b: u32, suly: u32| a * (EGESZ - suly) + b * suly;
    let mut ki = RgbImage::new(szel, mag);
    for (y, &(y0, y1, fuggoleges)) in (0..mag).zip(&sorok) {
        for (x, &(x0, x1, vizszintes)) in (0..szel).zip(&oszlopok) {
            let sarkok =
                [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(sx, sy)| kep.get_pixel(sx, sy).0);
            let csatorna = |c: usize| {
                let [bf, jf, ba, ja] = sarkok.map(|sarok| u32::from(sarok[c]));
                let ertek = kever(
                    kever(bf, jf, vizszintes),
                    kever(ba, ja, vizszintes),
                    fuggoleges,
                );
                ((ertek + EGESZ * EGESZ / 2) / (EGESZ * EGESZ)) as u8
            };
            ki.put_pixel(x, y, Rgb([csatorna(0), csatorna(1), csatorna(2)]));
        }
    }
    ki
}

#[cfg(test)]
#[path = "keresoraszter_tesztek.rs"]
mod tesztek;
