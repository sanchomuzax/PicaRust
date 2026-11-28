pub const NEV: &str = "desat";
pub const LANC_NEV: &str = "desat";

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let mut szin = [0; 3];
    for (index, csatorna) in szin.iter_mut().enumerate() {
        let nyers = parameterek.get(index);
        let suly = match nyers {
            Some(nyers) => nyers
                .trim()
                .parse::<f64>()
                .map_err(|_| hibas_suly(nyers))?,
            None => 1.0 / 3.0,
        };
        if !suly.is_finite() {
            return Err(hibas_suly(nyers.map_or("", String::as_str)));
        }
        let skala = suly * 255.0;
        if !skala.is_finite() {
            return Err(hibas_suly(nyers.map_or("", String::as_str)));
        }
        *csatorna = skala.round_ties_even().clamp(0.0, 255.0) as u8;
    }

    Ok(super::_effekt_ansel::alkalmaz_szin(kep, szin))
}

fn hibas_suly(nyers: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers.to_owned(),
    }
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    fn mintakep() -> RgbImage {
        egysoros_kep(&[
            [81, 139, 204],
            [10, 20, 30],
            [255, 0, 0],
            [128, 128, 128],
            [1, 254, 127],
        ])
    }

    fn egysoros_kep(pixelek: &[[u8; 3]]) -> RgbImage {
        RgbImage::from_fn(pixelek.len() as u32, 1, |x, _| Rgb(pixelek[x as usize]))
    }

    fn invertelt_mintakep() -> RgbImage {
        egysoros_kep(&[
            [174, 116, 51],
            [245, 235, 225],
            [0, 255, 255],
            [127, 127, 127],
            [254, 1, 128],
        ])
    }

    fn hex_bajtra(karakter: u8) -> u8 {
        match karakter {
            b'0'..=b'9' => karakter - b'0',
            b'a'..=b'f' => karakter - b'a' + 10,
            _ => 0,
        }
    }

    #[test]
    fn alapertelmezett_sulyek_a_picasapy_kimenetet_adjak() {
        let bemenet = mintakep();
        let elvart = egysoros_kep(&[
            [145, 145, 145],
            [21, 21, 21],
            [89, 89, 89],
            [132, 132, 132],
            [131, 131, 131],
        ]);

        assert_eq!(crate::alkalmaz("desat=1;", &bemenet), Ok(elvart));
        assert_eq!(
            crate::alkalmaz("desat=1;", &bemenet),
            crate::alkalmaz("ansel=1;", &bemenet)
        );
    }

    #[test]
    fn harom_suly_a_picasapy_kimenetet_adja() {
        let elvart = egysoros_kep(&[
            [128, 128, 128],
            [18, 18, 18],
            [133, 133, 133],
            [133, 133, 133],
            [106, 106, 106],
        ]);

        assert_eq!(
            crate::alkalmaz("desat=1,0.5,0.3,0.2;", &mintakep()),
            Ok(elvart)
        );
    }

    #[test]
    fn hibas_suly_kihagyja_a_lepest_es_a_lanc_folytatodik() {
        let elvart = egysoros_kep(&[
            [174, 116, 51],
            [245, 235, 225],
            [0, 255, 255],
            [127, 127, 127],
            [254, 1, 128],
        ]);
        let parameterek = ["nope", "0.3", "0.2"].map(str::to_owned);

        assert!(matches!(
            super::alkalmaz(&mintakep(), &parameterek),
            Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == "desat"
        ));
        assert_eq!(
            crate::alkalmaz("desat=1,nope,0.3,0.2;Invert=1;", &mintakep()),
            Ok(elvart)
        );
    }

    #[test]
    fn tartomanyon_kivuli_sulyeket_a_picasapy_szerint_korlatozza() {
        let elvart = egysoros_kep(&[
            [160, 160, 160],
            [23, 23, 23],
            [0, 0, 0],
            [127, 127, 127],
            [210, 210, 210],
        ]);

        assert_eq!(
            crate::alkalmaz("desat=1,-1,2,0.5;", &mintakep()),
            Ok(elvart)
        );
    }

    #[test]
    fn nem_vegessel_szorzodo_sulyek_kihagyjak_a_lepest() {
        let elvart = invertelt_mintakep();
        for lanc in [
            "desat=1,nan,0.3,0.2;Invert=1;",
            "desat=1,inf,0.3,0.2;Invert=1;",
            "desat=1,-inf,0.3,0.2;Invert=1;",
            "desat=1,1e308,0.3,0.2;Invert=1;",
        ] {
            assert_eq!(crate::alkalmaz(lanc, &mintakep()), Ok(elvart.clone()), "{lanc}");
        }
    }

    #[test]
    fn hibas_masodik_es_harmadik_suly_kihagyja_a_lepest() {
        let elvart = invertelt_mintakep();
        for lanc in [
            "desat=1,0.5,nope,0.2;Invert=1;",
            "desat=1,0.5,0.3,nope;Invert=1;",
        ] {
            assert_eq!(crate::alkalmaz(lanc, &mintakep()), Ok(elvart.clone()), "{lanc}");
        }
    }

    #[test]
    fn reszben_hianyzo_sulyek_a_picasapy_alapertekeit_hasznaljak() {
        let bemenet = mintakep();
        assert_eq!(
            crate::alkalmaz("desat=1,0.5;", &bemenet),
            Ok(egysoros_kep(&[
                [137, 137, 137],
                [19, 19, 19],
                [113, 113, 113],
                [132, 132, 132],
                [113, 113, 113],
            ]))
        );
        assert_eq!(
            crate::alkalmaz("desat=1,0.5,0.3;", &bemenet),
            Ok(egysoros_kep(&[
                [137, 137, 137],
                [20, 20, 20],
                [118, 118, 118],
                [133, 133, 133],
                [109, 109, 109],
            ]))
        );
    }

    #[test]
    fn pontos_feles_suly_parosra_kerekul_a_picasapy_kimenete_szerint() {
        let elvart = egysoros_kep(&[
            [172, 172, 172],
            [25, 25, 25],
            [2, 2, 2],
            [129, 129, 129],
            [189, 189, 189],
        ]);

        assert_eq!(
            crate::alkalmaz(
                "desat=1,0.00980392156862745,0.3333333333333333,0.3333333333333333;",
                &mintakep()
            ),
            Ok(elvart)
        );
    }

    #[test]
    fn szazotvenhat_szinu_atmenet_a_picasapy_kimenetet_adja() {
        let bemenet = RgbImage::from_fn(256, 1, |x, _| {
            let voros = u8::try_from(x).unwrap_or_default();
            Rgb([voros, 255 - voros, voros.wrapping_mul(73)])
        });
        let hex = concat!(
            "557ca2c9678eb4db7aa0c7668cb3d9789ec5648ab1d7769dc36288afd5749bc1",
            "6086add37299bf5e84abd17097bd5c83a9cf6e95bb5a81a7cd6c93b9587fa5cb",
            "6a91b7567da3ca688fb5547ba1c8678db452799fc6658bb250779dc46389b04e",
            "759cc26187ae4c739ac05f85ac4a7198be5d84aa486f96bc5b82a8476d94ba59",
            "80a6456b92b8577ea4436990b6557ca241688eb5537aa03f668cb351789e3d64",
            "8ab14f769d3b6288af4d749b396086ad4b7299375e85ab497097355c83a9486e",
            "95335a81a7466c9331587fa5446a912f567da342698f2d547ba140678d2b5279",
            "9f3e658b2950779e3c6389274e759c3a6187264c739a385f86244a7198365d84"
        );
        assert_eq!(hex.len(), 512);
        let pixelek: Vec<u8> = hex
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|par| (hex_bajtra(par[0]) << 4) | hex_bajtra(par[1]))
            .collect();
        assert_eq!(pixelek.len(), 256);
        let elvart = RgbImage::from_fn(256, 1, |x, _| Rgb([pixelek[x as usize]; 3]));

        assert_eq!(
            crate::alkalmaz("desat=1,0.2,0.5,0.8;", &bemenet),
            Ok(elvart)
        );
    }
}
