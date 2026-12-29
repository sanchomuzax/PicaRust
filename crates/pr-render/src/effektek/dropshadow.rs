/// A PicasaPy `DropShadow` effekt.
pub const NEV: &str = "dropshadow";
pub const LANC_NEV: &str = "DropShadow";

const ALAP_TAVOLSAG: f64 = 4.0;
const ALAP_SZOG: f64 = 90.0;
const ALAP_BLUR: f64 = 10.0;
const ALAP_FADE: f64 = 30.0;
const ELTOLAS_MEREDEK: f64 = 6.7e-6;
const ELTOLAS_OFFSET: f64 = 0.001_825;
const BLUR_KITERJEDES: f64 = 1.3501;
const KIMENET_FORRAS_SZORZO: u64 = 128;
const KIMENET_ABSZOLUT_PLAFON: u64 = 256_000_000;
const KIMENET_NAGY_FORRAS_SZORZO: u64 = 4;
type Eltolas = (i64, i64);
type Padok = (u32, u32, u32, u32);
type DropshadowGeometria = (f64, Eltolas, Padok);

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let tavolsag = szam_parameter(parameterek, 0, ALAP_TAVOLSAG)?;
    let szog = szam_parameter(parameterek, 1, ALAP_SZOG)?;
    let blur = szam_parameter(parameterek, 2, ALAP_BLUR)?;
    let arnyek_szin = szin_parameter(parameterek, 3, [0, 0, 0])?;
    let hatter_szin = szin_parameter(parameterek, 4, [255, 255, 255])?;
    let fade = szam_parameter(parameterek, 5, ALAP_FADE)?;

    let (szelesseg, magassag) = kep.dimensions();
    if szelesseg == 0 || magassag == 0 {
        return Ok(kep.clone());
    }

    let (blur_px, (dx, dy), (bal, fent, jobb, lent)) =
        dropshadow_margo(tavolsag, szog, blur)?;
    let kimeneti_szelesseg = szelesseg
        .checked_add(bal)
        .and_then(|meret| meret.checked_add(jobb))
        .ok_or_else(|| parameter_hiba("a kimeneti szélesség túl nagy"))?;
    let kimeneti_magassag = magassag
        .checked_add(fent)
        .and_then(|meret| meret.checked_add(lent))
        .ok_or_else(|| parameter_hiba("a kimeneti magasság túl nagy"))?;
    meret_ellenorzese(kep, kimeneti_szelesseg, kimeneti_magassag)?;
    if crate::alpha_allapot() == 0 {
        return Ok(image::RgbImage::from_pixel(
            kimeneti_szelesseg,
            kimeneti_magassag,
            image::Rgb(hatter_szin),
        ));
    }

    let mut alfa = vec![0; pixelek_szama(kimeneti_szelesseg, kimeneti_magassag)?];
    let shadow_alpha = fade_alfa(fade);
    let kep_bal = bal as i64;
    let kep_fent = fent as i64;
    let arnyek_bal = usize::try_from(kep_bal + dx)
        .map_err(|_| parameter_hiba("az árnyék vízszintes helye túl nagy"))?;
    let arnyek_fent = usize::try_from(kep_fent + dy)
        .map_err(|_| parameter_hiba("az árnyék függőleges helye túl nagy"))?;
    for y in 0..magassag as usize {
        let kezdet = (arnyek_fent + y) * kimeneti_szelesseg as usize + arnyek_bal;
        alfa[kezdet..kezdet + szelesseg as usize].fill(shadow_alpha);
    }

    blur_alfa(&mut alfa, kimeneti_szelesseg, kimeneti_magassag, blur_px);
    let mut kimenet = image::RgbImage::from_fn(
        kimeneti_szelesseg,
        kimeneti_magassag,
        |x, y| {
            let fedes = u32::from(alfa[y as usize * kimeneti_szelesseg as usize + x as usize]);
            image::Rgb(std::array::from_fn(|csatorna| {
                ((u32::from(arnyek_szin[csatorna]) * fedes
                    + u32::from(hatter_szin[csatorna]) * (255 - fedes))
                    / 255) as u8
            }))
        },
    );
    for (x, y, pixel) in kep.enumerate_pixels() {
        kimenet.put_pixel(x + bal, y + fent, *pixel);
    }
    Ok(kimenet)
}

fn szam_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    match nyers.trim().parse::<f64>() {
        Ok(ertek) if ertek.is_finite() => Ok(ertek),
        Ok(_) => Ok(alap),
        Err(_) => Err(parameter_hiba(nyers)),
    }
}

fn szin_parameter(
    parameterek: &[String],
    index: usize,
    alap: [u8; 3],
) -> Result<[u8; 3], crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let szoveg = nyers.trim();
    if szoveg.is_empty() || !szoveg.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
        return Err(parameter_hiba(nyers));
    }
    let forras = szoveg.as_bytes();
    let hossz = forras.len().min(8);
    let mut mezo = [b'0'; 8];
    mezo[8 - hossz..].copy_from_slice(&forras[..hossz]);
    Ok([
        hex_bajt(mezo[2], mezo[3]),
        hex_bajt(mezo[4], mezo[5]),
        hex_bajt(mezo[6], mezo[7]),
    ])
}

fn hex_bajt(elso: u8, masodik: u8) -> u8 {
    let nibble = |bajt: u8| match bajt {
        b'0'..=b'9' => bajt - b'0',
        b'a'..=b'f' => bajt - b'a' + 10,
        b'A'..=b'F' => bajt - b'A' + 10,
        _ => 0,
    };
    (nibble(elso) << 4) | nibble(masodik)
}

fn parameter_hiba(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.to_owned(),
    }
}

pub(crate) fn dropshadow_margo(
    tavolsag: f64,
    szog: f64,
    blur: f64,
) -> Result<DropshadowGeometria, crate::Hiba> {
    let blur_px = blur.clamp(1.0, 255.0);
    let margo = (blur_px * BLUR_KITERJEDES).ceil();
    if !margo.is_finite() || margo > f64::from(u32::MAX) {
        return Err(parameter_hiba("az árnyék margója túl nagy"));
    }
    let (dx, dy) = arnyek_eltolas(tavolsag, szog)?;
    let margo = i128::from(margo as u32);
    let szelesseg = |oldal: i128| {
        u32::try_from(oldal.max(0)).map_err(|_| parameter_hiba("az árnyék margója túl nagy"))
    };
    Ok((
        blur_px,
        (dx, dy),
        (
            szelesseg(margo - i128::from(dx))?,
            szelesseg(margo - i128::from(dy))?,
            szelesseg(margo + i128::from(dx))?,
            szelesseg(margo + i128::from(dy))?,
        ),
    ))
}

fn arnyek_eltolas(tavolsag: f64, szog: f64) -> Result<(i64, i64), crate::Hiba> {
    let radians = szog.to_radians();
    let dx = ((radians.cos() + ELTOLAS_MEREDEK) * tavolsag + ELTOLAS_OFFSET).floor();
    let dy = ((radians.sin() + ELTOLAS_MEREDEK) * tavolsag + ELTOLAS_OFFSET).floor();
    if !dx.is_finite() || !dy.is_finite() || dx < i64::MIN as f64 || dx >= i64::MAX as f64 {
        return Err(parameter_hiba("az árnyék vízszintes eltolása túl nagy"));
    }
    if dy < i64::MIN as f64 || dy >= i64::MAX as f64 {
        return Err(parameter_hiba("az árnyék függőleges eltolása túl nagy"));
    }
    Ok((dx as i64, dy as i64))
}

fn fade_alfa(fade: f64) -> u8 {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0) as f32;
    (f64::from(alfa) * 255.0).trunc() as u8
}

fn pixelek_szama(szelesseg: u32, magassag: u32) -> Result<usize, crate::Hiba> {
    usize::try_from(u64::from(szelesseg) * u64::from(magassag))
        .map_err(|_| parameter_hiba("a kimeneti kép túl nagy"))
}

fn meret_ellenorzese(
    kep: &image::RgbImage,
    szelesseg: u32,
    magassag: u32,
) -> Result<(), crate::Hiba> {
    let forras = u64::from(kep.width()) * u64::from(kep.height());
    let kimenet = u64::from(szelesseg) * u64::from(magassag);
    let plafon = forras
        .saturating_mul(KIMENET_FORRAS_SZORZO)
        .min(KIMENET_ABSZOLUT_PLAFON.max(forras.saturating_mul(KIMENET_NAGY_FORRAS_SZORZO)));
    if kimenet > plafon || kimenet.saturating_mul(3) > isize::MAX as u64 {
        return Err(parameter_hiba("az árnyék kimeneti képe túl nagy"));
    }
    Ok(())
}

fn blur_alfa(alfa: &mut [u8], szelesseg: u32, magassag: u32, blur_px: f64) {
    let sugar_x = vagott_sugar(blur_px, szelesseg);
    let sugar_y = vagott_sugar(blur_px, magassag);
    if szelesseg >= 2 && sugar_x > 1.0 {
        let egyutthatok = blur_egyutthatok(sugar_x);
        for _ in 0..3 {
            blur_menet(alfa, szelesseg, magassag, true, egyutthatok);
        }
    }
    if magassag >= 2 && sugar_y > 1.0 {
        let egyutthatok = blur_egyutthatok(sugar_y);
        for _ in 0..3 {
            blur_menet(alfa, szelesseg, magassag, false, egyutthatok);
        }
    }
}

fn vagott_sugar(sugar: f64, hossz: u32) -> f32 {
    let sugar = sugar as f32;
    if sugar.is_nan() || sugar <= 0.0 {
        return 0.0;
    }
    sugar.min(253.0).min(hossz as f32 * 0.5)
}

fn blur_egyutthatok(sugar: f32) -> (u32, usize, u32, u32) {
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
        let w = v & maszk;
        let h = ((v & !maszk) >> k) + 1;
        let oszto = (1_u32 << k) + 2 * v;
        (k, h as usize, w, oszto)
    } else {
        let r1 = f64::from((f64::from(sugar) - 1.0) as f32);
        let v = (r1.ceil() * -0.5).trunc() as i64;
        let h = (1 - v) as usize;
        (0, h, 0, (2 * h - 1) as u32)
    }
}

fn blur_menet(
    alfa: &mut [u8],
    szelesseg: u32,
    magassag: u32,
    vizszintes: bool,
    (k, h, w, oszto): (u32, usize, u32, u32),
) {
    let mut kimenet = vec![0; alfa.len()];
    let szeles = szelesseg as usize;
    let magas = magassag as usize;
    let belso_suly = 1_u32 << k;
    let feldolgoz = |kezdo: usize, lepes: usize, hossz: usize, forras: &[u8], cel: &mut [u8]| {
        let index = |pozicio: isize| -> usize {
            kezdo + pozicio.clamp(0, hossz as isize - 1) as usize * lepes
        };
        let mut belso_osszeg = 0_u32;
        for pozicio in -(h as isize) + 1..h as isize {
            belso_osszeg += u32::from(forras[index(pozicio)]);
        }
        for pozicio in 0..hossz {
            let bal = u32::from(forras[index(pozicio as isize - h as isize)]);
            let jobb = u32::from(forras[index(pozicio as isize + h as isize)]);
            let ertek =
                (belso_osszeg * belso_suly + (bal + jobb) * w) / oszto;
            cel[kezdo + pozicio * lepes] = ertek as u8;
            if pozicio + 1 < hossz {
                let kilepo = u32::from(forras[index(pozicio as isize - h as isize + 1)]);
                let belepo = u32::from(forras[index(pozicio as isize + h as isize)]);
                belso_osszeg = belso_osszeg - kilepo + belepo;
            }
        }
    };
    if vizszintes {
        for y in 0..magas {
            feldolgoz(y * szeles, 1, szeles, alfa, &mut kimenet);
        }
    } else {
        for x in 0..szeles {
            feldolgoz(x, szeles, magas, alfa, &mut kimenet);
        }
    }
    alfa.copy_from_slice(&kimenet);
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    // A tábla a PicasaPy 0740144f teljes parse_filters + apply_filters láncából készült.
    // Előállító parancs és futtatókód:
    // PYTHONPATH=.tmp/picasapy-0740144f/src /usr/bin/python3 - <<'PY' > .tmp/dropshadow.csv
    // import sys
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // cases = [
    //     ('odd_default', 5, 3, 'DropShadow=1;', [(0, 0), (32, 30), (14, 10), (18, 12), (13, 11), (16, 9), (16, 13), (16, 15)]),
    //     ('even_custom', 4, 3, 'DropShadow=1,2,45,3,00ff0000,00ffffff,50;', [(0, 0), (13, 12), (4, 4), (7, 6), (3, 5), (6, 3), (6, 7), (6, 9)]),
    //     ('one_by_n', 1, 5, 'DropShadow=1,2,270,1.5,000000ff,00cccccc,0;', [(0, 0), (6, 10), (3, 5), (3, 9), (2, 6), (3, 4), (3, 10)]),
    //     ('range_behavior', 3, 2, 'DropShadow=1,31,-1,-1,ff0000,eeeeee,101;', [(0, 0), (34, 5), (0, 3), (2, 4), (1, 2), (1, 5)]),
    //     ('k0_blur100', 200, 150, 'DropShadow=1,2,45,100,00112233,ff345678,42;', [(0, 0), (471, 0), (0, 421), (471, 421), (135, 135), (334, 284), (115, 210), (134, 210), (135, 210), (136, 210), (185, 210), (235, 210), (285, 210), (334, 210), (335, 210), (355, 210), (235, 115), (235, 134), (235, 135), (235, 136), (235, 172), (235, 247), (235, 284), (235, 285), (235, 286), (235, 305)]),
    //     ('blur255', 200, 150, 'DropShadow=1,2,45,255,00112233,ff345678,42;', [(0, 0), (889, 0), (0, 839), (889, 839), (344, 344), (543, 493), (324, 419), (343, 419), (344, 419), (345, 419), (394, 419), (444, 419), (494, 419), (543, 419), (544, 419), (564, 419), (444, 324), (444, 343), (444, 344), (444, 345), (444, 381), (444, 456), (444, 493), (444, 494), (444, 495), (444, 514)]),
    //     ('blur300', 200, 150, 'DropShadow=1,2,45,300,00112233,ff345678,42;', [(0, 0), (889, 0), (0, 839), (889, 839), (344, 344), (543, 493), (324, 419), (343, 419), (344, 419), (345, 419), (394, 419), (444, 419), (494, 419), (543, 419), (544, 419), (564, 419), (444, 324), (444, 343), (444, 344), (444, 345), (444, 381), (444, 456), (444, 493), (444, 494), (444, 495), (444, 514)]),
    //     ('nf_distance_base', 33, 31, 'DropShadow=1,4,45,3,00ff0000,00ffffff,50;', [(0, 0), (42, 0), (0, 40), (42, 40), (3, 3), (35, 33), (2, 18), (3, 18), (4, 18), (11, 18), (19, 18), (27, 18), (35, 18), (36, 18), (19, 2), (19, 3), (19, 4), (19, 10), (19, 26), (19, 33), (19, 34), (19, 35)]),
    //     ('nf_angle_base', 33, 31, 'DropShadow=1,2,90,3,00ff0000,00ffffff,50;', [(0, 0), (42, 0), (0, 40), (42, 40), (5, 3), (37, 33), (4, 18), (5, 18), (6, 18), (13, 18), (21, 18), (29, 18), (37, 18), (38, 18), (21, 2), (21, 3), (21, 4), (21, 10), (21, 26), (21, 33), (21, 34), (21, 35)]),
    //     ('nf_blur_base', 33, 31, 'DropShadow=1,2,45,10,00ff0000,00ffffff,50;', [(0, 0), (60, 0), (0, 58), (60, 58), (13, 13), (45, 43), (12, 28), (13, 28), (14, 28), (21, 28), (29, 28), (37, 28), (45, 28), (46, 28), (29, 12), (29, 13), (29, 14), (29, 20), (29, 36), (29, 43), (29, 44), (29, 45)]),
    //     ('nf_fade_base', 33, 31, 'DropShadow=1,2,45,3,00ff0000,00ffffff,30;', [(0, 0), (42, 0), (0, 40), (42, 40), (4, 4), (36, 34), (3, 19), (4, 19), (5, 19), (12, 19), (20, 19), (28, 19), (36, 19), (37, 19), (20, 3), (20, 4), (20, 5), (20, 11), (20, 27), (20, 34), (20, 35), (20, 36)]),
    //     ('background_short', 5, 3, 'DropShadow=1,2,45,3,000000,ffff,50;', [(0, 0), (14, 0), (0, 12), (14, 12), (4, 4), (8, 6), (3, 5), (4, 5), (5, 5), (6, 5), (7, 5), (8, 5), (9, 5), (6, 3), (6, 4), (6, 6), (6, 7), (6, 8)]),
    //     ('background_long', 5, 3, 'DropShadow=1,2,45,3,000000,123456789abc,50;', [(0, 0), (14, 0), (0, 12), (14, 12), (4, 4), (8, 6), (3, 5), (4, 5), (5, 5), (6, 5), (7, 5), (8, 5), (9, 5), (6, 3), (6, 4), (6, 6), (6, 7), (6, 8)]),
    //     ('alpha_blur', 9, 7, 'blur=1,0.5;DropShadow=1,6,135,12,ff00ff,00ffffff,65;', [(0, 0), (42, 40), (22, 13), (30, 19), (21, 14), (26, 12), (26, 20), (26, 22)]),
    //     ('alpha_dir_brite', 9, 7, 'dir_brite=1,0.5,-0.25;DropShadow=1,6,135,12,ff00ff,00123456,65;', [(0, 0), (42, 40), (22, 13), (30, 19), (21, 14), (26, 12), (26, 20), (26, 22)]),
    //     ('alpha_dir_sharp', 9, 7, 'dir_sharp=1,0.5,-0.25;DropShadow=1,4,45,8,00112233,00abcdef,40;', [(0, 0), (30, 28), (9, 9), (17, 15), (8, 10), (13, 8), (13, 16), (13, 18)]),
    //     ('alpha_dir_sat', 9, 7, 'dir_sat=1,0.5,-0.25;DropShadow=1,6,225,10,ff00ff,00654321,55;', [(0, 0), (36, 34), (19, 19), (27, 25), (18, 20), (23, 18), (23, 26), (23, 28)]),
    //     ('alpha_shadow', 9, 7, 'shadow=1,0.5,0.5,0.5;DropShadow=1,6,135,12,ff00ff,00ffffff,65;', [(0, 0), (42, 40), (22, 13), (30, 19), (21, 14), (26, 12), (26, 20), (26, 22)]),
    //     ('alpha_restored_by_warm', 9, 7, 'blur=1,0.5;warm=1;DropShadow=1,6,135,12,ff00ff,00ffffff,65;', [(0, 0), (42, 40), (22, 13), (30, 19), (21, 14), (26, 12), (26, 20), (26, 22)]),
    // ]
    // sorok = []
    // for name,w,h,lanc,coords in cases:
    //  src=np.empty((h,w,3),dtype=np.uint8)
    //  for y in range(h):
    //   for x in range(w): src[y,x]=[(67*x+29*y+11)%256,(17*x+83*y+37)%256,(113*x+41*y+73)%256]
    //  report=apply_filters(src.copy(),tuple(parse_filters(lanc))); assert not report.skipped; out=report.image
    //  pixels=";".join(f"{x},{y},{",".join(str(int(c)) for c in out[y,x])}" for x,y in coords)
    //  sorok.append(f"{name}|{w}|{h}|{lanc}|{out.shape[1]}|{out.shape[0]}|{pixels}")
    // sys.stdout.write("\n"+"\n".join(sorok)+"\n")
    // PY
    const PICASAPY_ELVARASOK: &str = r#"
odd_default|5|3|DropShadow=1;|33|31|0,0,255,255,255;32,30,255,255,255;14,10,11,37,73;18,12,81,15,95;13,11,247,247,247;16,9,248,248,248;16,13,243,243,243;16,15,242,242,242
even_custom|4|3|DropShadow=1,2,45,3,00ff0000,00ffffff,50;|14|13|0,0,255,255,255;13,12,255,255,255;4,4,11,37,73;7,6,14,254,238;3,5,255,245,245;6,3,255,240,240;6,7,255,195,195;6,9,255,240,240
one_by_n|1|5|DropShadow=1,2,270,1.5,000000ff,00cccccc,0;|7|11|0,0,204,204,204;6,10,204,204,204;3,5,11,37,73;3,9,127,113,237;2,6,160,160,215;3,4,127,127,223;3,10,204,204,204
range_behavior|3|2|DropShadow=1,31,-1,-1,ff0000,eeeeee,101;|35|6|0,0,238,238,238;34,5,238,238,238;0,3,11,37,73;2,4,174,154,84;1,2,238,238,238;1,5,238,238,238
k0_blur100|200|150|DropShadow=1,2,45,100,00112233,ff345678,42;|472|422|0,0,52,86,120;471,0,52,86,120;0,421,52,86,120;471,421,52,86,120;135,135,11,37,73;334,284,1,171,253;115,210,46,77,108;134,210,43,73,104;135,210,138,118,76;136,210,205,135,189;185,210,160,200,94;235,210,182,26,112;285,210,204,108,130;334,210,159,173,35;335,210,43,73,103;355,210,46,77,108;235,115,45,76,107;235,134,42,72,101;235,135,55,201,109;235,136,84,28,150;235,172,104,200,90;235,247,231,25,93;235,284,24,24,74;235,285,42,71,101;235,286,42,72,101;235,305,45,76,107
blur255|200|150|DropShadow=1,2,45,255,00112233,ff345678,42;|890|840|0,0,52,86,120;889,0,52,86,120;0,839,52,86,120;889,839,52,86,120;344,344,11,37,73;543,493,1,171,253;324,419,48,81,113;343,419,48,80,112;344,419,138,118,76;345,419,205,135,189;394,419,160,200,94;444,419,182,26,112;494,419,204,108,130;543,419,159,173,35;544,419,48,80,112;564,419,48,81,113;444,324,48,80,112;444,343,48,80,112;444,344,55,201,109;444,345,84,28,150;444,381,104,200,90;444,456,231,25,93;444,493,24,24,74;444,494,48,80,112;444,495,48,80,112;444,514,48,80,112
blur300|200|150|DropShadow=1,2,45,300,00112233,ff345678,42;|890|840|0,0,52,86,120;889,0,52,86,120;0,839,52,86,120;889,839,52,86,120;344,344,11,37,73;543,493,1,171,253;324,419,48,81,113;343,419,48,80,112;344,419,138,118,76;345,419,205,135,189;394,419,160,200,94;444,419,182,26,112;494,419,204,108,130;543,419,159,173,35;544,419,48,80,112;564,419,48,81,113;444,324,48,80,112;444,343,48,80,112;444,344,55,201,109;444,345,84,28,150;444,381,104,200,90;444,456,231,25,93;444,493,24,24,74;444,494,48,80,112;444,495,48,80,112;444,514,48,80,112
nf_distance_base|33|31|DropShadow=1,4,45,3,00ff0000,00ffffff,50;|43|41|0,0,255,255,255;42,0,255,255,255;0,40,255,255,255;42,40,255,255,255;3,3,11,37,73;35,33,209,255,55;2,18,255,251,251;3,18,190,2,176;4,18,1,19,33;11,18,214,138,56;19,18,238,18,192;27,18,6,154,72;35,18,30,34,208;36,18,255,148,148;19,2,255,251,251;19,3,59,53,89;19,4,88,136,130;19,10,6,122,120;19,26,214,170,8;19,33,161,239,39;19,34,255,148,148;19,35,255,176,176
nf_angle_base|33|31|DropShadow=1,2,90,3,00ff0000,00ffffff,50;|43|41|0,0,255,255,255;42,0,255,255,255;0,40,255,255,255;42,40,255,255,255;5,3,11,37,73;37,33,209,255,55;4,18,255,209,209;5,18,190,2,176;6,18,1,19,33;13,18,214,138,56;21,18,238,18,192;29,18,6,154,72;37,18,30,34,208;38,18,255,209,209;21,2,255,251,251;21,3,59,53,89;21,4,88,136,130;21,10,6,122,120;21,26,214,170,8;21,33,161,239,39;21,34,255,148,148;21,35,255,176,176
nf_blur_base|33|31|DropShadow=1,2,45,10,00ff0000,00ffffff,50;|61|59|0,0,255,255,255;60,0,255,255,255;0,58,255,255,255;60,58,255,255,255;13,13,11,37,73;45,43,209,255,55;12,28,255,208,208;13,28,190,2,176;14,28,1,19,33;21,28,214,138,56;29,28,238,18,192;37,28,6,154,72;45,28,30,34,208;46,28,255,189,189;29,12,255,207,207;29,13,59,53,89;29,14,88,136,130;29,20,6,122,120;29,36,214,170,8;29,43,161,239,39;29,44,255,188,188;29,45,255,198,198
nf_fade_base|33|31|DropShadow=1,2,45,3,00ff0000,00ffffff,30;|43|41|0,0,255,255,255;42,0,255,255,255;0,40,255,255,255;42,40,255,255,255;4,4,11,37,73;36,34,209,255,55;3,19,255,229,229;4,19,190,2,176;5,19,1,19,33;12,19,214,138,56;20,19,238,18,192;28,19,6,154,72;36,19,30,34,208;37,19,255,144,144;20,3,255,229,229;20,4,59,53,89;20,5,88,136,130;20,11,6,122,120;20,27,214,170,8;20,34,161,239,39;20,35,255,144,144;20,36,255,190,190
background_short|5|3|DropShadow=1,2,45,3,000000,ffff,50;|15|13|0,0,0,255,255;14,0,0,255,255;0,12,0,255,255;14,12,0,255,255;4,4,11,37,73;8,6,81,15,95;3,5,0,245,245;4,5,40,120,114;5,5,107,137,227;6,5,174,154,84;7,5,241,171,197;8,5,52,188,54;9,5,0,209,209;6,3,0,240,240;6,4,145,71,43;6,6,203,237,125;6,7,0,192,192;6,8,0,216,216
background_long|5|3|DropShadow=1,2,45,3,000000,123456789abc,50;|15|13|0,0,52,86,120;14,0,52,86,120;0,12,52,86,120;14,12,52,86,120;4,4,11,37,73;8,6,81,15,95;3,5,49,82,115;4,5,40,120,114;5,5,107,137,227;6,5,174,154,84;7,5,241,171,197;8,5,52,188,54;9,5,42,70,98;6,3,48,80,112;6,4,145,71,43;6,6,203,237,125;6,7,39,64,90;6,8,44,72,101
alpha_blur|9|7|blur=1,0.5;DropShadow=1,6,135,12,ff00ff,00ffffff,65;|43|41|0,0,255,255,255;42,40,255,255,255;22,13,255,255,255;30,19,255,255,255;21,14,255,255,255;26,12,255,255,255;26,20,255,255,255;26,22,255,255,255
alpha_dir_brite|9|7|dir_brite=1,0.5,-0.25;DropShadow=1,6,135,12,ff00ff,00123456,65;|43|41|0,0,18,52,86;42,40,18,52,86;22,13,18,52,86;30,19,18,52,86;21,14,18,52,86;26,12,18,52,86;26,20,18,52,86;26,22,18,52,86
alpha_dir_sharp|9|7|dir_sharp=1,0.5,-0.25;DropShadow=1,4,45,8,00112233,00abcdef,40;|31|29|0,0,171,205,239;30,28,171,205,239;9,9,171,205,239;17,15,171,205,239;8,10,171,205,239;13,8,171,205,239;13,16,171,205,239;13,18,171,205,239
alpha_dir_sat|9|7|dir_sat=1,0.5,-0.25;DropShadow=1,6,225,10,ff00ff,00654321,55;|37|35|0,0,101,67,33;36,34,101,67,33;19,19,101,67,33;27,25,101,67,33;18,20,101,67,33;23,18,101,67,33;23,26,101,67,33;23,28,101,67,33
alpha_shadow|9|7|shadow=1,0.5,0.5,0.5;DropShadow=1,6,135,12,ff00ff,00ffffff,65;|43|41|0,0,255,255,255;42,40,255,255,255;22,13,255,255,255;30,19,255,255,255;21,14,255,255,255;26,12,255,255,255;26,20,255,255,255;26,22,255,255,255
alpha_restored_by_warm|9|7|blur=1,0.5;warm=1;DropShadow=1,6,135,12,ff00ff,00ffffff,65;|43|41|0,0,255,255,255;42,40,255,255,255;22,13,27,62,62;30,19,194,117,156;21,14,255,243,255;26,12,255,249,255;26,20,255,242,255;26,22,255,242,255
"#;

    // A PicasaPy teljes lánca a hibás lépést kihagyta; a kimenet minden sorban a bemenet.
    // Ugyanaz az előállító parancs, mint a fenti táblánál, `report.skipped` kiírásával.
    const PICASAPY_KIHAGYASOK: &str = r#"
bad_angle|16|16|DropShadow=1,4,not-a-number,10,000000,ffffff,30;|DropShadow
bad_blur|16|16|DropShadow=1,4,90,nope,000000,ffffff,30;|DropShadow
bad_fade|16|16|DropShadow=1,4,90,10,000000,ffffff,nope;|DropShadow
background_empty|16|16|DropShadow=1,4,90,10,000000,,30;|DropShadow
background_bad_hex|16|16|DropShadow=1,4,90,10,000000,zzzz,30;|DropShadow
pixel_cap|1|1|DropShadow=1,2,45,10,000000,ffffff,30;|DropShadow
large_offset|16|16|DropShadow=1,1e30,90,10,000000,ffffff,30;|DropShadow
"#;

    fn mintakep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    #[test]
    fn dropshadow_teljes_picasapy_lanc_mert_pixelei_egyeznek() {
        for sor in PICASAPY_ELVARASOK
            .lines()
            .filter(|sor| !sor.is_empty() && !sor.starts_with('#'))
        {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 7);
            let szelesseg: u32 = mezok[1].parse().unwrap_or_default();
            let magassag: u32 = mezok[2].parse().unwrap_or_default();
            let vart_szelesseg: u32 = mezok[4].parse().unwrap_or_default();
            let vart_magassag: u32 = mezok[5].parse().unwrap_or_default();
            let futas = crate::alkalmaz_szigoruan(mezok[3], &mintakep(szelesseg, magassag));
            assert!(futas.is_ok(), "a teljes effektlánc hibát adott: {futas:?}");
            let eredmeny = futas.unwrap_or_default();
            assert_eq!(
                eredmeny.dimensions(),
                (vart_szelesseg, vart_magassag),
                "kimeneti méret, eset: {}",
                mezok[0]
            );
            for pixel in mezok[6].split(';') {
                let adatok: Vec<u32> = pixel
                    .split(',')
                    .map(|adat| adat.parse().unwrap_or_default())
                    .collect();
                assert_eq!(adatok.len(), 5);
                assert_eq!(
                    eredmeny.get_pixel(adatok[0], adatok[1]).0,
                    [adatok[2] as u8, adatok[3] as u8, adatok[4] as u8],
                    "képpont, eset: {}, hely: {},{}",
                    mezok[0],
                    adatok[0],
                    adatok[1]
                );
            }
        }
    }

    #[test]
    fn dropshadow_nagy_blurnel_a_picasapy_sugarfelso_korlatat_hasznalja() {
        assert_eq!(super::vagott_sugar(255.0, 890), 253.0);
        assert_eq!(super::vagott_sugar(300.0, 890), 253.0);
    }

    #[test]
    fn dropshadow_hianyzo_parameterek_alapertelmezettek() {
        let bemenet = mintakep(5, 3);
        let alap_futas = super::alkalmaz(&bemenet, &[]);
        assert!(alap_futas.is_ok(), "az alapértékek hibát adtak: {alap_futas:?}");
        let eredmeny = alap_futas.unwrap_or_default();
        let explicit_futas = super::alkalmaz(
            &bemenet,
            &parameterek(&["4", "90", "10", "000000", "ffffff", "30"]),
        );
        assert!(
            explicit_futas.is_ok(),
            "a megadott alapértékek hibát adtak: {explicit_futas:?}"
        );
        let explicit = explicit_futas.unwrap_or_default();

        assert_eq!(eredmeny, explicit);
        assert_eq!(eredmeny.dimensions(), (33, 31));
        assert_eq!(eredmeny.get_pixel(14, 10).0, bemenet.get_pixel(0, 0).0);
    }

    #[test]
    fn dropshadow_ures_es_nem_szam_parameterek_hibat_adnak() {
        let bemenet = mintakep(2, 2);
        for ertek in ["", "nem-szam"] {
            assert!(matches!(
                super::alkalmaz(&bemenet, &parameterek(&[ertek])),
                Err(crate::Hiba::HibasParameter { .. })
            ));
        }
        assert!(matches!(
            super::alkalmaz(&bemenet, &parameterek(&["4", "90", "10", ""])),
            Err(crate::Hiba::HibasParameter { .. })
        ));
    }

    #[test]
    fn dropshadow_tartomanyon_kivuli_parameterek_picasapy_szerint_mukodnek() {
        let bemenet = mintakep(3, 2);
        let futas = super::alkalmaz(
            &bemenet,
            &parameterek(&["31", "-1", "-1", "ff0000", "eeeeee", "101"]),
        );
        assert!(futas.is_ok(), "a szélső paraméterek hibát adtak: {futas:?}");
        let eredmeny = futas.unwrap_or_default();

        assert_eq!(eredmeny.dimensions(), (35, 6));
        assert_eq!(eredmeny.get_pixel(0, 3).0, bemenet.get_pixel(0, 0).0);
        assert_eq!(eredmeny.get_pixel(2, 4).0, bemenet.get_pixel(2, 1).0);
    }

    #[test]
    fn dropshadow_nem_veges_szamok_a_picasapy_alaperteket_hasznaljak() {
        let bemenet = mintakep(33, 31);
        let alap_parameterek = parameterek(&["2", "45", "3", "00ff0000", "00ffffff", "50"]);

        for (index, alap) in [(0, "4"), (1, "90"), (2, "10"), (5, "30")] {
            let mut fallback = alap_parameterek.clone();
            fallback[index] = alap.to_owned();
            let elvart = super::alkalmaz(&bemenet, &fallback);
            assert!(elvart.is_ok(), "a PicasaPy-alapérték hibát adott: {elvart:?}");
            let elvart = elvart.unwrap_or_default();

            for ertek in ["nan", "inf", "1e999"] {
                let mut parameterek = alap_parameterek.clone();
                parameterek[index] = ertek.to_owned();
                let kimenet = super::alkalmaz(&bemenet, &parameterek);
                assert!(
                    matches!(kimenet, Ok(ref kep) if kep == &elvart),
                    "nem véges érték, mező: {index}, érték: {ertek}"
                );
            }
        }
    }

    #[test]
    fn dropshadow_hibas_szamok_es_hatter_szin_kihagyjak_a_lepest() {
        let esetek: Vec<_> = PICASAPY_KIHAGYASOK.lines().filter(|sor| !sor.is_empty()).collect();
        for sor in esetek {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 5);
            let szelesseg: u32 = mezok[1].parse().unwrap_or_default();
            let magassag: u32 = mezok[2].parse().unwrap_or_default();
            let bemenet = mintakep(szelesseg, magassag);
            assert_eq!(mezok[4], "DropShadow");
            let futas = crate::alkalmaz(mezok[3], &bemenet);
            assert!(
                matches!(futas, Ok(ref kep) if kep == &bemenet),
                "kihagyott effekt kimenete, eset: {}",
                mezok[0]
            );
        }
    }

    #[test]
    fn dropshadow_szigoru_lancban_is_megkapja_a_nullas_alfaallapotot() {
        let bemenet = mintakep(9, 7);
        let lanc = "blur=1,0.5;DropShadow=1,6,135,12,ff00ff,00ffffff,65;";
        let egyben = crate::alkalmaz_szigoruan(lanc, &bemenet);
        assert!(egyben.is_ok(), "a teljes lánc hibát adott: {egyben:?}");
        let Ok(egyben) = egyben else { return };
        let elmosott = crate::alkalmaz_szigoruan("blur=1,0.5;", &bemenet);
        assert!(elmosott.is_ok(), "az elmosás hibát adott: {elmosott:?}");
        let Ok(elmosott) = elmosott else { return };
        let kulon = crate::alkalmaz_szigoruan(
            "DropShadow=1,6,135,12,ff00ff,00ffffff,65;",
            &elmosott,
        );
        assert!(kulon.is_ok(), "a külön Vetett árnyék lépés hibát adott: {kulon:?}");
        let Ok(kulon) = kulon else { return };
        assert_ne!(egyben, kulon);
        let megengedo = crate::alkalmaz(lanc, &bemenet);
        assert!(megengedo.is_ok(), "a megengedő lánc hibát adott: {megengedo:?}");
        let Ok(megengedo) = megengedo else { return };
        assert_eq!(egyben, megengedo);
    }
    fn regi_kerekites(tavolsag: f64, szog: f64) -> (i64, i64) {
        let kerekit = |ertek: f64| {
            if ertek >= 0.0 {
                (ertek + 0.5).floor() as i64
            } else {
                -((-ertek + 0.5).floor() as i64)
            }
        };
        let radian = szog.to_radians();
        (
            kerekit((radian.cos() + 6.7e-6) * tavolsag + 0.001825),
            kerekit((radian.sin() + 6.7e-6) * tavolsag + 0.001825),
        )
    }

    fn regio_digest(
        kep: &RgbImage,
        x0: u32,
        y0: u32,
        szelesseg: u32,
        magassag: u32,
    ) -> (String, String) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        let mut index = 0_u64;
        for y in y0..y0 + magassag {
            for x in x0..x0 + szelesseg {
                for bajt in kep.get_pixel(x, y).0 {
                    fnv = (fnv ^ u64::from(bajt)).wrapping_mul(0x100000001b3);
                    sulyozott = sulyozott.wrapping_add((index + 1) * u64::from(bajt));
                    index += 1;
                }
            }
        }
        (format!("{fnv:016x}"), format!("{sulyozott:016x}"))
    }

    #[test]
    fn arnyek_eltolas_a_picasapy_tablajaval_egyezik() {
        for (tavolsag, szog, vart) in [
            (3.0, 85.0, (0, 2)),
            (3.0, 100.0, (-1, 2)),
            (4.0, 45.0, (2, 2)),
            (3.0, 90.0, (0, 3)),
            (3.0, 80.0, (0, 2)),
            (1.0, 30.0, (0, 0)),
            (1.0, 60.0, (0, 0)),
            (1.0, 120.0, (-1, 0)),
            (3.0, 30.0, (2, 1)),
            (1.0, 90.0, (0, 1)),
            (5.0, 180.0, (-5, 0)),
            (5.0, 270.0, (0, -5)),
            (30.0, 0.0, (30, 0)),
            (30.0, 360.0, (30, 0)),
            (0.0, 45.0, (0, 0)),
        ] {
            assert_eq!(
                super::arnyek_eltolas(tavolsag, szog),
                Ok(vart),
                "távolság: {tavolsag}, szög: {szog}"
            );
        }
        for (tavolsag, szog, vart) in [
            (1.0, 30.0, (0, 0)),
            (1.0, 60.0, (0, 0)),
            (1.0, 120.0, (-1, 0)),
            (3.0, 30.0, (2, 1)),
            (3.0, 85.0, (0, 2)),
        ] {
            assert_ne!(regi_kerekites(tavolsag, szog), vart);
        }
        let mut eltero = 0;
        for tavolsag in 0..31 {
            for szog in 0..360 {
                let tavolsag = f64::from(tavolsag);
                let szog = f64::from(szog);
                if super::arnyek_eltolas(tavolsag, szog) != Ok(regi_kerekites(tavolsag, szog)) {
                    eltero += 1;
                }
            }
        }
        assert_eq!(eltero, 7980);
        for tavolsag in [1_i64, 2, 3, 5, 8, 12, 40] {
            for szog in 0..360 {
                let eltolas = super::arnyek_eltolas(tavolsag as f64, f64::from(szog));
                assert!(eltolas.is_ok(), "eltolás hibázott: {eltolas:?}");
                let Ok((dx, dy)) = eltolas else { return };
                assert!(dx.abs() <= tavolsag && dy.abs() <= tavolsag);
            }
        }
    }

    #[test]
    fn fade_alfa_a_picasapy_csonkolt_ertekekkel_egyezik() {
        for (fade, vart) in [
            (2.0, 249),
            (50.0, 127),
            (99.0, 2),
            (0.0, 255),
            (30.0, 178),
            (100.0, 0),
            (60.0, 102),
            (150.0, 0),
            (-50.0, 255),
        ] {
            assert_eq!(super::fade_alfa(fade), vart, "fade: {fade}");
        }
        let kep = RgbImage::from_pixel(80, 80, Rgb([128, 128, 128]));
        let futas = super::alkalmaz(
            &kep,
            &parameterek(&["60", "0", "1", "000000", "ffffff", "50"]),
        );
        assert!(futas.is_ok(), "a kész kép hibázott: {futas:?}");
        let Ok(kimenet) = futas else { return };
        let legnagyobb = kimenet
            .pixels()
            .map(|pixel| 255 - i32::from(pixel[0]))
            .fold(0, i32::max);
        assert_eq!(legnagyobb, 127);
        assert_eq!(kimenet.get_pixel(100, 40).0, [128, 128, 128]);
    }

    #[test]
    fn tavoli_arnyek_es_elmosas_a_picasapy_futtatasaval_egyezik() {
        let kep = RgbImage::from_pixel(60, 40, Rgb([128, 128, 128]));
        for (fade, vart) in [
            ("0", [10, 20, 30]),
            ("30", [82, 86, 90]),
            ("50", [130, 130, 130]),
            ("100", [250, 240, 230]),
        ] {
            let futas = super::alkalmaz(
                &kep,
                &parameterek(&["30", "0", "2", "000a141e", "00faf0e6", fade]),
            );
            assert!(futas.is_ok(), "a távoli árnyék hibázott: {futas:?}");
            let Ok(kimenet) = futas else { return };
            assert_eq!(kimenet.get_pixel(80, 23).0, vart, "fade: {fade}");
        }
        let futas = super::alkalmaz(
            &kep,
            &parameterek(&["6", "45", "5", "000a141e", "00faf0e6", "30"]),
        );
        assert!(futas.is_ok(), "az elmosás hibázott: {futas:?}");
        let Ok(kimenet) = futas else { return };
        assert_eq!(
            regio_digest(&kimenet, 51, 21, 20, 30),
            (
                "6c039a49e2cb8cdb".to_owned(),
                "000000000f923254".to_owned()
            )
        );
        let futas = super::alkalmaz(
            &kep,
            &parameterek(&["4", "90", "10", "000a141e", "00faf0e6", "30"]),
        );
        assert!(futas.is_ok(), "a vászon hibázott: {futas:?}");
        let Ok(kimenet) = futas else { return };
        assert_eq!(kimenet.dimensions(), (88, 68));
    }

    #[test]
    fn tort_tavolsagnal_a_kep_helye_a_picasapy_esetevel_egyezik() {
        let kep = RgbImage::from_pixel(1280, 807, Rgb([255, 255, 255]));
        let lanc = "DropShadow=1,5.692017,241.473639,41.331983,00c9dd31,005df725,98.258864;";
        let futas = crate::alkalmaz_szigoruan(lanc, &kep);
        assert!(futas.is_ok(), "a lánc hibázott: {futas:?}");
        let Ok(kimenet) = futas else { return };
        assert_eq!(kimenet.dimensions(), (1392, 919));
        let mut doboz = (u32::MAX, u32::MAX, 0_u32, 0_u32);
        for (x, y, pixel) in kimenet.enumerate_pixels() {
            if pixel.0 == [255, 255, 255] {
                doboz.0 = doboz.0.min(x);
                doboz.1 = doboz.1.min(y);
                doboz.2 = doboz.2.max(x + 1);
                doboz.3 = doboz.3.max(y + 1);
            }
        }
        assert_eq!(doboz, (59, 61, 1339, 868));
    }

}
