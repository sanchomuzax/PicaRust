// A PicasaPy Élesítés (unsharp) effektje a teljes renderelési lánc paramétereivel.
//
// A PicasaPy 0740144f teljes parse_filters + apply_filters láncának képpontjai
// és teljes képes ellenőrzőösszegei.
// Előállítás:
// ```sh
// mkdir -p .tmp/picasapy-0740144f
// git -C "$PICASAPY_REPO" archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 src/picasapy | tar -x -C .tmp/picasapy-0740144f
// PICASAPY_SRC=.tmp/picasapy-0740144f/src python3 - <<'PY'
// import logging, sys, warnings
// import numpy as np
// sys.path.insert(0, ".tmp/picasapy-0740144f/src")
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// warnings.filterwarnings("ignore")
// def lcg_image(w, h, seed):
//     state = seed
//     data = np.zeros((h, w, 3), dtype=np.uint8)
//     for y in range(h):
//         for x in range(w):
//             for c in range(3):
//                 state = (state * 6364136223846793005 + 1442695040888963407) & 0xffffffffffffffff
//                 data[y, x, c] = (state >> 33) & 0xff
//     return data
// def forras(nev, w, h):
//     if nev == "saturated":
//         kep = np.zeros((h, w, 3), dtype=np.uint8)
//         kep[h//4 : 3*h//4, w//4 : 3*w//4] = 255
//         return kep
//     if nev == "tie":
//         y, x = np.indices((h, w), dtype=np.uint64)
//         return np.stack(((x*13 + y*7)%256, (x*17 + y*31)%256, (x*23 + y*11)%256), axis=-1).astype(np.uint8)
//     if nev == "lcg_seed7":
//         return lcg_image(w, h, 7)
//     if nev == "lcg_seed36":
//         return lcg_image(w, h, 36)
//     y, x = np.indices((h, w), dtype=np.uint64)
//     return np.stack(((67*x + 29*y + 11)%256, (17*x + 83*y + 37)%256, (113*x + 41*y + 73)%256), axis=-1).astype(np.uint8)
// def digest(a):
//     fnv = 0xcbf29ce484222325
//     suly = 0
//     for i, b in enumerate(a.reshape(-1)):
//         fnv = ((fnv ^ int(b)) * 0x100000001b3) & 0xffffffffffffffff
//         suly = (suly + (i + 1) * int(b)) & 0xffffffffffffffff
//     return f"{fnv:016x}", f"{suly:016x}"
// cases = [
//     ("odd_9x7", 9, 7, "unsharp=1;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,0.0;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,0.3;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,0.6;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,1.0;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,1.5;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,-0.5;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,inf;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,-inf;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,nan;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,1e999;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,0.5,;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,0.5,,;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,0.5,x;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1, 0.5 ;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,0.001953125;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("odd_9x7", 9, 7, "unsharp=1,0.0019;", [(0,0), (8,0), (0,6), (8,6), (4,3), (2,1), (6,5)]),
//     ("even_8x6", 8, 6, "unsharp=1,0.3;", [(0,0), (7,0), (0,5), (7,5), (4,3), (2,1), (6,4)]),
//     ("non_square_15x3", 15, 3, "unsharp=1,0.7;", [(0,0), (14,0), (0,2), (14,2), (7,1), (3,0), (11,2)]),
//     ("one_by_n_1x11", 1, 11, "unsharp=1,0.5;", [(0,0), (0,10), (0,5), (0,2), (0,8)]),
//     ("n_by_one_13x1", 13, 1, "unsharp=1,0.5;", [(0,0), (12,0), (6,0), (3,0), (9,0)]),
//     ("saturated", 12, 10, "unsharp=1,1.0;", [(0,0), (11,0), (0,9), (11,9), (6,5), (3,2), (9,7)]),
//     ("tie", 11, 9, "unsharp=1,0.6;", [(0,0), (10,0), (0,8), (10,8), (5,4), (2,2), (8,6)]),
//     ("large_64x48", 64, 48, "unsharp=1;", [(0,0), (63,0), (0,47), (63,47), (32,24), (16,12), (48,36)]),
//     ("lcg_seed7", 16, 16, "unsharp=1;", [(0,0), (15,0), (0,15), (15,15), (8,8), (4,4), (12,12)]),
//     ("lcg_seed36", 16, 16, "unsharp=1;", [(0,0), (15,0), (0,15), (15,15), (8,8), (4,4), (12,12)]),
// ]
// for nev, w, h, lanc, sample_points in cases:
//     src = forras(nev, w, h)
//     res = apply_filters(src.copy(), tuple(parse_filters(lanc))).image
//     samples_str = ";".join(f"{x},{y},{bytes(res[y, x]).hex()}" for x, y in sample_points)
//     fnv, suly = digest(res)
//     print(f"{nev}|{w}|{h}|{lanc}|{samples_str}|{fnv}|{suly}")
// PY
// ```

pub const NEV: &str = "unsharp";
pub const LANC_NEV: &str = "unsharp";

const BSPLINE_TARTOSUGAR: f64 = 2.0;
const SZELESITO_TOBBLET: f64 = 0.001;
const KERNEL_SKALA: f64 = 1.5;
const FIX_KEREKITO: i32 = 255;
const FIX_ELTOLAS: u32 = 14;
const KEVERES_SKALA: f64 = 512.0;
const KEVERES_ELTOLAS: u32 = 8;
const ALAP_EROSSEG: f64 = 0.6;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let erosseg = hatas(parameterek)?;
    Ok(unsharp_alkalmaz(kep, erosseg))
}

pub(super) fn unsharp_alkalmaz(kep: &image::RgbImage, erosseg: f64) -> image::RgbImage {
    if kep.width() == 0 || kep.height() == 0 {
        return kep.clone();
    }

    let k = (KEVERES_SKALA * erosseg).trunc() as i32;
    if k == 0 {
        return kep.clone();
    }

    let elmosott = unsharp_elmosas(kep);
    unsharp_keveres(kep, &elmosott, k)
}

fn hatas(parameterek: &[String]) -> Result<f64, crate::Hiba> {
    if parameterek.is_empty() {
        return Ok(ALAP_EROSSEG);
    }
    let ertekek = parameterek
        .iter()
        .map(|param| {
            let ertek = param
                .trim()
                .parse::<f64>()
                .map_err(|_| hibas_parameter(param.clone()))?;
            if ertek.is_nan() {
                return Err(hibas_parameter(param.clone()));
            }
            Ok(ertek)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let erosseg = ertekek.first().copied().unwrap_or(ALAP_EROSSEG);
    Ok(erosseg.clamp(0.0, 1.0))
}

fn hibas_parameter(ok: String) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok,
    }
}

fn cubic_bspline(x: f64) -> f64 {
    let x = x.abs();
    if x >= BSPLINE_TARTOSUGAR {
        0.0
    } else if x >= 1.0 {
        let tav = 2.0 - x;
        tav * tav * tav / 6.0
    } else {
        (4.0 - 6.0 * x * x + 3.0 * x * x * x) / 6.0
    }
}

fn tengely_sulyok(meret: usize) -> Vec<[i32; 7]> {
    let leptek = KERNEL_SKALA + SZELESITO_TOBBLET;
    let nyers_sulyok = [
        cubic_bspline(-3.0 / leptek),
        cubic_bspline(-2.0 / leptek),
        cubic_bspline(-1.0 / leptek),
        cubic_bspline(0.0 / leptek),
        cubic_bspline(1.0 / leptek),
        cubic_bspline(2.0 / leptek),
        cubic_bspline(3.0 / leptek),
    ];

    let mut eredmeny = Vec::with_capacity(meret);
    for pos in 0..meret {
        let mut nyers = [0.0; 7];
        let mut osszeg = 0.0;
        for (csap, offset) in (-3..=3).enumerate() {
            let idx = pos as isize + offset;
            if idx >= 0 && (idx as usize) < meret {
                nyers[csap] = nyers_sulyok[csap];
                osszeg += nyers_sulyok[csap];
            }
        }

        let mut sulyok = [0i32; 7];
        let mut suly_osszeg = 0;
        for (csap, suly) in sulyok.iter_mut().enumerate() {
            let s = (nyers[csap] * 16383.0 / osszeg).trunc() as i32;
            *suly = s;
            suly_osszeg += s;
        }
        sulyok[3] += 16383 - suly_osszeg;
        eredmeny.push(sulyok);
    }
    eredmeny
}

fn unsharp_elmosas(kep: &image::RgbImage) -> image::RgbImage {
    let szelesseg = kep.width() as usize;
    let magassag = kep.height() as usize;

    let horiz_sulyok = tengely_sulyok(szelesseg);
    let mut koztes = image::RgbImage::new(kep.width(), kep.height());

    for y in 0..magassag {
        for (x, suly) in horiz_sulyok.iter().enumerate() {
            let mut osszeg_r = 0i32;
            let mut osszeg_g = 0i32;
            let mut osszeg_b = 0i32;

            for (csap, &w) in suly.iter().enumerate() {
                if w != 0 {
                    let sx = (x as isize + csap as isize - 3) as usize;
                    let pixel = kep.get_pixel(sx as u32, y as u32);
                    osszeg_r += w * i32::from(pixel[0]);
                    osszeg_g += w * i32::from(pixel[1]);
                    osszeg_b += w * i32::from(pixel[2]);
                }
            }

            let r = ((osszeg_r + FIX_KEREKITO) >> FIX_ELTOLAS) as u8;
            let g = ((osszeg_g + FIX_KEREKITO) >> FIX_ELTOLAS) as u8;
            let b = ((osszeg_b + FIX_KEREKITO) >> FIX_ELTOLAS) as u8;
            koztes.put_pixel(x as u32, y as u32, image::Rgb([r, g, b]));
        }
    }

    let vert_sulyok = tengely_sulyok(magassag);
    let mut elmosott = image::RgbImage::new(kep.width(), kep.height());

    for (y, suly) in vert_sulyok.iter().enumerate() {
        for x in 0..szelesseg {
            let mut osszeg_r = 0i32;
            let mut osszeg_g = 0i32;
            let mut osszeg_b = 0i32;

            for (csap, &w) in suly.iter().enumerate() {
                if w != 0 {
                    let sy = (y as isize + csap as isize - 3) as usize;
                    let pixel = koztes.get_pixel(x as u32, sy as u32);
                    osszeg_r += w * i32::from(pixel[0]);
                    osszeg_g += w * i32::from(pixel[1]);
                    osszeg_b += w * i32::from(pixel[2]);
                }
            }

            let r = ((osszeg_r + FIX_KEREKITO) >> FIX_ELTOLAS) as u8;
            let g = ((osszeg_g + FIX_KEREKITO) >> FIX_ELTOLAS) as u8;
            let b = ((osszeg_b + FIX_KEREKITO) >> FIX_ELTOLAS) as u8;
            elmosott.put_pixel(x as u32, y as u32, image::Rgb([r, g, b]));
        }
    }

    elmosott
}

fn unsharp_keveres(
    eredeti: &image::RgbImage,
    elmosott: &image::RgbImage,
    k: i32,
) -> image::RgbImage {
    let mut kimenet = image::RgbImage::new(eredeti.width(), eredeti.height());

    for (pixel_kimenet, (pixel_eredeti, pixel_elmosott)) in kimenet
        .pixels_mut()
        .zip(eredeti.pixels().zip(elmosott.pixels()))
    {
        *pixel_kimenet = unsharp_keveres_pixel(pixel_eredeti, pixel_elmosott, k);
    }

    kimenet
}

pub(super) fn unsharp_keveres_pixel(
    eredeti: &image::Rgb<u8>,
    elmosott: &image::Rgb<u8>,
    k: i32,
) -> image::Rgb<u8> {
    let mut csatornak = [0u8; 3];
    for (out_c, (&a_byte, &b_byte)) in csatornak
        .iter_mut()
        .zip(eredeti.0.iter().zip(elmosott.0.iter()))
    {
        let a = i32::from(a_byte);
        let b = i32::from(b_byte);
        let diff = a - b;
        let ki = a + ((diff * k) >> KEVERES_ELTOLAS);
        *out_c = ki.clamp(0, 255) as u8;
    }
    image::Rgb(csatornak)
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    const PICASAPY_ELVARASOK: &str = r#"
odd_9x7|9|7|unsharp=1;|0,0,00000d;8,0,00daf7;0,6,b4001b;8,6,ffc6ff;4,3,684b89;2,1,cda11f;6,5,0000ff|b71afc345ceb15f8|000000000022f146
odd_9x7|9|7|unsharp=1,0.0;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp=1,0.3;|0,0,000b2b;8,0,00c3e4;0,6,b6002d;8,6,eab2e8;4,3,6b5688;2,1,bd9d39;6,5,0c01e2|8b815009cf210b09|000000000022c32d
odd_9x7|9|7|unsharp=1,0.6;|0,0,00000d;8,0,00daf7;0,6,b4001b;8,6,ffc6ff;4,3,684b89;2,1,cda11f;6,5,0000ff|b71afc345ceb15f8|000000000022f146
odd_9x7|9|7|unsharp=1,1.0;|0,0,000000;8,0,00f9ff;0,6,b10003;8,6,ffe1ff;4,3,643c8a;2,1,e2a600;6,5,0000ff|572fda56ac089554|0000000000232d79
odd_9x7|9|7|unsharp=1,1.5;|0,0,000000;8,0,00f9ff;0,6,b10003;8,6,ffe1ff;4,3,643c8a;2,1,e2a600;6,5,0000ff|572fda56ac089554|0000000000232d79
odd_9x7|9|7|unsharp=1,-0.5;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp=1,inf;|0,0,000000;8,0,00f9ff;0,6,b10003;8,6,ffe1ff;4,3,643c8a;2,1,e2a600;6,5,0000ff|572fda56ac089554|0000000000232d79
odd_9x7|9|7|unsharp=1,-inf;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp=1,nan;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp=1,1e999;|0,0,000000;8,0,00f9ff;0,6,b10003;8,6,ffe1ff;4,3,643c8a;2,1,e2a600;6,5,0000ff|572fda56ac089554|0000000000232d79
odd_9x7|9|7|unsharp=1,0.5,;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp=1,0.5,,;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp=1,0.5,x;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp=1,;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
odd_9x7|9|7|unsharp=1, 0.5 ;|0,0,000017;8,0,00d3f1;0,6,b50021;8,6,fbc0ff;4,3,694f89;2,1,c8a028;6,5,0000fc|656e8a9560bbe704|000000000022f47d
odd_9x7|9|7|unsharp=1,0.001953125;|0,0,0a2448;8,0,22add1;0,6,b8163e;8,6,d19fc7;4,3,6d6188;2,1,ae9a53;6,5,2d29bc|b314fcd6f2ad0884|000000000022ab4a
odd_9x7|9|7|unsharp=1,0.0019;|0,0,0b2549;8,0,23add1;0,6,b9173f;8,6,d19fc7;4,3,6e6288;2,1,ae9a54;6,5,2e2abc|5e6c1fc6ba244ea3|000000000022ccce
even_8x6|8|6|unsharp=1,0.3;|0,0,000b2b;7,0,ee924c;0,5,99d500;7,5,811a15;4,3,6b5688;2,1,bd9d39;6,4,00ffa5|ece6465918cbbe30|000000000014d15a
non_square_15x3|15|3|unsharp=1,0.7;|0,0,000003;14,0,cc0094;0,2,30f3cb;14,2,fff6ff;7,1,ffff8a;3,0,ff2bdc;11,2,00a86d|90acba5e55556f41|000000000012aac8
one_by_n_1x11|1|11|unsharp=1,0.5;|0,0,000238;0,10,2e7cf5;0,5,9cff00;0,2,45ff9b;0,8,ffff91|eb7611ec18d4fc0a|0000000000011ee6
n_by_one_13x1|13|1|unsharp=1,0.5;|0,0,001e24;12,0,00f9bb;6,0,a68bff;3,0,ff58db;9,0,5ebe04|46dc88a596a7eda8|000000000001b3d6
saturated|12|10|unsharp=1,1.0;|0,0,000000;11,0,000000;0,9,000000;11,9,000000;6,5,ffffff;3,2,ffffff;9,7,000000|754b8c0e97c172bf|000000000038e7df
tie|11|9|unsharp=1,0.6;|0,0,000000;10,0,85a4ed;0,8,36ff53;10,8,c5bc4f;5,4,5ded9f;2,2,286044;8,6,923fff|0da2788914a54dbd|0000000000522d11
large_64x48|64|48|unsharp=1;|0,0,00000d;63,0,9c3300;0,47,4c77ff;63,47,ffb8dd;32,24,000000;16,12,a10000;48,36,ce0000|0f26c5ad05ec985e|0000000143a07f8e
lcg_seed7|16|16|unsharp=1;|0,0,501026;15,0,ff68f2;0,15,ec2706;15,15,9d5712;8,8,bb3cff;4,4,ccffc5;12,12,6b0bff|59a034a4e1b97b1a|00000000025cb060
lcg_seed36|16|16|unsharp=1;|0,0,ff5e4c;15,0,d8097f;0,15,fff6ff;15,15,cf3d00;8,8,85ffff;4,4,ffc500;12,12,f50000|55634dd02ee328d5|000000000239d7cf
"#;

    fn forras(nev: &str, szelesseg: u32, magassag: u32) -> RgbImage {
        if nev == "saturated" {
            let mut kep = RgbImage::new(szelesseg, magassag);
            for y in (magassag / 4)..(3 * magassag / 4) {
                for x in (szelesseg / 4)..(3 * szelesseg / 4) {
                    kep.put_pixel(x, y, Rgb([255, 255, 255]));
                }
            }
            return kep;
        }
        if nev == "tie" {
            return RgbImage::from_fn(szelesseg, magassag, |x, y| {
                let x = u64::from(x);
                let y = u64::from(y);
                Rgb([
                    ((x * 13 + y * 7) % 256) as u8,
                    ((x * 17 + y * 31) % 256) as u8,
                    ((x * 23 + y * 11) % 256) as u8,
                ])
            });
        }
        if nev == "lcg_seed7" {
            return lcg_kep(szelesseg, magassag, 7);
        }
        if nev == "lcg_seed36" {
            return lcg_kep(szelesseg, magassag, 36);
        }
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn lcg_kep(szelesseg: u32, magassag: u32, seed: u64) -> RgbImage {
        let mut state = seed;
        let mut kep = RgbImage::new(szelesseg, magassag);
        for y in 0..magassag {
            for x in 0..szelesseg {
                let mut csatornak = [0u8; 3];
                for c in &mut csatornak {
                    state = state
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    *c = ((state >> 33) & 0xff) as u8;
                }
                kep.put_pixel(x, y, Rgb(csatornak));
            }
        }
        kep
    }

    fn rgb(hex: &str) -> Rgb<u8> {
        assert_eq!(hex.len(), 6, "Hibas RGB-hexa: {hex}");
        let mut csatornak = [0; 3];
        for (index, csatorna) in csatornak.iter_mut().enumerate() {
            let kezdet = index * 2;
            let ertek = u8::from_str_radix(&hex[kezdet..kezdet + 2], 16);
            assert!(ertek.is_ok(), "Hibas RGB-hexa: {hex}");
            *csatorna = ertek.unwrap_or_default();
        }
        Rgb(csatornak)
    }

    fn mezo<'a>(mezok: &mut impl Iterator<Item = &'a str>, nev: &str) -> &'a str {
        let ertek = mezok.next();
        assert!(ertek.is_some(), "Hianyzo tablamezo: {nev}");
        ertek.unwrap_or_default()
    }

    fn u32_mezo(szoveg: &str, nev: &str) -> u32 {
        let ertek = szoveg.parse::<u32>();
        assert!(ertek.is_ok(), "Hibas tablamezo: {nev} ({szoveg})");
        ertek.unwrap_or_default()
    }

    fn parameter(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn teljes_hash(kep: &RgbImage) -> (String, String) {
        let mut fnv = 0xcbf29ce484222325_u64;
        let mut sulyozott = 0_u64;
        for (index, bajt) in kep.as_raw().iter().copied().enumerate() {
            fnv = (fnv ^ u64::from(bajt)).wrapping_mul(0x100000001b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(bajt));
        }
        (format!("{fnv:016x}"), format!("{sulyozott:016x}"))
    }

    #[test]
    fn picasapy_teljes_lanc_elvarasai_egyeznek() {
        let mut darab = 0;
        for sor in PICASAPY_ELVARASOK.trim().lines() {
            if sor.is_empty() || sor.starts_with('#') {
                continue;
            }
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 7, "Hibas mezoszam: {sor}");
            let nev = mezok[0];
            let szelesseg = u32_mezo(mezok[1], "szelesseg");
            let magassag = u32_mezo(mezok[2], "magassag");
            let lanc = mezok[3];
            let pontok = mezok[4];
            let vart_fnv = mezok[5];
            let vart_sulyozott = mezok[6];

            let bemenet = forras(nev, szelesseg, magassag);
            let eredmeny = crate::alkalmaz(lanc, &bemenet);
            assert!(eredmeny.is_ok(), "{nev}: a lanc hibat adott: {eredmeny:?}");
            let eredmeny = eredmeny.unwrap_or_default();
            assert_eq!(eredmeny.dimensions(), bemenet.dimensions(), "{nev}");

            for pont in pontok.split(';') {
                let mut adatok = pont.split(',');
                let x = u32_mezo(mezo(&mut adatok, "x"), "x");
                let y = u32_mezo(mezo(&mut adatok, "y"), "y");
                let vart_kimenet = rgb(mezo(&mut adatok, "kimeneti RGB"));
                assert_eq!(eredmeny.get_pixel(x, y), &vart_kimenet, "{nev} ({x},{y})");
            }
            assert_eq!(
                teljes_hash(&eredmeny),
                (vart_fnv.to_owned(), vart_sulyozott.to_owned()),
                "{nev} teljes kepe"
            );
            darab += 1;
        }
        assert_eq!(darab, 27);
    }

    #[test]
    fn parameterek_hianya_uressege_hibaja_es_neve_a_picasapy_szerint_viselkedik() {
        let kep = forras("parameter", 9, 7);
        let alap = alkalmaz(&kep, &[]);
        assert_eq!(alap, crate::alkalmaz("unsharp=1;", &kep));
        assert_ne!(alap, Ok(kep.clone()));

        // first() vs last() vedelem tobb parameter eseten:
        let elso_kettos = alkalmaz(&kep, &parameter(&["0.2", "0.8"]));
        assert_eq!(elso_kettos, alkalmaz(&kep, &parameter(&["0.2"])));
        assert_ne!(elso_kettos, alkalmaz(&kep, &parameter(&["0.8"])));

        // Szokozos parameter levagasa:
        assert_eq!(
            alkalmaz(&kep, &parameter(&["  0.5  "])),
            alkalmaz(&kep, &parameter(&["0.5"]))
        );

        // 1/512 kuszob erzekenysege (0.001953125 vs 0.0019):
        assert_eq!(crate::alkalmaz("unsharp=1,0.0019;", &kep), Ok(kep.clone()));
        assert_ne!(
            crate::alkalmaz("unsharp=1,0.001953125;", &kep),
            Ok(kep.clone())
        );

        // Zaro ures vagy hibas parameter kozvetlen hivasban hibat ad:
        for ertekek in [
            &[""][..],
            &["nem-szam"],
            &["nan"],
            &["0.5", ""],
            &["0.5", "", ""],
            &["0.5", "x"],
        ] {
            assert!(matches!(
                alkalmaz(&kep, &parameter(ertekek)),
                Err(Hiba::HibasParameter { effekt, .. }) if effekt == "unsharp"
            ));
        }

        // Lancban futtatva a hibas lepes kimarad, a kep valtozatlan marad:
        for lanc in [
            "unsharp=1,;",
            "unsharp=1,nem-szam;",
            "unsharp=1,nan;",
            "unsharp=1,0.5,;",
            "unsharp=1,0.5,,;",
            "unsharp=1,0.5,x;",
        ] {
            assert_eq!(crate::alkalmaz(lanc, &kep), Ok(kep.clone()), "{lanc}");
        }

        // Felesleges ervenyes parameter elvagja a lancot:
        let tobb_parameter = crate::lanc::ertelmez("unsharp=1,0.3,0.5;");
        assert!(tobb_parameter.lepesek.is_empty());
        assert!(tobb_parameter.elvagva.is_some());
        assert_eq!(crate::alkalmaz("unsharp=1,0.3,0.5;", &kep), Ok(kep.clone()));
    }

    #[test]
    fn tartomanyok_es_nem_veges_parameterek_a_picasapy_szerint_viselkednek() {
        let kep = forras("tartomany", 9, 7);
        let maximalis = crate::alkalmaz("unsharp=1,1.0;", &kep);
        assert_ne!(maximalis, Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("unsharp=1,0.0;", &kep), Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("unsharp=1,-0.5;", &kep), Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("unsharp=1,-inf;", &kep), Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("unsharp=1,1.5;", &kep), maximalis);
        assert_eq!(crate::alkalmaz("unsharp=1,inf;", &kep), maximalis);
        assert_eq!(crate::alkalmaz("unsharp=1,1e999;", &kep), maximalis);
    }

    #[test]
    fn ures_kepeken_sem_panikol_es_az_egypixeles_kep_valtozatlan() {
        let egy = RgbImage::from_pixel(1, 1, Rgb([11, 37, 73]));
        let eredmeny = alkalmaz(&egy, &[]);
        assert_eq!(eredmeny, Ok(egy));
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0)] {
            let kep = RgbImage::new(szelesseg, magassag);
            let kozvetlen = alkalmaz(&kep, &[]);
            assert!(kozvetlen.is_ok(), "{szelesseg}x{magassag}: {kozvetlen:?}");
            let kozvetlen = kozvetlen.unwrap_or_default();
            assert_eq!(kozvetlen.dimensions(), (szelesseg, magassag));
            assert_eq!(kozvetlen.pixels().count(), 0);
            let lanc = crate::alkalmaz("unsharp=1;", &kep);
            assert!(lanc.is_ok(), "{szelesseg}x{magassag}: {lanc:?}");
            let lanc = lanc.unwrap_or_default();
            assert_eq!(lanc.dimensions(), (szelesseg, magassag));
            assert_eq!(lanc.pixels().count(), 0);
        }
    }
}
