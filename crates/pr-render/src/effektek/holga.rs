/// A PicasaPy `Holga` effekt.
pub const NEV: &str = "holga";
pub const LANC_NEV: &str = "Holga";
const ALAP_BLUR: f64 = 70.0;
const ALAP_GRAIN: f64 = 30.0;
const ALAP_FADE: f64 = 0.0;
const AUTOFIX_MINTA_HATAR: u64 = 1000;
const MINOSEG: usize = 3;
const MT_MERET: usize = 624;
const MT_SZORZO: u32 = 1_664_525;
const MT_MASZK: u32 = 0x9908_b0df;
const GLOW_EROSSEG: f64 = 1.4;
const TINT_SULYOK: [i64; 3] = [1080, 853, 115];
const KONTRASZT_25_EGYUTTHATO: i64 = 2744;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let blur = csuszka(parameterek, 0, ALAP_BLUR)?;
    let grain = csuszka(parameterek, 1, ALAP_GRAIN)?;
    let fade = csuszka(parameterek, 2, ALAP_FADE)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }
    let outer_radius = f64::from(kep.width().max(kep.height())) * 0.5;
    let inner_radius = outer_radius * 0.9;
    let kulso_sugar = outer_radius * (2.0 - blur / 100.0);
    if kulso_sugar > inner_radius && kulso_sugar as f32 > f32::MAX * 0.5 {
        return Err(crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: parameterek.first().cloned().unwrap_or_default(),
        });
    }
    let circle = kor_maszk(
        kep.width(),
        kep.height(),
        inner_radius,
        kulso_sugar,
    );
    let fixed = autofix(kep);
    let glow = belso_ragyogas_fekete(
        &fixed,
        outer_radius * 0.5,
        outer_radius * 0.4,
        GLOW_EROSSEG,
    );
    let blurred = nativ_elmosas(&glow, 18.0, 20.0);
    let masked = maszkolt_vegyites(&glow, &blurred, &circle);
    let tinted = bw_tint(&masked);
    let contrasted = kontraszt_25(&tinted);
    let low = (255.0 - kerekites_bankparosra(grain / 200.0 * 255.0)).max(0.0);
    if !low.is_finite() || low > 256.0 {
        return Err(crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: parameterek.get(1).cloned().unwrap_or_default(),
        });
    }
    let low = low as u16;
    let noised = zaj_keveres(&contrasted, low);
    Ok(fade_keveres(kep, &noised, fade))
}
fn csuszka(parameterek: &[String], index: usize, alap: f64) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: nyers.clone(),
        })?;
    Ok(if ertek.is_finite() {
        ertek
    } else {
        alap
    })
}
fn kerekites_bankparosra(ertek: f64) -> f64 {
    let also = ertek.floor();
    let tort = ertek - also;
    if tort > 0.5 || (tort == 0.5 && (also as i64).rem_euclid(2) != 0) {
        also + 1.0
    } else {
        also
    }
}
fn kerekites_bankparosra_f32(ertek: f32) -> f32 { kerekites_bankparosra(f64::from(ertek)) as f32 }
fn autofix(kep: &image::RgbImage) -> image::RgbImage {
    let szelesseg = kep.width();
    let magassag = kep.height();
    let pixelek = u64::from(szelesseg) * u64::from(magassag);
    let (minta_szelesseg, minta_magassag) = if pixelek <= AUTOFIX_MINTA_HATAR {
        (szelesseg, magassag)
    } else {
        let arany = (AUTOFIX_MINTA_HATAR as f64 / pixelek as f64) as f32;
        let skala = f64::from(arany.sqrt());
        (
            ((f64::from(szelesseg) * skala + 0.5) as u32).max(1),
            ((f64::from(magassag) * skala + 0.5) as u32).max(1),
        )
    };
    let mut minimum = [u8::MAX; 3];
    let mut maximum = [u8::MIN; 3];
    if pixelek <= AUTOFIX_MINTA_HATAR {
        for pixel in kep.pixels() {
            for channel in 0..3 {
                minimum[channel] = minimum[channel].min(pixel[channel]);
                maximum[channel] = maximum[channel].max(pixel[channel]);
            }
        }
    } else {
        let oszlopok = minta_oszlopok(szelesseg, minta_szelesseg);
        let sorok = minta_sorok(magassag, minta_magassag);
        for y in sorok {
            for x in &oszlopok {
                let pixel = if *x < szelesseg && y < magassag {
                    kep.get_pixel(*x, y).0
                } else {
                    [0; 3]
                };
                for channel in 0..3 {
                    minimum[channel] = minimum[channel].min(pixel[channel]);
                    maximum[channel] = maximum[channel].max(pixel[channel]);
                }
            }
        }
    }
    image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
        let pixel = kep.get_pixel(x, y);
        image::Rgb(std::array::from_fn(|channel| {
            if minimum[channel] == maximum[channel] {
                u8::MAX
            } else {
                let also = f64::from(minimum[channel]);
                let tartomany = f64::from(maximum[channel] - minimum[channel]);
                (((f64::from(pixel[channel]) - also) / tartomany) * 255.0 + 0.5)
                    .floor()
                    .clamp(0.0, 255.0) as u8
            }
        }))
    })
}
fn minta_oszlopok(szelesseg: u32, darab: u32) -> Vec<u32> {
    let lepes = (f64::from(szelesseg) / f64::from(darab)) as f32;
    let fix_lepes = (f64::from(lepes) * 65_536.0).floor() as u64;
    let kezdo = ((0.5 * f64::from(lepes)) as f32 * 65_536.0_f32).floor() as u64;
    (0..darab)
        .map(|index| ((kezdo + u64::from(index) * fix_lepes) >> 16) as u32)
        .collect()
}
fn minta_sorok(magassag: u32, darab: u32) -> Vec<u32> {
    let lepes = f64::from((f64::from(magassag) / f64::from(darab)) as f32);
    (0..darab)
        .map(|index| {
            let koord = ((f64::from(index) + 0.5) * lepes) as f32;
            ((f64::from(koord) * 65_536.0).floor() as u64 >> 16) as u32
        })
        .collect()
}
fn kor_maszk(szelesseg: u32, magassag: u32, belso: f64, kulso: f64) -> Vec<u8> {
    if kulso <= belso {
        let cx = szelesseg as f32 * 0.5;
        let cy = magassag as f32 * 0.5;
        let inner_radius = belso as f32;
        let mut mask = vec![0_u8; szelesseg as usize * magassag as usize];
        for y in 0..magassag {
            let dy = y as f32 + 0.5 - cy;
            for x in 0..szelesseg {
                let dx = x as f32 + 0.5 - cx;
                mask[y as usize * szelesseg as usize + x as usize] =
                    if dx.hypot(dy) >= inner_radius { 255 } else { 0 };
            }
        }
        return mask;
    }
    let sugar = belso.max(kulso);
    let p1 = (255.0 * belso / sugar).trunc() as usize;
    let mut tabla = [0_u8; 257];
    for (index, cella) in tabla.iter_mut().enumerate().take(255).skip(p1) {
        let arany = ((index - p1) as f32 / (255 - p1) as f32) as f64;
        *cella = (255.0 * arany).trunc() as u8;
    }
    tabla[255] = 255;
    tabla[256] = 255;
    let radius = (belso as f32).max(kulso as f32);
    let height_f = 2.0_f32 * radius;
    let width_f = height_f;
    let box_width = kerekites_bankparosra_f32(width_f);
    let box_height = kerekites_bankparosra_f32(height_f);
    if box_width < 1.0 || box_height < 1.0 {
        return vec![0; szelesseg as usize * magassag as usize];
    }
    let cx = (f64::from(szelesseg) * 0.5) as f32;
    let cy = (f64::from(magassag) * 0.5) as f32;
    let left = kerekites_bankparosra_f32(cx - width_f * 0.5);
    let top = kerekites_bankparosra_f32(cy - height_f * 0.5);
    let box_cx = left + box_width * 0.5;
    let box_cy = top + box_height * 0.5;
    let scale = (1_638.4_f32 / box_width) * 79.6875_f32;
    let mut mask = vec![0_u8; (szelesseg as usize) * (magassag as usize)];
    for y in 0..magassag {
        let v = (y as f32 - box_cy) * scale;
        for x in 0..szelesseg {
            let u = (x as f32 - box_cx) * scale;
            let distance = (v * v + u * u).sqrt();
            let position = kerekites_bankparosra_f32(distance).min(65_280.0) as usize;
            let bin = position >> 8;
            let fraction = position & 0xff;
            mask[y as usize * szelesseg as usize + x as usize] = ((usize::from(tabla[bin + 1])
                * fraction
                + usize::from(tabla[bin]) * (256 - fraction))
                >> 8) as u8;
        }
    }
    mask
}
fn perem_sugar(blur: f64) -> usize {
    (((blur - 1.0) * 0.5).ceil() * MINOSEG as f64 + 1.0).clamp(0.0, 255.0) as usize
}
#[derive(Clone, Copy)]
struct DobozEgyutthatok {
    k: u32,
    tavolsag: i32,
    szelso_suly: u32,
    oszto: u32,
}
fn doboz_egyutthatok(sugar: f64) -> DobozEgyutthatok {
    let sugar = sugar as f32;
    let mut n = sugar.trunc() as u32;
    let mut k = 6_u32;
    if n > 1 {
        while k != 0 {
            k -= 1;
            n >>= 1;
            if n <= 1 {
                break;
            }
        }
    }
    if k != 0 {
        let v = ((f64::from(sugar) - 1.0) * f64::from(1_u32 << (k - 1))).trunc() as u32;
        let maszk = (1_u32 << k) - 1;
        return DobozEgyutthatok {
            k,
            tavolsag: (((v & !maszk) >> k) + 1) as i32,
            szelso_suly: v & maszk,
            oszto: (1_u32 << k) + 2 * v,
        };
    }
    let kerekitett = f64::from((f64::from(sugar) - 1.0) as f32).ceil();
    let tavolsag = 1 - (kerekitett * -0.5).trunc() as i32;
    DobozEgyutthatok {
        k,
        tavolsag,
        szelso_suly: 0,
        oszto: (2 * tavolsag - 1) as u32,
    }
}
fn ragyogas_maszk(szelesseg: usize, magassag: usize, xblur: f64, yblur: f64) -> Vec<u8> {
    let xblur = xblur.clamp(0.0, 253.0);
    let yblur = yblur.clamp(0.0, 253.0);
    let rx = perem_sugar(xblur);
    let ry = perem_sugar(yblur);
    let parna_szelesseg = szelesseg + rx * 2;
    let parna_magassag = magassag + ry * 2;
    let mut mask = vec![255_u8; parna_szelesseg * parna_magassag];
    for y in 0..magassag {
        for x in 0..szelesseg {
            mask[(y + ry) * parna_szelesseg + x + rx] = 0;
        }
    }
    if xblur > 1.0 {
        for _ in 0..MINOSEG {
            mask = doboz_menet_maszk(&mask, parna_szelesseg, parna_magassag, xblur, true);
        }
    }
    if yblur > 1.0 {
        for _ in 0..MINOSEG {
            mask = doboz_menet_maszk(&mask, parna_szelesseg, parna_magassag, yblur, false);
        }
    }
    let mut eredmeny = vec![0_u8; szelesseg * magassag];
    for y in 0..magassag {
        for x in 0..szelesseg {
            eredmeny[y * szelesseg + x] = mask[(y + ry) * parna_szelesseg + x + rx];
        }
    }
    eredmeny
}
fn doboz_menet_maszk(
    bemenet: &[u8],
    szelesseg: usize,
    magassag: usize,
    blur: f64,
    vizszintes: bool,
) -> Vec<u8> {
    let tengelymeret = if vizszintes { szelesseg } else { magassag };
    let egyutthatok = doboz_egyutthatok(blur.min(tengelymeret as f64 * 0.5));
    let belso_suly = 1_u32 << egyutthatok.k;
    let tavolsag = i64::from(egyutthatok.tavolsag);
    let teljes = 255_u32 * egyutthatok.oszto;
    let mut kimenet = vec![255_u8; bemenet.len()];
    for y in 0..magassag {
        for x in 0..szelesseg {
            let mut osszeg = 0_u32;
            for offset in -tavolsag..=tavolsag {
                let pozicio = (if vizszintes { x as i64 } else { y as i64 }) + offset;
                if pozicio < 0 || pozicio >= tengelymeret as i64 {
                    continue;
                }
                let minta_index = if vizszintes {
                    y * szelesseg + pozicio as usize
                } else {
                    pozicio as usize * szelesseg + x
                };
                let tavolsag = offset.unsigned_abs() as usize;
                let suly = if tavolsag == egyutthatok.tavolsag as usize {
                    egyutthatok.szelso_suly
                } else {
                    belso_suly
                };
                osszeg += suly * u32::from(255 - bemenet[minta_index]);
            }
            kimenet[y * szelesseg + x] = ((teljes - osszeg) / egyutthatok.oszto) as u8;
        }
    }
    kimenet
}
fn ragyogas_suly(maszk: &[u8], erosseg: f64) -> Vec<u8> {
    let erosseg = f64::from(erosseg as f32).clamp(0.0, 255.0);
    let szorzo = (erosseg * 256.0).trunc() as u32;
    maszk
        .iter()
        .map(|ertek| ((u32::from(*ertek) * szorzo) >> 8).min(255) as u8)
        .collect()
}
fn blur_atvalto(blur: f64, meret: u32) -> f32 {
    let blur = if blur <= 0.0 { 1e-5 } else { blur };
    let vagott = blur.min(255.0);
    let arany = vagott / blur;
    let x = (100.0 + f64::from(meret) - f64::from(meret) * arany) / vagott;
    (if x > 3.0 { arany } else { arany * x / 3.0 }) as f32
}
fn belso_ragyogas_fekete(
    kep: &image::RgbImage,
    xblur: f64,
    yblur: f64,
    erosseg: f64,
) -> image::RgbImage {
    let width = kep.width() as usize;
    let height = kep.height() as usize;
    let fx = blur_atvalto(xblur, kep.width());
    let fy = blur_atvalto(yblur, kep.height());
    let teljes_felbontasu = fx == 1.0 && fy == 1.0;
    let (mask_width, mask_height, mask_xblur, mask_yblur, kimeneti_szelesseg, kimeneti_magassag) =
        if teljes_felbontasu {
            (width, height, xblur, yblur, width, height)
        } else {
            let kis_w = ((fx * kep.width() as f32) as usize).max(1);
            let kis_h = ((fy * kep.height() as f32) as usize).max(1);
            (
                kis_w,
                kis_h,
                f64::from(fx * xblur as f32),
                f64::from(fy * yblur as f32),
                width,
                height,
            )
        };
    let maszk = ragyogas_maszk(mask_width, mask_height, mask_xblur, mask_yblur);
    let kis_suly = ragyogas_suly(&maszk, erosseg);
    let suly = if teljes_felbontasu {
        kis_suly
    } else {
        meretez_suly(&kis_suly, mask_width, mask_height, kimeneti_szelesseg, kimeneti_magassag)
    };
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let index = y as usize * width + x as usize;
        let weight = u32::from(suly[index]);
        let forras = kep.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|channel| {
            if teljes_felbontasu {
                (((256 - weight) * u32::from(forras[channel])) >> 8) as u8
            } else {
                ((u32::from(forras[channel]) * (255 - weight)) / 255) as u8
            }
        }))
    })
}
const RESIZE_EGYSEG: i64 = 16_383;
const RESIZE_KEREKITES: i64 = 255;
const RESIZE_ELTOLAS: u32 = 14;
const RESIZE_MAX: i64 = 0x3f_ffff;
fn meretez_suly(
    bemenet: &[u8],
    be_szelesseg: usize,
    be_magassag: usize,
    ki_szelesseg: usize,
    ki_magassag: usize,
) -> Vec<u8> {
    let doboz = ki_szelesseg <= be_szelesseg;
    let vizszintes = if doboz && ki_szelesseg == be_szelesseg {
        bemenet.to_vec()
    } else {
        let taps = tengely_sulyok(be_szelesseg, ki_szelesseg, doboz);
        let mut kimenet = vec![0_u8; ki_szelesseg * be_magassag];
        for y in 0..be_magassag {
            for (x, sor_taps) in taps.iter().enumerate() {
                let mut osszeg = RESIZE_KEREKITES;
                for (index, suly) in sor_taps {
                    osszeg += i64::from(bemenet[y * be_szelesseg + index]) * i64::from(*suly);
                }
                kimenet[y * ki_szelesseg + x] =
                    (osszeg.clamp(0, RESIZE_MAX) >> RESIZE_ELTOLAS) as u8;
            }
        }
        kimenet
    };
    if doboz && ki_magassag == be_magassag {
        return vizszintes;
    }
    let taps = tengely_sulyok(be_magassag, ki_magassag, doboz);
    let kerekites_hatar = ki_szelesseg & !3;
    let mut kimenet = vec![0_u8; ki_szelesseg * ki_magassag];
    for (y, sor_taps) in taps.iter().enumerate() {
        for x in 0..ki_szelesseg {
            let mut osszeg = if x < kerekites_hatar {
                RESIZE_KEREKITES
            } else {
                0
            };
            for (index, suly) in sor_taps {
                osszeg += i64::from(vizszintes[index * ki_szelesseg + x]) * i64::from(*suly);
            }
            kimenet[y * ki_szelesseg + x] =
                (osszeg.clamp(0, RESIZE_MAX) >> RESIZE_ELTOLAS) as u8;
        }
    }
    kimenet
}
fn tengely_sulyok(
    be_meret: usize,
    ki_meret: usize,
    doboz: bool,
) -> Vec<Vec<(usize, i32)>> {
    let cel_forras = ki_meret as f32 / be_meret as f32;
    let forras_cel = be_meret as f32 / ki_meret as f32;
    let skala = if doboz { 1.0_f32 / cel_forras } else { forras_cel };
    let nyujtas = f64::from(skala.max(1.0));
    let sugar = if doboz {
        f64::from(0.5_f32 / cel_forras)
    } else {
        2.0 * nyujtas
    };
    let ablak = (2.0 * sugar).ceil() as usize + 2;
    let mut eredmeny = Vec::with_capacity(ki_meret);
    for cel in 0..ki_meret {
        let kozep_f32 = (cel as f32 + 0.5_f32) * skala;
        let kozep = f64::from(kozep_f32);
        let elso = (kozep - sugar - 0.5).floor() as i64;
        let mut nyers = Vec::with_capacity(ablak);
        let mut ervenyes = Vec::with_capacity(ablak);
        for offset in 0..ablak {
            let index = elso + offset as i64;
            let ervenyes_index = index >= 0 && index < be_meret as i64;
            let suly = if doboz {
                let tapkozep = index as f32 + 0.5_f32;
                let tavolsag = (tapkozep - kozep_f32) * cel_forras;
                if ervenyes_index && tavolsag.abs() < 0.5_f32 {
                    1.0
                } else {
                    0.0
                }
            } else {
                let tavolsag = index as f64 + 0.5 - kozep;
                if ervenyes_index && tavolsag.abs() < sugar {
                    mitchell_netravali(tavolsag / nyujtas)
                } else {
                    0.0
                }
            };
            let ervenyes_tap = ervenyes_index
                && if doboz {
                    let tapkozep = index as f32 + 0.5_f32;
                    ((tapkozep - kozep_f32) * cel_forras).abs() < 0.5_f32
                } else {
                    (index as f64 + 0.5 - kozep).abs() < sugar
                };
            nyers.push(suly);
            ervenyes.push(ervenyes_tap);
        }
        let osszeg: f64 = nyers.iter().sum();
        let mut sulyok: Vec<i32> = nyers
            .iter()
            .map(|suly| (suly * RESIZE_EGYSEG as f64 / osszeg).trunc() as i32)
            .collect();
        let elso_ervenyes = ervenyes.iter().position(|van| *van);
        let utolso_ervenyes = ervenyes.iter().rposition(|van| *van);
        let kozep_index = kozep.trunc() as i64;
        let cel_eltolas = if let (Some(also), Some(felso)) = (elso_ervenyes, utolso_ervenyes) {
            (kozep_index - elso).clamp(also as i64, felso as i64) as usize
        } else {
            (kozep_index.clamp(0, be_meret.saturating_sub(1) as i64) - elso)
                .clamp(0, ablak.saturating_sub(1) as i64) as usize
        };
        let sulyosszeg: i32 = sulyok.iter().sum();
        sulyok[cel_eltolas] += RESIZE_EGYSEG as i32 - sulyosszeg;
        eredmeny.push(
            sulyok
                .into_iter()
                .enumerate()
                .map(|(offset, suly)| {
                    ((elso + offset as i64).clamp(0, be_meret as i64 - 1) as usize, suly)
                })
                .collect(),
        );
    }
    eredmeny
}
fn mitchell_netravali(tavolsag: f64) -> f64 {
    let tavolsag = tavolsag.abs();
    let negyzet = tavolsag * tavolsag;
    let kob = negyzet * tavolsag;
    if tavolsag < 1.0 {
        (6.0 * kob - 10.8 * negyzet + 5.2) / 6.0
    } else if tavolsag < 2.0 {
        (-2.8 * kob + 14.4 * negyzet - 24.0 * tavolsag + 12.8) / 6.0
    } else {
        0.0
    }
}
fn kvantal_blur(sugar: f64) -> f32 {
    let sugar = sugar as f32;
    if sugar > 255.0 {
        return 255.0;
    }
    if sugar.is_nan() || sugar < 1.0 {
        return 0.0;
    }
    for (also, felso, also_zart) in [
        (5.0_f32, 5.13_f32, false),
        (4.0, 4.13, false),
        (3.0, 3.0625, true),
        (2.0, 2.065, false),
    ] {
        if (if also_zart { sugar >= also } else { sugar > also }) && sugar < felso {
            return felso;
        }
    }
    sugar
}
fn nativ_elmosas(kep: &image::RgbImage, xblur: f64, yblur: f64) -> image::RgbImage {
    let width = kep.width() as usize;
    let height = kep.height() as usize;
    let xblur = kvantal_blur(xblur).min(width as f32 * 0.5);
    let yblur = kvantal_blur(yblur).min(height as f32 * 0.5);
    let mut pixelek: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();
    if width >= 2 && xblur > 1.0 {
        let egyutthatok = doboz_egyutthatok(xblur as f64);
        for _ in 0..MINOSEG {
            pixelek = doboz_menet_kep(&pixelek, width, height, true, egyutthatok);
        }
    }
    if height >= 2 && yblur > 1.0 {
        let egyutthatok = doboz_egyutthatok(yblur as f64);
        for _ in 0..MINOSEG {
            pixelek = doboz_menet_kep(&pixelek, width, height, false, egyutthatok);
        }
    }
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        image::Rgb(pixelek[y as usize * width + x as usize])
    })
}
fn doboz_menet_kep(
    bemenet: &[[u8; 3]],
    szelesseg: usize,
    magassag: usize,
    vizszintes: bool,
    egyutthatok: DobozEgyutthatok,
) -> Vec<[u8; 3]> {
    let mut kimenet = vec![[0_u8; 3]; bemenet.len()];
    let tengelymeret = if vizszintes { szelesseg } else { magassag };
    let belso_suly = 1_u32 << egyutthatok.k;
    for y in 0..magassag {
        for x in 0..szelesseg {
            let pozicio = (if vizszintes { x } else { y }) as i64;
            let index = y * szelesseg + x;
            let mut osszegek = [0_u64; 3];
            for offset in -(egyutthatok.tavolsag as i64)..=(egyutthatok.tavolsag as i64) {
                let tavolsag = offset.unsigned_abs() as usize;
                let suly = if tavolsag == egyutthatok.tavolsag as usize {
                    egyutthatok.szelso_suly
                } else {
                    belso_suly
                };
                let mintahely = (pozicio + offset).clamp(0, tengelymeret as i64 - 1) as usize;
                let minta_index = if vizszintes {
                    y * szelesseg + mintahely
                } else {
                    mintahely * szelesseg + x
                };
                for channel in 0..3 {
                    osszegek[channel] +=
                        u64::from(bemenet[minta_index][channel]) * u64::from(suly);
                }
            }
            for (channel, sum) in osszegek.into_iter().enumerate() {
                kimenet[index][channel] = (sum / u64::from(egyutthatok.oszto)) as u8;
            }
        }
    }
    kimenet
}
fn maszkolt_vegyites(
    alap: &image::RgbImage,
    reteg: &image::RgbImage,
    maszk: &[u8],
) -> image::RgbImage {
    let mut eredmeny = alap.clone();
    for (index, (cel, (also, felso))) in eredmeny
        .pixels_mut()
        .zip(alap.pixels().zip(reteg.pixels()))
        .enumerate()
    {
        let weight = i32::from(maszk[index]);
        for channel in 0..3 {
            let output = (i32::from(felso[channel]) * weight
                + i32::from(also[channel]) * (255 - weight))
                / 255;
            cel[channel] = output as u8;
        }
    }
    eredmeny
}
fn bw_tint(kep: &image::RgbImage) -> image::RgbImage {
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let pixel = kep.get_pixel(x, y);
        let osszeg = ((TINT_SULYOK[0] * i64::from(pixel[0])) >> 9)
            + ((TINT_SULYOK[1] * i64::from(pixel[1])) >> 9)
            + ((TINT_SULYOK[2] * i64::from(pixel[2])) >> 9)
            + 2;
        let gray = (osszeg >> 2).clamp(0, 255) as u8;
        image::Rgb([gray; 3])
    })
}
fn kontraszt_25(kep: &image::RgbImage) -> image::RgbImage {
    let bias_float = ((1.0 - 1.34) * 127.0 * 0.5) as f32;
    let bias = ((f64::from(bias_float) * 4.0 - 0.5).trunc() as i64) + 2;
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let gray = i64::from(kep.get_pixel(x, y)[0]);
        let output = (((KONTRASZT_25_EGYUTTHATO * gray) >> 9) + bias) >> 2;
        let output = output.clamp(0, 255) as u8;
        image::Rgb([output; 3])
    })
}
fn zaj_keveres(kep: &image::RgbImage, low: u16) -> image::RgbImage {
    let darab = (u64::from(kep.width()) * u64::from(kep.height())) as usize;
    let random = mt19937(5, darab);
    let span = 256_u32 - u32::from(low);
    let weight = ((0.6_f32 * 256.0_f32).trunc() as i32 - 1).max(0);
    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let index = y as usize * kep.width() as usize + x as usize;
        let noise = if span == 0 {
            0
        } else {
            (random[index] % span + u32::from(low)) as i32
        };
        let source = kep.get_pixel(x, y).0;
        let scalar = kep.width() % 2 == 1 && x + 1 == kep.width();
        image::Rgb(std::array::from_fn(|channel| {
            let base = i32::from(source[channel]);
            let multiply = base * noise / 255;
            let output = if scalar {
                multiply + (((base - multiply) * weight) >> 8)
            } else {
                (base * (255 - weight) + multiply * weight) >> 8
            };
            output.clamp(0, 255) as u8
        }))
    })
}
fn mt19937(seed: u32, darab: usize) -> Vec<u32> {
    let mut allapot = vec![0_u32; MT_MERET];
    allapot[0] = seed;
    for index in 1..MT_MERET {
        let elozo = allapot[index - 1];
        allapot[index] = MT_SZORZO
            .wrapping_mul(elozo ^ (elozo >> 30))
            .wrapping_add(index as u32);
    }
    let mut eredmeny = Vec::with_capacity(darab);
    let mut index = MT_MERET;
    for _ in 0..darab {
        if index >= MT_MERET {
            for hely in 0..MT_MERET {
                let y = (allapot[hely] & 0x8000_0000)
                    | (allapot[(hely + 1) % MT_MERET] & 0x7fff_ffff);
                let mut ertek = allapot[(hely + 397) % MT_MERET] ^ (y >> 1);
                if y & 1 != 0 {
                    ertek ^= MT_MASZK;
                }
                allapot[hely] = ertek;
            }
            index = 0;
        }
        let mut ertek = allapot[index];
        index += 1;
        ertek ^= ertek >> 11;
        ertek ^= (ertek << 7) & 0x9d2c_5680;
        ertek ^= (ertek << 15) & 0xefc6_0000;
        ertek ^= ertek >> 18;
        eredmeny.push(ertek);
    }
    eredmeny
}
fn fade_keveres(
    alap: &image::RgbImage,
    reteg: &image::RgbImage,
    fade: f64,
) -> image::RgbImage {
    let alpha = ((1.0 - fade / 100.0) as f32).clamp(0.0, 1.0);
    if alpha.to_bits().abs_diff(1.0_f32.to_bits()) < 8 {
        return reteg.clone();
    }
    if alpha.to_bits().abs_diff(0.0_f32.to_bits()) < 8 {
        return alap.clone();
    }
    let mut weight = (alpha * 256.0).trunc() as i32;
    if weight > 0 {
        weight -= 1;
    }
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let base = alap.get_pixel(x, y);
        let top = reteg.get_pixel(x, y);
        let scalar = alap.width() % 2 == 1 && x + 1 == alap.width();
        image::Rgb(std::array::from_fn(|channel| {
            let base = i32::from(base[channel]);
            let top = i32::from(top[channel]);
            let output = if scalar {
                top + (((base - top) * weight) >> 8)
            } else {
                (base * (255 - weight) + top * weight) >> 8
            };
            output.clamp(0, 255) as u8
        }))
    })
}


#[cfg(test)]
#[path = "holga/tabla.rs"]
mod tabla;
#[cfg(test)]
#[path = "holga/tesztek.rs"]
mod tesztek;
