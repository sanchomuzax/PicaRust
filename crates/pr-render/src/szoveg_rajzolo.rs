//! Szövegraszterező memóriából: kitöltés, körvonal, csak körvonal,
//! félkövér, dőlt, mért aláhúzás, többsoros igazítás, forgatás és
//! átlátszóság (#751). A csomag nem végez lemezműveletet.

use super::szoveg_betu_ttf::TtfForras;
pub use super::szoveg_betu_ttf::{ttf_betuk_adat, BetuAdat};
use image::{Rgba, RgbaImage};

#[path = "szoveg_betukeszlet.rs"]
mod betukeszlet;
#[path = "szoveg_rajzolo_cff.rs"]
mod cff;

use betukeszlet::Keszlet;

/// A hiányzó jelek tartalék betűje, mindkét rajzolási úton.
const TARTALEK_BETU: &[u8] = include_bytes!("../../pr-app/ui/fonts/LiberationSans-Regular.ttf");
const MAX_KEP_OLDAL: u32 = 4096;
const AL_SOROK: usize = 4;
/// A PicasaPy beviteli mezőjének kiemelése: sötétkék háttéren fehér betű.
const KIJELOLES_HATTER: [f32; 3] = [0.0, 0.0, 128.0];
const KIJELOLES_BETU: [f32; 3] = [255.0, 255.0, 255.0];

/// Szöveg rajzolási paraméterei memóriában lévő betűfájlhoz.
pub struct SzovegRajzolasParam<'a> {
    pub tartalom: &'a str,
    pub betu_bajtok: &'a [u8],
    pub subfont: u32,
    pub betu_px: f64,
    pub szintetikus_felkover: bool,
    pub szintetikus_dolt: bool,
    pub alahuzott: bool,
    pub igazitas: u32,
    pub kitolto_rgb: u32,
    pub korvonal_rgb: u32,
    pub korvonal_vastagsag: f64,
    pub csak_korvonal: bool,
    pub atlatszosag: f64,
    pub forgatas: f64,
    /// A szövegkurzor bájteltolása a tartalomban; `None`, ha nem látszik.
    pub kurzor: Option<usize>,
    /// A kijelölt bájtszakasz (kezdet, vég); `None`, ha nincs kijelölés.
    pub kijeloles: Option<(usize, usize)>,
}

/// Kirenderelt szövegkép és az eredeti szövegdoboz mért geometriája.
pub struct RendereltSzoveg {
    pub kep: Option<RgbaImage>,
    pub eltolas_x: i32,
    pub eltolas_y: i32,
    pub doboz_szel: f64,
    pub doboz_mag: f64,
    pub forgatott_szel: f64,
    pub forgatott_mag: f64,
}

fn sokszog_kitoltes(sokszogek: &[Vec<(f64, f64)>], szel: usize, mag: usize) -> Vec<f32> {
    let mut alfa = vec![0.0_f32; szel * mag];
    let mut metszesek: Vec<(f64, i32)> = Vec::new();
    for y in 0..mag {
        for sub in 0..AL_SOROK {
            let sy = y as f64 + (sub as f64 + 0.5) / AL_SOROK as f64;
            metszesek.clear();
            for poli in sokszogek {
                let n = poli.len();
                if n < 3 {
                    continue;
                }
                for i in 0..n {
                    let (x0, y0) = poli[i];
                    let (x1, y1) = poli[(i + 1) % n];
                    if (y0 <= sy && y1 > sy) || (y1 <= sy && y0 > sy) {
                        let mx = x0 + (sy - y0) * (x1 - x0) / (y1 - y0);
                        let irany = if y1 > y0 { 1 } else { -1 };
                        metszesek.push((mx, irany));
                    }
                }
            }
            if metszesek.is_empty() {
                continue;
            }
            metszesek.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut kanyar = 0_i32;
            let mut szakasz_kezdet = 0.0_f64;
            for &(mx, irany) in &metszesek {
                let volt_bent = kanyar != 0;
                kanyar += irany;
                let most_bent = kanyar != 0;
                if !volt_bent && most_bent {
                    szakasz_kezdet = mx;
                } else if volt_bent && !most_bent && mx > szakasz_kezdet {
                    fedezet_hozzaad(
                        &mut alfa[y * szel..(y + 1) * szel],
                        szel,
                        szakasz_kezdet,
                        mx,
                        1.0 / AL_SOROK as f32,
                    );
                }
            }
        }
    }
    alfa
}

fn fedezet_hozzaad(sor: &mut [f32], szel: usize, x0: f64, x1: f64, suly: f32) {
    let bal = (x0.floor() as isize).max(0) as usize;
    let jobb = (x1.ceil() as isize).min(szel as isize).max(0) as usize;
    for (px, cella) in sor.iter_mut().enumerate().take(jobb).skip(bal) {
        let lo = x0.max(px as f64);
        let hi = x1.min((px + 1) as f64);
        if hi > lo {
            *cella = (*cella + (hi - lo) as f32 * suly).min(1.0);
        }
    }
}

/// A szakasz egyik tengely menti, `sugar`-ral bővített képpont-tartománya a képen
/// belül; `None`, ha a szakasz ezen a tengelyen teljesen a képen kívül van.
fn kepen_beluli(a: f64, b: f64, sugar: f64, meret: usize) -> Option<(usize, usize)> {
    let min = ((a.min(b) - sugar).floor() as isize).max(0);
    let max = ((a.max(b) + sugar).ceil() as isize).min(meret as isize - 1);
    (min <= max).then_some((min as usize, max as usize))
}

fn korvonal_raszter(
    sokszogek: &[Vec<(f64, f64)>],
    szel: usize,
    mag: usize,
    fel_szel: f64,
) -> Vec<f32> {
    let mut alfa = vec![0.0_f32; szel * mag];
    let sugar = fel_szel + 0.5;
    let sugar_negyzet = sugar * sugar;
    for poli in sokszogek {
        let n = poli.len();
        if n < 2 {
            continue;
        }
        for i in 0..n {
            let (ax, ay) = poli[i];
            let (bx, by) = poli[(i + 1) % n];
            // A teljesen a képen kívüli szakasz tartománya üres; negatív határból előjel
            // nélküli szám lenne, és a ciklus gyakorlatilag nem érne véget.
            let Some((min_x, max_x)) = kepen_beluli(ax, bx, sugar, szel) else {
                continue;
            };
            let Some((min_y, max_y)) = kepen_beluli(ay, by, sugar, mag) else {
                continue;
            };
            let dx = bx - ax;
            let dy = by - ay;
            let l2 = dx * dx + dy * dy;
            for py in min_y..=max_y {
                let cy = py as f64 + 0.5;
                for px in min_x..=max_x {
                    let cx = px as f64 + 0.5;
                    let t = if l2 <= 1e-12 {
                        0.0
                    } else {
                        (((cx - ax) * dx + (cy - ay) * dy) / l2).clamp(0.0, 1.0)
                    };
                    let d2 = (cx - (ax + t * dx)).powi(2) + (cy - (ay + t * dy)).powi(2);
                    if d2 <= sugar_negyzet {
                        let cov = ((sugar - d2.sqrt()).clamp(0.0, 1.0)) as f32;
                        let idx = py * szel + px;
                        if cov > alfa[idx] {
                            alfa[idx] = cov;
                        }
                    }
                }
            }
        }
    }
    alfa
}

fn rgb_komponensek(rgb: u32) -> [f32; 3] {
    [
        ((rgb >> 16) & 0xff) as f32,
        ((rgb >> 8) & 0xff) as f32,
        (rgb & 0xff) as f32,
    ]
}

/// A kijelölt szakasz soronkénti téglalapjai (bal, felső, jobb, alsó) a
/// szövegdoboz bal felső sarkához képest.
fn kijeloles_teglalapok(
    tartalom: &str,
    (tol, ig): (usize, usize),
    sor_magassag: f64,
    sor_bal: impl Fn(usize) -> f64,
    elore: impl Fn(&str) -> f64,
) -> Vec<[f64; 4]> {
    let mut kezdet = 0;
    let mut eredmeny = Vec::new();
    for (sor_idx, nyers) in tartalom.split('\n').enumerate() {
        let sor = nyers.strip_suffix('\r').unwrap_or(nyers);
        let (a, b) = (tol.max(kezdet), ig.min(kezdet + sor.len()));
        if a < b {
            if let (Some(eleje), Some(vege)) = (sor.get(..a - kezdet), sor.get(..b - kezdet)) {
                let teto = sor_idx as f64 * sor_magassag;
                let bal = sor_bal(sor_idx);
                // a Qt a kiemelést kifelé kerekíti egész képpontra
                eredmeny.push([
                    (bal + elore(eleje)).floor(),
                    teto,
                    (bal + elore(vege)).ceil(),
                    teto + sor_magassag,
                ]);
            }
        }
        kezdet += nyers.len() + 1;
    }
    eredmeny
}

/// A kijelölés rétege a kész képpont fölött: `s` a kiemelés fedése, `betu` a
/// benne lévő jelé. A Qt mezője ezt tömören, saját színeivel rajzolja.
fn kijeloles_reteg(rgb: [f32; 3], alfa: f32, s: f32, betu: f32) -> ([f32; 3], f32) {
    if s <= 1e-6 {
        return (rgb, alfa);
    }
    let uj_alfa = alfa * (1.0 - s) + s;
    let szin = std::array::from_fn(|i| {
        let kiemelt = KIJELOLES_HATTER[i] + (KIJELOLES_BETU[i] - KIJELOLES_HATTER[i]) * betu;
        (rgb[i] * alfa * (1.0 - s) + kiemelt * s) / uj_alfa
    });
    (szin, uj_alfa)
}

/// A sorok mért geometriája, a raszterizáláshoz és a találathoz közösen.
struct Meres<'a> {
    betu_px: f64,
    keszlet: Keszlet<'a>,
    ascent: f64,
    sor_magassag: f64,
    sorok: Vec<&'a str>,
    felkover_eltolas: f64,
    sor_szelessegek: Vec<f64>,
    doboz_szel: f64,
    doboz_mag: f64,
}

fn meres<'a>(ttf: TtfForras<'a>, p: &SzovegRajzolasParam<'a>) -> Meres<'a> {
    let betu_px = p.betu_px.max(1.0);
    let skala = betu_px / f64::from(ttf.units_per_em());
    let (asc, desc, _, _) = ttf.metrikak();
    let keszlet = Keszlet::uj(p.betu_bajtok, p.subfont, ttf, betu_px);
    let ascent = f64::from(asc) * skala;
    // A Qt beviteli mezőjének sormagassága: az ascent és a descent külön
    // felfelé kerekítve (a PicasaPy kerete ehhez méretezett).
    let descent = -f64::from(desc) * skala;
    let sor_magassag = ascent.ceil() + descent.ceil();

    let tartalom: &'a str = p.tartalom;
    let sorok: Vec<&'a str> = if tartalom.is_empty() {
        vec![""]
    } else {
        tartalom
            .split('\n')
            .map(|s| s.strip_suffix('\r').unwrap_or(s))
            .collect()
    };
    let felkover_eltolas = if p.szintetikus_felkover {
        (betu_px * 0.045).max(0.8)
    } else {
        0.0
    };
    let mut sor_szelessegek = Vec::with_capacity(sorok.len());
    for sor in &sorok {
        let (_, mut sz) = keszlet.sor(sor);
        if sz > 0.0 {
            sz += felkover_eltolas;
        }
        sor_szelessegek.push(sz);
    }

    let doboz_szel = sor_szelessegek.iter().copied().fold(0.0_f64, f64::max);
    let doboz_mag = sor_magassag * sorok.len() as f64;
    Meres {
        betu_px,
        keszlet,
        ascent,
        sor_magassag,
        sorok,
        felkover_eltolas,
        sor_szelessegek,
        doboz_szel,
        doboz_mag,
    }
}

/// Az aláhúzás mélysége és vastagsága a betűméret hányadaként; a betű saját
/// adata, ennek híján becslés.
pub(crate) fn alahuzas_hanyadok(bajtok: &[u8], subfont: u32) -> (f64, f64) {
    betukeszlet::alahuzas_meretek(bajtok, subfont).unwrap_or((0.10, 1.0 / 14.0))
}

/// A szövegdoboz (elforgatás előtti) szélessége és magassága, raszterizálás nélkül.
pub fn szoveg_meret(p: &SzovegRajzolasParam<'_>) -> (f64, f64) {
    let Some(ttf) = TtfForras::betolt(p.betu_bajtok, p.subfont) else {
        return cff::szoveg_meret(p);
    };
    let m = meres(ttf, p);
    (m.doboz_szel, m.doboz_mag)
}

/// Szövegblokk kirajzolása és mérése; üres vagy rajzolatlan állapotnál `kep: None`.
pub fn szoveg_rendereles(p: &SzovegRajzolasParam<'_>) -> RendereltSzoveg {
    let Some(ttf) = TtfForras::betolt(p.betu_bajtok, p.subfont) else {
        return cff::szoveg_rendereles(p);
    };
    let Meres {
        betu_px,
        keszlet,
        ascent,
        sor_magassag,
        sorok,
        felkover_eltolas,
        sor_szelessegek,
        doboz_szel,
        doboz_mag,
    } = meres(ttf, p);
    let cos_t = p.forgatas.cos();
    let sin_t = p.forgatas.sin();
    let forgatott_szel = doboz_szel * cos_t.abs() + doboz_mag * sin_t.abs();
    let forgatott_mag = doboz_szel * sin_t.abs() + doboz_mag * cos_t.abs();

    // A PicasaPy körvonaltolla: round(v * 8) képpont.
    let toll = (p.korvonal_vastagsag * 8.0).round_ties_even().max(0.0);
    let van_korvonal = toll > 0.0;
    let kitoltes_lathato = !p.csak_korvonal || !van_korvonal;
    let van_rajz = doboz_szel > 0.0 && (kitoltes_lathato || van_korvonal);
    if !van_rajz && p.kurzor.is_none() {
        let igazitas_eltolas = if p.forgatas != 0.0 {
            0
        } else if p.igazitas == 1 {
            -(doboz_szel / 2.0).round() as i32
        } else if p.igazitas == 2 {
            -(doboz_szel.round() as i32)
        } else {
            0
        };
        return RendereltSzoveg {
            kep: None,
            eltolas_x: igazitas_eltolas,
            eltolas_y: 0,
            doboz_szel,
            doboz_mag,
            forgatott_szel,
            forgatott_mag,
        };
    }

    let mut poli_lista = Vec::new();
    let mut alahuzas_lista = Vec::new();
    let (alahuzas_le, alahuzas_vastag) = alahuzas_hanyadok(p.betu_bajtok, p.subfont);
    for (sor_idx, (sor, &sor_szel)) in sorok.iter().zip(&sor_szelessegek).enumerate() {
        let sor_x0 = match p.igazitas {
            1 => (doboz_szel - sor_szel) / 2.0,
            2 => doboz_szel - sor_szel,
            _ => 0.0,
        };
        // Az alapvonal egész képpontra esik, mint a Qt-ben.
        let alapvonal_y = sor_idx as f64 * sor_magassag + ascent.round();
        for jel in keszlet.sor(sor).0 {
            let (konturok, skala) = keszlet.konturok(&jel);
            for mut kontur in konturok {
                for (kx, ky) in &mut kontur {
                    let mut x = sor_x0 + jel.x + *kx * skala;
                    let y = alapvonal_y - *ky * skala;
                    if p.szintetikus_dolt {
                        x += (alapvonal_y - y) * 0.20;
                    }
                    *kx = x;
                    *ky = y;
                }
                poli_lista.push(kontur);
            }
        }
        if p.alahuzott && sor_szel > 0.0 {
            let v_vastag = (betu_px * alahuzas_vastag).max(1.0);
            let v_teto = alapvonal_y + (betu_px * alahuzas_le).max(1.0);
            alahuzas_lista.push(vec![
                (sor_x0, v_teto),
                (sor_x0 + sor_szel, v_teto),
                (sor_x0 + sor_szel, v_teto + v_vastag),
                (sor_x0, v_teto + v_vastag),
            ]);
        }
    }

    let fel_korvonal = if van_korvonal { toll / 2.0 } else { 0.0 };
    let dolt_tullepes = if p.szintetikus_dolt {
        (ascent * 0.22).ceil() as i32
    } else {
        0
    };
    let pad = fel_korvonal.ceil() as i32 + dolt_tullepes + (felkover_eltolas.ceil() as i32) + 4;
    let img_szel = ((forgatott_szel.ceil() as u32) + (pad as u32) * 2).clamp(1, MAX_KEP_OLDAL);
    let img_mag = ((forgatott_mag.ceil() as u32) + (pad as u32) * 2).clamp(1, MAX_KEP_OLDAL);

    // A kurzor egy képpont széles, a sor tetejétől az aljáig ér.
    let mut kurzor_lista: Vec<Vec<(f64, f64)>> = p
        .kurzor
        .map(|hely| {
            let elotte = p
                .tartalom
                .get(..hely.min(p.tartalom.len()))
                .unwrap_or(p.tartalom);
            let sor_idx = elotte.matches('\n').count().min(sorok.len() - 1);
            let sor_eleje = elotte.rfind('\n').map_or(0, |i| i + 1);
            let elore = keszlet.sor(elotte[sor_eleje..].trim_end_matches('\r')).1;
            let sor_x0 = match p.igazitas {
                1 => (doboz_szel - sor_szelessegek[sor_idx]) / 2.0,
                2 => doboz_szel - sor_szelessegek[sor_idx],
                _ => 0.0,
            };
            let x = (sor_x0 + elore).round();
            let teto = sor_idx as f64 * sor_magassag;
            let alj = teto + sor_magassag;
            vec![vec![(x, teto), (x + 1.0, teto), (x + 1.0, alj), (x, alj)]]
        })
        .unwrap_or_default();

    let mut kijeloles_lista: Vec<Vec<(f64, f64)>> = p
        .kijeloles
        .map(|szakasz| {
            let sor_bal = |i: usize| match p.igazitas {
                1 => (doboz_szel - sor_szelessegek[i]) / 2.0,
                2 => doboz_szel - sor_szelessegek[i],
                _ => 0.0,
            };
            let elore = |resz: &str| keszlet.sor(resz).1;
            kijeloles_teglalapok(p.tartalom, szakasz, sor_magassag, sor_bal, elore)
                .into_iter()
                .map(|[x0, y0, x1, y1]| vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
                .collect()
        })
        .unwrap_or_default();

    let cx0 = doboz_szel / 2.0;
    let cy0 = doboz_mag / 2.0;
    let cel_cx = pad as f64 + forgatott_szel / 2.0;
    let cel_cy = pad as f64 + forgatott_mag / 2.0;
    let pont_atvisz = |(x, y): (f64, f64)| -> (f64, f64) {
        let dx = x - cx0;
        let dy = y - cy0;
        (
            cel_cx + dx * cos_t - dy * sin_t,
            cel_cy + dx * sin_t + dy * cos_t,
        )
    };
    for poli in &mut poli_lista {
        for pont in poli {
            *pont = pont_atvisz(*pont);
        }
    }
    for poli in alahuzas_lista
        .iter_mut()
        .chain(&mut kurzor_lista)
        .chain(&mut kijeloles_lista)
    {
        for pont in poli {
            *pont = pont_atvisz(*pont);
        }
    }

    let (szel, mag) = (img_szel as usize, img_mag as usize);
    let eltolt_lista = (p.szintetikus_felkover && (kitoltes_lathato || van_korvonal)).then(|| {
        let tol_x = felkover_eltolas * cos_t;
        let tol_y = felkover_eltolas * sin_t;
        let mut eltolt = poli_lista.clone();
        for poli in &mut eltolt {
            for (x, y) in poli {
                *x += tol_x;
                *y += tol_y;
            }
        }
        eltolt
    });
    let mut fill_alfa = if kitoltes_lathato || (van_korvonal && eltolt_lista.is_some()) {
        sokszog_kitoltes(&poli_lista, szel, mag)
    } else {
        vec![0.0_f32; szel * mag]
    };
    if let Some(eltolt) = &eltolt_lista {
        let masodik = sokszog_kitoltes(eltolt, szel, mag);
        for (a, b) in fill_alfa.iter_mut().zip(masodik) {
            if b > *a {
                *a = b;
            }
        }
    }
    let stroke_alfa = if van_korvonal {
        if !kitoltes_lathato && eltolt_lista.is_some() {
            let tg = cff::maszk_tagitas(&fill_alfa, szel, mag, fel_korvonal as f32);
            let bel = cff::maszk_szukites(&fill_alfa, szel, mag, fel_korvonal as f32);
            tg.iter()
                .zip(bel)
                .map(|(k, b)| (k - b).clamp(0.0, 1.0))
                .collect()
        } else {
            let mut alap = korvonal_raszter(&poli_lista, szel, mag, fel_korvonal);
            if let Some(eltolt) = &eltolt_lista {
                let masodik = korvonal_raszter(eltolt, szel, mag, fel_korvonal);
                for (a, b) in alap.iter_mut().zip(masodik) {
                    if b > *a {
                        *a = b;
                    }
                }
            }
            alap
        }
    } else {
        vec![0.0_f32; szel * mag]
    };
    if !kitoltes_lathato {
        fill_alfa.fill(0.0);
    }
    let alahuzas_alfa = if !alahuzas_lista.is_empty() {
        sokszog_kitoltes(&alahuzas_lista, szel, mag)
    } else {
        vec![0.0_f32; szel * mag]
    };
    let kurzor_alfa = if !kurzor_lista.is_empty() {
        sokszog_kitoltes(&kurzor_lista, szel, mag)
    } else {
        vec![0.0_f32; szel * mag]
    };

    let kijeloles_alfa = if !kijeloles_lista.is_empty() {
        sokszog_kitoltes(&kijeloles_lista, szel, mag)
    } else {
        vec![0.0_f32; szel * mag]
    };

    let korvonal = rgb_komponensek(p.korvonal_rgb);
    let kitolto = if p.csak_korvonal {
        korvonal
    } else {
        rgb_komponensek(p.kitolto_rgb)
    };
    let alahuzas_szin = if p.csak_korvonal { korvonal } else { kitolto };
    let global_alfa = p.atlatszosag.clamp(0.0, 1.0) as f32;
    let mut kep = RgbaImage::new(img_szel, img_mag);
    for (idx, pixel) in kep.pixels_mut().enumerate() {
        let fa = fill_alfa[idx];
        let sa = stroke_alfa[idx];
        // A kurzor az aláhúzással azonos színű fedőréteg.
        let ua = alahuzas_alfa[idx].max(kurzor_alfa[idx]);
        let alap_a = fa + sa * (1.0 - fa);
        let (mut r, mut g, mut b, mut a) = if alap_a > 1e-6 {
            let w_s = sa * (1.0 - fa);
            (
                (kitolto[0] * fa + korvonal[0] * w_s) / alap_a,
                (kitolto[1] * fa + korvonal[1] * w_s) / alap_a,
                (kitolto[2] * fa + korvonal[2] * w_s) / alap_a,
                alap_a,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        if ua > 1e-6 {
            let uj_a = ua + a * (1.0 - ua);
            if uj_a > 1e-6 {
                let w_a = a * (1.0 - ua);
                r = (alahuzas_szin[0] * ua + r * w_a) / uj_a;
                g = (alahuzas_szin[1] * ua + g * w_a) / uj_a;
                b = (alahuzas_szin[2] * ua + b * w_a) / uj_a;
                a = uj_a;
            }
        }
        // a kurzor a kijelölés szélén is látszik
        let s = kijeloles_alfa[idx] * (1.0 - kurzor_alfa[idx]);
        let betu = if kitoltes_lathato { fa } else { sa };
        let ([r, g, b], a) =
            kijeloles_reteg([r, g, b], a * global_alfa, s, betu.max(alahuzas_alfa[idx]));
        let vegso_a = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        if vegso_a == 0 {
            *pixel = Rgba([0, 0, 0, 0]);
        } else {
            *pixel = Rgba([
                r.round().clamp(0.0, 255.0) as u8,
                g.round().clamp(0.0, 255.0) as u8,
                b.round().clamp(0.0, 255.0) as u8,
                vegso_a,
            ]);
        }
    }

    let igazitas_eltolas = if p.forgatas != 0.0 {
        0
    } else if p.igazitas == 1 {
        -(doboz_szel / 2.0).round() as i32
    } else if p.igazitas == 2 {
        -(doboz_szel.round() as i32)
    } else {
        0
    };
    RendereltSzoveg {
        kep: Some(kep),
        eltolas_x: igazitas_eltolas - pad,
        eltolas_y: -pad,
        doboz_szel,
        doboz_mag,
        forgatott_szel,
        forgatott_mag,
    }
}

#[cfg(test)]
mod tesztek {
    use super::{kepen_beluli, korvonal_raszter, szoveg_rendereles, SzovegRajzolasParam};
    use ab_glyph::{Font, FontRef};

    fn szelesseg(betuk: &[u8], tartalom: &str) -> f64 {
        szoveg_rendereles(&SzovegRajzolasParam {
            tartalom,
            betu_bajtok: betuk,
            subfont: 0,
            betu_px: 48.0,
            szintetikus_felkover: false,
            szintetikus_dolt: false,
            alahuzott: false,
            igazitas: 0,
            kitolto_rgb: 0xffffff,
            korvonal_rgb: 0,
            korvonal_vastagsag: 0.0,
            csak_korvonal: false,
            atlatszosag: 1.0,
            forgatas: 0.0,
            kurzor: None,
            kijeloles: None,
        })
        .doboz_szel
    }

    #[test]
    fn tdd751_az_alahuzas_a_betufajl_post_tablaja_szerint() {
        assert_eq!(
            super::betukeszlet::alahuzas_meretek(super::TARTALEK_BETU, 0),
            Some((67.0 / 2048.0, 150.0 / 2048.0))
        );
        assert_eq!(super::betukeszlet::alahuzas_meretek(b"nem betu", 0), None);
    }

    #[test]
    fn tdd751_a_kepen_kivuli_szakasz_tartomanya_ures() {
        // a bal vagy a felső szél előtt: ebből lett a véget nem érő ciklus
        assert_eq!(kepen_beluli(-30.0, -20.0, 1.5, 10), None);
        assert_eq!(kepen_beluli(20.0, 30.0, 1.5, 10), None);
        assert_eq!(kepen_beluli(-3.0, 2.0, 1.5, 10), Some((0, 4)));
        assert_eq!(kepen_beluli(8.0, 30.0, 1.5, 10), Some((6, 9)));
    }

    #[test]
    fn tdd751_a_kepen_tulnyulo_betu_korvonala_csak_a_belso_reszt_rajzolja() {
        let kint = vec![(-30.0, -30.0), (-20.0, -30.0), (-20.0, -20.0)];
        let bent = vec![(3.0, 3.0), (6.0, 3.0), (6.0, 6.0)];
        let egyutt = korvonal_raszter(&[kint, bent.clone()], 10, 10, 0.5);
        assert_eq!(egyutt, korvonal_raszter(&[bent], 10, 10, 0.5));
        assert!(egyutt.iter().any(|alfa| *alfa > 0.0));
    }

    #[test]
    fn tdd751_a_cff_otf_betutipus_lathato_feliratot_rajzol() {
        let bajtok = include_bytes!("../testadatok/Cantarell-VF.otf");
        let rajz = szoveg_rendereles(&SzovegRajzolasParam {
            tartalom: "OTF",
            betu_bajtok: bajtok,
            subfont: 0,
            betu_px: 32.0,
            szintetikus_felkover: false,
            szintetikus_dolt: false,
            alahuzott: false,
            igazitas: 0,
            kitolto_rgb: 0xffffff,
            korvonal_rgb: 0,
            korvonal_vastagsag: 0.0,
            csak_korvonal: false,
            atlatszosag: 1.0,
            forgatas: 0.0,
            kurzor: None,
            kijeloles: None,
        });
        let festett = rajz.kep.map_or(0, |kep| {
            kep.pixels()
                .filter(|p| p.0[3] > 200 && p.0[0] > 200)
                .count()
        });
        assert!(
            festett > 50,
            "a CFF kontúrú OTF-ből szöveg kirajzolható: {festett} fehér képpont"
        );
    }

    #[test]
    fn tdd751_a_betukoz_az_em_merethez_igazodik() -> Result<(), String> {
        let bajtok: &[u8] = include_bytes!("../../pr-app/ui/fonts/LiberationSans-Regular.ttf");
        let betu = FontRef::try_from_slice(bajtok).map_err(|h| h.to_string())?;
        let egyseg = betu.units_per_em().ok_or("nincs em-méret")?;
        let (a, v) = (betu.glyph_id('A'), betu.glyph_id('V'));
        let kern = betu.kern_unscaled(a, v);
        assert!(kern < 0.0, "az AV pár összébb kerül: {kern}");
        let vart = betu.h_advance_unscaled(a) + betu.h_advance_unscaled(v) + kern;
        let vart = f64::from(vart) * 48.0 / f64::from(egyseg);
        let kapott = szelesseg(bajtok, "AV");
        assert!(
            (kapott - vart).abs() < 0.001,
            "{kapott} helyett {vart} várt"
        );
        Ok(())
    }

    #[test]
    fn tdd751_a_hianyzo_jel_a_tartalek_betubol_jon_a_ttf_uton() {
        // az Open Sansban nincs nyíl, a tartalék Liberation Sansban van
        let open: &[u8] = include_bytes!("../../pr-app/ui/fonts/OpenSans-Regular.ttf");
        let tartalek: &[u8] = include_bytes!("../../pr-app/ui/fonts/LiberationSans-Regular.ttf");
        assert_eq!(szelesseg(open, "\u{2192}"), szelesseg(tartalek, "\u{2192}"));
    }

    #[test]
    fn tdd751_a_cff_betu_merete_az_em_meret() -> Result<(), String> {
        let bajtok: &[u8] = include_bytes!("../testadatok/Cantarell-VF.otf");
        let betu = FontRef::try_from_slice(bajtok).map_err(|h| h.to_string())?;
        let egyseg = betu.units_per_em().ok_or("nincs em-méret")?;
        let vart = f64::from(betu.h_advance_unscaled(betu.glyph_id('O'))) * 48.0;
        let vart = vart / f64::from(egyseg);
        let kapott = szelesseg(bajtok, "O");
        assert!((kapott - vart).abs() < 0.01, "{kapott} helyett {vart} várt");
        Ok(())
    }

    #[test]
    fn tdd751_a_kerneles_csokkenti_az_av_betukozet() {
        let betuk = include_bytes!("../../pr-app/ui/fonts/LiberationSans-Regular.ttf");
        assert!(
            szelesseg(betuk, "AV") < szelesseg(betuk, "A") + szelesseg(betuk, "V"),
            "a PicasaPy Qt mérése az AV betűpárt közelebb húzza"
        );
    }
}
