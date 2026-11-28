pub const NEV: &str = "sat";
pub const LANC_NEV: &str = "sat";

const LUT_MERET: usize = 2048;
const LUT_SZORZO: f64 = 256.0;
const LUT_TARTOMANY: f64 = 8.0;
const K_SZAMLALO: u32 = 65_535;
const NORMALIZALAS_SZAMLALO: u32 = 65_280;
const KITEVOK: [f64; 3] = [0.3, 0.7, 0.9];

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let erosseg = erosseg(parameterek)?;
    if erosseg.is_nan() {
        return Err(hibas_parameter(parameterek[0].clone()));
    }
    let erosseg = erosseg.clamp(-1.0, 1.0);
    if erosseg == 0.0 {
        return Ok(kep.clone());
    }

    if erosseg < 0.0 {
        Ok(negativ_ag(kep, erosseg))
    } else {
        Ok(pozitiv_ag(kep, erosseg))
    }
}

fn erosseg(parameterek: &[String]) -> Result<f64, crate::Hiba> {
    let ertekek = parameterek
        .iter()
        .map(|param| {
            param
                .trim()
                .parse::<f64>()
                .map_err(|_| hibas_parameter(param.clone()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    ertekek
        .first()
        .copied()
        .ok_or_else(|| hibas_parameter("hiányzó erősség-paraméter".to_owned()))
}

fn hibas_parameter(ok: String) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok,
    }
}

fn negativ_ag(kep: &image::RgbImage, erosseg: f64) -> image::RgbImage {
    let erosseg = f64::from(erosseg as f32);
    let keveresi_szorzo = (256.0 * (1.0 + erosseg)).trunc() as i32;
    let mut eredmeny = kep.clone();

    for pixel in eredmeny.pixels_mut() {
        let [voros, zold, kek] = pixel.0;
        let voros = i32::from(voros);
        let zold = i32::from(zold);
        let kek = i32::from(kek);
        let luma = (2 * voros + 5 * zold + kek + 4) >> 3;
        for (csatorna, eredmeny_csatorna) in [voros, zold, kek].into_iter().zip(&mut pixel.0) {
            *eredmeny_csatorna = (luma + (((csatorna - luma) * keveresi_szorzo) >> 8)) as u8;
        }
    }
    eredmeny
}

fn pozitiv_ag(kep: &image::RgbImage, erosseg: f64) -> image::RgbImage {
    let lutek = pozitiv_lutek(erosseg * 3.0);
    let mut eredmeny = kep.clone();

    for pixel in eredmeny.pixels_mut() {
        let [voros, zold, kek] = pixel.0;
        let luma = (2 * u32::from(voros) + 5 * u32::from(zold) + u32::from(kek)) >> 3;
        if luma == 0 {
            continue;
        }

        let modositott = [
            lut_ertek(&lutek[0], luma, voros),
            lut_ertek(&lutek[1], luma, zold),
            lut_ertek(&lutek[2], luma, kek),
        ];
        let maximum = modositott[0].max(modositott[1]).max(modositott[2]);
        let skala = if maximum > 255 {
            NORMALIZALAS_SZAMLALO / maximum
        } else {
            256
        };
        for (ertek, eredmeny_csatorna) in modositott.into_iter().zip(&mut pixel.0) {
            *eredmeny_csatorna = ((skala * ertek) >> 8) as u8;
        }
    }
    eredmeny
}

fn pozitiv_lutek(erosseg: f64) -> [[u32; LUT_MERET]; 3] {
    let mut lutek = [[0; LUT_MERET]; 3];
    for (csatorna, lut) in lutek.iter_mut().enumerate() {
        let kitevo = 1.0 + KITEVOK[csatorna] * erosseg;
        for (index, ertek) in lut.iter_mut().enumerate() {
            let x = index as f64 * LUT_TARTOMANY / LUT_MERET as f64;
            *ertek = kerekites_bankparosra(x.powf(kitevo) * LUT_SZORZO);
        }
    }
    lutek
}

fn kerekites_bankparosra(ertek: f64) -> u32 {
    let also = ertek.floor();
    let tort = ertek - also;
    let kerekitett = if tort < 0.5 {
        also
    } else if tort > 0.5 || (also as u64) % 2 == 1 {
        also + 1.0
    } else {
        also
    };
    kerekitett as u32
}

fn lut_ertek(lut: &[u32; LUT_MERET], luma: u32, csatorna: u8) -> u32 {
    let oszto = K_SZAMLALO / luma.max(1);
    let index = ((oszto * u32::from(csatorna)) >> 8).min((LUT_MERET - 1) as u32) as usize;
    (lut[index] * luma) >> 8
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use crate::Hiba;

    fn tesztkep() -> image::RgbImage {
        image::RgbImage::from_pixel(1, 1, image::Rgb([81, 139, 204]))
    }

    fn erosseg(ertek: &str) -> Vec<String> {
        vec![ertek.to_owned()]
    }

    #[test]
    fn pozitiv_telitetseg_a_picasapy_kimenetet_adja() {
        assert_eq!(
            alkalmaz(&tesztkep(), &erosseg("0.1618")),
            Ok(image::RgbImage::from_pixel(
                1,
                1,
                image::Rgb([74, 141, 245])
            ))
        );
    }

    #[test]
    fn negativ_telitetseg_a_picasapy_kimenetet_adja() {
        assert_eq!(
            alkalmaz(&tesztkep(), &erosseg("-0.4191")),
            Ok(image::RgbImage::from_pixel(
                1,
                1,
                image::Rgb([102, 136, 174])
            ))
        );
    }

    #[test]
    fn hianyzo_erosseg_hibat_ad() {
        assert!(matches!(
            alkalmaz(&tesztkep(), &[]),
            Err(Hiba::HibasParameter { effekt, .. }) if effekt == "sat"
        ));
    }

    #[test]
    fn ures_erosseg_hibat_ad() {
        assert!(matches!(
            alkalmaz(&tesztkep(), &erosseg("")),
            Err(Hiba::HibasParameter { effekt, .. }) if effekt == "sat"
        ));
    }

    #[test]
    fn nem_szamszeru_erosseg_hibat_ad() {
        assert!(matches!(
            alkalmaz(&tesztkep(), &erosseg("nem-szam")),
            Err(Hiba::HibasParameter { effekt, .. }) if effekt == "sat"
        ));
    }

    #[test]
    fn tartomanyon_kivuli_ertekeket_a_picasapy_szerint_vagja() {
        assert_eq!(
            alkalmaz(&tesztkep(), &erosseg("2.0")),
            Ok(image::RgbImage::from_pixel(
                1,
                1,
                image::Rgb([19, 59, 253])
            ))
        );
        assert_eq!(
            alkalmaz(&tesztkep(), &erosseg("-2.0")),
            Ok(image::RgbImage::from_pixel(
                1,
                1,
                image::Rgb([133, 133, 133])
            ))
        );
    }
}
