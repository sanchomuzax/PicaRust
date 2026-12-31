// A PicasaPy Fókusznagyítás effektje a teljes renderelési lánc paramétereivel.

use super::_effekt_radblur::{ellenoriz_fokuszpont, hibas_parameter, szam_param};

pub const NEV: &str = "focalzoom";
pub const LANC_NEV: &str = "FocalZoom";

const ALAP_X: f64 = 0.5;
const ALAP_Y: f64 = 0.5;
const ALAP_IMPACT: f64 = 50.0;
const ALAP_RADIUS: f64 = 50.0;
const ALAP_HARDNESS: f64 = 50.0;
const ALAP_FADE: f64 = 0.0;
const RADIUS_MIN: f64 = 10.0;
const HARDNESS_OSZTO: f64 = 101.0;
const MINTA_ALAP: usize = 5;
const MINTA_MAX: usize = 30;
const ELTOLAS_OSZTO: f64 = 200.0;
const MINTA_SULY: u32 = 38;
const AKKUMULATOR_SULY: u32 = 217;
const I64_FELSO_HATAR: f64 = 9_223_372_036_854_775_808.0;

struct ZoomLepes {
    kezdo_x: usize,
    kezdo_y: usize,
    x_indexek: Vec<usize>,
    y_indexek: Vec<i64>,
    ervenyes_sorok: Vec<bool>,
}

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let x = szam_param(parameterek, 0, ALAP_X, NEV, "érvénytelen paraméter")?;
    let y = szam_param(parameterek, 1, ALAP_Y, NEV, "érvénytelen paraméter")?;
    let impact = szam_param(parameterek, 2, ALAP_IMPACT, NEV, "érvénytelen paraméter")?;
    let radius_szazalek = szam_param(parameterek, 3, ALAP_RADIUS, NEV, "érvénytelen paraméter")?;
    let hardness = szam_param(parameterek, 4, ALAP_HARDNESS, NEV, "érvénytelen paraméter")?;
    let fade = szam_param(parameterek, 5, ALAP_FADE, NEV, "érvénytelen paraméter")?;

    ellenoriz_fokuszpont(x, y, parameterek, NEV)?;
    if !impact.is_finite() || impact < 0.0 {
        return Err(hiba(NEV, parameterek.get(2)));
    }

    let radius = dinamikus_sugar(kep.width(), kep.height(), radius_szazalek);
    if hardness < 0.0 {
        return Err(hiba(NEV, parameterek.get(4)));
    }
    if fade < 0.0 {
        return Err(hiba(NEV, parameterek.get(5)));
    }

    let elmosott = zoom_elmosas(kep, x, y, impact, parameterek.get(2))?;

    if fade.is_nan() {
        return Ok(image::RgbImage::from_pixel(
            kep.width(),
            kep.height(),
            image::Rgb([0, 0, 0]),
        ));
    }
    if radius.is_nan() || hardness.is_nan() {
        return Ok(kep.clone());
    }

    let sulya = (1.0 - fade / 100.0).clamp(0.0, 1.0) as f32;
    let maszk = fokusz_maszk(kep.width(), kep.height(), x, y, radius, hardness, false);
    let mut eredmeny = image::RgbImage::new(kep.width(), kep.height());
    for (index, (forras_pixel, cel)) in kep.pixels().zip(eredmeny.pixels_mut()).enumerate() {
        let maszk_bajt = i32::from(maszk[index]);
        for csatorna in 0..3 {
            let alap = i32::from(forras_pixel[csatorna]);
            let felso = i32::from(elmosott[index][csatorna]);
            let fokuszalt = (felso * maszk_bajt + alap * (255 - maszk_bajt)) / 255;
            let ertek = alap as f32 + sulya * (fokuszalt as f32 - alap as f32);
            cel[csatorna] = ertek.round_ties_even().clamp(0.0, 255.0) as u8;
        }
    }
    Ok(eredmeny)
}

pub(super) fn hiba(effekt: &str, nyers: Option<&String>) -> crate::Hiba {
    hibas_parameter(effekt, nyers, "érvénytelen paraméter")
}

pub(super) fn dinamikus_sugar(szelesseg: u32, magassag: u32, szazalek: f64) -> f64 {
    let t = szazalek.clamp(0.0, 100.0);
    let minimum = RADIUS_MIN as f32;
    let maximum = (f64::from(szelesseg.min(magassag)) / 2.0) as f32;
    f64::from(minimum) + (f64::from(maximum) - f64::from(minimum)) * t / 100.0
}

pub(super) fn fokusz_maszk(
    szelesseg: u32,
    magassag: u32,
    x: f64,
    y: f64,
    radius: f64,
    hardness: f64,
    reverse: bool,
) -> Vec<u8> {
    let hard = hardness.clamp(0.0, 100.0) / HARDNESS_OSZTO;
    let belso_eredeti = radius * hard;
    let kulso_eredeti = radius * (2.0 - hard);
    let belso = belso_eredeti as f32;
    let kulso = kulso_eredeti as f32;
    let kulonbseg = (kulso_eredeti - belso_eredeti) as f32;
    let fokusz_x = (x * f64::from(szelesseg)) as f32;
    let fokusz_y = (y * f64::from(magassag)) as f32;
    let mut maszk = Vec::with_capacity((szelesseg as usize) * (magassag as usize));

    for py in 0..magassag {
        let dy = (py as f32 + 0.5_f32) - fokusz_y;
        for px in 0..szelesseg {
            let dx = (px as f32 + 0.5_f32) - fokusz_x;
            let tavolsag = dx.hypot(dy);
            let arany = if kulso <= belso {
                if tavolsag >= belso { 1.0_f32 } else { 0.0_f32 }
            } else {
                ((tavolsag - belso) / kulonbseg).clamp(0.0, 1.0)
            };
            let alpha = if reverse { 1.0_f32 - arany } else { arany };
            maszk.push((alpha * 255.0_f32).round_ties_even() as u8);
        }
    }
    maszk
}

fn zoom_elmosas(
    kep: &image::RgbImage,
    x: f64,
    y: f64,
    impact: f64,
    nyers_impact: Option<&String>,
) -> Result<Vec<[u8; 3]>, crate::Hiba> {
    let (szelesseg, magassag) = kep.dimensions();
    let impact_egesz = impact.trunc();
    let mintak_szama = if impact_egesz >= (MINTA_MAX - MINTA_ALAP) as f64 {
        MINTA_MAX
    } else {
        (impact_egesz as usize) + MINTA_ALAP
    };
    let fokusz_x = (x * f64::from(szelesseg)) as f32;
    let fokusz_y = (y * f64::from(magassag)) as f32;
    let mut lepesek = Vec::with_capacity(mintak_szama);

    for k in (1..=mintak_szama).rev() {
        let eltolasi = eltolasi_ertek(szelesseg, impact_egesz, k, mintak_szama);
        let szelesseg_f64 = f64::from(szelesseg);
        let magassag_f64 = f64::from(magassag);
        let arany_x = ((szelesseg_f64 + eltolasi) / szelesseg_f64) as f32;
        let arany_y = ((magassag_f64 + eltolasi) / magassag_f64) as f32;
        let skala_x = (1.0 / f64::from(arany_x)) as f32;
        let skala_y = (1.0 / f64::from(arany_y)) as f32;
        let maradek_x = (eltolasi * (szelesseg_f64 - f64::from(fokusz_x)) / szelesseg_f64) as f32;
        let maradek_y = (eltolasi * (magassag_f64 - f64::from(fokusz_y)) / magassag_f64) as f32;
        let eltol_x = (eltolasi - f64::from(maradek_x)) as f32;
        let eltol_y = (eltolasi - f64::from(maradek_y)) as f32;
        if !skala_x.is_finite() || !skala_y.is_finite() || skala_x == 0.0 || skala_y == 0.0 {
            return Err(hiba(NEV, nyers_impact));
        }

        let kezdo_x = celhatar_kerekit(
            (0.0 - f64::from(eltol_x)) / f64::from(skala_x) - 0.499,
            szelesseg,
            true,
            nyers_impact,
        )?;
        let vege_x = celhatar_kerekit(
            (szelesseg_f64 - f64::from(eltol_x)) / f64::from(skala_x) - 0.499,
            szelesseg,
            false,
            nyers_impact,
        )?;
        let kezdo_y = celhatar_kerekit(
            (0.0 - f64::from(eltol_y)) / f64::from(skala_y) - 0.499,
            magassag,
            true,
            nyers_impact,
        )?;
        let vege_y = celhatar_kerekit(
            (magassag_f64 - f64::from(eltol_y)) / f64::from(skala_y) - 0.499,
            magassag,
            false,
            nyers_impact,
        )?;
        if vege_x <= kezdo_x || vege_y <= kezdo_y {
            continue;
        }
        let kezdo_x = usize::try_from(kezdo_x).map_err(|_| hiba(NEV, nyers_impact))?;
        let kezdo_y = usize::try_from(kezdo_y).map_err(|_| hiba(NEV, nyers_impact))?;
        let oszlopok = usize::try_from(vege_x - kezdo_x as i64)
            .map_err(|_| hiba(NEV, nyers_impact))?;
        let sorok = usize::try_from(vege_y - kezdo_y as i64)
            .map_err(|_| hiba(NEV, nyers_impact))?;

        let bazis_x = (f64::from(skala_x) * (kezdo_x as f64 + 0.5) + f64::from(eltol_x)) as f32;
        let fix_x_kezdet = fixpontos_egesz(f64::from(bazis_x) * 65_536.0, nyers_impact)?;
        let fix_x_lepes = fixpontos_egesz(f64::from(skala_x) * 65_536.0, nyers_impact)?;
        let mut x_indexek: Vec<i64> = (0..oszlopok)
            .map(|index| {
                fix_x_kezdet.wrapping_add((index as i64).wrapping_mul(fix_x_lepes)) >> 16
            })
            .collect();
        while x_indexek
            .last()
            .is_some_and(|index| *index < 0 || *index >= i64::from(szelesseg))
        {
            x_indexek.pop();
        }
        if x_indexek.is_empty() {
            continue;
        }

        let mut y_indexek = Vec::with_capacity(sorok);
        let mut ervenyes_sorok = Vec::with_capacity(sorok);
        for sor in kezdo_y..kezdo_y + sorok {
            let lekepzett = (f64::from(skala_y) * (sor as f64 + 0.5) + f64::from(eltol_y)) as f32;
            let fix_y = fixpontos_egesz(f64::from(lekepzett) * 65_536.0, nyers_impact)?;
            let index = fix_y >> 16;
            ervenyes_sorok.push(index >= 0 && index < i64::from(magassag));
            y_indexek.push(index);
        }
        // A PicasaPy NumPy-indexelése a negatív x-indexet a sor végéről hajtja vissza.
        let x_indexek = x_indexek
            .into_iter()
            .map(|index| x_index_numpy_modon(index, szelesseg, nyers_impact))
            .collect::<Result<Vec<_>, crate::Hiba>>()?;
        lepesek.push(ZoomLepes {
            kezdo_x,
            kezdo_y,
            x_indexek,
            y_indexek,
            ervenyes_sorok,
        });
    }

    let forras: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();
    let mut kimenet = forras.clone();
    for lepes in lepesek {
        let szelesseg_lepes = lepes.x_indexek.len();
        for (sor_index, forras_y) in lepes.y_indexek.iter().copied().enumerate() {
            if !lepes.ervenyes_sorok[sor_index] {
                continue;
            }
            let cel_y = lepes.kezdo_y + sor_index;
            let forras_y = usize::try_from(forras_y)
                .map_err(|_| hiba(NEV, nyers_impact))?;
            let teljes_csoportok = (szelesseg_lepes / 4) * 4;
            let mut oszlop = 0;
            while oszlop < teljes_csoportok {
                let cel_x = lepes.kezdo_x + oszlop;
                let regi = [
                    kimenet[cel_y * szelesseg as usize + cel_x],
                    kimenet[cel_y * szelesseg as usize + cel_x + 1],
                    kimenet[cel_y * szelesseg as usize + cel_x + 2],
                    kimenet[cel_y * szelesseg as usize + cel_x + 3],
                ];
                for sav in 0..4 {
                    let forras_x = lepes.x_indexek[oszlop + sav];
                    let forras_pixel = forras[forras_y * szelesseg as usize + forras_x];
                    let akk = regi[if sav == 2 { 0 } else if sav == 3 { 1 } else { sav }];
                    let cel = &mut kimenet[cel_y * szelesseg as usize + cel_x + sav];
                    for csatorna in 0..3 {
                        cel[csatorna] = ((MINTA_SULY * u32::from(forras_pixel[csatorna])
                            + AKKUMULATOR_SULY * u32::from(akk[csatorna]))
                            >> 8) as u8;
                    }
                }
                oszlop += 4;
            }
            while oszlop < szelesseg_lepes {
                let cel_x = lepes.kezdo_x + oszlop;
                let forras_x = lepes.x_indexek[oszlop];
                let forras_pixel = forras[forras_y * szelesseg as usize + forras_x];
                let cel = &mut kimenet[cel_y * szelesseg as usize + cel_x];
                for csatorna in 0..3 {
                    cel[csatorna] = ((MINTA_SULY * u32::from(forras_pixel[csatorna])
                        + AKKUMULATOR_SULY * u32::from(cel[csatorna]))
                        >> 8) as u8;
                }
                oszlop += 1;
            }
        }
    }
    Ok(kimenet)
}

fn eltolasi_ertek(szelesseg: u32, impact: f64, k: usize, mintak: usize) -> f64 {
    let legnagyobb = python_float_floordiv(
        f64::from(szelesseg) * impact.trunc(),
        ELTOLAS_OSZTO,
    );
    python_float_floordiv(k as f64 * legnagyobb, mintak as f64)
}

fn python_float_floordiv(szamlalo: f64, nevezo: f64) -> f64 {
    let maradek = szamlalo % nevezo;
    let mut hanyados = (szamlalo - maradek) / nevezo;
    if maradek != 0.0 && (nevezo < 0.0) != (maradek < 0.0) {
        hanyados -= 1.0;
    }
    if hanyados == 0.0 {
        hanyados = f64::copysign(0.0, szamlalo / nevezo);
    }

    let mut floordiv = hanyados.floor();
    if hanyados - floordiv > 0.5 {
        floordiv += 1.0;
    }
    floordiv
}

fn egeszre_kerekit(ertek: f64, nyers: Option<&String>) -> Result<i64, crate::Hiba> {
    let kerekitett = ertek.round_ties_even();
    if !kerekitett.is_finite() || kerekitett < i64::MIN as f64 || kerekitett >= I64_FELSO_HATAR {
        return Err(hiba(NEV, nyers));
    }
    Ok(kerekitett as i64)
}

fn celhatar_kerekit(
    ertek: f64,
    maximum: u32,
    kezdo: bool,
    nyers: Option<&String>,
) -> Result<i64, crate::Hiba> {
    let kerekitett = ertek.round_ties_even();
    if !kerekitett.is_finite() {
        return Err(hiba(NEV, nyers));
    }
    let maximum = i64::from(maximum);
    if kezdo {
        if kerekitett <= 0.0 {
            Ok(0)
        } else if kerekitett > maximum as f64 {
            Ok(maximum + 1)
        } else {
            egeszre_kerekit(ertek, nyers)
        }
    } else if kerekitett < 0.0 {
        Ok(-1)
    } else if kerekitett > maximum as f64 {
        Ok(maximum)
    } else {
        egeszre_kerekit(ertek, nyers)
    }
}

fn fixpontos_egesz(ertek: f64, nyers: Option<&String>) -> Result<i64, crate::Hiba> {
    let csonkitott = ertek.trunc();
    if !csonkitott.is_finite() || csonkitott < i64::MIN as f64 || csonkitott >= I64_FELSO_HATAR {
        return Err(hiba(NEV, nyers));
    }
    Ok(csonkitott as i64)
}

fn x_index_numpy_modon(
    index: i64,
    szelesseg: u32,
    nyers_impact: Option<&String>,
) -> Result<usize, crate::Hiba> {
    let szelesseg = i64::from(szelesseg);
    let index = if index < 0 { index + szelesseg } else { index };
    if !(0..szelesseg).contains(&index) {
        return Err(hiba(NEV, nyers_impact));
    }
    usize::try_from(index).map_err(|_| hiba(NEV, nyers_impact))
}

// A PicasaPy 0740144f teljes parse_filters + apply_filters láncának mérései.
// Add meg a PicasaPy 0740144f forrásgyökerét; üres munkakönyvtárból is fut.
// ```sh
// PICASAPY_SRC=/path/to/PicasaPy
// export PYTHONPATH="$PICASAPY_SRC/src" PYTHONDONTWRITEBYTECODE=1
// python3 - <<'PY'
// import array, logging, math, sys, warnings
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// from picasapy.render.focal import zoom_max_offset, zoom_offsets, zoom_sample_count
// logging.disable(logging.CRITICAL)
// warnings.filterwarnings("ignore", category=RuntimeWarning)
// def kep(w, h):
//     y, x = np.indices((h, w), dtype=np.uint32)
//     return np.stack(((x*41+y*23+19)%256, (x*13+y*67+83)%256,
//                      (x*97+y*31+7)%256), axis=-1).astype(np.uint8)
// def ellenorzoosszeg(a):
//     h, s = 0xcbf29ce484222325, 0
//     for i, b in enumerate(a.reshape(-1)):
//         h = ((h ^ int(b)) * 0x100000001b3) & 0xffffffffffffffff
//         s = (s + (i+1) * int(b)) & 0xffffffffffffffff
//     return f"{h:016x}", f"{s:016x}"
// esetek = [
// ("odd_tie_default",7,5,"FocalZoom=1;",[(0,0),(3,2),(6,4),(2,3),(6,0)]), ("even_custom",8,6,"FocalZoom=1,0.625,0.3333333333333333,23,70,73,15;",[(0,0),(7,5),(4,3),(2,1),(7,0)]),
// ("vertical_1x9",1,9,"FocalZoom=1,0.5,0.5,13,40,30,0;",[(0,0),(0,1),(0,4),(0,7),(0,8)]), ("large_1500x1001",1500,1001,"FocalZoom=1,0.371,0.619,11,64.5,68,12;",[(0,0),(1499,1000),(750,500),(375,250),(1125,750),(1499,0),(0,1000),(751,500),(500,333),(1000,667),(321,876),(1204,124)]), ("invalid_y_row_4366x4366",4366,4366,"FocalZoom=1,0,0,1048576,50,50,0;",[(0,0),(4365,4365),(2183,2183),(3845,3845)]),
// ("index_limit_32767",32767,1,"FocalZoom=1,0.5,0.5,3,50,50,0;",[(0,0),(8191,0),(16383,0),(24575,0),(32766,0)]), ("index_limit_32768",32768,1,"FocalZoom=1,0.5,0.5,3,50,50,0;",[(0,0),(8192,0),(16384,0),(24576,0),(32767,0)]),
// ("radius_high",11,8,"FocalZoom=1,0.4,0.6,35,150,150,0;",[(0,0),(10,7),(5,4),(4,2),(10,0)]), ("radius_negative",9,7,"FocalZoom=1,0.5,0.5,12,-5,50,0;",[(0,0),(8,6),(4,3),(2,3),(8,0)]),
// ("impact_negative",9,7,"FocalZoom=1,0.5,0.5,-1,50,50,0;",[(0,0),(8,6),(4,3),(2,3),(8,0)]), ("fade_100",9,7,"FocalZoom=1,0.5,0.5,35,65,50,100;",[(0,0),(8,6),(4,3),(2,3),(8,0)]),
// ("fade_high",9,7,"FocalZoom=1,0.5,0.5,35,65,50,150;",[(0,0),(8,6),(4,3),(2,3),(8,0)]), ("empty_impact",9,7,"FocalZoom=1,0.5,0.5,,65,50,0;",[(0,0),(8,6),(4,3),(2,3),(8,0)]),
// ("text_hardness",9,7,"FocalZoom=1,0.5,0.5,35,65,broken,0;",[(0,0),(8,6),(4,3),(2,3),(8,0)]), ("nan_x",9,7,"FocalZoom=1,nan,0.5,35,65,50,0;",[(0,0),(8,6),(4,3)]),
// ("inf_y",9,7,"FocalZoom=1,0.5,inf,35,65,50,0;",[(0,0),(8,6),(4,3)]), ("nan_impact",9,7,"FocalZoom=1,0.5,0.5,nan,65,50,0;",[(0,0),(8,6),(4,3)]),
// ("nan_radius",9,7,"FocalZoom=1,0.5,0.5,35,nan,50,0;",[(0,0),(8,6),(4,3)]), ("nan_hardness",9,7,"FocalZoom=1,0.5,0.5,35,65,nan,0;",[(0,0),(8,6),(4,3)]),
// ("nan_fade",9,7,"FocalZoom=1,0.5,0.5,35,65,50,nan;",[(0,0),(8,6),(4,3)]), ("defaults_9x7",9,7,"FocalZoom=1;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("impact_2",9,7,"FocalZoom=1,0.5,0.5,2,65,50,0;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("impact_fractional",9,7,"FocalZoom=1,0.5,0.5,2.9,65,50,0;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("impact_zero",9,7,"FocalZoom=1,0.5,0.5,0,65,50,0;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("sample_below_max_100",100,100,"FocalZoom=1,0.5,0.5,24,65,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]),
// ("sample_at_max_100",100,100,"FocalZoom=1,0.5,0.5,25,65,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]), ("sample_above_max_100",100,100,"FocalZoom=1,0.5,0.5,26,65,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]),
// ("offset_zero_200x80",200,80,"FocalZoom=1,0.5,0.5,0,65,50,0;",[(0,0),(0,79),(1,1),(100,40),(199,0),(199,79)]), ("offset_one_200x80",200,80,"FocalZoom=1,0.5,0.5,1,65,50,0;",[(0,0),(0,79),(1,1),(100,40),(199,0),(199,79)]),
// ("x_upper_edge",9,7,"FocalZoom=1,1,0.5,35,65,50,0;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("y_upper_edge",9,7,"FocalZoom=1,0.5,1,35,65,50,0;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("x_out_of_range",9,7,"FocalZoom=1,1.0001,0.5,35,65,50,0;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("y_out_of_range",9,7,"FocalZoom=1,0.5,1.0001,35,65,50,0;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("fade_half",9,7,"FocalZoom=1,0.5,0.5,13,65,50,50;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("negative_fade",9,7,"FocalZoom=1,0.5,0.5,13,65,50,-1;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("high_impact_159x46",159,46,"FocalZoom=1,0.5,0.5,10000,65,50,0;",[(0,0),(0,45),(1,1),(79,23),(158,0),(158,45)]), ("nan_radius_fade",9,7,"FocalZoom=1,0.5,0.5,35,nan,50,nan;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("nan_hardness_fade",9,7,"FocalZoom=1,0.5,0.5,35,65,nan,nan;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("impact_9e15_100x100",100,100,"FocalZoom=1,0,0,9007199254740993,50,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]),
// ("impact_2p53_100x100",100,100,"FocalZoom=1,0,0,9007199254740992,50,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]), ("impact_i64max_100x100",100,100,"FocalZoom=1,0,0,9223372036854775807,50,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]),
// ("impact_i64max_50x1000",50,1000,"FocalZoom=1,0,0,9223372036854775807,50,50,0;",[(0,0),(0,999),(1,1),(25,500),(49,0),(49,999)]), ("impact_i64max_1000x50",1000,50,"FocalZoom=1,0,0,9223372036854775807,50,50,0;",[(0,0),(0,49),(1,1),(500,25),(999,0),(999,49)]),
// ("impact_1e12_fade_nan",9,7,"FocalZoom=1,0.5,0.5,1e12,65,50,nan;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("nan_fade_3p4e38",9,7,"FocalZoom=1,0.5,0.5,3.4e38,50,50,nan;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("nan_fade_1e300",9,7,"FocalZoom=1,0.5,0.5,1e300,50,50,nan;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("nan_fade_1e41_9x7",9,7,"FocalZoom=1,0.5,0.5,1e41,50,50,nan;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("nan_fade_1e40_50x300",50,300,"FocalZoom=1,0.5,0.5,1e40,50,50,nan;",[(0,0),(0,299),(1,1),(25,150),(49,0),(49,299)]), ("nan_fade_1e39_300x50",300,50,"FocalZoom=1,0.5,0.5,1e39,50,50,nan;",[(0,0),(0,49),(1,1),(150,25),(299,0),(299,49)]),
// ("impact_2p127_100x100",100,100,"FocalZoom=1,0,0,170141183460469231731687303715884105728,50,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]), ("impact_2p128m1_100x100",100,100,"FocalZoom=1,0,0,340282366920938463463374607431768211455,50,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]),
// ("impact_2p128_100x100",100,100,"FocalZoom=1,0,0,340282366920938463463374607431768211456,50,50,0;",[(0,0),(0,99),(1,1),(50,50),(99,0),(99,99)]), ("impact_2p127_50x300",50,300,"FocalZoom=1,0,0,170141183460469231731687303715884105728,50,50,0;",[(0,0),(0,299),(1,1),(25,150),(49,0),(49,299)]),
// ("impact_2p127_300x50",300,50,"FocalZoom=1,0,0,170141183460469231731687303715884105728,50,50,0;",[(0,0),(0,49),(1,1),(150,25),(299,0),(299,49)]), ("defaults_256x80",256,80,"FocalZoom=1;",[(0,0),(0,79),(1,1),(128,40),(255,0),(255,79)]),
// ("fade_0",9,7,"FocalZoom=1,0.5,0.5,35,65,50,0;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("fade_0p01",9,7,"FocalZoom=1,0.5,0.5,35,65,50,0.01;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("fade_0p1",9,7,"FocalZoom=1,0.5,0.5,35,65,50,0.1;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]), ("fade_2",9,7,"FocalZoom=1,0.5,0.5,35,65,50,2;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("scale_f64_351x37",351,37,"FocalZoom=1,0.35739610017391565,0.3392114913040575,95,50,50,0;",[(0,0),(0,36),(1,1),(175,18),(350,0),(350,36)]), ("trailing_empty_fade",9,7,"FocalZoom=1,0.5,0.5,35,65,50,;",[(0,0),(0,6),(1,1),(4,3),(8,0),(8,6)]),
// ("floatdiv_255x7_x0",255,7,"FocalZoom=1,0,0,1.152921504606847e18,50,50,0;",[(0,0),(254,6),(127,3),(254,0),(0,6),(1,0)]), ("floatdiv_255x10_x0",255,10,"FocalZoom=1,0,0,9.671406556917033e24,50,50,0;",[(0,0),(254,9),(127,5),(254,0),(0,9),(1,0)]),
// ("floatdiv_255x33_x0",255,33,"FocalZoom=1,0,0,2.305843009213694e18,50,50,0;",[(0,0),(254,32),(127,16),(254,0),(0,32),(1,0)]), ("floatdiv_255x100_x0",255,100,"FocalZoom=1,0,0,2.4178516392292583e24,50,50,0;",[(0,0),(254,99),(127,50),(254,0),(0,99),(1,0)]),
// ("floatdiv_255x10_big_x0",255,10,"FocalZoom=1,0,0,1329227995784915872903807060280344574,50,50,0;",[(0,0),(254,9),(127,5),(254,0),(0,9),(1,0)]), ("floatdiv_15x7_2p56_x0",15,7,"FocalZoom=1,0,0,74309393851613184,50,50,0;",[(0,0),(14,6),(7,3),(14,0),(0,6),(1,0)]),
// ("floatdiv_255x7_x1",255,7,"FocalZoom=1,1,0,1.152921504606847e18,50,50,0;",[(0,0),(254,6),(127,3),(254,0),(0,6),(1,0)]), ("floatdiv_255x10_x1",255,10,"FocalZoom=1,1,0,9.671406556917033e24,50,50,0;",[(0,0),(254,9),(127,5),(254,0),(0,9),(1,0)]),
// ("floatdiv_255x33_x1",255,33,"FocalZoom=1,1,0,2.305843009213694e18,50,50,0;",[(0,0),(254,32),(127,16),(254,0),(0,32),(1,0)]), ("floatdiv_255x100_x1",255,100,"FocalZoom=1,1,0,2.4178516392292583e24,50,50,0;",[(0,0),(254,99),(127,50),(254,0),(0,99),(1,0)]),
// ("floatdiv_255x10_big_x1",255,10,"FocalZoom=1,1,0,1329227995784915872903807060280344574,50,50,0;",[(0,0),(254,9),(127,5),(254,0),(0,9),(1,0)]), ("floatdiv_15x7_2p56_x1",15,7,"FocalZoom=1,1,0,74309393851613184,50,50,0;",[(0,0),(14,6),(7,3),(14,0),(0,6),(1,0)]),
// ]
// print()
// for nev,w,h,lanc,pontok in esetek:
//     forras = kep(w,h)
//     riport = apply_filters(forras.copy(), tuple(parse_filters(lanc)))
//     kimenet = riport.image
//     mintak = ";".join(f"{x},{y},{bytes(forras[y,x]).hex()},{bytes(kimenet[y,x]).hex()}" for x,y in pontok)
//     fnv, sulyozott = ellenorzoosszeg(kimenet)
//     print(f"{nev}|{w}|{h}|{lanc}|{mintak}|{fnv}|{sulyozott}|skipped={','.join(riport.skipped)}")
// allapot, darab = 0xcbf29ce484222325, 0
// for kitev in range(50, 131):
//     mantisszak = range(0, 256, 16) if kitev < 130 else (0,)
//     for mantissa in mantisszak:
//         impact = math.ldexp(1.0 + mantissa / 256.0, kitev)
//         offszetek = array.array("d")
//         mintak = zoom_sample_count(impact)
//         for szelesseg in range(1, 601):
//             offszetek.extend(zoom_offsets(mintak, zoom_max_offset(szelesseg, impact)))
//         for fokusz in (0, 1):
//             allapot = ((allapot ^ fokusz) * 0x100000001b3) & 0xffffffffffffffff
//             for bits in memoryview(offszetek).cast("B").cast("Q"):
//                 allapot = ((allapot ^ bits) * 0x100000001b3) & 0xffffffffffffffff
//                 darab += 1
// print(f"SWEEP|szelesseg=1..600|impact=2^50..2^130|x=0,1|eltolas={darab}|fnv={allapot:016x}", file=sys.stderr)
// PY
// ```
#[cfg(test)]
const PICASAPY_TABLA: &str = r#"
odd_tie_default|7|5|FocalZoom=1;|0,0,135307,125206;3,2,bc0068,bc0068;6,4,65adc9,64acc8;2,3,aa3626,aa3626;6,0,09a14d,08a04c|bd3a4887b051e7d1|00000000000a5cf2|skipped=
even_custom|8|6|FocalZoom=1,0.625,0.3333333333333333,23,70,73,15;|0,0,135307,125106;7,5,a5fd49,97f752;4,3,fc50e8,fc50e8;2,1,7cb0e8,7cb0e8;7,0,32aeae,32aeae|ee7b00aed2419c4c|0000000000148f31|skipped=
vertical_1x9|1|9|FocalZoom=1,0.5,0.5,13,40,30,0;|0,0,135307,125206;0,1,2a9626,299525;0,4,6f5f83,6f5f83;0,7,b428e0,b327df;0,8,cb6bff,c96afd|e624fcfb11cbe9ec|000000000000d876|skipped=
large_1500x1001|1500|1001|FocalZoom=1,0.371,0.619,11,64.5,68,12;|0,0,135307,6f7a43;1499,1000,fe2a1a,7b6d77;750,500,1d45c1,2046bf;375,250,98cc64,89866f;1125,750,a2be1e,8d8e6b;1499,0,267202,826372;0,1000,eb0b1f,78587a;751,500,465222,4a5326;500,333,12dece,2ac4b5;1000,667,28acb4,86897b;321,876,30e4bc,42ba94;1204,124,0beb3f,7d7278|23805a68c1a4a7f0|000473c1972ad02d|skipped=
invalid_y_row_4366x4366|4366|4366|FocalZoom=1,0,0,1048576,50,50,0;|0,0,135307,135307;4365,4365,536387,45881f;2183,2183,d38387,536f2f;3845,3845,53e387,749e55|0b0421d053a1b608|028ed2ad3870622b|skipped=
index_limit_32767|32767|1|FocalZoom=1,0.5,0.5,3,50,50,0;|0,0,135307,135307;8191,0,ea46a6,ea46a6;16383,0,ea46a6,ea46a6;24575,0,ea46a6,ea46a6;32766,0,c13945,c13945|ae6125e5fed6cfc5|0000008f6f0e821a|skipped=
index_limit_32768|32768|1|FocalZoom=1,0.5,0.5,3,50,50,0;|0,0,135307,135307;8192,0,135307,135307;16384,0,135307,135307;24576,0,135307,135307;32767,0,ea46a6,ea46a6|1bb5818c09b82325|0000008f71cf8000|skipped=
radius_high|11|8|FocalZoom=1,0.4,0.6,35,150,150,0;|0,0,135307,125006;10,7,4eaaaa,4ca5a5;5,4,3ca068,3ca068;4,2,e50dc9,e50dc9;10,0,add5d1,a8c9cb|c6ada4f3be0f2a52|0000000000421e4a|skipped=
radius_negative|9|7|FocalZoom=1,0.5,0.5,12,-5,50,0;|0,0,135307,125206;8,6,e54dc9,e44cc8;4,3,fc50e8,fc50e8;2,3,aa3626,aa3626;8,0,5bbb0f,5aba0e|bf8753a338e7003b|0000000000238d7c|skipped=
impact_negative|9|7|FocalZoom=1,0.5,0.5,-1,50,50,0;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8;2,3,aa3626,aa3626;8,0,5bbb0f,5bbb0f|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
fade_100|9|7|FocalZoom=1,0.5,0.5,35,65,50,100;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8;2,3,aa3626,aa3626;8,0,5bbb0f,5bbb0f|57de1435ab21ae2b|00000000002391f0|skipped=
fade_high|9|7|FocalZoom=1,0.5,0.5,35,65,50,150;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8;2,3,aa3626,aa3626;8,0,5bbb0f,5bbb0f|57de1435ab21ae2b|00000000002391f0|skipped=
empty_impact|9|7|FocalZoom=1,0.5,0.5,,65,50,0;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8;2,3,aa3626,aa3626;8,0,5bbb0f,5bbb0f|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
text_hardness|9|7|FocalZoom=1,0.5,0.5,35,65,broken,0;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8;2,3,aa3626,aa3626;8,0,5bbb0f,5bbb0f|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
nan_x|9|7|FocalZoom=1,nan,0.5,35,65,50,0;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
inf_y|9|7|FocalZoom=1,0.5,inf,35,65,50,0;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
nan_impact|9|7|FocalZoom=1,0.5,0.5,nan,65,50,0;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
nan_radius|9|7|FocalZoom=1,0.5,0.5,35,nan,50,0;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8|57de1435ab21ae2b|00000000002391f0|skipped=
nan_hardness|9|7|FocalZoom=1,0.5,0.5,35,65,nan,0;|0,0,135307,135307;8,6,e54dc9,e54dc9;4,3,fc50e8,fc50e8|57de1435ab21ae2b|00000000002391f0|skipped=
nan_fade|9|7|FocalZoom=1,0.5,0.5,35,65,50,nan;|0,0,135307,000000;8,6,e54dc9,000000;4,3,fc50e8,000000|4f7f3de757e7326f|0000000000000000|skipped=
defaults_9x7|9|7|FocalZoom=1;|0,0,135307,125206;0,6,9de5c1,9be3be;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,5ab90e;8,6,e54dc9,e34cc6|61a9b745fb4ed629|0000000000236a83|skipped=
impact_2|9|7|FocalZoom=1,0.5,0.5,2,65,50,0;|0,0,135307,125106;0,6,9de5c1,9be2bf;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,59b90e;8,6,e54dc9,e24cc6|b28250ea262de0df|0000000000235151|skipped=
impact_fractional|9|7|FocalZoom=1,0.5,0.5,2.9,65,50,0;|0,0,135307,125106;0,6,9de5c1,9be2bf;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,59b90e;8,6,e54dc9,e24cc6|b28250ea262de0df|0000000000235151|skipped=
impact_zero|9|7|FocalZoom=1,0.5,0.5,0,65,50,0;|0,0,135307,125106;0,6,9de5c1,9be3bf;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,59b90e;8,6,e54dc9,e34cc7|65686e0f46aa45e5|0000000000235383|skipped=
sample_below_max_100|100|100|FocalZoom=1,0.5,0.5,24,65,50,0;|0,0,135307,3d7a30;0,99,f83c04,804230;1,1,53a387,6ca554;50,50,93f307,93f307;99,0,ee5a8a,936488;99,99,d34387,696b87|aaba97abb3e108c5|0000000cf34f0d5a|skipped=
sample_at_max_100|100|100|FocalZoom=1,0.5,0.5,25,65,50,0;|0,0,135307,3d7a30;0,99,f83c04,804231;1,1,53a387,6ca554;50,50,93f307,93f307;99,0,ee5a8a,936485;99,99,d34387,696b86|ee11a14643a9c33c|0000000cf30cba8c|skipped=
sample_above_max_100|100|100|FocalZoom=1,0.5,0.5,26,65,50,0;|0,0,135307,3d7732;0,99,f83c04,804031;1,1,53a387,6ba752;50,50,93f307,93f307;99,0,ee5a8a,936488;99,99,d34387,6c6b86|179b024c7e5ba235|0000000cf2ff3c01|skipped=
offset_zero_200x80|200|80|FocalZoom=1,0.5,0.5,0,65,50,0;|0,0,135307,125006;0,79,2c0098,2a0094;1,1,53a387,509e83;100,40,afdfc3,afdfc3;199,0,f26e6e,a8549e;199,79,0b1bff,9b0457|b7637392ef8fbd4c|000000215ec22fb6|skipped=
offset_one_200x80|200|80|FocalZoom=1,0.5,0.5,1,65,50,0;|0,0,135307,125006;0,79,2c0098,2a0094;1,1,53a387,509e83;100,40,afdfc3,afdfc3;199,0,f26e6e,a7549d;199,79,0b1bff,9a0457|d87c7b46d4b72c0d|000000214ee65d67|skipped=
x_upper_edge|9|7|FocalZoom=1,1,0.5,35,65,50,0;|0,0,135307,125006;0,6,9de5c1,98dfb6;1,1,53a387,509e83;4,3,fc50e8,f84fe4;8,0,5bbb0f,5aba0e;8,6,e54dc9,e44cc8|39c7d6d199805131|000000000022d10a|skipped=
y_upper_edge|9|7|FocalZoom=1,0.5,1,35,65,50,0;|0,0,135307,125006;0,6,9de5c1,9ce3c0;1,1,53a387,51a084;4,3,fc50e8,fa4fe6;8,0,5bbb0f,58b60e;8,6,e54dc9,e34cc7|3301524a4befb6bd|0000000000233604|skipped=
x_out_of_range|9|7|FocalZoom=1,1.0001,0.5,35,65,50,0;|0,0,135307,135307;0,6,9de5c1,9de5c1;1,1,53a387,53a387;4,3,fc50e8,fc50e8;8,0,5bbb0f,5bbb0f;8,6,e54dc9,e54dc9|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
y_out_of_range|9|7|FocalZoom=1,0.5,1.0001,35,65,50,0;|0,0,135307,135307;0,6,9de5c1,9de5c1;1,1,53a387,53a387;4,3,fc50e8,fc50e8;8,0,5bbb0f,5bbb0f;8,6,e54dc9,e54dc9|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
fade_half|9|7|FocalZoom=1,0.5,0.5,13,65,50,50;|0,0,135307,125206;0,6,9de5c1,9ce4c0;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,5aba0e;8,6,e54dc9,e44cc8|07256b3df0d8991e|0000000000237304|skipped=
negative_fade|9|7|FocalZoom=1,0.5,0.5,13,65,50,-1;|0,0,135307,135307;0,6,9de5c1,9de5c1;1,1,53a387,53a387;4,3,fc50e8,fc50e8;8,0,5bbb0f,5bbb0f;8,6,e54dc9,e54dc9|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
high_impact_159x46|159|46|FocalZoom=1,0.5,0.5,10000,65,50,0;|0,0,135307,135307;0,45,1e1a7a,1e1a7a;1,1,53a387,53a387;79,23,cb5bbf,cb5bbf;158,0,6159e5,6159e5;158,45,6c2058,6c2058|812edac7c8641c88|0000000725d924fe|skipped=
nan_radius_fade|9|7|FocalZoom=1,0.5,0.5,35,nan,50,nan;|0,0,135307,000000;0,6,9de5c1,000000;1,1,53a387,000000;4,3,fc50e8,000000;8,0,5bbb0f,000000;8,6,e54dc9,000000|4f7f3de757e7326f|0000000000000000|skipped=
nan_hardness_fade|9|7|FocalZoom=1,0.5,0.5,35,65,nan,nan;|0,0,135307,000000;0,6,9de5c1,000000;1,1,53a387,000000;4,3,fc50e8,000000;8,0,5bbb0f,000000;8,6,e54dc9,000000|4f7f3de757e7326f|0000000000000000|skipped=
impact_9e15_100x100|100|100|FocalZoom=1,0,0,9007199254740993,50,50,0;|0,0,135307,135307;0,99,f83c04,b74104;1,1,53a387,53a387;50,50,93f307,33b233;99,0,ee5a8a,754491;99,99,d34387,61348f|dc1cc9466f1d9671|0000000a9ead9095|skipped=
impact_2p53_100x100|100|100|FocalZoom=1,0,0,9007199254740992,50,50,0;|0,0,135307,135307;0,99,f83c04,b74104;1,1,53a387,53a387;50,50,93f307,33b233;99,0,ee5a8a,754491;99,99,d34387,61348f|dc1cc9466f1d9671|0000000a9ead9095|skipped=
impact_i64max_100x100|100|100|FocalZoom=1,0,0,9223372036854775807,50,50,0;|0,0,135307,135307;0,99,f83c04,b74104;1,1,53a387,53a387;50,50,93f307,33b233;99,0,ee5a8a,754491;99,99,d34387,61348f|dc1cc9466f1d9671|0000000a9ead9095|skipped=
impact_i64max_50x1000|50|1000|FocalZoom=1,0,0,9223372036854775807,50,50,0;|0,0,135307,135307;0,999,d4c800,9da501;1,1,53a387,53a387;25,500,00740c,04690a;49,0,ecd098,aeab6e;49,999,ad4591,814769|fe261d743441494e|00000107ad2e8a8a|skipped=
impact_i64max_1000x50|1000|50|FocalZoom=1,0,0,9223372036854775807,50,50,0;|0,0,135307,135307;0,49,7a26f6,244632;1,1,53a387,53a387;500,25,664282,204b1d;999,0,120e8e,326d29;999,49,79e17d,146527|a335ad01f89e2af0|00000084676949e5|skipped=
impact_1e12_fade_nan|9|7|FocalZoom=1,0.5,0.5,1e12,65,50,nan;|0,0,135307,000000;0,6,9de5c1,000000;1,1,53a387,000000;4,3,fc50e8,000000;8,0,5bbb0f,000000;8,6,e54dc9,000000|4f7f3de757e7326f|0000000000000000|skipped=
nan_fade_3p4e38|9|7|FocalZoom=1,0.5,0.5,3.4e38,50,50,nan;|0,0,135307,000000;0,6,9de5c1,000000;1,1,53a387,000000;4,3,fc50e8,000000;8,0,5bbb0f,000000;8,6,e54dc9,000000|4f7f3de757e7326f|0000000000000000|skipped=
nan_fade_1e300|9|7|FocalZoom=1,0.5,0.5,1e300,50,50,nan;|0,0,135307,135307;0,6,9de5c1,9de5c1;1,1,53a387,53a387;4,3,fc50e8,fc50e8;8,0,5bbb0f,5bbb0f;8,6,e54dc9,e54dc9|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
nan_fade_1e41_9x7|9|7|FocalZoom=1,0.5,0.5,1e41,50,50,nan;|0,0,135307,135307;0,6,9de5c1,9de5c1;1,1,53a387,53a387;4,3,fc50e8,fc50e8;8,0,5bbb0f,5bbb0f;8,6,e54dc9,e54dc9|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
nan_fade_1e40_50x300|50|300|FocalZoom=1,0.5,0.5,1e40,50,50,nan;|0,0,135307,135307;0,299,f0943c,f0943c;1,1,53a387,53a387;25,150,8edaaa,8edaaa;49,0,ecd098,ecd098;49,299,c911cd,c911cd|aaaed29c5fb22f69|0000001e0eb63f4a|skipped=FocalZoom
nan_fade_1e39_300x50|300|50|FocalZoom=1,0.5,0.5,1e39,50,50,nan;|0,0,135307,135307;0,49,7a26f6,7a26f6;1,1,53a387,53a387;150,25,587ce4,587ce4;299,0,f68252,f68252;299,49,5d5541,5d5541|4b31b507b49d9bf9|0000001e1077b9ee|skipped=FocalZoom
impact_2p127_100x100|100|100|FocalZoom=1,0,0,170141183460469231731687303715884105728,50,50,0;|0,0,135307,135307;0,99,f83c04,b74104;1,1,53a387,53a387;50,50,93f307,33b233;99,0,ee5a8a,754491;99,99,d34387,61348f|dc1cc9466f1d9671|0000000a9ead9095|skipped=
impact_2p128m1_100x100|100|100|FocalZoom=1,0,0,340282366920938463463374607431768211455,50,50,0;|0,0,135307,135307;0,99,f83c04,b74104;1,1,53a387,53a387;50,50,93f307,33b233;99,0,ee5a8a,754491;99,99,d34387,61348f|dc1cc9466f1d9671|0000000a9ead9095|skipped=
impact_2p128_100x100|100|100|FocalZoom=1,0,0,340282366920938463463374607431768211456,50,50,0;|0,0,135307,135307;0,99,f83c04,b74104;1,1,53a387,53a387;50,50,93f307,33b233;99,0,ee5a8a,754491;99,99,d34387,61348f|dc1cc9466f1d9671|0000000a9ead9095|skipped=
impact_2p127_50x300|50|300|FocalZoom=1,0,0,170141183460469231731687303715884105728,50,50,0;|0,0,135307,135307;0,299,f0943c,b1802c;1,1,53a387,53a387;25,150,8edaaa,6bb37b;49,0,ecd098,aeab6e;49,299,c911cd,952294|29bc89d4f497b64d|00000017bddbf2eb|skipped=
impact_2p127_300x50|300|50|FocalZoom=1,0,0,170141183460469231731687303715884105728,50,50,0;|0,0,135307,135307;0,49,7a26f6,373f5e;1,1,53a387,53a387;150,25,587ce4,0c550f;299,0,f68252,465838;299,49,5d5541,0c4632|4df49c9c36865b66|0000001000f16fb7|skipped=
defaults_256x80|256|80|FocalZoom=1;|0,0,135307,6c8b46;0,79,2c0098,677669;1,1,53a387,778840;128,40,2b4b5f,2b4b5f;255,0,ea46a6,557677;255,79,03f337,8f8e7c|af38ecaff5d85dea|000000356d3f8d44|skipped=
fade_0|9|7|FocalZoom=1,0.5,0.5,35,65,50,0;|0,0,135307,125106;0,6,9de5c1,9be2bf;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,59b90e;8,6,e54dc9,e24cc6|b60848317ef968b2|0000000000235139|skipped=
fade_0p01|9|7|FocalZoom=1,0.5,0.5,35,65,50,0.01;|0,0,135307,125106;0,6,9de5c1,9be2bf;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,59b90e;8,6,e54dc9,e24cc6|b60848317ef968b2|0000000000235139|skipped=
fade_0p1|9|7|FocalZoom=1,0.5,0.5,35,65,50,0.1;|0,0,135307,125106;0,6,9de5c1,9be2bf;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,59b90e;8,6,e54dc9,e24cc6|b60848317ef968b2|0000000000235139|skipped=
fade_2|9|7|FocalZoom=1,0.5,0.5,35,65,50,2;|0,0,135307,125106;0,6,9de5c1,9be2bf;1,1,53a387,52a286;4,3,fc50e8,fc50e8;8,0,5bbb0f,59b90e;8,6,e54dc9,e24cc6|bb2c0d46b7a1f947|0000000000235123|skipped=
scale_f64_351x37|351|37|FocalZoom=1,0.35739610017391565,0.3392114913040575,95,50,50,0;|0,0,135307,828e82;0,36,4fbf63,5f848d;1,1,53a387,7e7c83;175,18,b8ec84,3ea35c;350,0,2119a5,967c6d;350,36,5d8501,807267|597a49db7a444b3f|0000001582dbdbde|skipped=
trailing_empty_fade|9|7|FocalZoom=1,0.5,0.5,35,65,50,;|0,0,135307,135307;0,6,9de5c1,9de5c1;1,1,53a387,53a387;4,3,fc50e8,fc50e8;8,0,5bbb0f,5bbb0f;8,6,e54dc9,e54dc9|57de1435ab21ae2b|00000000002391f0|skipped=FocalZoom
floatdiv_255x7_x0|255|7|FocalZoom=1,0,0,1.152921504606847e18,50,50,0;|0,0,135307,135307;254,6,4bcbff,4bcbff;127,3,af8f83,af8f83;254,0,c13945,c13945;0,6,9de5c1,9de5c1;1,0,3c6068,3c6068|e32f4fc0f3308c84|000000006d1787ae|skipped=
floatdiv_255x10_x0|255|10|FocalZoom=1,0,0,9.671406556917033e24,50,50,0;|0,0,135307,135307;254,9,90945c,90945c;127,5,dd15c1,dd15c1;254,0,c13945,c13945;0,9,e2ae1e,e2ae1e;1,0,3c6068,3c6068|f63fecfe523761e4|00000000de76a5da|skipped=
floatdiv_255x33_x0|255|33|FocalZoom=1,0,0,2.305843009213694e18,50,50,0;|0,0,135307,135307;254,32,a19925,a19925;127,16,daf616,daf616;254,0,c13945,c13945;0,32,f3b3e7,f3b3e7;1,0,3c6068,3c6068|c0907f64f466c505|0000000975a90b1a|skipped=
floatdiv_255x100_x0|255|100|FocalZoom=1,0,0,2.4178516392292583e24,50,50,0;|0,0,135307,135307;254,99,a62242,a62242;127,50,e8dc34,e8dc34;254,0,c13945,c13945;0,99,f83c04,f83c04;1,0,3c6068,3c6068|882993098a5e52d1|00000056de8805d4|skipped=
floatdiv_255x10_big_x0|255|10|FocalZoom=1,0,0,1329227995784915872903807060280344574,50,50,0;|0,0,135307,135307;254,9,90945c,90945c;127,5,dd15c1,dd15c1;254,0,c13945,c13945;0,9,e2ae1e,e2ae1e;1,0,3c6068,3c6068|f63fecfe523761e4|00000000de76a5da|skipped=
floatdiv_15x7_2p56_x0|15|7|FocalZoom=1,0,0,74309393851613184,50,50,0;|0,0,135307,135307;14,6,db9b0f,db9b0f;7,3,77770b,77770b;14,0,510955,510955;0,6,9de5c1,9de5c1;1,0,3c6068,3c6068|c59268b5d1565e34|0000000000606f8e|skipped=
floatdiv_255x7_x1|255|7|FocalZoom=1,1,0,1.152921504606847e18,50,50,0;|0,0,135307,135307;254,6,4bcbff,4bcbff;127,3,af8f83,af8f83;254,0,c13945,c13945;0,6,9de5c1,9de5c1;1,0,3c6068,3c6068|e32f4fc0f3308c84|000000006d1787ae|skipped=
floatdiv_255x10_x1|255|10|FocalZoom=1,1,0,9.671406556917033e24,50,50,0;|0,0,135307,135307;254,9,90945c,90945c;127,5,dd15c1,dd15c1;254,0,c13945,c13945;0,9,e2ae1e,e2ae1e;1,0,3c6068,3c6068|f63fecfe523761e4|00000000de76a5da|skipped=
floatdiv_255x33_x1|255|33|FocalZoom=1,1,0,2.305843009213694e18,50,50,0;|0,0,135307,135307;254,32,a19925,a19925;127,16,daf616,daf616;254,0,c13945,c13945;0,32,f3b3e7,f3b3e7;1,0,3c6068,3c6068|c0907f64f466c505|0000000975a90b1a|skipped=
floatdiv_255x100_x1|255|100|FocalZoom=1,1,0,2.4178516392292583e24,50,50,0;|0,0,135307,135307;254,99,a62242,a62242;127,50,e8dc34,e8dc34;254,0,c13945,c13945;0,99,f83c04,f83c04;1,0,3c6068,3c6068|882993098a5e52d1|00000056de8805d4|skipped=
floatdiv_255x10_big_x1|255|10|FocalZoom=1,1,0,1329227995784915872903807060280344574,50,50,0;|0,0,135307,135307;254,9,90945c,90945c;127,5,dd15c1,dd15c1;254,0,c13945,c13945;0,9,e2ae1e,e2ae1e;1,0,3c6068,3c6068|f63fecfe523761e4|00000000de76a5da|skipped=
floatdiv_15x7_2p56_x1|15|7|FocalZoom=1,1,0,74309393851613184,50,50,0;|0,0,135307,135307;14,6,db9b0f,db9b0f;7,3,77770b,77770b;14,0,510955,510955;0,6,9de5c1,9de5c1;1,0,3c6068,3c6068|c59268b5d1565e34|0000000000606f8e|skipped=
"#;

#[cfg(test)]
const PICASAPY_ELTOLASI_SURU_SOPRES: (usize, u64) = (46_116_000, 0x02eb_8b23_f34f_a968);

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use image::{Rgb, RgbImage};

    fn mintakep(w: u32, h: u32) -> RgbImage {
        RgbImage::from_fn(w, h, |x, y| {
            Rgb([
                ((x * 41 + y * 23 + 19) % 256) as u8,
                ((x * 13 + y * 67 + 83) % 256) as u8,
                ((x * 97 + y * 31 + 7) % 256) as u8,
            ])
        })
    }
    fn ellenorzoosszeg(kep: &RgbImage) -> (u64, u64) {
        let mut fnv = 0xcbf2_9ce4_8422_2325_u64;
        let mut sulyozott = 0_u64;
        for (index, byte) in kep.as_raw().iter().enumerate() {
            fnv = (fnv ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(*byte));
        }
        (fnv, sulyozott)
    }
    fn hex(pixel: [u8; 3]) -> String {
        format!("{:02x}{:02x}{:02x}", pixel[0], pixel[1], pixel[2])
    }

    #[test]
    fn focalzoom_teljes_lanc_picasapy_merese_egyezik() {
        let mut elterek = Vec::new();
        for sor in super::PICASAPY_TABLA.lines().filter(|sor| !sor.is_empty()) {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 8, "méréssor mezőszáma");
            let w = mezok[1].parse::<u32>().unwrap_or_default();
            let h = mezok[2].parse::<u32>().unwrap_or_default();
            let forras = mintakep(w, h);
            let kimenet = crate::alkalmaz(mezok[3], &forras).unwrap_or_else(|_| forras.clone());
            let (fnv, sulyozott) = ellenorzoosszeg(&kimenet);
            let aktualis_fnv = format!("{fnv:016x}");
            let aktualis_sulyozott = format!("{sulyozott:016x}");
            if aktualis_fnv != mezok[5] || aktualis_sulyozott != mezok[6] {
                elterek.push(format!(
                    "{} teljes kép: fnv {aktualis_fnv} != {}, súlyozott {aktualis_sulyozott} != {}",
                    mezok[0], mezok[5], mezok[6]
                ));
            }
            for minta in mezok[4].split(';') {
                let reszek: Vec<_> = minta.split(',').collect();
                let x = reszek[0].parse::<u32>().unwrap_or_default();
                let y = reszek[1].parse::<u32>().unwrap_or_default();
                let aktualis_forras = hex(forras.get_pixel(x, y).0);
                let aktualis_kimenet = hex(kimenet.get_pixel(x, y).0);
                if aktualis_forras != reszek[2] || aktualis_kimenet != reszek[3] {
                    elterek.push(format!(
                        "{} ({x},{y}): forrás {aktualis_forras} != {}, kimenet {aktualis_kimenet} != {}",
                        mezok[0], reszek[2], reszek[3]
                    ));
                }
            }
        }
        assert!(elterek.is_empty(), "{}", elterek.join("\n"));
    }

    #[test]
    fn focalzoom_parameterek_hianyoznak_ures_szamhibas_es_tartomanyon_kivuliek() {
        let kep = mintakep(9, 7);
        let alap = alkalmaz(&kep, &[]);
        assert!(alap.is_ok(), "a hiányzó paraméterek alapértékei érvényesek");
        if let Ok(alap) = alap {
            assert_ne!(alap, kep);
        }

        for parameterek in [
            vec!["0.5", "0.5", "", "65", "50", "0"],
            vec!["0.5", "0.5", "35", "65", "broken", "0"],
            vec!["-0.1", "0.5", "35", "65", "50", "0"],
            vec!["0.5", "0.5", "-1", "65", "50", "0"],
            vec!["0.5", "0.5", "35", "65", "-1", "0"],
        ] {
            let parameterek: Vec<String> = parameterek.iter().map(|ertek| (*ertek).into()).collect();
            assert!(alkalmaz(&kep, &parameterek).is_err(), "{parameterek:?}");
        }

        let radius_alap = vec!["0.5", "0.5", "12", "-5", "50", "0"]
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert!(alkalmaz(&kep, &radius_alap).is_ok());
        let fade_veg = vec!["0.5", "0.5", "35", "65", "50", "150"]
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert_eq!(alkalmaz(&kep, &fade_veg), Ok(kep.clone()));

        assert_eq!(crate::alkalmaz("FocalZoom=1,0.5;", &kep), Ok(kep.clone()));
        assert_eq!(
            crate::alkalmaz("FocalZoom=1,0.5,0.5,35,65,50,0,1;", &kep),
            Ok(kep.clone())
        );
    }

    #[test]
    fn focalzoom_hardness_nullat_es_szokozt_szamot_picasapy_meressel_ellenoriz() {
        let kep = mintakep(9, 7);
        // PicasaPy 0740144f teljes parse_filters + apply_filters láncából mérve.
        for (lanc, vart) in [
            (
                "FocalZoom=1,0.5,0.5,35,65,0,0;",
                (0xc1d8_dac6_67a2_6b97, 0x22cc7e),
            ),
            (
                "FocalZoom=1, 0.5 ,0.5,35,65,50,0;",
                (0xb608_4831_7ef9_68b2, 0x235139),
            ),
        ] {
            let kimenet = crate::alkalmaz(lanc, &kep);
            assert!(kimenet.is_ok(), "{lanc}");
            if let Ok(kimenet) = kimenet {
                assert_eq!(ellenorzoosszeg(&kimenet), vart, "{lanc}");
            }
        }
    }

    #[test]
    fn focalzoom_hianyzo_impact_es_fade_ertekeket_szamszeruen_ellenorzi() {
        let kep = mintakep(9, 7);
        let explicit: Vec<String> = ["0.5", "0.5", "50", "50", "50", "0"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let impact_hianyzo: Vec<String> = ["0.5", "0.5"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let fade_hianyzo: Vec<String> = ["0.5", "0.5", "50", "50", "50"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let vart = alkalmaz(&kep, &explicit);
        assert_eq!(alkalmaz(&kep, &impact_hianyzo), vart);
        assert_eq!(alkalmaz(&kep, &fade_hianyzo), vart);
        assert_eq!(crate::alkalmaz("FocalZoom=1;", &kep), vart);
        if let Ok(vart) = vart {
            assert_eq!(
                ellenorzoosszeg(&vart),
                (0x61a9_b745_fb4e_d629, 0x0000_0000_0023_6a83)
            );
        }
    }
    #[test]
    fn focalzoom_kerekitesi_es_parameterhatarai_mertek() {
        assert_eq!(super::egeszre_kerekit(0.5, None), Ok(0));
        assert_eq!(super::egeszre_kerekit(1.5, None), Ok(2));
        assert_eq!(super::egeszre_kerekit(2.5, None), Ok(2));
        assert_eq!(super::egeszre_kerekit(-1.5, None), Ok(-2));
        assert_eq!(super::fixpontos_egesz(1.99, None), Ok(1));
        assert_eq!(super::fixpontos_egesz(-1.99, None), Ok(-1));

        let kep = mintakep(9, 7);
        let ervenyes_felso_hatar: Vec<String> = ["1", "1", "0", "65", "50", "0"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert!(alkalmaz(&kep, &ervenyes_felso_hatar).is_ok());
        for parameterek in [
            ["1.0001", "0.5", "35", "65", "50", "0"],
            ["0.5", "1.0001", "35", "65", "50", "0"],
            ["0.5", "0.5", "-1", "65", "50", "0"],
            ["0.5", "0.5", "35", "65", "50", "-1"],
        ] {
            let parameterek: Vec<String> = parameterek.into_iter().map(str::to_owned).collect();
            assert!(alkalmaz(&kep, &parameterek).is_err(), "{parameterek:?}");
        }
    }
    #[test]
    fn focalzoom_a_negativ_x_indexet_numpy_modon_visszahajtja() {
        let szelesseg = 4366;
        assert_eq!(super::x_index_numpy_modon(-1, szelesseg, None), Ok(4365));
        assert_eq!(super::x_index_numpy_modon(-4366, szelesseg, None), Ok(0));
        assert_eq!(super::x_index_numpy_modon(0, szelesseg, None), Ok(0));
        assert_eq!(super::x_index_numpy_modon(4365, szelesseg, None), Ok(4365));
        assert!(super::x_index_numpy_modon(-4367, szelesseg, None).is_err());
        assert!(super::x_index_numpy_modon(4366, szelesseg, None).is_err());
    }
    #[test]
    fn focalzoom_eltolas_a_pythoni_float_floordivot_koveti() {
        let meresek: [(u32, &str, usize, f64); 6] = [
            (255, "1.152921504606847e18", 29, 1.4209757544279386e18),
            (255, "9.671406556917033e24", 29, 1.192000858140024e25),
            (255, "2.305843009213694e18", 29, 2.841951508855877e18),
            (255, "2.4178516392292583e24", 29, 2.98000214535006e24),
            (
                255,
                "1329227995784915872903807060280344574",
                29,
                1.6382735048049084e36,
            ),
            (15, "74309393851613184", 30, 5_573_204_538_870_987.0),
        ];

        for (szelesseg, impact, k, vart) in meresek {
            let impact = impact.parse::<f64>().unwrap_or(f64::NAN);
            let aktualis = super::eltolasi_ertek(szelesseg, impact, k, 30);
            assert_eq!(aktualis.to_bits(), vart.to_bits(), "Impact={impact}");
        }
    }
    #[test]
    fn focalzoom_eltolasi_suru_sopres_picasapy_meresevel_egyezik() {
        let mut allapot = 0xcbf2_9ce4_8422_2325_u64;
        let mut darab = 0_usize;
        for kitev in 50_i32..=130 {
            let mantissa_vege = if kitev < 130 { 256_u32 } else { 1 };
            for mantissa in (0..mantissa_vege).step_by(16) {
                let impact = 2.0_f64.powi(kitev) * (1.0 + f64::from(mantissa) / 256.0);
                let mut offszetek = Vec::with_capacity(600 * super::MINTA_MAX);
                for szelesseg in 1..=600 {
                    for k in (1..=super::MINTA_MAX).rev() {
                        offszetek.push(super::eltolasi_ertek(
                            szelesseg,
                            impact,
                            k,
                            super::MINTA_MAX,
                        ));
                    }
                }
                for fokusz in [0_u64, 1] {
                    allapot = (allapot ^ fokusz).wrapping_mul(0x100_0000_01b3);
                    for eltolasi in &offszetek {
                        allapot = (allapot ^ eltolasi.to_bits()).wrapping_mul(0x100_0000_01b3);
                        darab += 1;
                    }
                }
            }
        }
        assert_eq!(darab, super::PICASAPY_ELTOLASI_SURU_SOPRES.0);
        assert_eq!(allapot, super::PICASAPY_ELTOLASI_SURU_SOPRES.1);
    }
    #[test]
    fn focalzoom_ures_kepek_nem_panikolnak() {
        for (w, h) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
            let kep = mintakep(w, h);
            let kimenet = alkalmaz(&kep, &[]);
            assert!(kimenet.is_ok(), "{w}x{h}");
            if let Ok(kimenet) = kimenet {
                assert_eq!(kimenet.dimensions(), kep.dimensions(), "{w}x{h}");
                if w == 0 || h == 0 {
                    assert!(kimenet.is_empty(), "{w}x{h}");
                }
            }
        }
    }
}
#[cfg(test)]
#[path = "../effekt_proba_1114_tesztek.rs"]
mod effekt_proba_1114_tesztek;
