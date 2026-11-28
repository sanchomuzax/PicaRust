pub const NEV: &str = "gamma";
pub const LANC_NEV: &str = "gamma";

const SZINT_MINIMUM: f64 = -1.0;
const SZINT_MAXIMUM: f64 = 1.0;

/// A PicasaPy 0740144f 8 bites gamma-tábláját alkalmazza, dithering nélkül.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let szint = szint(parameterek)?;
    let gamma = szint.exp() as f32;
    if !gamma.is_finite() || gamma <= 0.0 {
        return Err(hibas_parameter(
            parameterek
                .first()
                .cloned()
                .unwrap_or_else(|| "érvénytelen szint".to_owned()),
        ));
    }

    let inverz_gamma = 1.0_f32 / gamma;
    let tabla = gamma_tabla(inverz_gamma);
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        for csatorna in &mut pixel.0 {
            *csatorna = tabla[usize::from(*csatorna)];
        }
    }
    Ok(eredmeny)
}

fn szint(parameterek: &[String]) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.first() else {
        return Ok(0.0);
    };
    let nyers = nyers.trim();
    if nyers.is_empty() {
        return Ok(0.0);
    }
    let szint = nyers
        .parse::<f64>()
        .map_err(|_| hibas_parameter(nyers.to_owned()))?;
    Ok(szint.clamp(SZINT_MINIMUM, SZINT_MAXIMUM))
}

fn gamma_tabla(inverz_gamma: f32) -> [u8; 256] {
    let mut tabla = [0_u8; 256];
    for (bemenet, kimenet) in tabla.iter_mut().enumerate() {
        let normalizalt = (bemenet as f64 * (1.0_f64 / 255.0)) as f32;
        let hatvanyozott = f64::from(normalizalt).powf(f64::from(inverz_gamma));
        let skala = (hatvanyozott * 255.0) as f32;
        *kimenet = skala.round_ties_even() as u8;
    }
    tabla
}

fn hibas_parameter(ok: String) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok,
    }
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, szint};
    use crate::Hiba;

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn tesztkep() -> image::RgbImage {
        image::RgbImage::from_pixel(1, 1, image::Rgb([32, 128, 224]))
    }

    #[test]
    fn hianyzo_es_ures_parameternel_nulla_a_szint() {
        assert_eq!(szint(&[]), Ok(0.0));
        assert_eq!(szint(&parameterek(&[""])), Ok(0.0));

        let kep = tesztkep();
        assert_eq!(crate::alkalmaz("gamma=1;", &kep), Ok(kep.clone()));
        assert_eq!(crate::alkalmaz("gamma=1,;", &kep), Ok(kep));
    }

    #[test]
    fn nem_szamszeru_parameternel_hibat_ad() {
        assert_eq!(
            szint(&parameterek(&["nem-szam"])),
            Err(Hiba::HibasParameter {
                effekt: "gamma".to_owned(),
                ok: "nem-szam".to_owned(),
            })
        );

        let kep = tesztkep();
        assert_eq!(crate::alkalmaz("gamma=1,nem-szam;", &kep), Ok(kep));
    }

    #[test]
    fn tartomanyon_kivuli_szintet_a_picasa_tartomanyara_vagja() {
        assert_eq!(szint(&parameterek(&["2"])), Ok(1.0));
        assert_eq!(szint(&parameterek(&["-2"])), Ok(-1.0));
    }

    #[test]
    fn felso_tartomanyvegen_a_picasa_gamma_kimenetet_adja() {
        assert_eq!(
            alkalmaz(&tesztkep(), &parameterek(&["2"])),
            Ok(image::RgbImage::from_pixel(1, 1, image::Rgb([119, 198, 243])))
        );
    }

    #[test]
    fn also_tartomanyvegen_a_picasa_gamma_kimenetet_adja() {
        assert_eq!(
            alkalmaz(&tesztkep(), &parameterek(&["-2"])),
            Ok(image::RgbImage::from_pixel(1, 1, image::Rgb([1, 39, 179])))
        );
    }
}
