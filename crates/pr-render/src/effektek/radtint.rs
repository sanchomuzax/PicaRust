pub const NEV: &str = "radtint";
pub const LANC_NEV: &str = "radtint";

const ALAP_SZIN: [u8; 3] = [255, 255, 255];
const SUGARTABLA_MERET: usize = 1024;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let x = lebego(parameterek, 0, Some(0.5), NEV)?;
    let y = lebego(parameterek, 1, Some(0.5), NEV)?;
    let feather = lebego(parameterek, 2, Some(0.25), NEV)?.clamp(0.0, 1.0);
    let szin = match parameterek.get(3) {
        Some(nyers) => szin(nyers, nyers)?.0,
        None => ALAP_SZIN,
    };
    let kozeppont_x = kozeppont(kep.width(), x)
        .ok_or_else(|| hibas_parameter(&parameterek[0]))?;
    let kozeppont_y = kozeppont(kep.height(), y)
        .ok_or_else(|| hibas_parameter(&parameterek[1]))?;
    let (tabla, eltolva) = sugar_tabla(kep.width(), kep.height(), feather);

    let mut eredmeny = kep.clone();
    for (x, y, pixel) in eredmeny.enumerate_pixels_mut() {
        let tavolsag_x = i128::from(x) - kozeppont_x;
        let tavolsag_y = i128::from(y) - kozeppont_y;
        let tavolsag_negyzet = tavolsag_x
            .unsigned_abs()
            .saturating_mul(tavolsag_x.unsigned_abs())
            .saturating_add(
                tavolsag_y
                    .unsigned_abs()
                    .saturating_mul(tavolsag_y.unsigned_abs()),
            );
        let index = tavolsag_negyzet >> eltolva;

        for (csatorna, tinta) in pixel.0.iter_mut().zip(szin) {
            let faktor = if index < SUGARTABLA_MERET as u128 {
                let suly = tabla[index as usize];
                let tavolodo = 255_i64 - i64::from(tinta);
                let feherhez = 256_i64.wrapping_sub(suly);
                255_i64.wrapping_sub(tavolodo.wrapping_mul(feherhez) >> 8)
            } else {
                i64::from(tinta)
            };
            *csatorna = (i64::from(*csatorna).wrapping_mul(faktor) >> 8) as u8;
        }
    }
    Ok(eredmeny)
}

pub(super) fn lebego(
    parameterek: &[String],
    index: usize,
    alap: Option<f64>,
    effekt: &str,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return alap.ok_or_else(|| crate::Hiba::HibasParameter {
            effekt: effekt.to_owned(),
            ok: "hiányzó lebegőpontos paraméter".to_owned(),
        });
    };
    nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| crate::Hiba::HibasParameter {
            effekt: effekt.to_owned(),
            ok: nyers.clone(),
        })
}

pub(super) fn szin(
    nyers: &str,
    hibas_mezo: &str,
) -> Result<([u8; 3], u8), crate::Hiba> {
    let nyers = nyers.trim().as_bytes();
    if nyers.is_empty() || !nyers.iter().all(u8::is_ascii_hexdigit) {
        return Err(hibas_parameter(hibas_mezo));
    }

    let mut mezo = [b'0'; 8];
    if nyers.len() >= mezo.len() {
        mezo.copy_from_slice(&nyers[..8]);
    } else {
        let kezdet = mezo.len() - nyers.len();
        mezo[kezdet..].copy_from_slice(nyers);
    }
    Ok((
        [
            hex_bajt(mezo[2], mezo[3]),
            hex_bajt(mezo[4], mezo[5]),
            hex_bajt(mezo[6], mezo[7]),
        ],
        hex_bajt(mezo[0], mezo[1]),
    ))
}

pub(super) fn hex_bajt(felso: u8, also: u8) -> u8 {
    (hex_jegy(felso) << 4) | hex_jegy(also)
}

pub(super) fn hex_jegy(jegy: u8) -> u8 {
    match jegy {
        b'0'..=b'9' => jegy - b'0',
        b'a'..=b'f' => jegy - b'a' + 10,
        b'A'..=b'F' => jegy - b'A' + 10,
        _ => 0,
    }
}

fn kozeppont(meret: u32, pozicio: f64) -> Option<i128> {
    let ertek = meret as f32 * pozicio as f32;
    ertek.is_finite().then(|| ertek.trunc() as i128)
}

fn sugar_tabla(szelesseg: u32, magassag: u32, feather: f64) -> (Vec<i64>, u32) {
    let sugar = f64::from(szelesseg.min(magassag)) / 2.0 * (feather + 1.0);
    let mut sugar_negyzet = sugar * sugar;
    let mut eltolva = 0;
    while sugar_negyzet > SUGARTABLA_MERET as f64 {
        sugar_negyzet *= 0.5;
        eltolva += 1;
    }
    let oszto = if sugar_negyzet < 1e-9 {
        1e-9
    } else {
        sugar_negyzet
    };
    let tabla = (0..SUGARTABLA_MERET)
        .map(|index| {
            let normalizalt = ((index as f64 / SUGARTABLA_MERET as f64)
                * (SUGARTABLA_MERET as f64 / oszto))
                .sqrt();
            let el = (0.5 + (normalizalt - 0.5) / 1.0).clamp(0.0, 1.0);
            let belso = 1.0 - el;
            let suly = (3.0 - 2.0 * belso) * belso * belso * 255.0;
            if suly.is_nan() {
                i64::MIN
            } else {
                suly.trunc() as i64
            }
        })
        .collect();
    (tabla, eltolva)
}

fn hibas_parameter(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.to_owned(),
    }
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;

    struct Pixelertek {
        nev: &'static str,
        lanc: &'static str,
        szelesseg: u32,
        magassag: u32,
        x: u32,
        y: u32,
        vart: [u8; 3],
    }

    // PicasaPy 0740144f teljes láncából mért táblázat.
    // Előállítás: a PicasaPy `apply_filters(kep, tuple(parse_filters(lanc)))` futtatása
    // a `tesztkep` függvény szerinti képen, a táblázat minden sorára.
    const PIXELERTEKEK: &[Pixelertek] = &[
        Pixelertek { nev: "alap, páratlan nem négyzetes", lanc: "radtint=1;", szelesseg: 5, magassag: 3, x: 0, y: 0, vart: [12, 46, 100] },
        Pixelertek { nev: "alap, páratlan nem négyzetes", lanc: "radtint=1;", szelesseg: 5, magassag: 3, x: 2, y: 1, vart: [115, 155, 39] },
        Pixelertek { nev: "alap, páratlan nem négyzetes", lanc: "radtint=1;", szelesseg: 5, magassag: 3, x: 4, y: 2, vart: [218, 8, 234] },
        Pixelertek { nev: "egyedi paraméterek", lanc: "radtint=1,0.2,0.7,0.6,ff8040;", szelesseg: 5, magassag: 3, x: 0, y: 0, vart: [12, 23, 26] },
        Pixelertek { nev: "egyedi paraméterek", lanc: "radtint=1,0.2,0.7,0.6,ff8040;", szelesseg: 5, magassag: 3, x: 2, y: 1, vart: [115, 106, 20] },
        Pixelertek { nev: "egyedi paraméterek", lanc: "radtint=1,0.2,0.7,0.6,ff8040;", szelesseg: 5, magassag: 3, x: 4, y: 2, vart: [218, 4, 58] },
        Pixelertek { nev: "alsó tartományra vágva", lanc: "radtint=1,0.8,0.2,-2,ff8040;", szelesseg: 4, magassag: 3, x: 0, y: 0, vart: [12, 23, 25] },
        Pixelertek { nev: "alsó tartományra vágva", lanc: "radtint=1,0.8,0.2,-2,ff8040;", szelesseg: 4, magassag: 3, x: 2, y: 1, vart: [115, 78, 10] },
        Pixelertek { nev: "alsó tartományra vágva", lanc: "radtint=1,0.8,0.2,-2,ff8040;", szelesseg: 4, magassag: 3, x: 3, y: 2, vart: [175, 123, 38] },
        Pixelertek { nev: "felső tartományra vágva", lanc: "radtint=1,0.6,0.2,3,ff8040;", szelesseg: 4, magassag: 3, x: 0, y: 0, vart: [12, 29, 44] },
        Pixelertek { nev: "felső tartományra vágva", lanc: "radtint=1,0.6,0.2,3,ff8040;", szelesseg: 4, magassag: 3, x: 2, y: 1, vart: [115, 135, 32] },
        Pixelertek { nev: "felső tartományra vágva", lanc: "radtint=1,0.6,0.2,3,ff8040;", szelesseg: 4, magassag: 3, x: 3, y: 2, vart: [175, 143, 56] },
        Pixelertek { nev: "1xN, külső fókusz", lanc: "radtint=1,-0.25,1.4,0.4,ff8040;", szelesseg: 1, magassag: 5, x: 0, y: 0, vart: [12, 23, 25] },
        Pixelertek { nev: "1xN, külső fókusz", lanc: "radtint=1,-0.25,1.4,0.4,ff8040;", szelesseg: 1, magassag: 5, x: 0, y: 2, vart: [46, 94, 39] },
        Pixelertek { nev: "1xN, külső fókusz", lanc: "radtint=1,-0.25,1.4,0.4,ff8040;", szelesseg: 1, magassag: 5, x: 0, y: 4, vart: [80, 37, 54] },
    ];

    fn tesztkep(szelesseg: u32, magassag: u32) -> image::RgbImage {
        image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
            image::Rgb([
                (x * 43 + y * 17 + 13) as u8,
                (x * 19 + y * 71 + 47) as u8,
                (x * 83 + y * 29 + 101) as u8,
            ])
        })
    }

    #[test]
    fn picasapy_teljes_lancabol_rogzitett_pixelek_egyeznek() {
        for referencia in PIXELERTEKEK {
            let kep = tesztkep(referencia.szelesseg, referencia.magassag);
            assert!(
                matches!(
                    crate::alkalmaz(referencia.lanc, &kep),
                    Ok(ref eredmeny)
                        if *eredmeny.get_pixel(referencia.x, referencia.y)
                            == image::Rgb(referencia.vart)
                ),
                "{}: {} ({}, {})",
                referencia.nev,
                referencia.lanc,
                referencia.x,
                referencia.y
            );
        }
    }

    #[test]
    fn hianyzo_parameterek_alaperteket_hasznalnak() {
        let kep = tesztkep(5, 3);
        assert_eq!(alkalmaz(&kep, &[]), crate::alkalmaz("radtint=1;", &kep));
    }

    #[test]
    fn ures_es_nem_szam_parameternel_hibat_ad() {
        let kep = tesztkep(5, 3);
        for elso in ["", "nem-szam"] {
            let parameterek = vec![
                elso.to_owned(),
                "0.5".to_owned(),
                "0.25".to_owned(),
                "ff8040".to_owned(),
            ];
            assert!(matches!(
                alkalmaz(&kep, &parameterek),
                Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "radtint"
            ));
        }
    }

    #[test]
    fn dir_brite_dir_tint_parameternel_a_hiba_a_hivot_nevezi() {
        let rossz = ["nem-szam".to_owned()];
        for effekt in ["dir_brite", "dir_tint", "radtint"] {
            assert!(matches!(
                super::lebego(&rossz, 0, None, effekt),
                Err(crate::Hiba::HibasParameter { effekt: hibas_effekt, .. })
                    if hibas_effekt == effekt
            ));
        }
        let hianyzo: Vec<String> = Vec::new();
        for effekt in ["dir_brite", "dir_tint", "radtint"] {
            assert!(matches!(
                super::lebego(&hianyzo, 0, None, effekt),
                Err(crate::Hiba::HibasParameter { effekt: hibas_effekt, .. })
                    if hibas_effekt == effekt
            ));
            assert_eq!(super::lebego(&hianyzo, 0, Some(0.5), effekt), Ok(0.5));
        }
        let kep = tesztkep(1, 1);
        let parameterek = ["nem-szam", "0.5", "0.25", "ff8040"].map(str::to_owned);
        assert!(matches!(
            super::alkalmaz(&kep, &parameterek),
            Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "radtint"
        ));
    }

    #[test]
    fn a_lanc_a_feathert_a_regiszter_tartomanyara_vagja() {
        let kep = tesztkep(4, 3);
        assert_eq!(
            crate::alkalmaz("radtint=1,0.8,0.2,-2,ff8040;", &kep),
            crate::alkalmaz("radtint=1,0.8,0.2,0,ff8040;", &kep)
        );
        assert_eq!(
            crate::alkalmaz("radtint=1,0.6,0.2,3,ff8040;", &kep),
            crate::alkalmaz("radtint=1,0.6,0.2,1,ff8040;", &kep)
        );
    }

    #[test]
    fn reszleges_parameternel_a_picarust_lancszabaly_elvagja_a_lancot() {
        let kep = tesztkep(5, 3);
        assert_eq!(
            crate::alkalmaz("radtint=1,0.2,0.7;Invert=1;", &kep),
            Ok(kep)
        );
    }
}
