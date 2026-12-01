pub const NEV: &str = "colorfix";
pub const LANC_NEV: &str = "colorfix";

const I64_FELSO_KIZART_HATAR: f64 = 9_223_372_036_854_775_808.0;

/// A PicasaPy `colorfix` lépését alkalmazza a hőmérséklet, majd a szín mezőivel.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let regi_sorrend = parameterek
        .first()
        .is_some_and(|ertek| regi_sorrendu_szin(ertek));
    let homerseklet = homerseklet(parameterek, regi_sorrend)?;
    let szin_parameterek = if regi_sorrend {
        let mut rendezett = Vec::with_capacity(parameterek.len());
        if let Some(homerseklet) = parameterek.get(1) {
            rendezett.push(homerseklet.clone());
        }
        if let Some(szin) = parameterek.first() {
            rendezett.push(szin.clone());
        }
        rendezett.extend(parameterek.iter().skip(2).cloned());
        rendezett
    } else {
        parameterek.to_vec()
    };
    let szin = super::_effekt_whitept::feherpont_szin(&szin_parameterek);
    let mut eredmeny = if let Some(szin) = szin {
        super::_effekt_whitept::alkalmaz_szin(kep, szin)
    } else {
        kep.clone()
    };

    if homerseklet != 0.0 {
        eredmeny =
            super::_effekt_colortemp::alkalmaz_homerseklet(&eredmeny, homerseklet, 0.0);
    }
    Ok(eredmeny)
}

fn homerseklet(parameterek: &[String], regi_sorrend: bool) -> Result<f64, crate::Hiba> {
    let nyers = if regi_sorrend {
        parameterek
            .get(1)
            .map(String::as_str)
            .unwrap_or("0.000000")
    } else {
        parameterek.first().map(String::as_str).unwrap_or("")
    };
    let nyers = nyers.trim();
    if nyers.is_empty() {
        return Ok(0.0);
    }
    let ertek = nyers
        .parse::<f64>()
        .map_err(|_| hibas_parameter(nyers))?;
    if !ertek.is_finite() {
        return Err(hibas_parameter(nyers));
    }
    let skala = ertek * 256.0;
    if skala >= I64_FELSO_KIZART_HATAR || skala < -I64_FELSO_KIZART_HATAR {
        return Err(hibas_parameter(nyers));
    }
    Ok(ertek)
}

fn regi_sorrendu_szin(ertek: &str) -> bool {
    let ertek = ertek.trim();
    if ertek.parse::<f64>().is_ok() {
        return false;
    }
    matches!(ertek.len(), 6 | 8) && ertek.bytes().all(|bajt| bajt.is_ascii_hexdigit())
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

    fn kep(hex: &str, szelesseg: u32, magassag: u32) -> RgbImage {
        assert_eq!(hex.len() % 6, 0, "A táblabeli képpont hex hossza hibás: {hex}");
        assert!(
            hex.bytes().all(|bajt| bajt.is_ascii_hexdigit()),
            "A táblabeli képpont hex karaktere hibás: {hex}"
        );
        let hex_jegy = |jegy| match jegy {
            b'0'..=b'9' => jegy - b'0',
            b'a'..=b'f' => jegy - b'a' + 10,
            b'A'..=b'F' => jegy - b'A' + 10,
            _ => 0,
        };
        let (pixelek, maradek) = hex.as_bytes().as_chunks::<6>();
        assert!(maradek.is_empty(), "A táblabeli hexben csonka képpont van");
        let pixelek = pixelek
            .iter()
            .map(|pixel| {
                let csatorna = |index| hex_jegy(pixel[index]) * 16 + hex_jegy(pixel[index + 1]);
                Rgb([csatorna(0), csatorna(2), csatorna(4)])
            })
            .collect::<Vec<_>>();
        assert_eq!(pixelek.len(), (szelesseg * magassag) as usize);
        let mut kep = RgbImage::new(szelesseg, magassag);
        for (cel, pixel) in kep.pixels_mut().zip(pixelek) {
            *cel = pixel;
        }
        kep
    }

    fn mezoszam<T: std::str::FromStr + Default>(szoveg: &str, nev: &str) -> T {
        let ertek = szoveg.parse::<T>();
        assert!(ertek.is_ok(), "Hibás táblabeli {nev}: {szoveg}");
        ertek.unwrap_or_default()
    }

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn lanc_parameterek(mezok: &[&str], darab: usize) -> String {
        if darab == 0 {
            String::new()
        } else {
            format!(",{}", mezok[..darab].join(","))
        }
    }

    #[test]
    #[should_panic]
    fn kep_hibas_hex_bemenetet_visszautasit() {
        let _ = kep("gggggg", 1, 1);
    }

    #[test]
    fn picasapy_teljes_lanc_pixeljei_egyeznek_a_merotablaval() {
        let mut esetek = 0;
        for sor in include_str!("../../tests/colorfix_elvaras.csv").lines() {
            if sor.is_empty() || sor.starts_with('#') {
                continue;
            }
            let mezok: Vec<&str> = sor.split(',').collect();
            if mezok[0] != "P" {
                continue;
            }
            assert_eq!(mezok.len(), 10, "Hibás P mérősor: {sor}");
            let darab = mezoszam::<usize>(mezok[2], "P paraméterszám");
            assert!(darab <= 3, "Hibás paraméterszám: {sor}");
            let szelesseg = mezoszam::<u32>(mezok[6], "P szélesség");
            let magassag = mezoszam::<u32>(mezok[7], "P magasság");
            let bemenet = kep(mezok[8], szelesseg, magassag);
            let vart = kep(mezok[9], szelesseg, magassag);
            let parameterek: Vec<String> = mezok[3..3 + darab]
                .iter()
                .map(|ertek| (*ertek).to_owned())
                .collect();
            let lanc = if parameterek.is_empty() {
                "colorfix=1;".to_owned()
            } else {
                format!("colorfix=1,{};", parameterek.join(","))
            };

            assert_eq!(
                crate::alkalmaz(&lanc, &bemenet),
                Ok(vart),
                "PicasaPy colorfix lánc eltérése: {}",
                mezok[1]
            );
            esetek += 1;
        }
        assert!(esetek >= 20, "Kevés PicasaPy colorfix mérősor: {esetek}");
    }

    #[test]
    fn valtozo_aritasu_colorfix_a_picasapy_teljes_lanc_kimenetet_adja() {
        let mut esetek = 0;
        for sor in include_str!("../../tests/colorfix_elvaras.csv").lines() {
            if sor.is_empty() || sor.starts_with('#') {
                continue;
            }
            let mezok: Vec<&str> = sor.split(',').collect();
            if mezok[0] != "C" {
                continue;
            }
            assert_eq!(mezok.len(), 11, "Hibás C mérősor: {sor}");
            let darab = mezoszam::<usize>(mezok[3], "C paraméterszám");
            let szelesseg = mezoszam::<u32>(mezok[7], "C szélesség");
            let magassag = mezoszam::<u32>(mezok[8], "C magasság");
            let bemenet = kep(mezok[9], szelesseg, magassag);
            let vart = kep(mezok[10], szelesseg, magassag);
            let parameterek = [mezok[4], mezok[5], mezok[6]];
            let lanc = format!(
                "{};colorfix=1{};Invert=1;",
                mezok[2],
                lanc_parameterek(&parameterek, darab)
            );

            assert_eq!(
                crate::alkalmaz(&lanc, &bemenet),
                Ok(vart),
                "A változó aritású colorfix PicasaPy kimenete eltér: {}",
                mezok[1]
            );
            esetek += 1;
        }
        assert_eq!(esetek, 3, "A változó aritású lánc mérőesetei hiányosak");
    }

    #[test]
    fn hianyzo_es_ures_parameternel_alapertelmezett_ertekeket_hasznal() {
        let bemenet = RgbImage::from_pixel(1, 1, Rgb([81, 139, 204]));

        assert_eq!(super::alkalmaz(&bemenet, &[]), Ok(bemenet.clone()));
        assert_eq!(
            super::alkalmaz(&bemenet, &parameterek(&["", ""])),
            Ok(bemenet.clone())
        );
        assert_eq!(
            super::alkalmaz(&bemenet, &parameterek(&["", "ffff0000"])),
            Ok(RgbImage::from_pixel(1, 1, Rgb([255, 255, 0])))
        );
    }

    #[test]
    fn nem_szamszeru_homerseklet_hibas_parameter() {
        let bemenet = RgbImage::from_pixel(1, 1, Rgb([81, 139, 204]));

        assert!(matches!(
            super::alkalmaz(&bemenet, &parameterek(&["nem-szam", "ff0000"])),
            Err(crate::Hiba::HibasParameter { ref effekt, .. }) if effekt == "colorfix"
        ));
    }

    #[test]
    fn nem_veges_homerseklet_hibas_parameter() {
        let bemenet = RgbImage::from_pixel(1, 1, Rgb([81, 139, 204]));

        for ertek in ["nan", "inf", "-inf", "1e309"] {
            assert!(matches!(
                super::alkalmaz(&bemenet, &parameterek(&[ertek, "ff0000"])),
                Err(crate::Hiba::HibasParameter { ref effekt, .. }) if effekt == "colorfix"
            ));
        }
    }
}
