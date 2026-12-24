//! A mentett felirat rajzolása a képbe (#724), a PicasaPy `render/text_overlay.py` szabályaival:
//! horgony a tárolt pont, körvonal a tárolt érték nyolcszorosa, üres belső csak körvonal módban.
use crate::lanc::szoveg::SzovegBlokk;
use ab_glyph::{point, Font, FontRef, Glyph, PxScale, ScaleFont};
use image::RgbImage;
use std::panic::{catch_unwind, AssertUnwindSafe};
const BETUK: [&[u8]; 6] = [
    include_bytes!("../../pr-app/ui/fonts/LiberationSans-Regular.ttf"),
    include_bytes!("../../pr-app/ui/fonts/LiberationSans-Bold.ttf"),
    include_bytes!("../../pr-app/ui/fonts/LiberationSans-Italic.ttf"),
    include_bytes!("../../pr-app/ui/fonts/LiberationSans-BoldItalic.ttf"),
    include_bytes!("../../pr-app/ui/fonts/OpenSans-Regular.ttf"),
    include_bytes!("../../pr-app/ui/fonts/OpenSans-Bold.ttf"),
];
/// A blokkok feliratát a képre rajzolja; hibás blokk nem rajzolódik.
pub fn felirat_rajzolas(kep: &RgbImage, blokkok: &[SzovegBlokk]) -> RgbImage {
    felirat_rajzolas_leptekkel(kep, blokkok, 1.0)
}
/// Mint a `felirat_rajzolas`, de a körvonal képpontban a tárolt érték `korvonal_leptek`-szerese
/// (#814). A betűméret a képmagassághoz mért, a körvonal viszont a szerkesztő előnézetének 8
/// képpontjához, ezért a nagyobb vászonra a hívó adja meg az arányt.
pub fn felirat_rajzolas_leptekkel(
    kep: &RgbImage,
    blokkok: &[SzovegBlokk],
    korvonal_leptek: f32,
) -> RgbImage {
    catch_unwind(AssertUnwindSafe(|| {
        let mut ered = kep.clone();
        blokkok
            .iter()
            .for_each(|b| blokk_rajzolasa(&mut ered, b, korvonal_leptek));
        ered
    }))
    .unwrap_or_else(|_| kep.clone())
}
fn betu(b: &SzovegBlokk) -> Option<FontRef<'static>> {
    let ny = (b.rajzolt_betutipus() == "Open Sans") as usize;
    let i = ny * 4 + (1 - ny) * 2 * b.dolt() as usize;
    FontRef::try_from_slice(BETUK[i + b.felkover() as usize]).ok()
}
fn sor_szel<F: Font>(betu: &ab_glyph::PxScaleFont<F>, sor: &str) -> f32 {
    sor.chars()
        .fold((0.0, None), |(szel, e), jel| {
            let id = betu.glyph_id(jel);
            (
                szel + e.map_or(0.0, |e| betu.kern(e, id)) + betu.h_advance(id),
                Some(id),
            )
        })
        .0
}
type Maszk = (Vec<f32>, usize, usize, f32, f32);
fn fedettseg(b: &SzovegBlokk, meret: f32, margo: usize) -> Option<Maszk> {
    let betu = betu(b)?;
    let sk = meret * (betu.ascent_unscaled() - betu.descent_unscaled())
        / betu.units_per_em().unwrap_or(2048.0);
    let m = betu.as_scaled(PxScale::from(sk));
    // A PicasaPy a kocsi-vissza jelre hibázik, ezért kivesszük, a sorvég marad.
    let tartalom: String = b.tartalom.chars().filter(|j| *j != '\r').collect();
    let ss: Vec<&str> = tartalom.split('\n').collect();
    let szel = ss.iter().map(|s| sor_szel(&m, s)).fold(0.0f32, f32::max);
    // A sorok távolsága a betűméret, ahogy a PicasaPy méri.
    let (sm, mag) = (
        meret * 0.98,
        m.height() + meret * 0.98 * (ss.len() - 1) as f32,
    );
    if !szel.is_finite() || !mag.is_finite() || szel <= 0.0 {
        return None;
    }
    let (ds, dm) = (
        szel.ceil() as usize + 2 * margo,
        mag.ceil() as usize + 2 * margo,
    );
    if ds.checked_mul(dm).is_none_or(|db| db > 64_000_000) {
        return None;
    }
    let mut mm = vec![0.0f32; ds * dm];
    for (index, sor) in ss.iter().enumerate() {
        let s2 = sor_szel(&m, sor);
        let ig = (b.igazitas() == 1) as usize + 2 * (b.igazitas() == 2) as usize;
        let k = margo as f32 + [0.0, (szel - s2) / 2.0, szel - s2][ig];
        let a = margo as f32 + m.ascent() + index as f32 * sm;
        let (mut x, mut e) = (k, None);
        for jel in sor.chars() {
            let id = m.glyph_id(jel);
            x += e.map_or(0.0, |e| m.kern(e, id));
            let kep = Glyph {
                id,
                scale: PxScale::from(sk),
                position: point(x, a),
            };
            if let Some(kv) = m.outline_glyph(kep) {
                let h = kv.px_bounds();
                kv.draw(|gx, gy, fedett| {
                    let (px, py) = (h.min.x as i32 + gx as i32, h.min.y as i32 + gy as i32);
                    if (0..ds as i32).contains(&px) && (0..dm as i32).contains(&py) {
                        let hely = py as usize * ds + px as usize;
                        mm[hely] = mm[hely].max(fedett);
                    }
                });
            }
            x += m.h_advance(id);
            e = Some(id);
        }
        if b.alahuzott() && s2 > 0.0 {
            let fedett = |kezd: f32, hossz: f32, p: usize| {
                ((kezd + hossz).min(p as f32 + 1.0) - kezd.max(p as f32)).clamp(0.0, 1.0)
            };
            let (y0, vast) = (a + meret * 0.033, meret * 0.073);
            for py in y0.floor() as usize..((y0 + vast).ceil() as usize).min(dm) {
                for px in k.floor() as usize..((k + s2).ceil() as usize).min(ds) {
                    let hely = py * ds + px;
                    mm[hely] = mm[hely].max(fedett(k, s2, px) * fedett(y0, vast, py));
                }
            }
        }
    }
    Some((mm, ds, dm, szel, mag))
}
fn tagitas(m: &[f32], szel: usize, mag: usize, s: f32) -> Vec<f32> {
    let l = s.ceil() as i32;
    (0..mag as i32)
        .flat_map(|y| (0..szel as i32).map(move |x| (x, y)))
        .map(|(x, y)| {
            (-l..=l)
                .flat_map(|dy| (-l..=l).map(move |dx| (dx, dy)))
                .filter_map(|(dx, dy)| {
                    let (sx, sy, tav) = (x + dx, y + dy, ((dx * dx + dy * dy) as f32).sqrt());
                    (tav <= s + 1.0
                        && (0..szel as i32).contains(&sx)
                        && (0..mag as i32).contains(&sy))
                    .then(|| {
                        m[sy as usize * szel + sx as usize]
                            * (1.0 - (tav - s).max(0.0)).clamp(0.0, 1.0)
                    })
                })
                .fold(0.0f32, f32::max)
        })
        .collect()
}
fn szukites(m: &[f32], szel: usize, mag: usize, s: f32) -> Vec<f32> {
    let ford: Vec<f32> = m.iter().map(|e| 1.0 - e).collect();
    tagitas(&ford, szel, mag, s)
        .iter()
        .map(|e| 1.0 - e)
        .collect()
}
fn minta(m: &[f32], szel: usize, mag: usize, x: f32, y: f32) -> f32 {
    let e = |px: i32, py: i32| {
        if (0..szel as i32).contains(&px) && (0..mag as i32).contains(&py) {
            m[py as usize * szel + px as usize]
        } else {
            0.0
        }
    };
    let (x0, y0) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    e(x0, y0) * (1.0 - fx) * (1.0 - fy)
        + e(x0 + 1, y0) * fx * (1.0 - fy)
        + e(x0, y0 + 1) * (1.0 - fx) * fy
        + e(x0 + 1, y0 + 1) * fx * fy
}
fn szin(argb: u32) -> [f32; 3] {
    [16, 8, 0].map(|e| ((argb >> e) & 0xff) as f32)
}
fn blokk_rajzolasa(kep: &mut RgbImage, b: &SzovegBlokk, korvonal_leptek: f32) {
    let (ks, km) = (kep.width() as f32, kep.height() as f32);
    let veges = |e: f64| {
        if e.is_finite() {
            e.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let alfa = veges(b.atlatszosag) as f32;
    let meret = (b.meret * km as f64).round();
    if b.tartalom.is_empty()
        || alfa <= 0.0
        || !(1.0..=8192.0).contains(&meret)
        || [b.x, b.y].iter().any(|e| !e.is_finite() || e.abs() > 10.0)
        || ![b.meret, b.forgatas].iter().all(|e| e.is_finite())
    {
        return;
    }
    let meret = meret as f32;
    // Körvonal képpontban (`_outline_px`), kívül a fele látszik.
    let vast = ((veges(b.korvonal_vastagsag) * 8.0).round() as f32 * korvonal_leptek).round();
    let csak = b.elrendezes & 0xff == 1;
    if csak && vast <= 0.0 {
        return;
    }
    let s = vast / 2.0;
    let margo = s.ceil() as usize + (meret * 0.4).ceil() as usize + 2;
    let Some((m, ds, dm, szel, mag)) = fedettseg(b, meret, margo) else {
        return;
    };
    let kv = if vast > 0.0 {
        let tg = tagitas(&m, ds, dm, s);
        if csak {
            let bel = szukites(&m, ds, dm, s);
            tg.iter()
                .zip(&bel)
                .map(|(k, bent)| (k - bent).clamp(0.0, 1.0))
                .collect()
        } else {
            tg
        }
    } else {
        vec![0.0; m.len()]
    };
    let (fs, ks2) = (szin(b.kitolto_argb), szin(b.korvonal_argb));
    let pont = ((b.x as f32 * ks).round(), (b.y as f32 * km).round());
    let ig = (b.igazitas() == 1) as usize + 2 * (b.igazitas() == 2) as usize;
    let e = [0.0, szel / 2.0, szel][ig];
    let (sin, cos) = (b.forgatas.sin() as f32, b.forgatas.cos() as f32);
    let forg = (
        szel * cos.abs() + mag * sin.abs(),
        szel * sin.abs() + mag * cos.abs(),
    );
    let (k, bal) = if b.forgatas == 0.0 {
        // Elforgatatlan felirat egész képpontra áll.
        let bal = ((pont.0 - e).round(), pont.1);
        ((bal.0 + szel / 2.0, bal.1 + mag / 2.0), bal)
    } else {
        let k = (pont.0 + forg.0 / 2.0, pont.1 + forg.1 / 2.0);
        let h = k.0 - szel / 2.0 + e;
        (k, (h.round() - e, (k.1 - mag / 2.0).round()))
    };
    let h = (forg.0.max(forg.1) / 2.0 + margo as f32 + 2.0).ceil();
    let tart = |k: f32, m: f32| {
        (
            (k - h).floor().clamp(0.0, m) as i32,
            (k + h).ceil().clamp(0.0, m) as i32,
        )
    };
    let ((x0, x1), (y0, y1)) = (tart(k.0, ks), tart(k.1, km));
    for py in y0..y1 {
        for px in x0..x1 {
            let (dx, dy) = (px as f32 - k.0, py as f32 - k.1);
            let mut hx = dx * cos + dy * sin + szel / 2.0;
            let hy = -dx * sin + dy * cos + mag / 2.0;
            if b.dolt() && b.rajzolt_betutipus() == "Open Sans" {
                // Soronként az alapvonalhoz mérve nyírás, nem a teljes magassághoz.
                let sorok = b.tartalom.matches('\n').count() as f32 + 1.0;
                let sor_mag = mag / sorok;
                hx -= (sor_mag - hy.rem_euclid(sor_mag)) * 0.18;
            }
            let (fx, fy) = (bal.0 + hx, bal.1 + hy);
            if fx < 0.0 || fy < 0.0 || fx >= ks || fy >= km {
                continue;
            }
            let (mx, my) = (hx + margo as f32, hy + margo as f32);
            let kf = minta(&kv, ds, dm, mx, my) * alfa;
            let ff = (!csak) as u8 as f32 * minta(&m, ds, dm, mx, my) * alfa;
            if kf <= 0.0 && ff <= 0.0 {
                continue;
            }
            for (pont, (k, f)) in kep
                .get_pixel_mut(px as u32, py as u32)
                .0
                .iter_mut()
                .zip(ks2.iter().zip(&fs))
            {
                let e = *pont as f32 * (1.0 - kf) + k * kf;
                *pont = (e * (1.0 - ff) + f * ff).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}
#[cfg(test)]
mod tesztek {
    use super::*;
    use image::Rgb;
    fn f() -> RgbImage {
        RgbImage::from_pixel(400, 300, Rgb([0, 0, 0]))
    }
    fn sp(k: &RgbImage) -> (f32, f32) {
        let (x, y, db) = k
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] > 128)
            .fold((0.0, 0.0, 0.0), |(x, y, db), (px, py, _)| {
                (x + px as f32, y + py as f32, db + 1.0)
            });
        (x / db, y / db)
    }
    #[test]
    fn a_picasapy_merce_esetei_724() -> Result<(), String> {
        let kep_be = |nev: &str| {
            let ut = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/szoveg_rajz/");
            image::open(format!("{ut}{nev}.png"))
                .map(|k| k.to_rgb8())
                .map_err(|h| format!("{nev}: {h}"))
        };
        let ut = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/szoveg_rajz/");
        let h = kep_be("hatter")?;
        let sorok =
            std::fs::read_to_string(format!("{ut}esetek.tsv")).map_err(|h| h.to_string())?;
        for sor in sorok.lines().skip(1) {
            let m: Vec<&str> = sor.split('\t').collect();
            let n = |i: usize| m[i].parse::<f64>().map_err(|h| format!("{sor}: {h}"));
            let sz = |i: usize| {
                m[i].split(',').try_fold(0xffu32, |a, v| {
                    v.parse::<u32>()
                        .map(|v| (a << 8) | v)
                        .map_err(|h| format!("{sor}: {h}"))
                })
            };
            let mut b = SzovegBlokk::uj(m[1].replace("\\n", "\n"), n(2)?, n(3)?);
            (b.meret, b.forgatas, b.atlatszosag) = (n(4)? / 360.0, n(5)?, n(14)?);
            (b.kitolto_argb, b.korvonal_argb, b.korvonal_vastagsag) = (sz(6)?, sz(7)?, n(8)? / 8.0);
            b.suly = if m[10] == "1" { 700 } else { 400 };
            b.jelzok = ((m[11] == "1") as u32 * 0x8) | (m[12] == "1") as u32;
            b.elrendezes = ([0, 1, 2][match m[13] {
                "center" => 1,
                "right" => 2,
                _ => 0,
            }] << 8)
                | (m[9] != "1") as u32;
            let kep = felirat_rajzolas(&h, &[b]);
            let v = kep_be(m[0])?;
            // Mérés a felirat befoglaló területén, nem a teljes felületen.
            let (mut x0, mut y0, mut x1, mut y1, mut d) = (u32::MAX, u32::MAX, 0, 0, 0usize);
            for (x, y, p) in kep.enumerate_pixels() {
                if p != h.get_pixel(x, y) || v.get_pixel(x, y) != h.get_pixel(x, y) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
                d +=
                    (0..3).any(|c| (p[c] as i32 - v.get_pixel(x, y)[c] as i32).abs() > 64) as usize;
            }
            let t = ((x1 - x0 + 1) * (y1 - y0 + 1)) as usize;
            println!(
                "{} befoglalo={}x{} d={d}/{t} arany={:.4}",
                m[0],
                x1 - x0 + 1,
                y1 - y0 + 1,
                d as f32 / t as f32
            );
            assert!(d * 20 <= t, "{} d={d}/{t}", m[0]);
        }
        Ok(())
    }
    /// A legnagyobb és a legkisebb érték különbsége; üres sornál nulla.
    fn kiterjedes(ertekek: impl Iterator<Item = u32> + Clone) -> u32 {
        let min = ertekek.clone().min().unwrap_or(0);
        ertekek.max().unwrap_or(0) - min
    }
    #[test]
    fn forgatott_felirat_fuggolegesen_all_724() {
        let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.4, 0.1);
        b.forgatas = std::f64::consts::FRAC_PI_2;
        b.kitolto_argb = 0xffff_0000;
        let kep = felirat_rajzolas(&f(), &[b]);
        let p: Vec<(u32, u32)> = kep
            .enumerate_pixels()
            .filter(|(_, _, p)| p[0] > 128)
            .map(|(x, y, _)| (x, y))
            .collect();
        let szel = kiterjedes(p.iter().map(|p| p.0));
        let mag = kiterjedes(p.iter().map(|p| p.1));
        assert!(mag > szel, "szel={szel} mag={mag}");
        let kk: Vec<RgbImage> = [0, 1, 2]
            .iter()
            .map(|i| {
                let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.3, 0.3);
                (b.meret, b.forgatas, b.elrendezes) = (48.0 / 360.0, 0.5, i << 8);
                felirat_rajzolas(&f(), &[b])
            })
            .collect();
        let (x0, y0) = sp(&kk[0]);
        for kep in &kk[1..] {
            let (x, y) = sp(kep);
            assert!(
                (x - x0).abs() < 3.0 && (y - y0).abs() < 3.0,
                "{x},{y} vs {x0},{y0}"
            );
        }
    }
    #[test]
    fn a_korvonal_leptek_csak_a_korvonalat_szelesiti_814() {
        let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.2, 0.2);
        (b.meret, b.korvonal_vastagsag, b.korvonal_argb) = (48.0 / 360.0, 1.0, 0xffff_0000);
        b.kitolto_argb = 0xff00_ff00;
        let blokkok = [b];
        let egyszeres = felirat_rajzolas(&f(), &blokkok);
        assert_eq!(felirat_rajzolas_leptekkel(&f(), &blokkok, 1.0), egyszeres);
        let db = |k: &RgbImage, c: usize| k.pixels().filter(|p| p[c] > 128).count();
        let dupla = felirat_rajzolas_leptekkel(&f(), &blokkok, 2.0);
        assert!(db(&dupla, 0) > db(&egyszeres, 0) * 3 / 2, "körvonal");
        assert_eq!(db(&dupla, 1), db(&egyszeres, 1), "kitöltés");
    }
    #[test]
    fn hibas_bemenet_nem_rajzol_724() {
        for (meret, x, y, forg) in [
            (f64::INFINITY, 0.1, 0.1, 0.0),
            (f64::NAN, 0.1, 0.1, 0.0),
            (1e30, 0.1, 0.1, 0.0),
            (0.1, f64::NAN, 0.1, 0.0),
            (0.1, 0.1, f64::INFINITY, 0.0),
            (0.1, 0.1, 0.1, f64::NAN),
            (-1.0, 0.1, 0.1, 0.0),
        ] {
            let mut b = SzovegBlokk::uj("Felirat".to_owned(), x, y);
            (b.meret, b.forgatas) = (meret, forg);
            assert_eq!(felirat_rajzolas(&f(), &[b]), f());
        }
        let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.1, 0.1);
        b.atlatszosag = f64::NAN;
        assert_eq!(felirat_rajzolas(&f(), &[b]), f());
        // Open Sans betűvel rajzol, az alfabájt nem számít: a várt kép az
        // alfabájtban eltérő, egyébként azonos blokk képe.
        let mut b = SzovegBlokk::uj("Felirat".to_owned(), 0.1, 0.1);
        b.betutipus = "Open Sans".to_owned();
        b.kitolto_argb = 0x00ff_0000;
        let mut vart = b.clone();
        vart.kitolto_argb = 0xffff_0000;
        assert_eq!(
            felirat_rajzolas(&f(), &[b]),
            felirat_rajzolas(&f(), &[vart])
        );
    }
}
