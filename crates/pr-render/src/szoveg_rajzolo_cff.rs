//! CFF/CFF2 OpenType-betűk memóriabeli raszterezése.

use super::{rgb_komponensek, RendereltSzoveg, SzovegRajzolasParam, MAX_KEP_OLDAL, TARTALEK_BETU};
use ab_glyph::{point, Font, FontRef, Glyph, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};

/// Az `ab_glyph` mérete a betű teljes magassága; a Qt `pixelSize`-a viszont az
/// em-négyzet oldala, ezért át kell váltani.
fn em_meret(betu: &FontRef<'_>, px: f32) -> PxScale {
    let egyseg = betu.units_per_em().unwrap_or(1000.0).max(1.0);
    PxScale::from(px * betu.height_unscaled() / egyseg)
}

fn cff_kontur_maszk(forras: &[f32], szel: usize, mag: usize, sugar: usize) -> Vec<f32> {
    let mut eredmeny = vec![0.0; forras.len()];
    for y in 0..mag {
        for x in 0..szel {
            let mut kint = 0.0_f32;
            let mut bent = 1.0_f32;
            for dy in -(sugar as isize)..=sugar as isize {
                for dx in -(sugar as isize)..=sugar as isize {
                    let xx = x as isize + dx;
                    let yy = y as isize + dy;
                    let alfa =
                        if (0..szel as isize).contains(&xx) && (0..mag as isize).contains(&yy) {
                            forras[yy as usize * szel + xx as usize]
                        } else {
                            0.0
                        };
                    kint = kint.max(alfa);
                    bent = bent.min(alfa);
                }
            }
            eredmeny[y * szel + x] = (kint - bent).max(0.0);
        }
    }
    eredmeny
}

fn cff_maszk_forgatasa(
    forras: &[f32],
    szel: usize,
    mag: usize,
    szog: f64,
) -> (Vec<f32>, usize, usize) {
    let (c, s) = (szog.cos(), szog.sin());
    let uj_szel = ((szel as f64 * c.abs() + mag as f64 * s.abs()).ceil() as usize)
        .clamp(1, MAX_KEP_OLDAL as usize);
    let uj_mag = ((szel as f64 * s.abs() + mag as f64 * c.abs()).ceil() as usize)
        .clamp(1, MAX_KEP_OLDAL as usize);
    let mut eredmeny = vec![0.0; uj_szel * uj_mag];
    for y in 0..uj_mag {
        for x in 0..uj_szel {
            let dx = x as f64 + 0.5 - uj_szel as f64 * 0.5;
            let dy = y as f64 + 0.5 - uj_mag as f64 * 0.5;
            let sx = c * dx + s * dy + szel as f64 * 0.5 - 0.5;
            let sy = -s * dx + c * dy + mag as f64 * 0.5 - 0.5;
            if sx < 0.0 || sy < 0.0 || sx > szel as f64 - 1.0 || sy > mag as f64 - 1.0 {
                continue;
            }
            let (x0, y0) = (sx.floor() as usize, sy.floor() as usize);
            let (x1, y1) = ((x0 + 1).min(szel - 1), (y0 + 1).min(mag - 1));
            let (fx, fy) = ((sx - x0 as f64) as f32, (sy - y0 as f64) as f32);
            let a = forras[y0 * szel + x0] * (1.0 - fx) + forras[y0 * szel + x1] * fx;
            let b = forras[y1 * szel + x0] * (1.0 - fx) + forras[y1 * szel + x1] * fx;
            eredmeny[y * uj_szel + x] = a * (1.0 - fy) + b * fy;
        }
    }
    (eredmeny, uj_szel, uj_mag)
}

pub(super) fn szoveg_rendereles(p: &SzovegRajzolasParam<'_>) -> RendereltSzoveg {
    let Some(betu) = FontRef::try_from_slice_and_index(p.betu_bajtok, p.subfont).ok() else {
        return RendereltSzoveg {
            kep: None,
            eltolas_x: 0,
            eltolas_y: 0,
            doboz_szel: 0.0,
            doboz_mag: p.betu_px * 1.2,
            forgatott_szel: 0.0,
            forgatott_mag: p.betu_px * 1.2,
        };
    };
    let tartalek = FontRef::try_from_slice(TARTALEK_BETU).ok();
    let px = p.betu_px.max(1.0) as f32;
    let meret = em_meret(&betu, px);
    let skala = betu.as_scaled(meret);
    let tartalek_skala = tartalek.as_ref().map(|b| b.as_scaled(em_meret(b, px)));
    let sorok: Vec<&str> = p
        .tartalom
        .split('\n')
        .map(|s| s.strip_suffix('\r').unwrap_or(s))
        .collect();
    let sor_mag = (skala.ascent().ceil() - skala.descent().floor()).max(1.0);
    let mer_sor = |sor: &str| {
        let mut szel = 0.0_f32;
        let mut elozo = None;
        for ch in sor.chars() {
            let id = skala.glyph_id(ch);
            let hasznal_tartalek = id.0 == 0
                && tartalek_skala
                    .as_ref()
                    .is_some_and(|t| t.glyph_id(ch).0 != 0);
            let font = if hasznal_tartalek {
                tartalek_skala.as_ref().unwrap_or(&skala)
            } else {
                &skala
            };
            let glyph = font.glyph_id(ch);
            if let Some((elozo_tartalek, elozo_id)) = elozo {
                if elozo_tartalek == hasznal_tartalek {
                    szel += font.kern(elozo_id, glyph);
                }
            }
            szel += font.h_advance(glyph);
            elozo = Some((hasznal_tartalek, glyph));
        }
        szel
    };
    let sor_szelek: Vec<f32> = sorok.iter().map(|s| mer_sor(s)).collect();
    let doboz_szel = sor_szelek.iter().copied().fold(0.0_f32, f32::max)
        + if p.szintetikus_felkover {
            (px * 0.045).max(0.8)
        } else {
            0.0
        };
    let doboz_mag = sor_mag * sorok.len().max(1) as f32;
    let van_korvonal = (p.korvonal_vastagsag * 8.0).round_ties_even() > 0.0;
    if doboz_szel <= 0.0 && p.kurzor.is_none() {
        return RendereltSzoveg {
            kep: None,
            eltolas_x: 0,
            eltolas_y: 0,
            doboz_szel: 0.0,
            doboz_mag: f64::from(doboz_mag),
            forgatott_szel: 0.0,
            forgatott_mag: f64::from(doboz_mag),
        };
    }
    let (cos, sin) = (p.forgatas.cos(), p.forgatas.sin());
    let forgatott_szel = f64::from(doboz_szel) * cos.abs() + f64::from(doboz_mag) * sin.abs();
    let forgatott_mag = f64::from(doboz_szel) * sin.abs() + f64::from(doboz_mag) * cos.abs();
    let toll = (p.korvonal_vastagsag * 8.0).round_ties_even().max(0.0) as usize;
    let pad = (toll.div_ceil(2) + (p.szintetikus_dolt as usize) * (px * 0.22).ceil() as usize + 4)
        .min(MAX_KEP_OLDAL as usize / 4);
    let core_szel = (f64::from(doboz_szel).ceil() as usize).max(1);
    let core_mag = (f64::from(doboz_mag).ceil() as usize).max(1);
    let (szel, mag) = (core_szel + pad * 2, core_mag + pad * 2);
    if szel > MAX_KEP_OLDAL as usize || mag > MAX_KEP_OLDAL as usize || szel * mag > 16_000_000 {
        return RendereltSzoveg {
            kep: None,
            eltolas_x: 0,
            eltolas_y: 0,
            doboz_szel: f64::from(doboz_szel),
            doboz_mag: f64::from(doboz_mag),
            forgatott_szel,
            forgatott_mag,
        };
    }
    let mut kitoltes = vec![0.0_f32; szel * mag];
    let mut alahuzas = vec![0.0_f32; szel * mag];
    let mut kurzor = vec![0.0_f32; szel * mag];
    for (sor_idx, sor) in sorok.iter().enumerate() {
        let sor_szel = sor_szelek[sor_idx];
        let sor_x = match p.igazitas {
            1 => (doboz_szel - sor_szel) * 0.5,
            2 => doboz_szel - sor_szel,
            _ => 0.0,
        };
        let alapvonal = pad as f32 + skala.ascent().round() + sor_idx as f32 * sor_mag;
        let mut x = pad as f32 + sor_x;
        let mut elozo = None;
        for ch in sor.chars() {
            let id = skala.glyph_id(ch);
            let hasznal_tartalek = id.0 == 0
                && tartalek_skala
                    .as_ref()
                    .is_some_and(|t| t.glyph_id(ch).0 != 0);
            let font = if hasznal_tartalek {
                tartalek_skala.as_ref().unwrap_or(&skala)
            } else {
                &skala
            };
            let glyph = font.glyph_id(ch);
            if let Some((elozo_tartalek, elozo_id)) = elozo {
                if elozo_tartalek == hasznal_tartalek {
                    x += font.kern(elozo_id, glyph);
                }
            }
            let glyph = Glyph {
                id: glyph,
                scale: font.scale(),
                position: point(x, alapvonal),
            };
            let glyph_id = glyph.id;
            if let Some(kep) = font.font().outline_glyph(glyph) {
                let min = kep.px_bounds().min;
                kep.draw(|gx, gy, fedett| {
                    let xx = min.x.floor() as i32
                        + gx as i32
                        + if p.szintetikus_dolt {
                            ((alapvonal - (min.y.floor() + gy as f32)) * 0.20).round() as i32
                        } else {
                            0
                        };
                    let yy = min.y.floor() as i32 + gy as i32;
                    if (0..szel as i32).contains(&xx) && (0..mag as i32).contains(&yy) {
                        let hely = yy as usize * szel + xx as usize;
                        kitoltes[hely] = kitoltes[hely].max(fedett);
                        if p.szintetikus_felkover {
                            let vastag = ((px * 0.045).max(0.8).round() as i32).max(1);
                            let vastag_x = xx + vastag;
                            if (0..szel as i32).contains(&vastag_x) {
                                let hely = yy as usize * szel + vastag_x as usize;
                                kitoltes[hely] = kitoltes[hely].max(fedett);
                            }
                        }
                    }
                });
            }
            x += font.h_advance(glyph_id);
            elozo = Some((hasznal_tartalek, glyph_id));
        }
        if p.alahuzott && sor_szel > 0.0 {
            let (le, magas) = super::alahuzas_hanyadok(p.betu_bajtok, p.subfont);
            let y0 = (alapvonal + (px * le as f32).max(1.0)).round() as usize;
            let vastag = ((px * magas as f32).round() as usize).max(1);
            let x0 = (pad as f32 + sor_x).floor().max(0.0) as usize;
            let x1 = (pad as f32 + sor_x + sor_szel).ceil().min(szel as f32) as usize;
            for y in y0..(y0 + vastag).min(mag) {
                for x in x0..x1 {
                    alahuzas[y * szel + x] = 1.0;
                }
            }
        }
    }
    if let Some(hely) = p.kurzor {
        let elotte = p
            .tartalom
            .get(..hely.min(p.tartalom.len()))
            .unwrap_or(p.tartalom);
        let sor_idx = elotte
            .matches('\n')
            .count()
            .min(sorok.len().saturating_sub(1));
        let sor_eleje = elotte.rfind('\n').map_or(0, |i| i + 1);
        let prefix = &elotte[sor_eleje..];
        let sor_x = match p.igazitas {
            1 => (doboz_szel - sor_szelek[sor_idx]) * 0.5,
            2 => doboz_szel - sor_szelek[sor_idx],
            _ => 0.0,
        };
        let kurzor_x = pad as f32 + sor_x + mer_sor(prefix);
        let y0 = pad + sor_idx * sor_mag as usize;
        let x0 = kurzor_x.round().max(0.0) as usize;
        for y in y0..(y0 + (sor_mag.ceil() as usize)).min(mag) {
            if x0 < szel {
                kurzor[y * szel + x0] = 1.0;
            }
        }
    }
    let mut kijeloles = vec![0.0_f32; szel * mag];
    if let Some(szakasz) = p.kijeloles {
        let sor_bal = |i: usize| match p.igazitas {
            1 => f64::from((doboz_szel - sor_szelek[i]) * 0.5),
            2 => f64::from(doboz_szel - sor_szelek[i]),
            _ => 0.0,
        };
        let elore = |resz: &str| f64::from(mer_sor(resz));
        let sorhely = f64::from(sor_mag);
        for [x0, y0, x1, y1] in
            super::kijeloles_teglalapok(p.tartalom, szakasz, sorhely, sor_bal, elore)
        {
            let hatar = |v: f64, meret: usize| (v.max(0.0) as usize + pad).min(meret);
            for y in hatar(y0, mag)..hatar(y1, mag) {
                for x in hatar(x0, szel)..hatar(x1, szel) {
                    kijeloles[y * szel + x] = 1.0;
                }
            }
        }
    }
    let korvonal = if van_korvonal {
        cff_kontur_maszk(&kitoltes, szel, mag, toll.div_ceil(2).max(1))
    } else {
        vec![0.0; szel * mag]
    };
    let (kitoltes, out_szel, out_mag) = cff_maszk_forgatasa(&kitoltes, szel, mag, p.forgatas);
    let (korvonal, _, _) = cff_maszk_forgatasa(&korvonal, szel, mag, p.forgatas);
    let (alahuzas, _, _) = cff_maszk_forgatasa(&alahuzas, szel, mag, p.forgatas);
    let (kurzor, _, _) = cff_maszk_forgatasa(&kurzor, szel, mag, p.forgatas);
    let (kijeloles, _, _) = cff_maszk_forgatasa(&kijeloles, szel, mag, p.forgatas);
    let (kitoltes_szin, korvonal_szin) = (
        rgb_komponensek(p.kitolto_rgb),
        rgb_komponensek(p.korvonal_rgb),
    );
    let alahuzas_szin = if p.csak_korvonal {
        korvonal_szin
    } else {
        kitoltes_szin
    };
    let mut kep = RgbaImage::new(out_szel as u32, out_mag as u32);
    let global_alfa = p.atlatszosag.clamp(0.0, 1.0) as f32;
    for (i, pixel) in kep.pixels_mut().enumerate() {
        let f = if p.csak_korvonal { 0.0 } else { kitoltes[i] };
        let k = korvonal[i];
        let u = alahuzas[i].max(kurzor[i]);
        let a = f + k * (1.0 - f);
        let (mut r, mut g, mut b) = if a > 1e-6 {
            let wk = k * (1.0 - f);
            (
                (kitoltes_szin[0] * f + korvonal_szin[0] * wk) / a,
                (kitoltes_szin[1] * f + korvonal_szin[1] * wk) / a,
                (kitoltes_szin[2] * f + korvonal_szin[2] * wk) / a,
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        let uj_a = u + a * (1.0 - u);
        if u > 1e-6 && uj_a > 1e-6 {
            let wa = a * (1.0 - u);
            r = (alahuzas_szin[0] * u + r * wa) / uj_a;
            g = (alahuzas_szin[1] * u + g * wa) / uj_a;
            b = (alahuzas_szin[2] * u + b * wa) / uj_a;
        }
        let s = kijeloles[i] * (1.0 - kurzor[i]);
        let betu = if p.csak_korvonal { k } else { f };
        let ([r, g, b], alfa) = super::kijeloles_reteg(
            [r, g, b],
            uj_a.max(a) * global_alfa,
            s,
            betu.max(alahuzas[i]),
        );
        *pixel = Rgba([
            r.round().clamp(0.0, 255.0) as u8,
            g.round().clamp(0.0, 255.0) as u8,
            b.round().clamp(0.0, 255.0) as u8,
            (alfa * 255.0).round().clamp(0.0, 255.0) as u8,
        ]);
    }
    let igazitas = match p.igazitas {
        1 => -(f64::from(doboz_szel) / 2.0).round() as i32,
        2 => -(f64::from(doboz_szel).round() as i32),
        _ => 0,
    };
    let (eltolas_x, eltolas_y) = if p.forgatas == 0.0 {
        (f64::from(igazitas - pad as i32), -(pad as f64))
    } else {
        (
            (forgatott_szel - out_szel as f64) / 2.0,
            (forgatott_mag - out_mag as f64) / 2.0,
        )
    };
    RendereltSzoveg {
        kep: Some(kep),
        eltolas_x: eltolas_x.round() as i32,
        eltolas_y: eltolas_y.round() as i32,
        doboz_szel: f64::from(doboz_szel),
        doboz_mag: f64::from(doboz_mag),
        forgatott_szel,
        forgatott_mag,
    }
}
