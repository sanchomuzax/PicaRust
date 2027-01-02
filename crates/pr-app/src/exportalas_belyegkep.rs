//! Az export EXIF-bélyegképe a PicasaPy `exif_belyegkep.py` és `glimmer_resize_ops.py`
//! szerint: mindkét oldal > 300 esetén 160 px-es (8-ra kerekített) előfelezett +
//! fixpontos Lanczos-3 kép, q85..q10 minőség-visszalépéssel.

use image::RgbImage;

#[path = "exportalas_jpeg420.rs"]
mod jpeg420;

#[cfg(test)]
#[path = "exportalas_belyegkep_tesztek.rs"]
mod tesztek;

/// A bélyegkép küszöbe: mindkét kimeneti oldal ennél szigorúan nagyobb.
pub(super) const KUSZOB: u32 = 300;
const HOSSZU_OLDAL: f64 = 160.499;
const EPSZILON: f64 = 1e-5;
/// A PicasaPy által használt minőséglépcső: 85 -> 70 -> 55 -> 40 -> 25 -> 10.
pub(super) const MINOSEGEK: [u8; 6] = [85, 70, 55, 40, 25, 10];

const RESIZE_EGYSEG: f64 = 16383.0;
const RESIZE_ELTOLAS: i32 = 14;
const RESIZE_KEREKITO: i32 = 255;
const RESIZE_FELSO: i32 = 0x3F_FFFF;

/// Igaz, ha a kimenet szélessége és magassága is meghaladja a 300 képpontot.
pub(super) fn kell_belyegkep(szel: u32, mag: u32) -> bool {
    szel > KUSZOB && mag > KUSZOB
}

/// A bélyegkép 8-cal osztható `(szelesseg, magassag)` mérete a PicasaPy szerint.
pub(super) fn belyegkep_meret(szelesseg: u32, magassag: u32) -> (u32, u32) {
    let s = (HOSSZU_OLDAL / f64::from(szelesseg)).min(HOSSZU_OLDAL / f64::from(magassag));
    let kerekit = |oldal: u32| -> u32 {
        let ertek = (f64::from(oldal) * s + EPSZILON) as f32;
        (ertek.round_ties_even() as i32).max(1) as u32
    };
    let nyolcra = |oldal: u32| (oldal + 7) & !7;
    (nyolcra(kerekit(szelesseg)), nyolcra(kerekit(magassag)))
}

/// A kódolt kimeneti JPEG-ből kicsinyített bélyegkép-pixelek, vagy `None`, ha nem kell.
pub(super) fn kicsinyitett_kodoltbol(kodolt: &[u8]) -> Option<RgbImage> {
    let kep = image::load_from_memory_with_format(kodolt, image::ImageFormat::Jpeg)
        .ok()?
        .into_rgb8();
    kell_belyegkep(kep.width(), kep.height()).then(|| kicsinyitett(kep))
}

/// Előfelezés (`floor((a+b+c+d)/4)`), majd fixpontos Lanczos-3 a `belyegkep_meret`-re.
pub(crate) fn kicsinyitett(mut kep: RgbImage) -> RgbImage {
    let (cel_szel, cel_mag) = belyegkep_meret(kep.width(), kep.height());
    while kep.width() >= 2 * cel_szel && kep.height() >= 2 * cel_mag {
        kep = felez(&kep);
    }
    lanczos3_meretez(&kep, cel_szel, cel_mag)
}

/// A kicsinyített bélyegkép JPEG-kódolása a megadott minőséggel (4:2:0, optimalizált Huffman).
pub(super) fn kodol_belyegkep(kep: &RgbImage, minoseg: u8) -> Option<Vec<u8>> {
    jpeg420::kodol_420(kep, minoseg)
}

fn felez(kep: &RgbImage) -> RgbImage {
    let (uj_szel, uj_mag) = (kep.width() / 2, kep.height() / 2);
    RgbImage::from_fn(uj_szel, uj_mag, |x, y| {
        let p00 = kep.get_pixel(2 * x, 2 * y).0;
        let p10 = kep.get_pixel(2 * x + 1, 2 * y).0;
        let p01 = kep.get_pixel(2 * x, 2 * y + 1).0;
        let p11 = kep.get_pixel(2 * x + 1, 2 * y + 1).0;
        let mut ki = [0u8; 3];
        for c in 0..3 {
            let osszeg =
                u16::from(p00[c]) + u16::from(p10[c]) + u16::from(p01[c]) + u16::from(p11[c]);
            ki[c] = (osszeg >> 2) as u8;
        }
        image::Rgb(ki)
    })
}

fn sinc_norm(t: f64) -> f64 {
    if t == 0.0 {
        1.0
    } else {
        let p = std::f64::consts::PI * t;
        p.sin() / p
    }
}

fn lanczos3_mag(x: f64) -> f64 {
    let tav = x.abs();
    if tav < 3.0 {
        sinc_norm(tav) * sinc_norm(tav / 3.0)
    } else {
        0.0
    }
}

struct TengelyCsapok {
    ablak: usize,
    indexek: Vec<usize>,
    sulyok: Vec<i32>,
}

fn tengely_sulyok(be_meret: u32, ki_meret: u32) -> TengelyCsapok {
    let skala = (be_meret as f32) / (ki_meret as f32);
    let nyujtas = 1.0_f64.max(f64::from(skala));
    let sugar = 3.0 * nyujtas;
    let ablak = (2.0 * sugar).ceil() as usize + 2;
    let mut indexek = Vec::with_capacity(ki_meret as usize * ablak);
    let mut sulyok = Vec::with_capacity(ki_meret as usize * ablak);

    for j in 0..ki_meret {
        let kozep = f64::from((j as f32 + 0.5_f32) * skala);
        let elso = (kozep - sugar - 0.5).floor() as isize;
        let mut nyers = vec![0.0_f64; ablak];
        let mut ervenyes = vec![false; ablak];
        let mut j_idx = vec![0usize; ablak];
        for k in 0..ablak {
            let idx = elso + k as isize;
            let tav = idx as f64 + 0.5 - kozep;
            let erv = tav.abs() < sugar && idx >= 0 && idx < be_meret as isize;
            ervenyes[k] = erv;
            if erv {
                nyers[k] = lanczos3_mag(tav / nyujtas);
            }
            j_idx[k] = idx.clamp(0, (be_meret - 1) as isize) as usize;
        }
        let osszeg: f64 = nyers.iter().sum();
        let mut j_suly = vec![0i32; ablak];
        if osszeg != 0.0 {
            for k in 0..ablak {
                j_suly[k] = (nyers[k] * RESIZE_EGYSEG / osszeg).trunc() as i32;
            }
        }
        let van = ervenyes.iter().any(|&e| e);
        let also = ervenyes.iter().position(|&e| e).unwrap_or(0);
        let felso = ervenyes.iter().rposition(|&e| e).unwrap_or(ablak - 1);
        let mut cel = kozep.trunc() as isize;
        if !van {
            cel = cel.clamp(0, (be_meret - 1) as isize);
        }
        cel -= elso;
        if van {
            cel = cel.clamp(also as isize, felso as isize);
        }
        let cel = cel.clamp(0, (ablak - 1) as isize) as usize;
        let maradek = (RESIZE_EGYSEG as i32) - j_suly.iter().sum::<i32>();
        j_suly[cel] += maradek;
        indexek.extend(j_idx);
        sulyok.extend(j_suly);
    }

    TengelyCsapok {
        ablak,
        indexek,
        sulyok,
    }
}

fn lanczos3_meretez(kep: &RgbImage, cel_szel: u32, cel_mag: u32) -> RgbImage {
    let (be_szel, be_mag) = kep.dimensions();
    if cel_szel == be_szel && cel_mag == be_mag {
        return kep.clone();
    }

    let vizszintes = if cel_szel == be_szel {
        kep.clone()
    } else {
        let csapok = tengely_sulyok(be_szel, cel_szel);
        let mut ki = RgbImage::new(cel_szel, be_mag);
        let nyers = kep.as_raw();
        let ki_nyers = ki.as_mut();
        let be_sor = be_szel as usize * 3;
        let ki_sor = cel_szel as usize * 3;
        for y in 0..be_mag as usize {
            let forras_sor = &nyers[y * be_sor..(y + 1) * be_sor];
            let cel_sor = &mut ki_nyers[y * ki_sor..(y + 1) * ki_sor];
            for x in 0..cel_szel as usize {
                let alap = x * csapok.ablak;
                let mut ossz = [RESIZE_KEREKITO; 3];
                for k in 0..csapok.ablak {
                    let suly = csapok.sulyok[alap + k];
                    if suly == 0 {
                        continue;
                    }
                    let sx = csapok.indexek[alap + k] * 3;
                    for c in 0..3 {
                        ossz[c] += i32::from(forras_sor[sx + c]) * suly;
                    }
                }
                for c in 0..3 {
                    cel_sor[x * 3 + c] = (ossz[c].clamp(0, RESIZE_FELSO) >> RESIZE_ELTOLAS) as u8;
                }
            }
        }
        ki
    };

    if cel_mag == be_mag {
        return vizszintes;
    }
    fuggoleges_menet(&vizszintes, &tengely_sulyok(be_mag, cel_mag), cel_mag)
}

/// A függőleges menet: a négyes csoportokból kimaradó utolsó `W mod 4` oszlop nem kap `+255`
/// kerekítést (PicasaPy `ytResampler`, #4004).
fn fuggoleges_menet(vizszintes: &RgbImage, csapok: &TengelyCsapok, cel_mag: u32) -> RgbImage {
    let cel_szel = vizszintes.width();
    let mut ki = RgbImage::new(cel_szel, cel_mag);
    let nyers = vizszintes.as_raw();
    let ki_nyers = ki.as_mut();
    let sor = cel_szel as usize * 3;
    let kerekito_hatar = (cel_szel as usize) & !3;
    for y in 0..cel_mag as usize {
        let alap = y * csapok.ablak;
        let cel_sor = &mut ki_nyers[y * sor..(y + 1) * sor];
        for x in 0..cel_szel as usize {
            let kezdo = if x < kerekito_hatar {
                RESIZE_KEREKITO
            } else {
                0
            };
            let mut ossz = [kezdo; 3];
            for k in 0..csapok.ablak {
                let suly = csapok.sulyok[alap + k];
                if suly == 0 {
                    continue;
                }
                let sy = csapok.indexek[alap + k] * sor + x * 3;
                for c in 0..3 {
                    ossz[c] += i32::from(nyers[sy + c]) * suly;
                }
            }
            for c in 0..3 {
                cel_sor[x * 3 + c] = (ossz[c].clamp(0, RESIZE_FELSO) >> RESIZE_ELTOLAS) as u8;
            }
        }
    }
    ki
}
