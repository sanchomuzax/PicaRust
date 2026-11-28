// Előállító parancs:
// PICASAPY_SRC=.tmp/ir-ref-0740144f/src python3 - <<'PY'
// import os, sys
// sys.dont_write_bytecode = True
// sys.path.insert(0, os.environ["PICASAPY_SRC"])
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
// image = np.empty((4, 4, 3), dtype=np.uint8)
// for y in range(4):
//     for x in range(4):
//         image[y, x] = [(67*x+29*y+11)%256, (17*x+83*y+37)%256, (113*x+41*y+73)%256]
// for fade in [-50, 0, 12.5, 25, 50, 75, 100, 150]:
//     report = apply_filters(image.copy(), parse_filters(f"IR=1,{fade:g};"))
//     print(f"{fade:g},{report.image.tobytes().hex()}")
// PY

pub const NEV: &str = "ir";
pub const LANC_NEV: &str = "IR";

const ELMOSAS_SUGAR: f32 = 5.0;
const KEVERES_SULY: i32 = 63;

#[cfg(test)]
const ELVARAS_PIXEL_TABLA: &str = r#"
-50,4545450d0d0d5757571f1f1fbebebe868686cccccc909090ffffffffffffffffffffffff0000001e1e1e000000aeaeae
0,4545450d0d0d5757571f1f1fbebebe868686cccccc909090ffffffffffffffffffffffff0000001e1e1e000000aeaeae
12.5,3d40451512225d545135262eaab4b3828591c7c4bc9b9296e6f7f1eff9dff7fbeddffdfb0c03182e20201d08149ca19a
25,363c451d173865524b4c2d3e97abaa7e869cc3beada7969ccff1e5e0f5c1f1f9ddc1fdf91807313f22233a10298c9687
50,2734462d2163734e40793b5d729a977786b3bcb28fbf9ca9a1e4ccc2ec84e4f5bd85fdf5310f626126297420536b7e61
75,192c473d2b8e824a35a6497c4c88847187cbb4a571d8a3b772d7b3a4e347d7f09c49fdf1491693832a2fae307c4b673c
100,0b25494e36ba91472bd4589c2878726b89e3ae9a54f1abc545cb9b88dc0ccbed7d0efeee621ec4a52f35e840a62b5117
150,0b25494e36ba91472bd4589c2878726b89e3ae9a54f1abc545cb9b88dc0ccbed7d0efeee621ec4a52f35e840a62b5117
"#;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let fade = fade_ertek(parameterek)?;
    let zold_elmosva = zold_elmosasa(kep);
    let (szelesseg, _) = kep.dimensions();
    let fade_alpha = (1.0 - fade / 100.0).clamp(0.0, 1.0);
    let mut eredmeny = kep.clone();

    for (x, y, pixel) in eredmeny.enumerate_pixels_mut() {
        let index = (y * szelesseg + x) as usize;
        let [voros, zold, kek] = pixel.0;
        let zold_screen = screen(zold, zold_elmosva[index]);
        let utolso_paratlan = szelesseg % 2 == 1 && x + 1 == szelesseg;
        let glowed = [
            alfa_keveres(voros, voros, utolso_paratlan, KEVERES_SULY),
            alfa_keveres(zold, zold_screen, utolso_paratlan, KEVERES_SULY),
            alfa_keveres(kek, kek, utolso_paratlan, KEVERES_SULY),
        ];
        let luma_ir = (-0.5_f32 * f32::from(glowed[0])
            + 2.0_f32 * f32::from(glowed[1])
            - 0.5_f32 * f32::from(glowed[2]))
        .clamp(0.0, 255.0);
        pixel.0 = [
            fade_keveres(voros, luma_ir, fade_alpha, utolso_paratlan),
            fade_keveres(zold, luma_ir, fade_alpha, utolso_paratlan),
            fade_keveres(kek, luma_ir, fade_alpha, utolso_paratlan),
        ];
    }

    Ok(eredmeny)
}

fn fade_ertek(parameterek: &[String]) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.first() else {
        return Ok(0.0);
    };
    let ertek = nyers.trim().parse::<f64>().map_err(|_| {
        crate::Hiba::HibasParameter {
            effekt: NEV.to_owned(),
            ok: nyers.clone(),
        }
    })?;
    if ertek.is_finite() {
        Ok(ertek.clamp(0.0, 100.0))
    } else {
        Ok(0.0)
    }
}

fn screen(alap: u8, reteg: u8) -> u8 {
    let alap = i32::from(alap);
    let reteg = i32::from(reteg);
    ((65_025 - (255 - alap) * (255 - reteg)) / 255) as u8
}

fn alfa_keveres(alap: u8, reteg: u8, utolso_paratlan: bool, suly: i32) -> u8 {
    let alap = i32::from(alap);
    let reteg = i32::from(reteg);
    let eredmeny = if utolso_paratlan {
        reteg + (((alap - reteg) * suly) >> 8)
    } else {
        (alap * (255 - suly) + reteg * suly) >> 8
    };
    eredmeny as u8
}

fn fade_keveres(alap: u8, reteg: f32, alpha: f64, utolso_paratlan: bool) -> u8 {
    if float32_kozel(alpha, 1.0) {
        return reteg.round_ties_even() as u8;
    }
    if float32_kozel(alpha, 0.0) {
        return alap;
    }

    let mut suly = ((alpha as f32) * 256.0_f32) as i32;
    if suly > 0 {
        suly -= 1;
    }
    alfa_keveres(alap, reteg.round_ties_even() as u8, utolso_paratlan, suly)
}

fn float32_kozel(ertek: f64, cel: f32) -> bool {
    ((ertek as f32).to_bits()).abs_diff(cel.to_bits()) < 8
}

#[derive(Clone, Copy)]
struct ElmosasEgyutthatok {
    k: u32,
    h: i32,
    szelso_suly: u32,
    oszto: u32,
}

fn elmosas_egyutthatok(hossz: u32) -> Option<ElmosasEgyutthatok> {
    if hossz < 2 {
        return None;
    }
    let sugar = (f64::from(hossz) * 0.5).min(f64::from(ELMOSAS_SUGAR)) as f32;
    if sugar <= 1.0 {
        return None;
    }

    let mut egesz_sugar = sugar.trunc() as u32;
    let mut k = 6_u32;
    while egesz_sugar > 1 && k > 0 {
        k -= 1;
        egesz_sugar >>= 1;
        if egesz_sugar <= 1 {
            break;
        }
    }

    if k > 0 {
        let skala = 1_u32 << (k - 1);
        let v = ((f64::from(sugar) - 1.0) * f64::from(skala)).trunc() as u32;
        let maszk = (1_u32 << k) - 1;
        let h = (((v & !maszk) >> k) + 1) as i32;
        let szelso_suly = v & maszk;
        let oszto = (1_u32 << k).wrapping_add(v.wrapping_mul(2));
        Some(ElmosasEgyutthatok {
            k,
            h,
            szelso_suly,
            oszto,
        })
    } else {
        let sugar_utan = (sugar - 1.0_f32).ceil();
        let v = (f64::from(sugar_utan) * -0.5).trunc() as i32;
        let h = 1 - v;
        Some(ElmosasEgyutthatok {
            k,
            h,
            szelso_suly: 0,
            oszto: (2 * h - 1) as u32,
        })
    }
}

fn zold_elmosasa(kep: &image::RgbImage) -> Vec<u8> {
    let (szelesseg, magassag) = kep.dimensions();
    let mut eredmeny: Vec<u8> = kep.pixels().map(|pixel| pixel[1]).collect();

    if let Some(egyutthatok) = elmosas_egyutthatok(szelesseg) {
        for _ in 0..3 {
            eredmeny = elmosas_menet(&eredmeny, szelesseg, magassag, egyutthatok, true);
        }
    }
    if let Some(egyutthatok) = elmosas_egyutthatok(magassag) {
        for _ in 0..3 {
            eredmeny = elmosas_menet(&eredmeny, szelesseg, magassag, egyutthatok, false);
        }
    }
    eredmeny
}

fn elmosas_menet(
    bemenet: &[u8],
    szelesseg: u32,
    magassag: u32,
    egyutthatok: ElmosasEgyutthatok,
    vizszintes: bool,
) -> Vec<u8> {
    let mut kimenet = vec![0_u8; bemenet.len()];
    let belso_suly = 1_u32 << egyutthatok.k;
    for y in 0..magassag {
        for x in 0..szelesseg {
            let index = (y * szelesseg + x) as usize;
            let mintavetel = |eltolas: i32| {
                let (minta_x, minta_y) = if vizszintes {
                    let minta_x = (i64::from(x) + i64::from(eltolas))
                        .clamp(0, i64::from(szelesseg - 1))
                        as usize;
                    (minta_x, y as usize)
                } else {
                    let minta_y = (i64::from(y) + i64::from(eltolas))
                        .clamp(0, i64::from(magassag - 1))
                        as usize;
                    (x as usize, minta_y)
                };
                u32::from(bemenet[minta_y * szelesseg as usize + minta_x])
            };
            let mut osszeg = egyutthatok.szelso_suly
                * (mintavetel(-egyutthatok.h) + mintavetel(egyutthatok.h));
            for eltoltas in (-egyutthatok.h + 1)..egyutthatok.h {
                osszeg += belso_suly * mintavetel(eltoltas);
            }
            kimenet[index] = (osszeg / egyutthatok.oszto) as u8;
        }
    }
    kimenet
}

#[cfg(test)]
mod tesztek {
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    use super::ELVARAS_PIXEL_TABLA;

    fn bemenet() -> RgbImage {
        RgbImage::from_fn(4, 4, |x, y| {
            let x = x as u16;
            let y = y as u16;
            Rgb([
                ((67 * x + 29 * y + 11) % 256) as u8,
                ((17 * x + 83 * y + 37) % 256) as u8,
                ((113 * x + 41 * y + 73) % 256) as u8,
            ])
        })
    }

    fn elvart_kimenet(fade: &str) -> RgbImage {
        let hex = ELVARAS_PIXEL_TABLA
            .lines()
            .find_map(|sor| {
                let (sor_fade, pixelek) = sor.split_once(',')?;
                (sor_fade == fade).then_some(pixelek)
            })
            .unwrap_or_default();
        assert_eq!(hex.len(), 4 * 4 * 3 * 2, "Hibás képponttábla-sor: {fade}");
        let bajtok: Vec<u8> = hex
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|jegyek| {
                let par = std::str::from_utf8(jegyek).unwrap_or_default();
                u8::from_str_radix(par, 16).unwrap_or_default()
            })
            .collect();
        RgbImage::from_fn(4, 4, |x, y| {
            let kezdet = ((y * 4 + x) * 3) as usize;
            Rgb([bajtok[kezdet], bajtok[kezdet + 1], bajtok[kezdet + 2]])
        })
    }

    #[test]
    fn teljes_lancban_egyezik_a_futtatott_picasapy_pixel_tabla() {
        let kep = bemenet();
        for fade in ["-50", "0", "12.5", "25", "50", "75", "100", "150"] {
            let lanc = format!("IR=1,{fade};");
            let kapott = crate::alkalmaz_szigoruan(&lanc, &kep).unwrap_or_default();
            assert_eq!(kapott, elvart_kimenet(fade), "Fade: {fade}");
        }
    }

    #[test]
    fn parameterek_hianyzasa_es_hibaja_a_picasapy_szerint_viselkedik() {
        let kep = bemenet();
        let alap = elvart_kimenet("0");
        assert_eq!(
            crate::alkalmaz_szigoruan("IR=1;", &kep),
            Ok(alap.clone())
        );

        for fade in ["nan", "inf", "1e999"] {
            assert_eq!(
                crate::alkalmaz_szigoruan(&format!("IR=1,{fade};"), &kep),
                Ok(alap.clone()),
                "Nem véges Fade: {fade}"
            );
        }

        for lanc in ["IR=1,;", "IR=1,nem-szam;"] {
            assert!(matches!(
                crate::alkalmaz_szigoruan(lanc, &kep),
                Err(Hiba::HibasParameter { .. })
            ));
            assert_eq!(crate::alkalmaz(lanc, &kep), Ok(kep.clone()));
        }
    }
}
