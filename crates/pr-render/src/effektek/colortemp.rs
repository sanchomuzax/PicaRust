pub const NEV: &str = "colortemp";
pub const LANC_NEV: &str = "colortemp";

const HIDEG_MELEG_MINIMUM: f64 = -0.5;
const HIDEG_MELEG_MAXIMUM: f64 = 0.5;
const FEHERVALTAS_MAXIMUM: f64 = 1.0;

/// A PicasaPy natív színhőmérséklet-lépését alkalmazza 8 bites RGB-képen.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let hideg_meleg = csuszka(parameterek, 0, HIDEG_MELEG_MINIMUM, HIDEG_MELEG_MAXIMUM)?;
    let fehervaltas = csuszka(parameterek, 1, 0.0, FEHERVALTAS_MAXIMUM)?;
    Ok(alkalmaz_homerseklet(kep, hideg_meleg, fehervaltas))
}

pub(super) fn alkalmaz_homerseklet(
    kep: &image::RgbImage,
    hideg_meleg: f64,
    fehervaltas: f64,
) -> image::RgbImage {
    let meleg = (hideg_meleg * 256.0) as i64;
    let fehereltolas = (fehervaltas * 128.0) as i32;
    if meleg == 0 && fehereltolas == 0 {
        return kep.clone();
    }

    let lefele = std::array::from_fn::<_, 256, _>(|szint| {
        (szint as i32 * (256 - fehereltolas)) >> 8
    });
    let felfele = std::array::from_fn::<_, 256, _>(|szint| {
        let tartomany = 256 - fehereltolas;
        ((szint as i32 * (65_536 / tartomany)) >> 8).clamp(0, 255) as u8
    });
    let meleg_zold = if meleg >= 1 { meleg } else { 0 };
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        for csatorna in 0..3 {
            let lefele_vett = lefele[usize::from(pixel[csatorna])];
            let parabola = i64::from(lefele_vett) * i64::from(256 - lefele_vett);
            // A PicasaPy NumPy int64 szorzása túlcsorduláskor körbefordul.
            let valtozas = match csatorna {
                0 => parabola.wrapping_mul(meleg) >> 15,
                1 => parabola.wrapping_mul(meleg_zold) >> 17,
                _ => -((parabola.wrapping_mul(meleg)) >> 15),
            };
            let eltolva = (i64::from(lefele_vett) + valtozas).clamp(0, 255) as usize;
            pixel[csatorna] = felfele[eltolva];
        }
    }
    eredmeny
}

fn csuszka(
    parameterek: &[String],
    index: usize,
    minimum: f64,
    maximum: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(0.0);
    };
    let nyers = nyers.trim();
    if nyers.is_empty() {
        return Ok(0.0);
    }
    let ertek = nyers
        .parse::<f64>()
        .map_err(|_| hibas_parameter(nyers))?;
    if ertek.is_nan() {
        return Err(hibas_parameter(nyers));
    }
    Ok(ertek.clamp(minimum, maximum))
}

fn hibas_parameter(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.to_owned(),
    }
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    fn kep(pixelek: &[[u8; 3]]) -> RgbImage {
        RgbImage::from_fn(pixelek.len() as u32, 1, |x, _| Rgb(pixelek[x as usize]))
    }

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn bemenet() -> RgbImage {
        kep(&[
            [0, 0, 0],
            [81, 139, 204],
            [128, 128, 128],
            [255, 255, 255],
            [10, 20, 30],
        ])
    }

    #[test]
    fn hianyzo_es_ures_parameternel_alapertelmez_es_a_masodik_csuszkat_is_olvassa() {
        let bemenet = bemenet();

        assert_eq!(super::alkalmaz(&bemenet, &[]), Ok(bemenet.clone()));
        assert_eq!(
            super::alkalmaz(&bemenet, &parameterek(&["", ""])),
            Ok(bemenet.clone())
        );
        assert_eq!(
            super::alkalmaz(&bemenet, &parameterek(&["0.25", ""])),
            Ok(kep(&[
                [0, 0, 0],
                [108, 146, 184],
                [160, 136, 96],
                [255, 255, 255],
                [14, 22, 17],
            ]))
        );
    }

    #[test]
    fn ures_elso_parameternel_a_masodik_csuszka_alapertelmezett_elso_csuszkat_hasznal() {
        assert_eq!(
            super::alkalmaz(&bemenet(), &parameterek(&["", "0.5"])),
            Ok(kep(&[
                [0, 0, 0],
                [79, 138, 203],
                [127, 127, 127],
                [254, 254, 254],
                [9, 19, 29],
            ]))
        );
    }

    #[test]
    fn nem_szamszeru_parameternel_hibat_ad_a_lanc_kihagyasahoz() {
        let bemenet = bemenet();
        assert!(super::alkalmaz(&bemenet, &parameterek(&["nem-szam", "0.5"])).is_err());
        assert_eq!(
            crate::alkalmaz("colortemp=1,nem-szam,0.5;", &bemenet),
            Ok(bemenet)
        );
    }

    #[test]
    fn tartomanyon_kivuli_parametert_a_picasapy_lanc_tartomanyara_vagja() {
        assert_eq!(
            super::alkalmaz(&bemenet(), &parameterek(&["1.0", "-1.0"])),
            Ok(kep(&[
                [0, 0, 0],
                [136, 154, 163],
                [192, 144, 64],
                [255, 255, 255],
                [19, 24, 4],
            ]))
        );
    }
}
