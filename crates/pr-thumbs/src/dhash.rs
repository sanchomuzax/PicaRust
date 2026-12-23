//! Perceptuális hash (dHash) számítás a PicasaPy `dedup/phash.py` szerint.

use std::path::Path;

use image::metadata::Orientation;
use image::{Rgb, RgbImage};

use crate::belyegkep::{dekodol_bajtokbol_tajolva, forgat};
use crate::keresoraszter::{
    beagyazott_elonezet_tajolva, bilinearis_kicsinyites, kicsinyit_celra, oszto,
};

/// A `dedup/phash.py` konstansa: 8x8 = 64 bites hash (`9x8` rácsból).
const HASH_MERET: u32 = 8;
/// A `dedup/phash.py` redukált dekódolási célja (`_DECODE_GOAL`).
const DEKODOLASI_CEL: u32 = 32;
/// Ettől a hosszabb oldalt elérve a JPEG már csökkentve dekódolódik: a teljes
/// felbontás képpontjai ekkor sok helyet foglalnak, a 9x8-as rácshoz feleslegesen.
/// Kisebb képen a teljes dekódolás utáni blokkátlag adja a PicasaPy mért értékét
/// pontosan, a meglévő `jpeg-decoder` léptékezése attól mért 1-2 bittel eltér (#681).
const NAGY_JPEG_OLDAL: u32 = 4000;

/// A kép 64 bites dHash ujjlenyomata; `None`, ha a fájl nem olvasható vagy nem dekódolható.
pub fn compute_dhash(ut: &Path) -> Option<u64> {
    let bajtok = std::fs::read(ut).ok()?;
    if bajtok.is_empty() {
        return None;
    }
    let kep = if let Some((kep, tajolas)) = jpeg_csokkentve(&bajtok, NAGY_JPEG_OLDAL) {
        // a csökkentett dekódolás már a célméret közelébe hozta a képet, ahogy a
        // PicasaPy `reduced_color_flag` útja: további kicsinyítés nem kell
        forgat(kep, tajolas)
    } else {
        match dekodol_bajtokbol_tajolva(&bajtok) {
            Ok((kep, tajolas)) => {
                let kicsinyitett = kicsinyit_celra(kep, &bajtok, DEKODOLASI_CEL);
                forgat(kicsinyitett, tajolas)
            }
            Err(_) if nyers_fajl(ut) => {
                let (kep, tajolas) = beagyazott_elonezet_tajolva(&bajtok)?;
                forgat(kep, tajolas)
            }
            Err(_) => return None,
        }
    };
    let szurke = szurkearnyalatos(&kep);
    let racs = area_kicsinyites(
        &szurke,
        kep.width(),
        kep.height(),
        HASH_MERET + 1,
        HASH_MERET,
    );

    let mut hash = 0_u64;
    let szel = usize::try_from(HASH_MERET + 1).ok()?;
    for y in 0..usize::try_from(HASH_MERET).ok()? {
        let sor = &racs[y * szel..(y + 1) * szel];
        for x in 0..usize::try_from(HASH_MERET).ok()? {
            hash = (hash << 1) | u64::from(sor[x + 1] > sor[x]);
        }
    }
    Some(hash)
}

/// Nagy JPEG csökkentett dekódolása a meglévő `jpeg-decoder` léptékezése útján, ahogy a
/// PicasaPy a `reduced_color_flag` osztójával (fele, negyed, nyolcad) olvassa be: a
/// 9x8-as rácshoz nem kell a teljes felbontás. `None`, ha nem JPEG, ha a hosszabb oldal
/// a küszöb alatt van, ha az osztó 1, vagy ha nem sima RGB a kép: azt a teljes
/// dekódolás adja.
fn jpeg_csokkentve(bajtok: &[u8], legkisebb_oldal: u32) -> Option<(RgbImage, Orientation)> {
    if !bajtok.starts_with(&[0xff, 0xd8, 0xff]) {
        return None;
    }
    let mut dekoder = jpeg_decoder::Decoder::new(bajtok);
    dekoder.read_info().ok()?;
    let info = dekoder.info()?;
    let hosszabb = u32::from(info.width).max(u32::from(info.height));
    if hosszabb < legkisebb_oldal {
        return None;
    }
    let osztas = oszto(hosszabb, DEKODOLASI_CEL);
    if osztas == 1 {
        return None;
    }
    let kert = |oldal: u16| {
        u16::try_from(u32::from(oldal).div_ceil(osztas))
            .unwrap_or(u16::MAX)
            .max(1)
    };
    let (szel, mag) = dekoder.scale(kert(info.width), kert(info.height)).ok()?;
    let adat = dekoder.decode().ok()?;
    if adat.len() != usize::from(szel) * usize::from(mag) * 3 {
        return None;
    }
    let tajolas = dekoder
        .exif_data()
        .and_then(Orientation::from_exif_chunk)
        .unwrap_or(Orientation::NoTransforms);
    let kep = RgbImage::from_raw(u32::from(szel), u32::from(mag), adat)?;
    Some((kep, tajolas))
}

/// A PicasaPy csak RAW fájlnál veszi elő a tárolóba ágyazott JPEG-et.
fn nyers_fajl(ut: &Path) -> bool {
    const NYERS: [&str; 18] = [
        "3fr", "arw", "cr2", "crw", "dcr", "dng", "kdc", "mrw", "nef", "nrw", "orf", "pef", "raf",
        "raw", "rw2", "sr2", "srf", "x3f",
    ];
    ut.extension()
        .and_then(|kiterjesztes| kiterjesztes.to_str())
        .is_some_and(|kiterjesztes| {
            NYERS
                .iter()
                .any(|nyers| kiterjesztes.eq_ignore_ascii_case(nyers))
        })
}

/// Két 64 bites dHash közötti Hamming-távolság (eltérő bitek száma).
pub fn hamming_distance(bal: u64, jobb: u64) -> u32 {
    (bal ^ jobb).count_ones()
}

/// A `cv2.cvtColor(BGR2GRAY)` BT.601 kerekítése fixpontban.
fn szurkearnyalatos(kep: &RgbImage) -> Vec<u8> {
    kep.pixels()
        .map(|&Rgb([r, g, b])| {
            let y = (u32::from(r) * 4899 + u32::from(g) * 9617 + u32::from(b) * 1868 + 8192) >> 14;
            y.min(255) as u8
        })
        .collect()
}

/// A `cv2.resize(..., interpolation=cv2.INTER_AREA)` leképezése: nagyításnál/kis forrásnál a
/// bilineáris átméretezésre esik vissza, kicsinyítésnél területi átlagot számol.
fn area_kicsinyites(forras: &[u8], f_szel: u32, f_mag: u32, c_szel: u32, c_mag: u32) -> Vec<u8> {
    if f_szel < c_szel || f_mag < c_mag {
        let rgb = RgbImage::from_fn(f_szel, f_mag, |x, y| {
            let ertek = forras[y as usize * f_szel as usize + x as usize];
            Rgb([ertek, ertek, ertek])
        });
        return bilinearis_kicsinyites(&rgb, c_szel, c_mag)
            .pixels()
            .map(|p| p.0[0])
            .collect();
    }

    let x_sulyok = tengely_area_sulyok(f_szel, c_szel);
    let y_sulyok = tengely_area_sulyok(f_mag, c_mag);
    let mut ki = Vec::with_capacity(c_szel as usize * c_mag as usize);
    for ry in &y_sulyok {
        for rx in &x_sulyok {
            let mut osszeg = 0.0_f64;
            for &(sy, wy) in ry {
                let sor = &forras[sy as usize * f_szel as usize..];
                for &(sx, wx) in rx {
                    osszeg += f64::from(sor[sx as usize]) * wx * wy;
                }
            }
            ki.push(osszeg.round_ties_even().clamp(0.0, 255.0) as u8);
        }
    }
    ki
}

/// Az `INTER_AREA` tengelyenkénti forrássúlyai: minden célpixel az `[fs1, fs2]` szakasz átlaga.
fn tengely_area_sulyok(forras: u32, cel: u32) -> Vec<Vec<(u32, f64)>> {
    let leptek = f64::from(forras) / f64::from(cel);
    let norm = 1.0 / leptek;
    (0..cel)
        .map(|d| {
            let fs1 = f64::from(d) * leptek;
            let fs2 = fs1 + leptek;
            let start = fs1.floor() as u32;
            let end = (fs2.ceil() as u32).min(forras);
            let mut elemek = Vec::new();
            for s in start..end {
                let bal = fs1.max(f64::from(s));
                let jobb = fs2.min(f64::from(s + 1));
                let atfedes = (jobb - bal).max(0.0);
                if atfedes > 1e-9 {
                    elemek.push((s, atfedes * norm));
                }
            }
            elemek
        })
        .collect()
}

#[cfg(test)]
#[path = "dhash_tesztek.rs"]
mod tesztek;
