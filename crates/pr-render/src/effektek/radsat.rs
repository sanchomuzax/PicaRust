pub const NEV: &str = "radsat";
pub const LANC_NEV: &str = "radsat";

const TABLA_MERET: usize = 1024;
const ELEK_LAPOSZTO: f64 = 0.99;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let x = parameter(parameterek, 0, 0.5)?;
    let y = parameter(parameterek, 1, 0.5)?;
    let meret = parameter(parameterek, 2, 0.5)?.clamp(-1.0, 1.0);
    let elesseg = parameter(parameterek, 3, 0.5)?.clamp(0.0, 1.0);
    if !x.is_finite() || !y.is_finite() || meret.is_nan() || elesseg.is_nan() {
        return Err(hibas_parameter("nem véges geometriai érték".to_owned()));
    }

    let szelesseg = kep.width();
    let magassag = kep.height();
    let (tabla, eltol) = sugaras_tabla(szelesseg, magassag, meret, elesseg.sqrt());
    if meret <= -1.0 {
        let mut tabla = tabla;
        tabla.fill(0);
        return Ok(alkalmaz_tabla(kep, &tabla, eltol, x, y));
    }
    Ok(alkalmaz_tabla(kep, &tabla, eltol, x, y))
}

fn parameter(parameterek: &[String], index: usize, alap: f64) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| hibas_parameter(nyers.clone()))
}

fn hibas_parameter(ok: String) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok,
    }
}

fn sugaras_tabla(
    szelesseg: u32,
    magassag: u32,
    meret: f64,
    elesseg: f64,
) -> ([u8; TABLA_MERET], u32) {
    let sugar = f64::from(szelesseg.min(magassag)) / 2.0 * (meret + 1.0);
    let mut sugar_negyzet = sugar * sugar;
    let mut eltol = 0;
    while sugar_negyzet > TABLA_MERET as f64 {
        sugar_negyzet *= 0.5;
        eltol += 1;
    }

    let tartomany = (1.0 - elesseg * ELEK_LAPOSZTO).max(1e-9);
    let oszto = sugar_negyzet.max(1e-9);
    let mut tabla = [0; TABLA_MERET];
    for (index, ertek) in tabla.iter_mut().enumerate() {
        let tavolsag = ((index as f64 / TABLA_MERET as f64)
            * (TABLA_MERET as f64 / oszto))
            .sqrt();
        let szel = (0.5 + (tavolsag - 0.5) / tartomany).clamp(0.0, 1.0);
        let belso = 1.0 - szel;
        *ertek = (((3.0 - 2.0 * belso) * belso * belso * 255.0).trunc()) as u8;
    }
    (tabla, eltol)
}

fn alkalmaz_tabla(
    kep: &image::RgbImage,
    tabla: &[u8; TABLA_MERET],
    eltol: u32,
    x: f64,
    y: f64,
) -> image::RgbImage {
    let szelesseg = kep.width();
    let magassag = kep.height();
    let kozep_x = (f64::from(szelesseg) * x).round_ties_even() as i128;
    let kozep_y = (f64::from(magassag) * y).round_ties_even() as i128;
    let mut eredmeny = image::RgbImage::new(szelesseg, magassag);

    for sor in 0..magassag {
        let dy = (i128::from(sor) - kozep_y).unsigned_abs();
        let dy_negyzet = dy.saturating_mul(dy);
        for oszlop in 0..szelesseg {
            let dx = (i128::from(oszlop) - kozep_x).unsigned_abs();
            let dx_negyzet = dx.saturating_mul(dx);
            let index = dx_negyzet.saturating_add(dy_negyzet) >> eltol;
            let [voros, zold, kek] = kep.get_pixel(oszlop, sor).0;
            let vilagossag = (77 * u32::from(voros)
                + 151 * u32::from(zold)
                + 28 * u32::from(kek))
                >> 8;
            let kimenet = if index < TABLA_MERET as u128 {
                let suly = 256 - i32::from(tabla[index as usize]);
                [voros, zold, kek].map(|csatorna| {
                    let csatorna = i32::from(csatorna);
                    let kulonbseg = vilagossag as i32 - csatorna;
                    (csatorna + ((kulonbseg * suly) >> 8)).clamp(0, 255) as u8
                })
            } else {
                [vilagossag as u8; 3]
            };
            *eredmeny.get_pixel_mut(oszlop, sor) = image::Rgb(kimenet);
        }
    }
    eredmeny
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    // PicasaPy 0740144f teljes lánca: parse_filters, majd apply_filters.
    // Előállító parancs:
    // PYTHONPATH=.tmp/picasapy-0740144f/src python3 -c 'import numpy as np; from picasapy.ini.filters import parse_filters; from picasapy.render.chain import apply_filters; [(print(nev+"|"+str(szelesseg)+"x"+str(magassag)+"|"+apply_filters(kep, parse_filters("radsat=1"+param+";")).image.tobytes().hex())) for szelesseg,magassag in [(5,3),(4,3),(1,7)] for nev,param in [("alap",""),("kozepeltolas",",0.25,0.65,0.2,0.8"),("vagott",",0.25,0.65,2,-1")] for kep in [np.fromfunction(lambda y,x,c:(y*47+x*31+c*83+11)%256,(magassag,szelesseg,3),dtype=int).astype(np.uint8)]]'
    // A méretek lefedik a páratlan és páros szélességet, a nem négyzetes
    // alakot és az 1xN esetet.
    const ELVARASOK: &[(&str, u32, u32, &str)] = &[
        (
            "",
            5,
            3,
            "4e4e4e6d6d6d8c8c8c8f8f8faeaeae7d7d7d9b9c9d81c03cbdbebc46464690909091d04ca7f94dab2766757575",
        ),
        (
            ",0.25,0.65,0.2,0.8",
            5,
            3,
            "4e4e4e6d6d6d8c8c8c8f8f8faeaeae7d7d7d9c9c9c9f9f9fbebebe46464690909088da2ececece565656757575",
        ),
        (
            ",0.25,0.65,2,-1",
            5,
            3,
            "43505d5b7186818e9b8e8f8daeaeae5885b26aa7e489b659b7c5a946464673b03188da2eb1ee6f72465b757575",
        ),
        (
            "",
            4,
            3,
            "4e4e4e6d6d6d8c8c8c8f8f8f7d7d7d9b9c9d81c03cbdbebc90909091d04ca7f94dab2766",
        ),
        (
            ",0.25,0.65,0.2,0.8",
            4,
            3,
            "4e4e4e6d6d6d8c8c8c8f8f8f7d7d7d9c9c9c9f9f9fbebebe90909088da2ececece565656",
        ),
        (
            ",0.25,0.65,2,-1",
            4,
            3,
            "43505d5b7186818e9b8e8f8d5885b26aa7e489b659b7c5a973b03188da2eb1ee6f72465b",
        ),
        (
            "",
            1,
            7,
            "4e4e4e7d7d7d909090bfbfbfc61a6c868686686868",
        ),
        (
            ",0.25,0.65,0.2,0.8",
            1,
            7,
            "4e4e4e7d7d7d909090bfbfbf575757f5499b686868",
        ),
        (
            ",0.25,0.65,2,-1",
            1,
            7,
            "4e4e4e7d7d7d909090bfbfbf575757f5499b686868",
        ),
    ];

    fn bemeneti_kep(szelesseg: u32, magassag: u32) -> RgbImage {
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let alapertek = y * 47 + x * 31 + 11;
            Rgb([
                (alapertek % 256) as u8,
                ((alapertek + 83) % 256) as u8,
                ((alapertek + 166) % 256) as u8,
            ])
        })
    }

    fn elvart_kep(szelesseg: u32, magassag: u32, hex: &str) -> RgbImage {
        let bajtok: Option<Vec<_>> = hex
            .as_bytes()
            .chunks(2)
            .map(|par| {
                Some((hex_bajtra(*par.first()?)? << 4) | hex_bajtra(*par.get(1)?)?)
            })
            .collect();
        bajtok
            .and_then(|ertekek| RgbImage::from_raw(szelesseg, magassag, ertekek))
            .unwrap_or_else(|| RgbImage::new(0, 0))
    }

    fn hex_bajtra(karakter: u8) -> Option<u8> {
        match karakter {
            b'0'..=b'9' => Some(karakter - b'0'),
            b'a'..=b'f' => Some(karakter - b'a' + 10),
            _ => None,
        }
    }

    #[test]
    fn picasapy_teljes_lancanak_tablaja_bitre_egyezik() {
        for (parameterek, szelesseg, magassag, elvart_hex) in ELVARASOK {
            let bemenet = bemeneti_kep(*szelesseg, *magassag);
            let elvart = elvart_kep(*szelesseg, *magassag, elvart_hex);
            let lanc = format!("radsat=1{parameterek};");

            assert_eq!(
                crate::alkalmaz(&lanc, &bemenet),
                Ok(elvart),
                "Eltérő teljes lánc: {lanc}, {szelesseg}x{magassag}"
            );
        }
    }

    #[test]
    fn hianyzo_parametereknel_a_picasapy_alapertelmezeset_hasznalja() {
        let bemenet = bemeneti_kep(5, 3);
        let elvart = elvart_kep(5, 3, ELVARASOK[0].3);

        assert_eq!(alkalmaz(&bemenet, &[]), Ok(elvart));
    }

    #[test]
    fn ures_es_nem_szamszeru_parameternel_hibat_ad() {
        let bemenet = bemeneti_kep(5, 3);

        for parameterek in [
            ["", "0.65", "0.2", "0.8"],
            ["nem-szam", "0.65", "0.2", "0.8"],
        ] {
            let parameterek = parameterek.map(str::to_owned);
            assert!(matches!(
                alkalmaz(&bemenet, &parameterek),
                Err(Hiba::HibasParameter { effekt, .. }) if effekt == "radsat"
            ));
        }
    }

    #[test]
    fn tartomanyon_kivuli_ertekeket_a_teljes_lanc_vagja() {
        let bemenet = bemeneti_kep(5, 3);
        let elvart = elvart_kep(5, 3, ELVARASOK[2].3);

        assert_eq!(
            crate::alkalmaz("radsat=1,0.25,0.65,2,-1;", &bemenet),
            Ok(elvart)
        );
    }
}
