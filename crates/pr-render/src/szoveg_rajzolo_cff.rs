//! CFF/CFF2 OpenType-betűk memóriabeli mérése és raszterezése.

use super::{rgb_komponensek, RendereltSzoveg, SzovegRajzolasParam, MAX_KEP_OLDAL, TARTALEK_BETU};
use crate::szoveg_betu_ttf::GposKern;
use ab_glyph::{point, Font, FontRef, Glyph, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};

/// Az `ab_glyph` mérete a betű teljes magassága; a Qt `pixelSize`-a viszont az
/// em-négyzet oldala, ezért át kell váltani.
fn em_meret(betu: &FontRef<'_>, px: f32) -> PxScale {
    let egyseg = betu.units_per_em().unwrap_or(1000.0).max(1.0);
    PxScale::from(px * betu.height_unscaled() / egyseg)
}

/// Euklideszi tágítás a fedettségi maszkon (körvonalhoz és félkövérhez).
pub(super) fn maszk_tagitas(forras: &[f32], szel: usize, mag: usize, sugar: f32) -> Vec<f32> {
    let limit = sugar.ceil() as isize;
    let max_tav = sugar + 1.0;
    let mut eredmeny = vec![0.0_f32; forras.len()];
    for y in 0..mag {
        for x in 0..szel {
            let mut legjobb = 0.0_f32;
            for dy in -limit..=limit {
                let yy = y as isize + dy;
                if !(0..mag as isize).contains(&yy) {
                    continue;
                }
                for dx in -limit..=limit {
                    let xx = x as isize + dx;
                    if !(0..szel as isize).contains(&xx) {
                        continue;
                    }
                    let tav = ((dx * dx + dy * dy) as f32).sqrt();
                    if tav <= max_tav {
                        let suly = (1.0 - (tav - sugar).max(0.0)).clamp(0.0, 1.0);
                        let ertek = forras[yy as usize * szel + xx as usize] * suly;
                        if ertek > legjobb {
                            legjobb = ertek;
                        }
                    }
                }
            }
            eredmeny[y * szel + x] = legjobb;
        }
    }
    eredmeny
}

/// Euklideszi szűkítés a csak körvonal belső kivágásához.
pub(super) fn maszk_szukites(forras: &[f32], szel: usize, mag: usize, sugar: f32) -> Vec<f32> {
    let forditott: Vec<f32> = forras.iter().map(|&e| 1.0 - e).collect();
    maszk_tagitas(&forditott, szel, mag, sugar)
        .into_iter()
        .map(|e| 1.0 - e)
        .collect()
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

fn betukoz_px<F: Font>(
    font: &ab_glyph::PxScaleFont<F>,
    gpos: Option<&GposKern<'_>>,
    px: f32,
    elozo: ab_glyph::GlyphId,
    aktualis: ab_glyph::GlyphId,
) -> f32 {
    if let Some(gpos) = gpos {
        let egyseg = font.font().units_per_em().unwrap_or(1000.0).max(1.0);
        return gpos.igazitas(elozo.0, aktualis.0) as f32 * px / egyseg;
    }
    font.kern(elozo, aktualis)
}

fn sor_meres<'a>(
    sor: &str,
    skala: &ab_glyph::PxScaleFont<&'a FontRef<'a>>,
    gpos: Option<&GposKern<'a>>,
    tartalek_skala: Option<&ab_glyph::PxScaleFont<&'a FontRef<'a>>>,
    tartalek_gpos: Option<&GposKern<'a>>,
    px: f32,
) -> f32 {
    let mut szel = 0.0_f32;
    let mut elozo = None;
    for ch in sor.chars() {
        let id = skala.glyph_id(ch);
        let hasznal_tartalek = id.0 == 0
            && tartalek_skala
                .as_ref()
                .is_some_and(|t| t.glyph_id(ch).0 != 0);
        let (font, font_gpos) = if hasznal_tartalek {
            (tartalek_skala.unwrap_or(skala), tartalek_gpos)
        } else {
            (skala, gpos)
        };
        let glyph = font.glyph_id(ch);
        if let Some((elozo_tartalek, elozo_id)) = elozo {
            if elozo_tartalek == hasznal_tartalek {
                szel += betukoz_px(font, font_gpos, px, elozo_id, glyph);
            }
        }
        szel += font.h_advance(glyph);
        elozo = Some((hasznal_tartalek, glyph));
    }
    szel
}

struct CffMeres<'a> {
    betu: FontRef<'a>,
    gpos: Option<GposKern<'a>>,
    tartalek: Option<FontRef<'a>>,
    tartalek_gpos: Option<GposKern<'static>>,
    px: f32,
    sorok: Vec<&'a str>,
    sor_mag: f32,
    sor_szelek: Vec<f32>,
    doboz_szel: f32,
    doboz_mag: f32,
}

fn cff_meres<'a>(p: &SzovegRajzolasParam<'a>) -> Option<CffMeres<'a>> {
    let betu = FontRef::try_from_slice_and_index(p.betu_bajtok, p.subfont).ok()?;
    let gpos = GposKern::betolt(p.betu_bajtok, p.subfont);
    let tartalek = FontRef::try_from_slice(TARTALEK_BETU).ok();
    let tartalek_gpos = GposKern::betolt(TARTALEK_BETU, 0);
    let px = p.betu_px.max(1.0) as f32;
    let skala = betu.as_scaled(em_meret(&betu, px));
    let tartalek_skala = tartalek.as_ref().map(|b| b.as_scaled(em_meret(b, px)));
    let sorok: Vec<&'a str> = p
        .tartalom
        .split('\n')
        .map(|s| s.strip_suffix('\r').unwrap_or(s))
        .collect();
    let sor_mag = (skala.ascent().ceil() - skala.descent().floor()).max(1.0);
    let sor_szelek: Vec<f32> = sorok
        .iter()
        .map(|s| {
            sor_meres(
                s,
                &skala,
                gpos.as_ref(),
                tartalek_skala.as_ref(),
                tartalek_gpos.as_ref(),
                px,
            )
        })
        .collect();
    let doboz_szel = sor_szelek.iter().copied().fold(0.0_f32, f32::max)
        + if p.szintetikus_felkover {
            (px * 0.045).max(0.8)
        } else {
            0.0
        };
    let doboz_mag = sor_mag * sorok.len().max(1) as f32;
    Some(CffMeres {
        betu,
        gpos,
        tartalek,
        tartalek_gpos,
        px,
        sorok,
        sor_mag,
        sor_szelek,
        doboz_szel,
        doboz_mag,
    })
}

/// A CFF/OTF szövegdoboz (elforgatás előtti) mérete raszterizálás nélkül.
pub(super) fn szoveg_meret(p: &SzovegRajzolasParam<'_>) -> (f64, f64) {
    match cff_meres(p) {
        Some(m) => (f64::from(m.doboz_szel), f64::from(m.doboz_mag)),
        None => (0.0, p.betu_px * 1.2),
    }
}

pub(super) fn szoveg_rendereles(p: &SzovegRajzolasParam<'_>) -> RendereltSzoveg {
    let Some(m) = cff_meres(p) else {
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
    let CffMeres {
        betu,
        gpos,
        tartalek,
        tartalek_gpos,
        px,
        sorok,
        sor_mag,
        sor_szelek,
        doboz_szel,
        doboz_mag,
    } = m;
    let skala = betu.as_scaled(em_meret(&betu, px));
    let tartalek_skala = tartalek.as_ref().map(|b| b.as_scaled(em_meret(b, px)));
    let toll = (p.korvonal_vastagsag * 8.0).round_ties_even().max(0.0) as f32;
    let van_korvonal = toll > 0.0;
    let kitoltes_lathato = !p.csak_korvonal || !van_korvonal;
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
    let fel_korvonal = if van_korvonal { toll / 2.0 } else { 0.0 };
    let felkover_vastag = if p.szintetikus_felkover {
        ((px * 0.045).max(0.8).round() as usize).max(1)
    } else {
        0
    };
    let pad = (fel_korvonal.ceil() as usize
        + 1
        + felkover_vastag
        + (p.szintetikus_dolt as usize) * (px * 0.22).ceil() as usize
        + 4)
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
            let (font, font_gpos) = if hasznal_tartalek {
                (
                    tartalek_skala.as_ref().unwrap_or(&skala),
                    tartalek_gpos.as_ref(),
                )
            } else {
                (&skala, gpos.as_ref())
            };
            let glyph = font.glyph_id(ch);
            if let Some((elozo_tartalek, elozo_id)) = elozo {
                if elozo_tartalek == hasznal_tartalek {
                    x += betukoz_px(font, font_gpos, px, elozo_id, glyph);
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
                        for dx in 0..=felkover_vastag as i32 {
                            let vastag_x = xx + dx;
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
        let kurzor_x = pad as f32
            + sor_x
            + sor_meres(
                prefix,
                &skala,
                gpos.as_ref(),
                tartalek_skala.as_ref(),
                tartalek_gpos.as_ref(),
                px,
            );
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
        let elore = |resz: &str| {
            f64::from(sor_meres(
                resz,
                &skala,
                gpos.as_ref(),
                tartalek_skala.as_ref(),
                tartalek_gpos.as_ref(),
                px,
            ))
        };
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
        let tg = maszk_tagitas(&kitoltes, szel, mag, fel_korvonal);
        if p.csak_korvonal {
            let bel = maszk_szukites(&kitoltes, szel, mag, fel_korvonal);
            tg.iter()
                .zip(bel)
                .map(|(k, b)| (k - b).clamp(0.0, 1.0))
                .collect()
        } else {
            tg
        }
    } else {
        vec![0.0; szel * mag]
    };
    let (kitoltes, out_szel, out_mag) = cff_maszk_forgatasa(&kitoltes, szel, mag, p.forgatas);
    let (korvonal, _, _) = cff_maszk_forgatasa(&korvonal, szel, mag, p.forgatas);
    let (alahuzas, _, _) = cff_maszk_forgatasa(&alahuzas, szel, mag, p.forgatas);
    let (kurzor, _, _) = cff_maszk_forgatasa(&kurzor, szel, mag, p.forgatas);
    let (kijeloles, _, _) = cff_maszk_forgatasa(&kijeloles, szel, mag, p.forgatas);
    let (kitoltes_szin, korvonal_szin) = (
        rgb_komponensek(if p.csak_korvonal {
            p.korvonal_rgb
        } else {
            p.kitolto_rgb
        }),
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
        let f = if kitoltes_lathato { kitoltes[i] } else { 0.0 };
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
        let betu = if kitoltes_lathato { f } else { k };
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
