/// A PicasaPy `contrast` effekt.
pub const NEV: &str = "contrast";
pub const LANC_NEV: &str = "contrast";

const LUT_TELJES: i64 = 0xFF00;
const LUT_KOZEP: f64 = 32_768.0;
const DIHTER_MAG: u32 = 0x2D82_28BE;
const MT_ALLAP_MERET: usize = 624;
const KONTRASZT_MINIMUM: f64 = -0.5;
const KONTRASZT_MAXIMUM: f64 = 0.5;

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let kontraszt = kontraszt(parameterek)?.clamp(KONTRASZT_MINIMUM, KONTRASZT_MAXIMUM);
    Ok(alkalmaz_kontraszttal(kep, kontraszt, 0.0))
}

fn kontraszt(parameterek: &[String]) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.first() else {
        return Ok(0.0);
    };
    let nyers = nyers.trim();
    if nyers.is_empty() {
        return Ok(0.0);
    }
    nyers
        .parse::<f64>()
        .map_err(|_| hibas_parameter(nyers.to_owned()))
}

fn hibas_parameter(ok: String) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok,
    }
}

pub(super) fn kontraszt_lut_fenyero(kontraszt: f64, fenyeros: f64) -> [i64; 257] {
    let szorzo = (2.0 * kontraszt).exp();
    let mut lut = [0; 257];
    for (index, ertek) in lut.iter_mut().take(256).enumerate() {
        let gorbe = (index as f64 / 255.0) * LUT_TELJES as f64 + fenyeros * 25_600.0;
        let nyers = szorzo * (gorbe - LUT_KOZEP) + LUT_KOZEP;
        *ertek = kerekites_bankparosra(nyers).clamp(0.0, LUT_TELJES as f64) as i64;
    }
    lut[256] = lut[255];
    lut
}

pub(super) fn alkalmaz_kontraszttal(
    kep: &image::RgbImage,
    kontraszt: f64,
    fenyeros: f64,
) -> image::RgbImage {
    if kontraszt.is_nan() || fenyeros.is_nan() {
        // A PicasaPy NumPy kimenete NaN csúszkánál fekete kép.
        return image::RgbImage::from_pixel(
            kep.width(),
            kep.height(),
            image::Rgb([0, 0, 0]),
        );
    }
    let lut = kontraszt_lut_fenyero(kontraszt, fenyeros);
    alkalmaz_lutot(kep, &lut)
}

fn azonossag_lut(lut: &[i64; 257]) -> bool {
    lut.iter()
        .take(256)
        .enumerate()
        .all(|(index, ertek)| *ertek == index as i64 * 256)
}

fn kerekites_bankparosra(ertek: f64) -> f64 {
    let also = ertek.floor();
    let tort = ertek - also;
    if tort < 0.5 {
        also
    } else if tort > 0.5 || (also as i64) % 2 != 0 {
        also + 1.0
    } else {
        also
    }
}

pub(super) fn alkalmaz_lutot(kep: &image::RgbImage, lut: &[i64; 257]) -> image::RgbImage {
    if azonossag_lut(lut) {
        return kep.clone();
    }

    let mut eredmeny = kep.clone();
    let mut veletlen = Mt19937::uj(DIHTER_MAG);

    for (forras, cel) in kep.pixels().zip(eredmeny.pixels_mut()) {
        let minta = i64::from(veletlen.kovetkezo() & 0xFF);
        for (bemenet, kimenet) in forras.0.into_iter().zip(&mut cel.0) {
            let index = usize::from(bemenet);
            let alja = lut[index];
            let delta = lut[index + 1] - alja;
            let szorzat = (delta as u32).wrapping_mul(minta as u32) >> 8;
            let ertek = alja + i64::from(szorzat) - (delta >> 1);
            *kimenet = (ertek >> 8).clamp(0, 255) as u8;
        }
    }
    eredmeny
}

struct Mt19937 {
    allapot: [u32; MT_ALLAP_MERET],
    index: usize,
}

impl Mt19937 {
    fn uj(mag: u32) -> Self {
        let mut allapot = [0; MT_ALLAP_MERET];
        allapot[0] = mag;
        for index in 1..MT_ALLAP_MERET {
            let elozo = allapot[index - 1];
            allapot[index] = 1_812_433_253_u32
                .wrapping_mul(elozo ^ (elozo >> 30))
                .wrapping_add(index as u32);
        }
        Self {
            allapot,
            index: MT_ALLAP_MERET,
        }
    }

    fn kovetkezo(&mut self) -> u32 {
        if self.index == MT_ALLAP_MERET {
            self.csavar();
        }

        let mut ertek = self.allapot[self.index];
        self.index += 1;
        ertek ^= ertek >> 11;
        ertek ^= (ertek << 7) & 0x9D2C_5680;
        ertek ^= (ertek << 15) & 0xEFC6_0000;
        ertek ^= ertek >> 18;
        ertek
    }

    fn csavar(&mut self) {
        for index in 0..MT_ALLAP_MERET {
            let kovetkezo = (index + 1) % MT_ALLAP_MERET;
            let masik = (index + 397) % MT_ALLAP_MERET;
            let osszefuzott = (self.allapot[index] & 0x8000_0000)
                | (self.allapot[kovetkezo] & 0x7FFF_FFFF);
            self.allapot[index] = self.allapot[masik]
                ^ (osszefuzott >> 1)
                ^ if osszefuzott & 1 == 1 {
                    0x9908_B0DF
                } else {
                    0
                };
        }
        self.index = 0;
    }
}

#[cfg(test)]
mod tesztek {
    use crate::Hiba;
    use image::{Rgb, RgbImage};

    const BEMENET_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const ELVART_ALAP_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/contrast/alap__alakzatok.png");
    const ELVART_ALAP_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/contrast/alap__borton.png");
    const ELVART_NEM_ALAP_ALAKZATOK: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/contrast/nem_alap__alakzatok.png");
    const BEMENET_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const ELVART_NEM_ALAP_BORTON: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/contrast/nem_alap__borton.png");
    const BEMENET_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png");
    const ELVART_NEM_ALAP_SZINATMENET: &[u8] =
        include_bytes!("../../../../elvarasok/effekt/contrast/nem_alap__szinatmenet.png");

    fn kep(adat: &[u8]) -> Result<RgbImage, image::ImageError> {
        Ok(image::load_from_memory(adat)?.to_rgb8())
    }

    fn eltero_pixelek(eredmeny: &RgbImage, elvart: &RgbImage) -> usize {
        eredmeny
            .pixels()
            .zip(elvart.pixels())
            .filter(|(kapott, vart)| kapott != vart)
            .count()
    }

    fn ellenoriz_rogzitett_elvarast(
        bemenet: &[u8],
        elvart: &[u8],
        parameterek: &[String],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let eredmeny = super::alkalmaz(&kep(bemenet)?, parameterek)?;
        let elvart = kep(elvart)?;

        assert_eq!(eltero_pixelek(&eredmeny, &elvart), 0);
        Ok(())
    }

    fn mintakep() -> RgbImage {
        RgbImage::from_fn(5, 1, |x, _| {
            Rgb(
                [
                    [81, 139, 204],
                    [10, 20, 30],
                    [128, 128, 128],
                    [250, 5, 120],
                    [255, 0, 1],
                ][x as usize],
            )
        })
    }

    fn parameter(ertek: &str) -> Vec<String> {
        vec![ertek.to_owned()]
    }

    #[test]
    fn az_effekt_nevei_a_picasapy_lancnevet_hasznaljak() {
        assert_eq!(super::NEV, "contrast");
        assert_eq!(super::LANC_NEV, "contrast");
    }

    #[test]
    fn mind_az_ot_rogzitett_picasapy_elvaras_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        ellenoriz_rogzitett_elvarast(BEMENET_ALAKZATOK, ELVART_ALAP_ALAKZATOK, &[])?;
        ellenoriz_rogzitett_elvarast(BEMENET_BORTON, ELVART_ALAP_BORTON, &[])?;
        ellenoriz_rogzitett_elvarast(
            BEMENET_ALAKZATOK,
            ELVART_NEM_ALAP_ALAKZATOK,
            &parameter("-0.2"),
        )?;
        ellenoriz_rogzitett_elvarast(
            BEMENET_BORTON,
            ELVART_NEM_ALAP_BORTON,
            &parameter("-0.2"),
        )?;
        ellenoriz_rogzitett_elvarast(
            BEMENET_SZINATMENET,
            ELVART_NEM_ALAP_SZINATMENET,
            &parameter("-0.2"),
        )
    }

    #[test]
    fn hianyzo_es_ures_parameternel_a_picasapy_alaperteket_hasznalja() {
        let kep = mintakep();
        let ures = parameter("");

        assert_eq!(super::alkalmaz(&kep, &[]), Ok(kep.clone()));
        assert_eq!(super::alkalmaz(&kep, &ures), Ok(kep));
    }

    #[test]
    fn nem_szamszeru_parameternel_hibat_ad_a_lanc_az_effekt_kihagyasahoz() {
        assert!(matches!(
            super::alkalmaz(&mintakep(), &parameter("hibas")),
            Err(Hiba::HibasParameter { effekt, .. }) if effekt == "contrast"
        ));
    }

    #[test]
    fn nan_parameternel_a_picasapy_fekete_kepet_ad() {
        assert_eq!(
            super::alkalmaz(&mintakep(), &parameter("nan")),
            Ok(RgbImage::from_pixel(5, 1, Rgb([0, 0, 0])))
        );
    }

    #[test]
    fn pozitiv_kontraszt_es_lut_azonossag_picasapy_szerint() {
        let kep = mintakep();
        let vart = RgbImage::from_fn(5, 1, |x, _| {
            Rgb(
                [
                    [41, 147, 255],
                    [0, 0, 0],
                    [127, 127, 127],
                    [255, 0, 114],
                    [255, 0, 0],
                ][x as usize],
            )
        });

        assert_eq!(super::alkalmaz(&kep, &parameter("0.3")), Ok(vart));

        let hatar = super::alkalmaz(&kep, &parameter("0.5"));
        assert_eq!(hatar, super::alkalmaz(&kep, &parameter("0.6")));

        let kapott = ["1e-6", "-1e-9"]
            .map(|ertek| super::alkalmaz(&kep, &parameter(ertek)));
        let vart = [Ok(kep.clone()), Ok(kep)];
        assert_eq!(kapott, vart);
    }

    #[test]
    fn triple_kozos_lut_azonossag_es_kontraszt_picasapy_meres() {
        let rampa = RgbImage::from_fn(256, 1, |x, _| {
            let szint = x as u8;
            Rgb([szint, szint, szint])
        });
        let mut lut = [0_i64; 257];
        for (index, cel) in lut.iter_mut().take(256).enumerate() {
            *cel = index as i64 * 256;
        }
        lut[256] = lut[255];

        assert_eq!(
            crate::alkalmaz("contrast=0.000005;", &rampa),
            Ok(rampa.clone()),
            "a PicasaPy teljes lánca ezen a majdnem semleges kontraszton azonosságot ad"
        );
        assert_eq!(
            super::alkalmaz_lutot(&rampa, &lut),
            rampa,
            "az azonossági LUT-ot a közös segéd sem ditherezheti"
        );
    }

    #[test]
    fn pozitiv_tartomanyon_kivuli_erteket_a_picasapy_szerint_vagja() {
        let vart = RgbImage::from_fn(5, 1, |x, _| {
            Rgb(
                [
                    [0, 156, 255],
                    [0, 0, 0],
                    [127, 127, 127],
                    [255, 0, 107],
                    [255, 0, 0],
                ][x as usize],
            )
        });

        assert_eq!(
            super::alkalmaz(&mintakep(), &parameter("1.2")),
            Ok(vart)
        );
    }

    #[test]
    fn negativ_tartomanyon_kivuli_erteket_a_picasapy_szerint_vagja() {
        let vart = RgbImage::from_fn(5, 1, |x, _| {
            Rgb(
                [
                    [110, 131, 155],
                    [84, 88, 91],
                    [127, 127, 127],
                    [173, 82, 125],
                    [174, 80, 81],
                ][x as usize],
            )
        });

        assert_eq!(
            super::alkalmaz(&mintakep(), &parameter("-1.2")),
            Ok(vart)
        );
    }
    // Elvárt érték forrása: a PicasaPy test_nativ_dither_3092.py próbája és
    // PicasaPy futtatás: PYTHONPATH=src .venv/bin/python, benne
    // apply_native_lut16 és native_contrast_lut hívás a szürke képen.
    #[test]
    fn dither_magja_szurke_zaja_es_savosodasa_a_picasapy_eseteivel_egyezik() {
        assert_eq!(super::DIHTER_MAG, 0x2D82_28BE);
        let kep = RgbImage::from_fn(256, 64, |x, _| {
            let szint = x as u8;
            Rgb([szint, szint, szint])
        });
        let elso = super::alkalmaz(&kep, &parameter("0.35"));
        let masodik = super::alkalmaz(&kep, &parameter("0.35"));
        assert_eq!(elso, masodik, "a dither kétszer futtatva ugyanaz");
        let Ok(eredmeny) = elso else {
            assert!(elso.is_ok(), "a kontraszt próba hibázott");
            return;
        };
        assert!(
            eredmeny.pixels().all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2]),
            "a három csatorna eltolása azonos, a zaj szürke"
        );
        let mut szintek = [false; 256];
        let mut osszeg = 0_u64;
        for pixel in eredmeny.pixels() {
            szintek[usize::from(pixel[0])] = true;
            osszeg += u64::from(pixel[0]);
        }
        assert_eq!(szintek.iter().filter(|van| **van).count(), 256);
        let atlag = osszeg as f64 / f64::from(eredmeny.width() * eredmeny.height());
        assert!((atlag - 127.003_906).abs() < 1.0, "középérték: {atlag}");
        let hash = eredmeny.as_raw().iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, bajt| {
            (hash ^ u64::from(*bajt)).wrapping_mul(0x100_0000_01b3)
        });
        assert_eq!(hash, 0x3c03_ce6e_a9a7_2a90);
    }

    #[test]
    fn dither_lapos_tablanal_es_szelso_szinteken_nem_ad_zajt() {
        let kep = RgbImage::from_fn(256, 32, |x, _| {
            let szint = x as u8;
            Rgb([szint, szint, szint])
        });
        let lapos = [0x8000_i64; 257];
        let eredmeny = super::alkalmaz_lutot(&kep, &lapos);
        assert!(eredmeny.pixels().all(|pixel| pixel.0 == [128, 128, 128]));
        let mut meredek = [0_i64; 257];
        for (index, ertek) in meredek.iter_mut().enumerate() {
            *ertek = (index as i64 * 512).min(65_280);
        }
        let magas = RgbImage::from_fn(256, 64, |x, _| {
            let szint = x as u8;
            Rgb([szint, szint, szint])
        });
        let eredmeny = super::alkalmaz_lutot(&magas, &meredek);
        let hash = eredmeny.as_raw().iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, bajt| {
            (hash ^ u64::from(*bajt)).wrapping_mul(0x100_0000_01b3)
        });
        assert_eq!(hash, 0x21b4_b6ac_68b6_32ac);
        for szint in [0_u8, 255] {
            let kep = RgbImage::from_pixel(8, 8, Rgb([szint, szint, szint]));
            let eredmeny = super::alkalmaz(&kep, &parameter("0"));
            assert_eq!(eredmeny, Ok(kep), "szélső szint: {szint}");
        }
    }
}
