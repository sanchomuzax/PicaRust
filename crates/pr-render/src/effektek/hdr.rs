/// A PicasaPy `HDR` effekt a teljes lánc paramétereivel.
pub const NEV: &str = "hdr";
pub const LANC_NEV: &str = "HDR";

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let sugar = szam_parameter(parameterek, 0, 20.0, NEV)?.max(1.3);
    let erosseg = szam_parameter(parameterek, 1, 3.0, NEV)?;
    let fade = szam_parameter(parameterek, 2, 0.0, NEV)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let elmosott = nativ_elmosas(kep, sugar);
    let q11 = erosseg_q11(erosseg, NEV, "Strength Q11 értéken kívül")?;
    let kontrasztos = helyi_kontraszt(kep, &elmosott, q11);
    Ok(fade_keveres(kep, &kontrasztos, fade))
}

pub(super) fn szam_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
    effekt: &str,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = picasapy_float(nyers).ok_or_else(|| crate::Hiba::HibasParameter {
        effekt: effekt.to_owned(),
        ok: nyers.clone(),
    })?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}

pub(super) fn picasapy_float(nyers: &str) -> Option<f64> {
    let nyers = nyers.trim();
    let bajtok = nyers.as_bytes();
    if bajtok.iter().enumerate().any(|(index, bajt)| {
        *bajt == b'_' && (index == 0
            || index + 1 == bajtok.len()
            || !bajtok[index - 1].is_ascii_digit()
            || !bajtok[index + 1].is_ascii_digit())
    }) {
        return None;
    }
    let normalizalt = nyers.replace('_', "");
    let (negativ, szamjegyek) = if let Some(szamjegyek) = normalizalt.strip_prefix('-') {
        (true, szamjegyek)
    } else if let Some(szamjegyek) = normalizalt.strip_prefix('+') {
        (false, szamjegyek)
    } else {
        (false, normalizalt.as_str())
    };
    match szamjegyek.to_ascii_lowercase().as_str() {
        "nan" => Some(f64::NAN),
        "inf" | "infinity" => Some(if negativ { f64::NEG_INFINITY } else { f64::INFINITY }),
        _ => normalizalt.parse::<f64>().ok(),
    }
}

pub(super) fn erosseg_q11(
    erosseg: f64,
    effekt: &str,
    tartomany_hiba: &str,
) -> Result<i32, crate::Hiba> {
    let f32_erosseg = erosseg as f32;
    let q_float = f32_erosseg * 2048.0_f32;
    let eltol = if q_float >= 0.0 { 0.5_f32 } else { -0.5_f32 };
    let q_kerek = (q_float + eltol).trunc();
    let q_f64 = f64::from(q_kerek);
    if !q_kerek.is_finite() || q_f64 < f64::from(i32::MIN) || q_f64 > f64::from(i32::MAX) {
        return Err(crate::Hiba::HibasParameter {
            effekt: effekt.to_owned(),
            ok: format!("{tartomany_hiba}: {erosseg}"),
        });
    }
    Ok(q_kerek as i32)
}

fn helyi_kontraszt(
    kep: &image::RgbImage,
    elmosott: &image::RgbImage,
    q11: i32,
) -> image::RgbImage {
    let mut kimenet = image::RgbImage::new(kep.width(), kep.height());
    for ((bemenet, blur), cel) in kep
        .pixels()
        .zip(elmosott.pixels())
        .zip(kimenet.pixels_mut())
    {
        for csatorna in 0..3 {
            let eredeti = i32::from(bemenet[csatorna]);
            let lagyitott = i32::from(blur[csatorna]);
            let elso = szorzott_resz(eredeti - lagyitott, q11);
            let a = (eredeti + elso).clamp(0, 255);
            let masodik = szorzott_resz(lagyitott - eredeti, q11);
            cel[csatorna] = (a - masodik).clamp(0, 255) as u8;
        }
    }
    kimenet
}

pub(super) fn szorzott_resz(kulonbseg: i32, q11: i32) -> i32 {
    let pixel = kulonbseg.clamp(0, 255);
    let szorzat = pixel.wrapping_mul(q11);
    let sar9 = szorzat >> 9;
    ((sar9 + 2) >> 2).clamp(0, 255)
}

fn fade_keveres(
    alap: &image::RgbImage,
    felso: &image::RgbImage,
    fade: f64,
) -> image::RgbImage {
    let alfa = (1.0 - fade / 100.0).clamp(0.0, 1.0) as f32;
    let alfa_bitek = alfa.to_bits();
    if alfa_bitek.abs_diff(1.0_f32.to_bits()) < 8 {
        return felso.clone();
    }
    if alfa_bitek.abs_diff(0.0_f32.to_bits()) < 8 {
        return alap.clone();
    }

    let mut suly = (alfa * 256.0_f32) as i32;
    if suly > 0 {
        suly -= 1;
    }
    let utolso_oszlop_paratlan = alap.width() % 2 == 1;
    let mut kimenet = image::RgbImage::new(alap.width(), alap.height());
    for y in 0..alap.height() {
        for x in 0..alap.width() {
            let also = alap.get_pixel(x, y);
            let felso = felso.get_pixel(x, y);
            let cel = kimenet.get_pixel_mut(x, y);
            for csatorna in 0..3 {
                let a = i32::from(also[csatorna]);
                let f = i32::from(felso[csatorna]);
                let ertek = if utolso_oszlop_paratlan && x + 1 == alap.width() {
                    f + (((a - f) * suly) >> 8)
                } else {
                    (a * (255 - suly) + f * suly) >> 8
                };
                cel[csatorna] = ertek.clamp(0, 255) as u8;
            }
        }
    }
    kimenet
}

#[derive(Clone, Copy)]
pub(super) struct BlurEgyutthatok {
    k: u32,
    tavolsag: usize,
    szelso_suly: u32,
    oszto: u32,
}

pub(super) fn nativ_elmosas(kep: &image::RgbImage, sugar: f64) -> image::RgbImage {
    let szelesseg = kep.width() as usize;
    let magassag = kep.height() as usize;
    let muveleti_sugar = sugar as f32;
    let muveleti_sugar = if muveleti_sugar > 255.0 {
        255.0
    } else {
        sugar_kvantal(muveleti_sugar)
    };
    let sugar_x = vagott_sugar(muveleti_sugar, kep.width());
    let sugar_y = vagott_sugar(muveleti_sugar, kep.height());
    let mut pixelek: Vec<[u8; 3]> = kep.pixels().map(|pixel| pixel.0).collect();

    for (sugar, vizszintes, hossz) in [
        (sugar_x, true, szelesseg),
        (sugar_y, false, magassag),
    ] {
        if hossz < 2 || sugar <= 1.0 {
            continue;
        }
        let egyutthatok = blur_egyutthatok(sugar);
        for _ in 0..3 {
            pixelek = blur_menet(&pixelek, szelesseg, magassag, vizszintes, egyutthatok);
        }
    }

    image::RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        image::Rgb(pixelek[y as usize * szelesseg + x as usize])
    })
}

pub(super) fn sugar_kvantal(sugar: f32) -> f32 {
    if sugar.is_nan() || sugar < 1.0 {
        return 0.0;
    }
    for (also, felso, also_zart) in [
        (5.0_f32, 5.13_f32, false),
        (4.0_f32, 4.13_f32, false),
        (3.0_f32, 3.0625_f32, true),
        (2.0_f32, 2.065_f32, false),
    ] {
        let also_benne = if also_zart {
            sugar >= also
        } else {
            sugar > also
        };
        if also_benne && sugar < felso {
            return felso;
        }
    }
    sugar
}

pub(super) fn vagott_sugar(sugar: f32, hossz: u32) -> f32 {
    let sugar = if sugar > 0.0 { sugar } else { 0.0 };
    sugar.min(253.0).min(hossz as f32 * 0.5)
}

pub(super) fn blur_egyutthatok(sugar: f32) -> BlurEgyutthatok {
    let mut egesz = sugar.trunc() as u32;
    let mut k = 6_u32;
    if egesz > 1 {
        while k != 0 {
            k -= 1;
            egesz >>= 1;
            if egesz <= 1 {
                break;
            }
        }
    }
    if k != 0 {
        let resz = ((f64::from(sugar) - 1.0) * f64::from(1_u32 << (k - 1))).trunc() as u32;
        let maszk = (1_u32 << k) - 1;
        return BlurEgyutthatok {
            k,
            tavolsag: (((resz & !maszk) >> k) + 1) as usize,
            szelso_suly: resz & maszk,
            oszto: (1_u32 << k) + 2 * resz,
        };
    }
    let resz = f64::from((f64::from(sugar) - 1.0) as f32);
    let eltolva = resz.ceil() * -0.5;
    let tavolsag = (1 - eltolva.trunc() as i64) as usize;
    BlurEgyutthatok {
        k,
        tavolsag,
        szelso_suly: 0,
        oszto: (2 * tavolsag - 1) as u32,
    }
}

pub(super) fn blur_menet(
    pixelek: &[[u8; 3]],
    szelesseg: usize,
    magassag: usize,
    vizszintes: bool,
    egyutthatok: BlurEgyutthatok,
) -> Vec<[u8; 3]> {
    let hossz = if vizszintes { szelesseg } else { magassag };
    let vonalak = if vizszintes { magassag } else { szelesseg };
    let lepes = if vizszintes { 1 } else { szelesseg };
    let tavolsag = egyutthatok.tavolsag as isize;
    let belso_suly = 1_u32 << egyutthatok.k;
    let mut kimenet = vec![[0_u8; 3]; pixelek.len()];

    for vonal in 0..vonalak {
        let kezdo = if vizszintes {
            vonal * szelesseg
        } else {
            vonal
        };
        let index = |pozicio: isize| {
            kezdo + pozicio.clamp(0, hossz as isize - 1) as usize * lepes
        };
        let mut belso_osszeg = [0_u32; 3];
        for pozicio in (-tavolsag + 1)..tavolsag {
            for (csatorna, osszeg) in belso_osszeg.iter_mut().enumerate() {
                *osszeg += u32::from(pixelek[index(pozicio)][csatorna]);
            }
        }
        for pozicio in 0..hossz {
            let bal = index(pozicio as isize - tavolsag);
            let jobb = index(pozicio as isize + tavolsag);
            let cel = kezdo + pozicio * lepes;
            for csatorna in 0..3 {
                let szelso_osszeg =
                    u32::from(pixelek[bal][csatorna]) + u32::from(pixelek[jobb][csatorna]);
                let osszeg = belso_osszeg[csatorna] * belso_suly
                    + szelso_osszeg * egyutthatok.szelso_suly;
                kimenet[cel][csatorna] = (osszeg / egyutthatok.oszto) as u8;
            }
            if pozicio + 1 < hossz {
                let kilepo = index(pozicio as isize - tavolsag + 1);
                let belepo = index(pozicio as isize + tavolsag);
                for csatorna in 0..3 {
                    belso_osszeg[csatorna] = belso_osszeg[csatorna]
                        - u32::from(pixelek[kilepo][csatorna])
                        + u32::from(pixelek[belepo][csatorna]);
                }
            }
        }
    }
    kimenet
}

// A PicasaPy 0740144f teljes parse_filters + apply_filters láncából mért tábla.
//
// Előállítás:
// ```sh
// mkdir -p .tmp/picasapy-0740144f
// git -C ../../PicasaPy archive 0740144f550d87ebb29e5e62cfdb70683f141ad2 | tar -x -C .tmp/picasapy-0740144f
// PICASAPY_SRC=.tmp/picasapy-0740144f/src PYTHONPATH=.tmp/picasapy-0740144f/src python3 - <<'PY' > .tmp/hdr-elvarasok.txt
// import logging
// import warnings
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// logging.disable(logging.CRITICAL)
// warnings.filterwarnings('ignore', category=RuntimeWarning)
// 
// CASES = (
//     ('default_5x3', 5, 3, 'HDR=1;'),
//     ('default_one_by_n', 1, 9, 'HDR=1;'),
//     ('radius_min_strength_round_half_odd', 9, 7, 'HDR=1,1.29,1.000244140625,50;'),
//     ('even_radius_40_strength_5', 8, 6, 'HDR=1,40,5,50;'),
//     ('negative_strength_and_fade', 9, 7, 'HDR=1,-5,-1.000244140625,-25;'),
//     ('strength_q11_half_effective_large', 65, 47, 'HDR=1,20,1.099853515625,0;'),
//     ('strength_q11_f32_rounding', 65, 47, 'HDR=1,20,1.099853514625,0;'),
//     ('strength_slider_max_large', 65, 47, 'HDR=1,20,7,0;'),
//     ('strength_above_slider_max_large', 65, 47, 'HDR=1,20,8,0;'),
//     ('strength_int32_wrap_1000000', 9, 7, 'HDR=1,20,1000000,0;'),
//     ('strength_int32_wrap_near_max', 9, 7, 'HDR=1,20,1048575.9,0;'),
//     ('strength_q11_i32_min', 9, 7, 'HDR=1,20,-1048576,0;'),
//     ('fade_above_range', 9, 7, 'HDR=1,20,3,125;'),
//     ('fade_below_range', 8, 6, 'HDR=1,20,3,-25;'),
//     ('fade_exact_100', 9, 7, 'HDR=1,20,3,100;'),
//     ('fade_f32_near_zero', 9, 7, 'HDR=1,20,3,0.0000001;'),
//     ('fade_f32_near_hundred', 9, 7, 'HDR=1,20,3,99.9999995;'),
//     ('fade_alpha_7_ulp_below_one', 9, 7, 'HDR=1,20,3,0.000041723251342773438;'),
//     ('fade_alpha_8_ulp_below_one', 9, 7, 'HDR=1,20,3,0.0000476837158203125;'),
//     ('nonfinite_defaults', 9, 7, 'HDR=1,nan,inf,-inf;'),
//     ('radius_above_dimension_cap', 65, 47, 'HDR=1,300,7,0;'),
//     ('radius_2_quantization_band', 33, 27, 'HDR=1,2.001,3,25;'),
//     ('radius_2_exact_open_lower_bound', 33, 27, 'HDR=1,2,3,25;'),
//     ('radius_3_quantization_band', 33, 27, 'HDR=1,3,3,25;'),
//     ('radius_4_quantization_band', 33, 27, 'HDR=1,4.001,3,25;'),
//     ('radius_4_exact_open_lower_bound', 33, 27, 'HDR=1,4,3,25;'),
//     ('radius_5_quantization_band', 33, 27, 'HDR=1,5.001,3,25;'),
//     ('radius_5_exact_open_lower_bound', 33, 27, 'HDR=1,5,3,25;'),
//     ('radius_k0_f32_rounding_boundary', 150, 101, 'HDR=1,64.000001,3,0;'),
//     ('radius_k0_noninteger_64_5', 150, 101, 'HDR=1,64.5,3,0;'),
//     ('radius_253_cap_520', 520, 520, 'HDR=1,254,3,50;'),
//     ('empty_parameter_skips', 9, 7, 'HDR=1,,3,0;'),
//     ('nonnumeric_parameter_skips', 9, 7, 'HDR=1,nope,3,0;'),
//     ('strength_overflow_skips', 9, 7, 'HDR=1,20,1e300,0;'),
// )
// EDGE = ((0,0,0), (1,1,1), (2,254,253), (3,252,255), (127,128,129),
//         (128,127,254), (253,1,255), (254,255,0), (255,0,1), (255,255,255))
// 
// def source(width, height):
//     y, x = np.indices((height, width), dtype=np.uint32)
//     image = np.stack(((43*x+17*y+19)%256, (11*x+71*y+83)%256,
//                       (29*x+37*y+151)%256), axis=-1).astype(np.uint8)
//     for x0, color in enumerate(EDGE[:width]):
//         image[0, x0] = color
//     return image
// 
// def points(width, height):
//     if width <= 9 and height <= 9:
//         return {(x,y) for y in range(height) for x in range(width)}
//     coords = {(0,0), (width-1,0), (0,height-1), (width-1,height-1),
//               (width//2,height//2), (1,1), (width-2,height-2)}
//     for xslot in range(5):
//         for yslot in range(5):
//             coords.add((xslot*(width-1)//4, yslot*(height-1)//4))
//     coords.update((x,0) for x in range(min(width, len(EDGE))))
//     return coords
// 
// def digest(array):
//     fnv, weighted = 0xcbf29ce484222325, 0
//     for i, value in enumerate(array.reshape(-1)):
//         fnv = ((fnv ^ int(value)) * 0x100000001b3) & 0xffffffffffffffff
//         weighted = (weighted + (i+1)*int(value)) & 0xffffffffffffffff
//     return f'{fnv:016x}', f'{weighted:016x}'
// 
// for name, width, height, chain in CASES:
//     image = source(width, height)
//     output = apply_filters(image.copy(), tuple(parse_filters(chain))).image
//     pixels = ';'.join(f'{x},{y},{bytes(image[y,x]).hex()},{bytes(output[y,x]).hex()}'
//                       for x,y in sorted(points(width,height), key=lambda p:(p[1],p[0])))
//     fnv, weighted = digest(output)
//     print(f'{name}|{width}|{height}|{chain}|{pixels}|{fnv}|{weighted}')
// PY
// ```
// A színparaméter-ág nem alkalmazható: a HDR három numerikus paramétert olvas.
#[cfg(test)]
const PICASAPY_ELVARASOK: &str = r#"
default_5x3|5|3|HDR=1;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,c1005d;0,1,249abc,00beff;1,1,4fa5d9,76ccff;2,1,7ab0f6,cee6ff;3,1,a5bb13,ffff00;4,1,d0c630,ffff00;0,2,35e1e1,02ffff;1,2,60ecfe,72ffff;2,2,8bf71b,b8ff00;3,2,b60238,fe0000;4,2,e10d55,ff0070|5a5aa4408132126e|0000000000026a9c
default_one_by_n|1|9|HDR=1;|0,0,000000,000000;0,1,249abc,1bffff;0,2,35e1e1,38ffff;0,3,462806,4c0000;0,4,576f2b,5d2700;0,5,68b650,71ff00;0,6,79fd75,8bff66;0,7,8a449a,b100d6;0,8,9b8bbf,e076ff|8b33bc13bcb1326c|000000000000c64c
radius_min_strength_round_half_odd|9|7|HDR=1,1.29,1.000244140625,50;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,01fdfd;3,0,03fcff,01fcfe;4,0,7f8081,7f7175;5,0,807ffe,717efd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,ff0000;0,1,249abc,22a4ce;1,1,4fa5d9,56aceb;2,1,7ab0f6,85aef9;3,1,a5bb13,b3c609;4,1,d0c630,e3df19;5,1,fbd14d,fce738;6,1,26dc6a,13ec5c;7,1,51e787,3af28c;8,1,7cf2a4,70f8b6;0,2,35e1e1,30efef;1,2,60ecfe,61f4fd;2,2,8bf71b,8cfa0d;3,2,b60238,bc012d;4,2,e10d55,ef0652;5,2,0c1872,060c6f;6,2,37238f,2b118d;7,2,622eac,6017ae;8,2,8d39c9,921fd3;0,3,462806,401403;1,3,713323,711911;2,3,9c3e40,9d2637;3,3,c7495d,d13f5b;4,3,f2547a,f7507a;5,3,1d5f97,0e5b97;6,3,486ab4,4467b6;7,3,7375d1,7375db;8,3,9e80ee,a582f6;0,4,576f2b,516b24;1,4,827a48,817945;2,4,ad8565,b08564;3,4,d89082,ea9281;4,4,039b9f,019ea0;5,4,2ea6bc,25aabf;6,4,59b1d9,58bbe5;7,4,84bcf6,84d4f9;8,4,afc713,b6e309;0,5,68b650,63bd4d;1,5,93c16d,93d86d;2,5,becc8a,c2e48a;3,5,e9d7a7,f3eaa8;4,5,14e2c4,0aefcb;5,5,3fede1,3bf5ef;6,5,6af8fe,6afafd;7,5,95031b,96010d;8,5,c00e38,c80631;0,6,79fd75,76fd77;1,6,a40892,a60497;2,6,cf13af,d509b4;3,6,fa1ecc,fb0fd4;4,6,2529e9,1214f3;5,6,503406,4f1e03;6,6,7b3f23,7d2f11;7,6,a64a40,a94b3c;8,6,d1555d,db5e66|f7df705b5e38aed9|000000000022fc71
even_radius_40_strength_5|8|6|HDR=1,40,5,50;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,01fdfd;3,0,03fcff,01fcfe;4,0,7f8081,8f4b6a;5,0,807ffe,6e40fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;0,1,249abc,12cbdc;1,1,4fa5d9,58d1eb;2,1,7ab0f6,bbd6f9;3,1,a5bb13,d1dc09;4,1,d0c630,e6e118;5,1,fbd14d,fce726;6,1,26dc6a,13ec35;7,1,51e787,28f28d;0,2,35e1e1,1aefef;1,2,60ecfe,5df4fd;2,2,8bf71b,c4fa0d;3,2,b60238,d9011c;4,2,e10d55,ef062a;5,2,0c1872,060c3d;6,2,37238f,1b1193;7,2,622eac,3717d4;0,3,462806,231403;1,3,713323,701911;2,3,9c3e40,cc1f20;3,3,c7495d,e2242e;4,3,f2547a,f72a60;5,3,1d5f97,0e2fa7;6,3,486ab4,243cd8;7,3,7375d1,8d68e7;0,4,576f2b,2b3715;1,4,827a48,924c24;2,4,ad8565,d56e46;3,4,d89082,ea9186;4,4,039b9f,01b8c6;5,4,2ea6bc,17d1dc;6,4,59b1d9,2ed7eb;7,4,84bcf6,c0dcf9;0,5,68b650,34d936;1,5,93c16d,c4df82;2,5,becc8a,dde4bd;3,5,e9d7a7,f3ead2;4,5,14e2c4,0aefe0;5,5,3fede1,1ff5ef;6,5,6af8fe,69fafd;7,5,95031b,c9010d|33af7e4c666c43b3|0000000000159b12
negative_strength_and_fade|9|7|HDR=1,-5,-1.000244140625,-25;|0,0,000000,000000;1,0,010101,010101;2,0,02fefd,02fefd;3,0,03fcff,03fcff;4,0,7f8081,7f8081;5,0,807ffe,807ffe;6,0,fd01ff,fd01ff;7,0,feff00,feff00;8,0,ff0001,ff0001;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;5,1,fbd14d,fbd14d;6,1,26dc6a,26dc6a;7,1,51e787,51e787;8,1,7cf2a4,7cf2a4;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55;5,2,0c1872,0c1872;6,2,37238f,37238f;7,2,622eac,622eac;8,2,8d39c9,8d39c9;0,3,462806,462806;1,3,713323,713323;2,3,9c3e40,9c3e40;3,3,c7495d,c7495d;4,3,f2547a,f2547a;5,3,1d5f97,1d5f97;6,3,486ab4,486ab4;7,3,7375d1,7375d1;8,3,9e80ee,9e80ee;0,4,576f2b,576f2b;1,4,827a48,827a48;2,4,ad8565,ad8565;3,4,d89082,d89082;4,4,039b9f,039b9f;5,4,2ea6bc,2ea6bc;6,4,59b1d9,59b1d9;7,4,84bcf6,84bcf6;8,4,afc713,afc713;0,5,68b650,68b650;1,5,93c16d,93c16d;2,5,becc8a,becc8a;3,5,e9d7a7,e9d7a7;4,5,14e2c4,14e2c4;5,5,3fede1,3fede1;6,5,6af8fe,6af8fe;7,5,95031b,95031b;8,5,c00e38,c00e38;0,6,79fd75,79fd75;1,6,a40892,a40892;2,6,cf13af,cf13af;3,6,fa1ecc,fa1ecc;4,6,2529e9,2529e9;5,6,503406,503406;6,6,7b3f23,7b3f23;7,6,a64a40,a64a40;8,6,d1555d,d1555d|3c79da744e213017|000000000022ffb4
strength_q11_half_effective_large|65|47|HDR=1,20,1.099853515625,0;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,8b8a8e;5,0,807ffe,8d88ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;9,0,ffffff,ffffff;16,0,c30367,ff004f;32,0,73b337,66f100;48,0,236307,004900;64,0,d313d7,ff00ff;1,1,4fa5d9,2ad9ff;0,11,ce602e,ff4200;16,11,7e10fe,7f00ff;32,11,2ec0ce,00ffff;48,11,de709e,ff63c3;64,11,8e206e,9f005a;0,23,9ab4ea,bdf1ff;16,23,4a64ba,1248fd;32,23,fa148a,ff0098;48,23,aac45a,dcff35;64,23,5a742a,366c00;0,34,55c181,2cff89;16,34,057151,006522;32,34,b52121,f50000;48,34,65d1f1,4cffff;64,34,1581c1,0084ff;63,45,a5833b,ca8300;0,46,21153d,000000;16,46,d1c50d,ffff00;32,46,8175dd,896cff;48,46,3125ad,0000e2;64,46,e1d57d,ffff84|413844e92316cfde|0000000142b9dffd
strength_q11_f32_rounding|65|47|HDR=1,20,1.099853514625,0;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,8b8a8e;5,0,807ffe,8d88ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;9,0,ffffff,ffffff;16,0,c30367,ff004f;32,0,73b337,66f100;48,0,236307,004900;64,0,d313d7,ff00ff;1,1,4fa5d9,2ad9ff;0,11,ce602e,ff4200;16,11,7e10fe,7f00ff;32,11,2ec0ce,00ffff;48,11,de709e,ff63c3;64,11,8e206e,9f005a;0,23,9ab4ea,bdf1ff;16,23,4a64ba,1248fd;32,23,fa148a,ff0098;48,23,aac45a,dcff35;64,23,5a742a,366c00;0,34,55c181,2cff89;16,34,057151,006522;32,34,b52121,f50000;48,34,65d1f1,4cffff;64,34,1581c1,0084ff;63,45,a5833b,ca8300;0,46,21153d,000000;16,46,d1c50d,ffff00;32,46,8175dd,896cff;48,46,3125ad,0000e2;64,46,e1d57d,ffff84|413844e92316cfde|0000000142b9dffd
strength_slider_max_large|65|47|HDR=1,20,7,0;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,ccbfd5;5,0,807ffe,d4b7ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;9,0,ffffff,ffffff;16,0,c30367,ff0000;32,0,73b337,1fff00;48,0,236307,000000;64,0,d313d7,ff00ff;1,1,4fa5d9,00ffff;0,11,ce602e,ff0000;16,11,7e10fe,8500ff;32,11,2ec0ce,00ffff;48,11,de709e,ff1cff;64,11,8e206e,f70000;0,23,9ab4ea,ffffff;16,23,4a64ba,0000ff;32,23,fa148a,ff00e5;48,23,aac45a,ffff00;64,23,5a742a,004300;0,34,55c181,00ffb2;16,34,057151,002400;32,34,b52121,ff0000;48,34,65d1f1,00ffff;64,34,1581c1,0096ff;63,45,a5833b,ff8300;0,46,21153d,000000;16,46,d1c50d,ffff00;32,46,8175dd,b23dff;48,46,3125ad,0000ff;64,46,e1d57d,ffffa7|5162bcb2c62e8c79|00000001458a5bee
strength_above_slider_max_large|65|47|HDR=1,20,8,0;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,d7c8e1;5,0,807ffe,e0bfff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;9,0,ffffff,ffffff;16,0,c30367,ff0000;32,0,73b337,13ff00;48,0,236307,000000;64,0,d313d7,ff00ff;1,1,4fa5d9,00ffff;0,11,ce602e,ff0000;16,11,7e10fe,8600ff;32,11,2ec0ce,00ffff;48,11,de709e,ff10ff;64,11,8e206e,ff0000;0,23,9ab4ea,ffffff;16,23,4a64ba,0000ff;32,23,fa148a,ff00f2;48,23,aac45a,ffff00;64,23,5a742a,003c00;0,34,55c181,00ffb9;16,34,057151,001900;32,34,b52121,ff0000;48,34,65d1f1,00ffff;64,34,1581c1,0099ff;63,45,a5833b,ff8300;0,46,21153d,000000;16,46,d1c50d,ffff00;32,46,8175dd,b935ff;48,46,3125ad,0000ff;64,46,e1d57d,ffffad|820fa53413952c79|0000000145ada2d2
strength_int32_wrap_1000000|9|7|HDR=1,20,1000000,0;|0,0,000000,000000;1,0,010101,000001;2,0,02fefd,00ffff;3,0,03fcff,00fcff;4,0,7f8081,ff0081;5,0,807ffe,8000ff;6,0,fd01ff,ff01ff;7,0,feff00,feff00;8,0,ff0001,ff0001;0,1,249abc,24ffbc;1,1,4fa5d9,ffa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,ffff13;4,1,d0c630,ffc630;5,1,fbd14d,ffd100;6,1,26dc6a,00dc6a;7,1,51e787,51ff87;8,1,7cf2a4,7cffa4;0,2,35e1e1,00ffff;1,2,60ecfe,60ffff;2,2,8bf71b,8bff1b;3,2,b60238,b60000;4,2,e10d55,e10055;5,2,0c1872,0c0000;6,2,37238f,37008f;7,2,622eac,6200ff;8,2,8d39c9,ff39ff;0,3,462806,460006;1,3,713323,ff0023;2,3,9c3e40,9c3e40;3,3,c7495d,c74900;4,3,f2547a,f25400;5,3,1d5f97,0000ff;6,3,486ab4,0000ff;7,3,7375d1,0000ff;8,3,9e80ee,9effff;0,4,576f2b,57002b;1,4,827a48,820000;2,4,ad8565,adff00;3,4,d89082,ffffff;4,4,039b9f,009b9f;5,4,2ea6bc,00ffff;6,4,59b1d9,59b1ff;7,4,84bcf6,84fff6;8,4,afc713,ffff00;0,5,68b650,00b650;1,5,93c16d,93c16d;2,5,becc8a,beffff;3,5,e9d7a7,e9d7ff;4,5,14e2c4,00ffc4;5,5,3fede1,3fedff;6,5,6af8fe,6affff;7,5,95031b,950300;8,5,c00e38,ff0000;0,6,79fd75,00ffff;1,6,a40892,ff08ff;2,6,cf13af,ff13ff;3,6,fa1ecc,ff00ff;4,6,2529e9,2529ff;5,6,503406,000000;6,6,7b3f23,003f00;7,6,a64a40,a64a00;8,6,d1555d,ff5500|d48ab56e45954185|000000000023a119
strength_int32_wrap_near_max|9|7|HDR=1,20,1048575.9,0;|0,0,000000,000000;1,0,010101,010100;2,0,02fefd,02fefd;3,0,03fcff,00ffff;4,0,7f8081,ff0081;5,0,807ffe,8000fe;6,0,fd01ff,ff00ff;7,0,feff00,feff00;8,0,ff0001,ff0000;0,1,249abc,009aff;1,1,4fa5d9,ffffd9;2,1,7ab0f6,ffb0ff;3,1,a5bb13,ffff00;4,1,d0c630,ffff00;5,1,fbd14d,fbff00;6,1,26dc6a,00dc00;7,1,51e787,00e787;8,1,7cf2a4,00f2ff;0,2,35e1e1,35ffe1;1,2,60ecfe,60ffff;2,2,8bf71b,fff71b;3,2,b60238,ff0238;4,2,e10d55,e10d55;5,2,0c1872,000000;6,2,37238f,00008f;7,2,622eac,002eac;8,2,8d39c9,ff39ff;0,3,462806,000006;1,3,713323,ff3300;2,3,9c3e40,ff0040;3,3,c7495d,ff495d;4,3,f2547a,ff0000;5,3,1d5f97,005fff;6,3,486ab4,0000b4;7,3,7375d1,0000d1;8,3,9e80ee,ffffff;0,4,576f2b,00002b;1,4,827a48,820048;2,4,ad8565,adff00;3,4,d89082,ff90ff;4,4,039b9f,03ffff;5,4,2ea6bc,2effff;6,4,59b1d9,00b1d9;7,4,84bcf6,84bcff;8,4,afc713,afff13;0,5,68b650,68b600;1,5,93c16d,93c16d;2,5,becc8a,beccff;3,5,e9d7a7,e9d7a7;4,5,14e2c4,00e2c4;5,5,3fede1,3fffff;6,5,6af8fe,00fffe;7,5,95031b,950300;8,5,c00e38,ff0000;0,6,79fd75,00fdff;1,6,a40892,a40092;2,6,cf13af,cf13ff;3,6,fa1ecc,fa00cc;4,6,2529e9,2500ff;5,6,503406,000006;6,6,7b3f23,000023;7,6,a64a40,ff0000;8,6,d1555d,d15500|97e37d2fff6da76d|000000000021ebb4
strength_q11_i32_min|9|7|HDR=1,20,-1048576,0;|0,0,000000,000000;1,0,010101,010101;2,0,02fefd,02fefd;3,0,03fcff,03fcff;4,0,7f8081,7f8081;5,0,807ffe,807ffe;6,0,fd01ff,fd01ff;7,0,feff00,feff00;8,0,ff0001,ff0001;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;5,1,fbd14d,fbd14d;6,1,26dc6a,26dc6a;7,1,51e787,51e787;8,1,7cf2a4,7cf2a4;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55;5,2,0c1872,0c1872;6,2,37238f,37238f;7,2,622eac,622eac;8,2,8d39c9,8d39c9;0,3,462806,462806;1,3,713323,713323;2,3,9c3e40,9c3e40;3,3,c7495d,c7495d;4,3,f2547a,f2547a;5,3,1d5f97,1d5f97;6,3,486ab4,486ab4;7,3,7375d1,7375d1;8,3,9e80ee,9e80ee;0,4,576f2b,576f2b;1,4,827a48,827a48;2,4,ad8565,ad8565;3,4,d89082,d89082;4,4,039b9f,039b9f;5,4,2ea6bc,2ea6bc;6,4,59b1d9,59b1d9;7,4,84bcf6,84bcf6;8,4,afc713,afc713;0,5,68b650,68b650;1,5,93c16d,93c16d;2,5,becc8a,becc8a;3,5,e9d7a7,e9d7a7;4,5,14e2c4,14e2c4;5,5,3fede1,3fede1;6,5,6af8fe,6af8fe;7,5,95031b,95031b;8,5,c00e38,c00e38;0,6,79fd75,79fd75;1,6,a40892,a40892;2,6,cf13af,cf13af;3,6,fa1ecc,fa1ecc;4,6,2529e9,2529e9;5,6,503406,503406;6,6,7b3f23,7b3f23;7,6,a64a40,a64a40;8,6,d1555d,d1555d|3c79da744e213017|000000000022ffb4
fade_above_range|9|7|HDR=1,20,3,125;|0,0,000000,000000;1,0,010101,010101;2,0,02fefd,02fefd;3,0,03fcff,03fcff;4,0,7f8081,7f8081;5,0,807ffe,807ffe;6,0,fd01ff,fd01ff;7,0,feff00,feff00;8,0,ff0001,ff0001;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;5,1,fbd14d,fbd14d;6,1,26dc6a,26dc6a;7,1,51e787,51e787;8,1,7cf2a4,7cf2a4;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55;5,2,0c1872,0c1872;6,2,37238f,37238f;7,2,622eac,622eac;8,2,8d39c9,8d39c9;0,3,462806,462806;1,3,713323,713323;2,3,9c3e40,9c3e40;3,3,c7495d,c7495d;4,3,f2547a,f2547a;5,3,1d5f97,1d5f97;6,3,486ab4,486ab4;7,3,7375d1,7375d1;8,3,9e80ee,9e80ee;0,4,576f2b,576f2b;1,4,827a48,827a48;2,4,ad8565,ad8565;3,4,d89082,d89082;4,4,039b9f,039b9f;5,4,2ea6bc,2ea6bc;6,4,59b1d9,59b1d9;7,4,84bcf6,84bcf6;8,4,afc713,afc713;0,5,68b650,68b650;1,5,93c16d,93c16d;2,5,becc8a,becc8a;3,5,e9d7a7,e9d7a7;4,5,14e2c4,14e2c4;5,5,3fede1,3fede1;6,5,6af8fe,6af8fe;7,5,95031b,95031b;8,5,c00e38,c00e38;0,6,79fd75,79fd75;1,6,a40892,a40892;2,6,cf13af,cf13af;3,6,fa1ecc,fa1ecc;4,6,2529e9,2529e9;5,6,503406,503406;6,6,7b3f23,7b3f23;7,6,a64a40,a64a40;8,6,d1555d,d1555d|3c79da744e213017|000000000022ffb4
fade_below_range|8|6|HDR=1,20,3,-25;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,944166;5,0,807ffe,6b34ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;0,1,249abc,00e8ff;1,1,4fa5d9,5bffff;2,1,7ab0f6,d7ffff;3,1,a5bb13,ffff00;4,1,d0c630,ffff00;5,1,fbd14d,ffff00;6,1,26dc6a,00ff19;7,1,51e787,00ff90;0,2,35e1e1,00ffff;1,2,60ecfe,5dffff;2,2,8bf71b,e5ff00;3,2,b60238,ff0000;4,2,e10d55,ff0000;5,2,0c1872,000033;6,2,37238f,000095;7,2,622eac,2f00fa;0,3,462806,000000;1,3,713323,710000;2,3,9c3e40,ff0000;3,3,c7495d,ff0006;4,3,f2547a,ff005c;5,3,1d5f97,0005ac;6,3,486ab4,0034ff;7,3,7375d1,9466ff;0,4,576f2b,001b00;1,4,827a48,974400;2,4,ad8565,ff6a41;3,4,d89082,ff9388;4,4,039b9f,00bfcf;5,4,2ea6bc,00f7ff;6,4,59b1d9,26ffff;7,4,84bcf6,deffff;0,5,68b650,29ff32;1,5,93c16d,cfff88;2,5,becc8a,ffffc9;3,5,e9d7a7,ffffff;4,5,14e2c4,00ffff;5,5,3fede1,00ffff;6,5,6af8fe,6affff;7,5,95031b,ff0000|bed0fc7318ea3ace|00000000001635fe
fade_exact_100|9|7|HDR=1,20,3,100;|0,0,000000,000000;1,0,010101,010101;2,0,02fefd,02fefd;3,0,03fcff,03fcff;4,0,7f8081,7f8081;5,0,807ffe,807ffe;6,0,fd01ff,fd01ff;7,0,feff00,feff00;8,0,ff0001,ff0001;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;5,1,fbd14d,fbd14d;6,1,26dc6a,26dc6a;7,1,51e787,51e787;8,1,7cf2a4,7cf2a4;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55;5,2,0c1872,0c1872;6,2,37238f,37238f;7,2,622eac,622eac;8,2,8d39c9,8d39c9;0,3,462806,462806;1,3,713323,713323;2,3,9c3e40,9c3e40;3,3,c7495d,c7495d;4,3,f2547a,f2547a;5,3,1d5f97,1d5f97;6,3,486ab4,486ab4;7,3,7375d1,7375d1;8,3,9e80ee,9e80ee;0,4,576f2b,576f2b;1,4,827a48,827a48;2,4,ad8565,ad8565;3,4,d89082,d89082;4,4,039b9f,039b9f;5,4,2ea6bc,2ea6bc;6,4,59b1d9,59b1d9;7,4,84bcf6,84bcf6;8,4,afc713,afc713;0,5,68b650,68b650;1,5,93c16d,93c16d;2,5,becc8a,becc8a;3,5,e9d7a7,e9d7a7;4,5,14e2c4,14e2c4;5,5,3fede1,3fede1;6,5,6af8fe,6af8fe;7,5,95031b,95031b;8,5,c00e38,c00e38;0,6,79fd75,79fd75;1,6,a40892,a40892;2,6,cf13af,cf13af;3,6,fa1ecc,fa1ecc;4,6,2529e9,2529e9;5,6,503406,503406;6,6,7b3f23,7b3f23;7,6,a64a40,a64a40;8,6,d1555d,d1555d|3c79da744e213017|000000000022ffb4
fade_f32_near_zero|9|7|HDR=1,20,3,0.0000001;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,9a6b6f;5,0,807ffe,6e70ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;0,1,249abc,00eeff;1,1,4fa5d9,52ffff;2,1,7ab0f6,d7ffff;3,1,a5bb13,ffff00;4,1,d0c630,ffff00;5,1,fbd14d,ffff00;6,1,26dc6a,00ff19;7,1,51e787,00ff93;8,1,7cf2a4,25ffff;0,2,35e1e1,00ffff;1,2,60ecfe,66ffff;2,2,8bf71b,f4ff00;3,2,b60238,ff0000;4,2,e10d55,ff0000;5,2,0c1872,000033;6,2,37238f,0000a1;7,2,622eac,0000ff;8,2,8d39c9,9000ff;0,3,462806,000000;1,3,713323,7a0000;2,3,9c3e40,ff0000;3,3,c7495d,ff0000;4,3,f2547a,ff005f;5,3,1d5f97,0011c4;6,3,486ab4,0043ff;7,3,7375d1,4672ff;8,3,9e80ee,e9a1ff;0,4,576f2b,003000;1,4,827a48,9a6500;2,4,ad8565,ff9a2c;3,4,d89082,ffd28b;4,4,039b9f,00fff0;5,4,2ea6bc,00ffff;6,4,59b1d9,00ffff;7,4,84bcf6,8affff;8,4,afc713,ffff00;0,5,68b650,1aff00;1,5,93c16d,c3ff55;2,5,becc8a,ffffb1;3,5,e9d7a7,ffffff;4,5,14e2c4,00ffff;5,5,3fede1,00ffff;6,5,6af8fe,25ffff;7,5,95031b,bf0000;8,5,c00e38,ff0000;0,6,79fd75,4cff78;1,6,a40892,f800da;2,6,cf13af,ff00ff;3,6,fa1ecc,ff00ff;4,6,2529e9,0000ff;5,6,503406,000000;6,6,7b3f23,600000;7,6,a64a40,f70000;8,6,d1555d,ff2b36|047ba62ba8e43159|0000000000237b62
fade_f32_near_hundred|9|7|HDR=1,20,3,99.9999995;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,01fdfc;3,0,03fcff,02fbfe;4,0,7f8081,7e7f80;5,0,807ffe,7f7efd;6,0,fd01ff,fc00fe;7,0,feff00,fdfe00;8,0,ff0001,ff0000;0,1,249abc,2399bb;1,1,4fa5d9,4ea4d8;2,1,7ab0f6,79aff5;3,1,a5bb13,a4ba12;4,1,d0c630,cfc52f;5,1,fbd14d,fad04c;6,1,26dc6a,25db69;7,1,51e787,50e686;8,1,7cf2a4,25ffff;0,2,35e1e1,34e0e0;1,2,60ecfe,5febfd;2,2,8bf71b,8af61a;3,2,b60238,b50137;4,2,e10d55,e00c54;5,2,0c1872,0b1771;6,2,37238f,36228e;7,2,622eac,612dab;8,2,8d39c9,9000ff;0,3,462806,452705;1,3,713323,703222;2,3,9c3e40,9b3d3f;3,3,c7495d,c6485c;4,3,f2547a,f15379;5,3,1d5f97,1c5e96;6,3,486ab4,4769b3;7,3,7375d1,7274d0;8,3,9e80ee,e9a1ff;0,4,576f2b,566e2a;1,4,827a48,817947;2,4,ad8565,ac8464;3,4,d89082,d78f81;4,4,039b9f,029a9e;5,4,2ea6bc,2da5bb;6,4,59b1d9,58b0d8;7,4,84bcf6,83bbf5;8,4,afc713,ffff00;0,5,68b650,67b54f;1,5,93c16d,92c06c;2,5,becc8a,bdcb89;3,5,e9d7a7,e8d6a6;4,5,14e2c4,13e1c3;5,5,3fede1,3eece0;6,5,6af8fe,69f7fd;7,5,95031b,94021a;8,5,c00e38,ff0000;0,6,79fd75,78fc74;1,6,a40892,a30791;2,6,cf13af,ce12ae;3,6,fa1ecc,f91dcb;4,6,2529e9,2428e8;5,6,503406,4f3305;6,6,7b3f23,7a3e22;7,6,a64a40,a5493f;8,6,d1555d,ff2b36|4ad875cf807bd1eb|00000000002318be
fade_alpha_7_ulp_below_one|9|7|HDR=1,20,3,0.000041723251342773438;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,9a6b6f;5,0,807ffe,6e70ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;0,1,249abc,00eeff;1,1,4fa5d9,52ffff;2,1,7ab0f6,d7ffff;3,1,a5bb13,ffff00;4,1,d0c630,ffff00;5,1,fbd14d,ffff00;6,1,26dc6a,00ff19;7,1,51e787,00ff93;8,1,7cf2a4,25ffff;0,2,35e1e1,00ffff;1,2,60ecfe,66ffff;2,2,8bf71b,f4ff00;3,2,b60238,ff0000;4,2,e10d55,ff0000;5,2,0c1872,000033;6,2,37238f,0000a1;7,2,622eac,0000ff;8,2,8d39c9,9000ff;0,3,462806,000000;1,3,713323,7a0000;2,3,9c3e40,ff0000;3,3,c7495d,ff0000;4,3,f2547a,ff005f;5,3,1d5f97,0011c4;6,3,486ab4,0043ff;7,3,7375d1,4672ff;8,3,9e80ee,e9a1ff;0,4,576f2b,003000;1,4,827a48,9a6500;2,4,ad8565,ff9a2c;3,4,d89082,ffd28b;4,4,039b9f,00fff0;5,4,2ea6bc,00ffff;6,4,59b1d9,00ffff;7,4,84bcf6,8affff;8,4,afc713,ffff00;0,5,68b650,1aff00;1,5,93c16d,c3ff55;2,5,becc8a,ffffb1;3,5,e9d7a7,ffffff;4,5,14e2c4,00ffff;5,5,3fede1,00ffff;6,5,6af8fe,25ffff;7,5,95031b,bf0000;8,5,c00e38,ff0000;0,6,79fd75,4cff78;1,6,a40892,f800da;2,6,cf13af,ff00ff;3,6,fa1ecc,ff00ff;4,6,2529e9,0000ff;5,6,503406,000000;6,6,7b3f23,600000;7,6,a64a40,f70000;8,6,d1555d,ff2b36|047ba62ba8e43159|0000000000237b62
fade_alpha_8_ulp_below_one|9|7|HDR=1,20,3,0.0000476837158203125;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00fefd;3,0,03fcff,00fdfe;4,0,7f8081,996a6e;5,0,807ffe,6d6ffe;6,0,fd01ff,fd00fe;7,0,feff00,fefe00;8,0,ff0001,ff0000;0,1,249abc,00ecfd;1,1,4fa5d9,51fdfd;2,1,7ab0f6,d5fdfd;3,1,a5bb13,fdfd00;4,1,d0c630,fdfd00;5,1,fbd14d,fdfd00;6,1,26dc6a,00fd19;7,1,51e787,00fd92;8,1,7cf2a4,7bf2a4;0,2,35e1e1,00fdfd;1,2,60ecfe,65fdfe;2,2,8bf71b,f2fd00;3,2,b60238,fd0000;4,2,e10d55,fd0000;5,2,0c1872,000033;6,2,37238f,0000a0;7,2,622eac,0000fd;8,2,8d39c9,8d38c9;0,3,462806,000000;1,3,713323,790000;2,3,9c3e40,fd0000;3,3,c7495d,fd0000;4,3,f2547a,fd005e;5,3,1d5f97,0011c3;6,3,486ab4,0042fd;7,3,7375d1,4571fd;8,3,9e80ee,9e80ee;0,4,576f2b,003000;1,4,827a48,996400;2,4,ad8565,fd992c;3,4,d89082,fdd08a;4,4,039b9f,00fdee;5,4,2ea6bc,00fdfd;6,4,59b1d9,00fdfd;7,4,84bcf6,89fdfd;8,4,afc713,afc712;0,5,68b650,1afd00;1,5,93c16d,c2fd54;2,5,becc8a,fdfdb0;3,5,e9d7a7,fdfdfd;4,5,14e2c4,00fdfd;5,5,3fede1,00fdfd;6,5,6af8fe,25fdfe;7,5,95031b,be0000;8,5,c00e38,c00d37;0,6,79fd75,4bfd77;1,6,a40892,f600d8;2,6,cf13af,fd00fd;3,6,fa1ecc,fd00fd;4,6,2529e9,0000fd;5,6,503406,000000;6,6,7b3f23,5f0000;7,6,a64a40,f50000;8,6,d1555d,d1545c|9b80187c64f452ee|000000000022e509
nonfinite_defaults|9|7|HDR=1,nan,inf,-inf;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,9a6b6f;5,0,807ffe,6e70ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;0,1,249abc,00eeff;1,1,4fa5d9,52ffff;2,1,7ab0f6,d7ffff;3,1,a5bb13,ffff00;4,1,d0c630,ffff00;5,1,fbd14d,ffff00;6,1,26dc6a,00ff19;7,1,51e787,00ff93;8,1,7cf2a4,25ffff;0,2,35e1e1,00ffff;1,2,60ecfe,66ffff;2,2,8bf71b,f4ff00;3,2,b60238,ff0000;4,2,e10d55,ff0000;5,2,0c1872,000033;6,2,37238f,0000a1;7,2,622eac,0000ff;8,2,8d39c9,9000ff;0,3,462806,000000;1,3,713323,7a0000;2,3,9c3e40,ff0000;3,3,c7495d,ff0000;4,3,f2547a,ff005f;5,3,1d5f97,0011c4;6,3,486ab4,0043ff;7,3,7375d1,4672ff;8,3,9e80ee,e9a1ff;0,4,576f2b,003000;1,4,827a48,9a6500;2,4,ad8565,ff9a2c;3,4,d89082,ffd28b;4,4,039b9f,00fff0;5,4,2ea6bc,00ffff;6,4,59b1d9,00ffff;7,4,84bcf6,8affff;8,4,afc713,ffff00;0,5,68b650,1aff00;1,5,93c16d,c3ff55;2,5,becc8a,ffffb1;3,5,e9d7a7,ffffff;4,5,14e2c4,00ffff;5,5,3fede1,00ffff;6,5,6af8fe,25ffff;7,5,95031b,bf0000;8,5,c00e38,ff0000;0,6,79fd75,4cff78;1,6,a40892,f800da;2,6,cf13af,ff00ff;3,6,fa1ecc,ff00ff;4,6,2529e9,0000ff;5,6,503406,000000;6,6,7b3f23,600000;7,6,a64a40,f70000;8,6,d1555d,ff2b36|047ba62ba8e43159|0000000000237b62
radius_above_dimension_cap|65|47|HDR=1,300,7,0;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,dacdea;5,0,807ffe,dbc5ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;9,0,ffffff,ffffff;16,0,c30367,ff0000;32,0,73b337,18ff00;48,0,236307,000000;64,0,d313d7,ff00ff;1,1,4fa5d9,00ffff;0,11,ce602e,ff0000;16,11,7e10fe,9a00ff;32,11,2ec0ce,00ffff;48,11,de709e,ff2aff;64,11,8e206e,e90000;0,23,9ab4ea,ffffff;16,23,4a64ba,0000ff;32,23,fa148a,ff00e5;48,23,aac45a,ffff00;64,23,5a742a,003c00;0,34,55c181,00ffb2;16,34,057151,002b00;32,34,b52121,ff0000;48,34,65d1f1,00ffff;64,34,1581c1,008fff;63,45,a5833b,ff8300;0,46,21153d,000000;16,46,d1c50d,ffff00;32,46,8175dd,a436ff;48,46,3125ad,0000ff;64,46,e1d57d,ffff92|a3e36b46b1eefa48|0000000145d9207c
radius_2_quantization_band|33|27|HDR=1,2.001,3,25;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00fdfd;3,0,03fcff,00fdfe;4,0,7f8081,7e4558;5,0,807ffe,5268fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,fe0000;9,0,ffffff,fefefe;16,0,c30367,ef0039;24,0,1b5b4f,06161b;32,0,73b337,7fb329;1,1,4fa5d9,70e7f4;0,6,79fd75,47fd59;8,6,d1555d,f21538;16,6,29ad45,0ae911;24,6,81052d,87010b;32,6,d95d15,e2500f;0,13,f0ee78,faf95c;8,13,484660,121149;16,13,a09e48,bed312;24,13,f8f630,fcfb0c;32,13,504e18,533a11;0,19,569856,1fc82d;8,19,aef03e,e0fa0f;16,19,064826,011209;24,19,5ea00e,47d503;32,19,b6f8f6,c8f9f8;31,25,f197b7,fa9ad1;0,26,cd8959,f1b563;8,26,25e141,09f610;16,26,7d3929,8e0e0a;24,26,d59111,f3d304;32,26,2de9f9,21eefa|69d769af8a4c3761|000000001b81b602
radius_2_exact_open_lower_bound|33|27|HDR=1,2,3,25;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00fdfd;3,0,03fcff,00fdfe;4,0,7f8081,7a4355;5,0,807ffe,4c68fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,fe0000;9,0,ffffff,fefefe;16,0,c30367,ef0039;24,0,1b5b4f,06161b;32,0,73b337,7eb129;1,1,4fa5d9,70e3f4;0,6,79fd75,49fd57;8,6,d1555d,f21538;16,6,29ad45,0ae911;24,6,81052d,84010b;32,6,d95d15,e2500f;0,13,f0ee78,faf95a;8,13,484660,121149;16,13,a09e48,bad012;24,13,f8f630,fcfb0c;32,13,504e18,523a11;0,19,569856,22c62f;8,19,aef03e,dcfa0f;16,19,064826,011209;24,19,5ea00e,45d203;32,19,b6f8f6,c8f9f8;31,25,f197b7,fa96ce;0,26,cd8959,f1b263;8,26,25e141,09f610;16,26,7d3929,8c0e0a;24,26,d59111,f3d104;32,26,2de9f9,21eefa|d9f210202a07851a|000000001b54d513
radius_3_quantization_band|33|27|HDR=1,3,3,25;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00fdfd;3,0,03fcff,00fdfe;4,0,7f8081,805463;5,0,807ffe,5d68fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,fe0000;9,0,ffffff,fefefe;16,0,c30367,ef0035;24,0,1b5b4f,061613;32,0,73b337,7fb829;1,1,4fa5d9,65e7f4;0,6,79fd75,42fd59;8,6,d1555d,f21529;16,6,29ad45,0ae911;24,6,81052d,8b010b;32,6,d95d15,e24d0f;0,13,f0ee78,faf95c;8,13,484660,12113b;16,13,a09e48,cede12;24,13,f8f630,fcfb0c;32,13,504e18,4d3a11;0,19,569856,15d11f;8,19,aef03e,e9fa0f;16,19,064826,011209;24,19,5ea00e,35e003;32,19,b6f8f6,c8f9f8;31,25,f197b7,fa98e0;0,26,cd8959,f1b25f;8,26,25e141,09f610;16,26,7d3929,830e0a;24,26,d59111,f3d304;32,26,2de9f9,21eefa|96bb015dfbd6cb79|000000001b81f586
radius_4_quantization_band|33|27|HDR=1,4.001,3,25;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00fdfd;3,0,03fcff,00fdfe;4,0,7f8081,90726c;5,0,807ffe,6f71fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,fe0000;9,0,ffffff,fefefe;16,0,c30367,ef0033;24,0,1b5b4f,061613;32,0,73b337,79c629;1,1,4fa5d9,50e7f4;0,6,79fd75,54fd64;8,6,d1555d,f21517;16,6,29ad45,0ae911;24,6,81052d,90010b;32,6,d95d15,e2480f;0,13,f0ee78,faf96c;8,13,484660,121127;16,13,a09e48,e4e512;24,13,f8f630,fcfb0c;32,13,504e18,3f3a11;0,19,569856,15da15;8,19,aef03e,e9fa0f;16,19,064826,011209;24,19,5ea00e,1ee603;32,19,b6f8f6,c8f9f8;31,25,f197b7,fa98ec;0,26,cd8959,f1a13d;8,26,25e141,09f610;16,26,7d3929,730e0a;24,26,d59111,f3c304;32,26,2de9f9,21eefa|fa7e53064a374953|000000001b626fee
radius_4_exact_open_lower_bound|33|27|HDR=1,4,3,25;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00fdfd;3,0,03fcff,00fdfe;4,0,7f8081,8e6f6a;5,0,807ffe,6d71fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,fe0000;9,0,ffffff,fefefe;16,0,c30367,ef0030;24,0,1b5b4f,061613;32,0,73b337,79c529;1,1,4fa5d9,50e7f4;0,6,79fd75,52fd62;8,6,d1555d,f21517;16,6,29ad45,0ae911;24,6,81052d,8b010b;32,6,d95d15,e2490f;0,13,f0ee78,faf96a;8,13,484660,121125;16,13,a09e48,e2e512;24,13,f8f630,fcfb0c;32,13,504e18,403a11;0,19,569856,15da15;8,19,aef03e,e9fa0f;16,19,064826,011209;24,19,5ea00e,1ce603;32,19,b6f8f6,c8f9f8;31,25,f197b7,fa96ec;0,26,cd8959,f1a140;8,26,25e141,09f610;16,26,7d3929,710e0a;24,26,d59111,f3c304;32,26,2de9f9,21eefa|2bd1c51a948cd58e|000000001b492c6b
radius_5_quantization_band|33|27|HDR=1,5.001,3,25;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00fdfd;3,0,03fcff,00fdfe;4,0,7f8081,947d70;5,0,807ffe,7877fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,fe0000;9,0,ffffff,fefefe;16,0,c30367,ef0033;24,0,1b5b4f,061613;32,0,73b337,74c629;1,1,4fa5d9,45e7f4;0,6,79fd75,62fd69;8,6,d1555d,f21517;16,6,29ad45,0ae911;24,6,81052d,90010b;32,6,d95d15,e2460f;0,13,f0ee78,faf970;8,13,484660,121123;16,13,a09e48,e6e512;24,13,f8f630,fcfb0c;32,13,504e18,3b3a11;0,19,569856,15df15;8,19,aef03e,e9fa0f;16,19,064826,011209;24,19,5ea00e,1ce603;32,19,b6f8f6,c8f9f8;31,25,f197b7,fa9aec;0,26,cd8959,f19c30;8,26,25e141,09f610;16,26,7d3929,710e0a;24,26,d59111,f3bf04;32,26,2de9f9,21eefa|09cf871141c59f91|000000001b60775d
radius_5_exact_open_lower_bound|33|27|HDR=1,5,3,25;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00fdfd;3,0,03fcff,00fdfe;4,0,7f8081,92786e;5,0,807ffe,7475fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,fe0000;9,0,ffffff,fefefe;16,0,c30367,ef0030;24,0,1b5b4f,061613;32,0,73b337,75c629;1,1,4fa5d9,47e7f4;0,6,79fd75,5dfd67;8,6,d1555d,f21517;16,6,29ad45,0ae911;24,6,81052d,8d010b;32,6,d95d15,e2460f;0,13,f0ee78,faf96e;8,13,484660,121123;16,13,a09e48,e4e512;24,13,f8f630,fcfb0c;32,13,504e18,3b3a11;0,19,569856,15dc15;8,19,aef03e,e9fa0f;16,19,064826,011209;24,19,5ea00e,18e603;32,19,b6f8f6,c8f9f8;31,25,f197b7,fa98ec;0,26,cd8959,f19c30;8,26,25e141,09f610;16,26,7d3929,6f0e0a;24,26,d59111,f3bd04;32,26,2de9f9,21eefa|a799ec5538cfe35b|000000001b4a6270
radius_k0_f32_rounding_boundary|150|101|HDR=1,64.000001,3,0;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,a9adae;5,0,807ffe,ada6ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;9,0,ffffff,ffffff;37,0,4aeac8,00ffff;74,0,8181f9,908dff;111,0,b8182a,ff0000;149,0,1aba78,00ff69;1,1,4fa5d9,00ffff;0,25,bc4234,ff0000;37,25,f3d965,ffff23;74,25,2a7096,0049e1;111,25,6107c7,1600ff;149,25,c3a915,ffff00;0,50,6531d1,1d00ff;37,50,9cc802,f9ff00;74,50,d35f33,ff0500;75,50,fe6a50,ff3100;111,50,0af664,00ff19;149,50,6c98b2,3fe6ff;0,75,0e206e,000050;37,75,45b79f,00ffff;74,75,7c4ed0,7900ff;111,75,b3e501,ffff00;149,75,15874f,00a800;148,99,8224aa,8b00ff;0,100,b70f0b,ff0000;37,100,eea63c,ffff00;74,100,253d6d,00003d;111,100,5cd49e,00fff5;149,100,be76ec,ff6aff|ad5c941554451224|0000001f3b3fd829
radius_k0_noninteger_64_5|150|101|HDR=1,64.5,3,0;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,00ffff;3,0,03fcff,00ffff;4,0,7f8081,a9adae;5,0,807ffe,ada6ff;6,0,fd01ff,ff00ff;7,0,feff00,ffff00;8,0,ff0001,ff0000;9,0,ffffff,ffffff;37,0,4aeac8,00ffff;74,0,8181f9,908dff;111,0,b8182a,ff0000;149,0,1aba78,00ff69;1,1,4fa5d9,00ffff;0,25,bc4234,ff0000;37,25,f3d965,ffff26;74,25,2a7096,0049e1;111,25,6107c7,1600ff;149,25,c3a915,ffff00;0,50,6531d1,1d00ff;37,50,9cc802,f9ff00;74,50,d35f33,ff0500;75,50,fe6a50,ff3100;111,50,0af664,00ff19;149,50,6c98b2,3fe6ff;0,75,0e206e,000050;37,75,45b79f,00ffff;74,75,7c4ed0,7900ff;111,75,b3e501,ffff00;149,75,15874f,00a800;148,99,8224aa,8b00ff;0,100,b70f0b,ff0000;37,100,eea63c,ffff00;74,100,253d6d,00003a;111,100,5cd49e,00fff5;149,100,be76ec,ff6aff|33c5784ae925a4ab|0000001f3c89eac3
radius_253_cap_520|520|520|HDR=1,254,3,50;|0,0,000000,000000;1,0,010101,000000;2,0,02fefd,01fdfd;3,0,03fcff,01fcfe;4,0,7f8081,949798;5,0,807ffe,9794fd;6,0,fd01ff,fd00fe;7,0,feff00,fdfe00;8,0,ff0001,fe0000;9,0,ffffff,fefefe;129,0,bede34,dded1a;259,0,9474ee,b766f5;389,0,6a0aa8,5105d2;519,0,40a062,20ce3d;1,1,4fa5d9,27d1eb;0,129,a41a3c,d00d1e;129,129,4fa5d9,27d1eb;259,129,253b93,121db4;389,129,fbd14d,fce726;519,129,d16707,e74403;0,259,462806,231403;129,259,f1b3a3,f7d8d0;259,259,c7495d,e2242e;389,259,9ddf17,cdee0b;519,259,7375d1,6568e7;260,260,039b9f,01c7ce;0,389,e836d0,f21be6;129,389,93c16d,b3df54;259,389,695727,492b13;389,389,3fede1,1ff5ef;519,389,15839b,0a8bca;518,518,7b3f23,701f11;0,519,8a449a,9c22c1;129,519,35cf37,1ae61b;259,519,0b65f1,0540f7;389,519,e1fbab,effcd4;519,519,b79165,daae45|ece346c48a5d7ad8|0000263ffaf64e2c
empty_parameter_skips|9|7|HDR=1,,3,0;|0,0,000000,000000;1,0,010101,010101;2,0,02fefd,02fefd;3,0,03fcff,03fcff;4,0,7f8081,7f8081;5,0,807ffe,807ffe;6,0,fd01ff,fd01ff;7,0,feff00,feff00;8,0,ff0001,ff0001;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;5,1,fbd14d,fbd14d;6,1,26dc6a,26dc6a;7,1,51e787,51e787;8,1,7cf2a4,7cf2a4;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55;5,2,0c1872,0c1872;6,2,37238f,37238f;7,2,622eac,622eac;8,2,8d39c9,8d39c9;0,3,462806,462806;1,3,713323,713323;2,3,9c3e40,9c3e40;3,3,c7495d,c7495d;4,3,f2547a,f2547a;5,3,1d5f97,1d5f97;6,3,486ab4,486ab4;7,3,7375d1,7375d1;8,3,9e80ee,9e80ee;0,4,576f2b,576f2b;1,4,827a48,827a48;2,4,ad8565,ad8565;3,4,d89082,d89082;4,4,039b9f,039b9f;5,4,2ea6bc,2ea6bc;6,4,59b1d9,59b1d9;7,4,84bcf6,84bcf6;8,4,afc713,afc713;0,5,68b650,68b650;1,5,93c16d,93c16d;2,5,becc8a,becc8a;3,5,e9d7a7,e9d7a7;4,5,14e2c4,14e2c4;5,5,3fede1,3fede1;6,5,6af8fe,6af8fe;7,5,95031b,95031b;8,5,c00e38,c00e38;0,6,79fd75,79fd75;1,6,a40892,a40892;2,6,cf13af,cf13af;3,6,fa1ecc,fa1ecc;4,6,2529e9,2529e9;5,6,503406,503406;6,6,7b3f23,7b3f23;7,6,a64a40,a64a40;8,6,d1555d,d1555d|3c79da744e213017|000000000022ffb4
nonnumeric_parameter_skips|9|7|HDR=1,nope,3,0;|0,0,000000,000000;1,0,010101,010101;2,0,02fefd,02fefd;3,0,03fcff,03fcff;4,0,7f8081,7f8081;5,0,807ffe,807ffe;6,0,fd01ff,fd01ff;7,0,feff00,feff00;8,0,ff0001,ff0001;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;5,1,fbd14d,fbd14d;6,1,26dc6a,26dc6a;7,1,51e787,51e787;8,1,7cf2a4,7cf2a4;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55;5,2,0c1872,0c1872;6,2,37238f,37238f;7,2,622eac,622eac;8,2,8d39c9,8d39c9;0,3,462806,462806;1,3,713323,713323;2,3,9c3e40,9c3e40;3,3,c7495d,c7495d;4,3,f2547a,f2547a;5,3,1d5f97,1d5f97;6,3,486ab4,486ab4;7,3,7375d1,7375d1;8,3,9e80ee,9e80ee;0,4,576f2b,576f2b;1,4,827a48,827a48;2,4,ad8565,ad8565;3,4,d89082,d89082;4,4,039b9f,039b9f;5,4,2ea6bc,2ea6bc;6,4,59b1d9,59b1d9;7,4,84bcf6,84bcf6;8,4,afc713,afc713;0,5,68b650,68b650;1,5,93c16d,93c16d;2,5,becc8a,becc8a;3,5,e9d7a7,e9d7a7;4,5,14e2c4,14e2c4;5,5,3fede1,3fede1;6,5,6af8fe,6af8fe;7,5,95031b,95031b;8,5,c00e38,c00e38;0,6,79fd75,79fd75;1,6,a40892,a40892;2,6,cf13af,cf13af;3,6,fa1ecc,fa1ecc;4,6,2529e9,2529e9;5,6,503406,503406;6,6,7b3f23,7b3f23;7,6,a64a40,a64a40;8,6,d1555d,d1555d|3c79da744e213017|000000000022ffb4
strength_overflow_skips|9|7|HDR=1,20,1e300,0;|0,0,000000,000000;1,0,010101,010101;2,0,02fefd,02fefd;3,0,03fcff,03fcff;4,0,7f8081,7f8081;5,0,807ffe,807ffe;6,0,fd01ff,fd01ff;7,0,feff00,feff00;8,0,ff0001,ff0001;0,1,249abc,249abc;1,1,4fa5d9,4fa5d9;2,1,7ab0f6,7ab0f6;3,1,a5bb13,a5bb13;4,1,d0c630,d0c630;5,1,fbd14d,fbd14d;6,1,26dc6a,26dc6a;7,1,51e787,51e787;8,1,7cf2a4,7cf2a4;0,2,35e1e1,35e1e1;1,2,60ecfe,60ecfe;2,2,8bf71b,8bf71b;3,2,b60238,b60238;4,2,e10d55,e10d55;5,2,0c1872,0c1872;6,2,37238f,37238f;7,2,622eac,622eac;8,2,8d39c9,8d39c9;0,3,462806,462806;1,3,713323,713323;2,3,9c3e40,9c3e40;3,3,c7495d,c7495d;4,3,f2547a,f2547a;5,3,1d5f97,1d5f97;6,3,486ab4,486ab4;7,3,7375d1,7375d1;8,3,9e80ee,9e80ee;0,4,576f2b,576f2b;1,4,827a48,827a48;2,4,ad8565,ad8565;3,4,d89082,d89082;4,4,039b9f,039b9f;5,4,2ea6bc,2ea6bc;6,4,59b1d9,59b1d9;7,4,84bcf6,84bcf6;8,4,afc713,afc713;0,5,68b650,68b650;1,5,93c16d,93c16d;2,5,becc8a,becc8a;3,5,e9d7a7,e9d7a7;4,5,14e2c4,14e2c4;5,5,3fede1,3fede1;6,5,6af8fe,6af8fe;7,5,95031b,95031b;8,5,c00e38,c00e38;0,6,79fd75,79fd75;1,6,a40892,a40892;2,6,cf13af,cf13af;3,6,fa1ecc,fa1ecc;4,6,2529e9,2529e9;5,6,503406,503406;6,6,7b3f23,7b3f23;7,6,a64a40,a64a40;8,6,d1555d,d1555d|3c79da744e213017|000000000022ffb4
"#;

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, PICASAPY_ELVARASOK};
    use image::{Rgb, RgbImage};

    const SZELSO_SZINEK: [[u8; 3]; 10] = [
        [0, 0, 0],
        [1, 1, 1],
        [2, 254, 253],
        [3, 252, 255],
        [127, 128, 129],
        [128, 127, 254],
        [253, 1, 255],
        [254, 255, 0],
        [255, 0, 1],
        [255, 255, 255],
    ];

    fn minta_kep(szelesseg: u32, magassag: u32) -> RgbImage {
        let mut kep = RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            Rgb([
                ((43 * x + 17 * y + 19) % 256) as u8,
                ((11 * x + 71 * y + 83) % 256) as u8,
                ((29 * x + 37 * y + 151) % 256) as u8,
            ])
        });
        for (x, szin) in SZELSO_SZINEK.iter().take(szelesseg as usize).enumerate() {
            kep.put_pixel(x as u32, 0, Rgb(*szin));
        }
        kep
    }

    fn rgb(hex: &str) -> Result<[u8; 3], Box<dyn std::error::Error>> {
        Ok([
            u8::from_str_radix(&hex[0..2], 16)?,
            u8::from_str_radix(&hex[2..4], 16)?,
            u8::from_str_radix(&hex[4..6], 16)?,
        ])
    }

    fn teljes_hash(kep: &RgbImage) -> (String, String) {
        let mut fnv = 0xcbf2_9ce4_8422_2325_u64;
        let mut sulyozott = 0_u64;
        for (index, bajt) in kep.as_raw().iter().enumerate() {
            fnv = (fnv ^ u64::from(*bajt)).wrapping_mul(0x100_0000_01b3);
            sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(*bajt));
        }
        (format!("{fnv:016x}"), format!("{sulyozott:016x}"))
    }

    #[test]
    fn picasapy_teljes_lanc_meresi_tabla_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        let mut esetek = 0;
        for sor in PICASAPY_ELVARASOK.lines().filter(|sor| !sor.is_empty()) {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 7, "Hibás HDR táblasor: {sor}");
            let szelesseg: u32 = mezok[1].parse()?;
            let magassag: u32 = mezok[2].parse()?;
            let bemenet = minta_kep(szelesseg, magassag);
            let kimenet = crate::alkalmaz(mezok[3], &bemenet)?;
            for minta in mezok[4].split(';') {
                let adatok: Vec<_> = minta.split(',').collect();
                assert_eq!(adatok.len(), 4, "Hibás HDR pixelminta: {minta}");
                let x: u32 = adatok[0].parse()?;
                let y: u32 = adatok[1].parse()?;
                assert_eq!(bemenet.get_pixel(x, y).0, rgb(adatok[2])?, "{} bemenet", mezok[0]);
                assert_eq!(kimenet.get_pixel(x, y).0, rgb(adatok[3])?, "{} ({x},{y})", mezok[0]);
            }
            assert_eq!(teljes_hash(&kimenet), (mezok[5].to_owned(), mezok[6].to_owned()), "{} teljes kimenet", mezok[0]);
            esetek += 1;
        }
        assert_eq!(esetek, 34);
        Ok(())
    }

    #[test]
    fn q11_szorzott_resz_a_bajttartomanyba_vag() {
        assert_eq!(super::szorzott_resz(255, 2048), 255);
        assert_eq!(super::szorzott_resz(0, 2048), 0);
        assert_eq!(super::szorzott_resz(-1, 2048), 0);
    }

    #[test]
    fn picasapy_parameterek_alapertelmezese_es_tartomanyai() -> Result<(), Box<dyn std::error::Error>> {
        let kep = minta_kep(65, 47);
        let futtat = |lanc: &str| crate::alkalmaz(lanc, &kep);
        let alap = futtat("HDR=1,20,3,0;")?;
        assert_ne!(alap, kep, "a nem üres HDR bemenetet módosít");
        assert_eq!(futtat("HDR=1;")?, alap, "hiányzó összes paraméter alapértéke");
        assert_eq!(
            alkalmaz(&kep, &["20".to_owned()])?,
            alap,
            "hiányzó Strength és Fade alapértéke"
        );
        assert_eq!(
            alkalmaz(&kep, &["20".to_owned(), "3".to_owned()])?,
            alap,
            "hiányzó Fade alapértéke"
        );
        assert!(
            alkalmaz(&kep, &["20".to_owned(), "-1048576".to_owned(), "0".to_owned()]).is_ok(),
            "az i32::MIN Q11 érték érvényes határ"
        );
        assert_eq!(futtat("HDR=1,nan,inf,-inf;")?, alap, "nem véges paraméter alapértéke");
        assert_eq!(
            alkalmaz(&kep, &["-5".to_owned(), "3".to_owned(), "0".to_owned()])?,
            alkalmaz(&kep, &["1.3".to_owned(), "3".to_owned(), "0".to_owned()])?,
            "a Radius 1,3-as alsó korlátja"
        );
        assert_eq!(
            alkalmaz(&kep, &["20".to_owned(), "3".to_owned(), "-25".to_owned()])?,
            alkalmaz(&kep, &["20".to_owned(), "3".to_owned(), "0".to_owned()])?,
            "a negatív Fade nullára vágása"
        );
        assert_eq!(
            alkalmaz(&kep, &["20".to_owned(), "3".to_owned(), "125".to_owned()])?,
            kep,
            "a 100 fölötti Fade azonossága"
        );
        assert_ne!(
            futtat("HDR=1,20,8,0;")?,
            futtat("HDR=1,20,7,0;")?,
            "a Strength nincs a csúszka 7-es értékére vágva"
        );
        for hibas in [
            vec![String::new(), "3".to_owned(), "0".to_owned()],
            vec!["nem-szam".to_owned(), "3".to_owned(), "0".to_owned()],
            vec!["20".to_owned(), "1e300".to_owned(), "0".to_owned()],
        ] {
            assert!(alkalmaz(&kep, &hibas).is_err(), "hibás szám: {hibas:?}");
        }
        assert_eq!(futtat("HDR=1,,3,0;")?, kep, "üres paraméter kihagyja az effektet");
        assert_eq!(futtat("HDR=1,nope,3,0;")?, kep, "nem számszerű paraméter kihagyja az effektet");
        let kis_kep = minta_kep(9, 7);
        for lanc in ["HDR=1,20,3;bw=1;", "HDR=1,20,3,0,1;bw=1;"] {
            let ertelmezett = crate::lanc::ertelmez(lanc);
            assert!(ertelmezett.elvagva.is_some(), "nem vágódott el: {lanc}");
            assert!(ertelmezett.lepesek.is_empty(), "lépés maradt: {lanc}");
            assert_eq!(crate::alkalmaz(lanc, &kis_kep), Ok(kis_kep.clone()), "{lanc}");
        }
        Ok(())
    }
}
