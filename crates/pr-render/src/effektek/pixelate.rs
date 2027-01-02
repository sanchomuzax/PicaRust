pub const NEV: &str = "pixelate";
pub const LANC_NEV: &str = "Pixelate";

const SULYEGYSEG: i32 = 16_383;
const KEREKITO: i32 = 255;
const OSSZEG_FELSO: i32 = 0x3f_ffff;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Beallitas {
    meret: f64,
    keveresi_mod: u8,
    halvanyitas: f64,
}

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    if kep.width() == 0 || kep.height() == 0 {
        return Ok(kep.clone());
    }

    let beallitas = beallitas(parameterek)?;
    let meret = kep.dimensions();
    let kicsi_meret = kicsi_meret(meret, beallitas.meret);
    let kicsi = atmeretez_dobozzal(kep, kicsi_meret);
    let kockas = atmeretez_legkozelebbi_szomszeddal(&kicsi, meret);
    Ok(kever(kep, &kockas, beallitas))
}

fn beallitas(parameterek: &[String]) -> Result<Beallitas, crate::Hiba> {
    let meret = szam_parameter(parameterek, 0, 20.0)?.max(2.0);
    let mod_float = szam_parameter(parameterek, 1, 9.0)?.trunc();
    if !(0.0..=9.0).contains(&mod_float) {
        return Err(hibas_parameter(parameterek.get(1)));
    }
    let halvanyitas = szam_parameter(parameterek, 2, 0.0)?;
    Ok(Beallitas {
        meret,
        keveresi_mod: mod_float as u8,
        halvanyitas,
    })
}

fn szam_parameter(
    parameterek: &[String],
    index: usize,
    alap: f64,
) -> Result<f64, crate::Hiba> {
    let Some(nyers) = parameterek.get(index) else {
        return Ok(alap);
    };
    let ertek = nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| hibas_parameter(Some(nyers)))?;
    Ok(if ertek.is_finite() { ertek } else { alap })
}

fn hibas_parameter(nyers: Option<&String>) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: nyers.cloned().unwrap_or_else(|| "érvénytelen keverési mód".to_owned()),
    }
}

pub(super) fn kicsi_meret(meret: (u32, u32), faktor: f64) -> (u32, u32) {
    (
        ((f64::from(meret.0) / faktor + 0.5).trunc() as u32).max(1),
        ((f64::from(meret.1) / faktor + 0.5).trunc() as u32).max(1),
    )
}

// A simított átméretezés a PicasaPy szerint: a módot a vízszintes lépték
// dönti el, kicsinyítésnél és azonos szélességnél doboz, nagyításnál
// Mitchell-mag mindkét tengelyen.
pub(super) fn atmeretez_dobozzal(kep: &image::RgbImage, cel: (u32, u32)) -> image::RgbImage {
    let doboz = cel.0 <= kep.width();
    let koztes = if cel.0 == kep.width() {
        kep.clone()
    } else {
        let sulyok = tengely_sulyok(kep.width(), cel.0, doboz);
        image::RgbImage::from_fn(cel.0, kep.height(), |x, y| {
            let pixel = sulyozott_pixel(kep, &sulyok[x as usize], y, true, true);
            image::Rgb(pixel)
        })
    };
    if doboz && cel.1 == kep.height() {
        return koztes;
    }

    let sulyok = tengely_sulyok(kep.height(), cel.1, doboz);
    image::RgbImage::from_fn(cel.0, cel.1, |x, y| {
        let kerekit = x < (cel.0 & !3);
        let pixel = sulyozott_pixel(&koztes, &sulyok[y as usize], x, false, kerekit);
        image::Rgb(pixel)
    })
}

fn tengely_sulyok(bemenet: u32, kimenet: u32, doboz: bool) -> Vec<Vec<(u32, i32)>> {
    (0..kimenet)
        .map(|cel| {
            if doboz {
                tengely_sulyok_egyhez(bemenet, kimenet, cel)
            } else {
                mitchell_sulyok_egyhez(bemenet, kimenet, cel)
            }
        })
        .collect()
}

// Mitchell-mag B és C értéke 0,4, a súly csonkolt, a maradék a középpont
// csapja kapja, az érvényes csapok tartományába szorítva.
fn mitchell_sulyok_egyhez(bemenet: u32, kimenet: u32, cel: u32) -> Vec<(u32, i32)> {
    let skala = bemenet as f32 / kimenet as f32;
    let nyujtas = f64::from(skala).max(1.0);
    let sugar = 2.0 * nyujtas;
    let kozep = f64::from((cel as f32 + 0.5_f32) * skala);
    let elso = (kozep - sugar - 0.5).floor() as i64;
    let ablak = (2.0 * sugar).ceil() as i64 + 2;
    let nyers: Vec<(i64, f64)> = (0..ablak)
        .filter_map(|pozicio| {
            let index = elso + pozicio;
            let tav = index as f64 + 0.5 - kozep;
            (tav.abs() < sugar && index >= 0 && index < i64::from(bemenet))
                .then_some((index, mitchell_mag(tav / nyujtas)))
        })
        .collect();
    if nyers.is_empty() {
        let index = (kozep.trunc() as i64).clamp(0, i64::from(bemenet - 1)) as u32;
        return vec![(index, SULYEGYSEG)];
    }
    let osszeg: f64 = nyers.iter().map(|(_, suly)| suly).sum();
    let mut sulyok: Vec<(u32, i32)> = nyers
        .iter()
        .map(|(index, suly)| {
            (
                *index as u32,
                (suly * f64::from(SULYEGYSEG) / osszeg).trunc() as i32,
            )
        })
        .collect();
    let maradek = SULYEGYSEG - sulyok.iter().map(|(_, suly)| suly).sum::<i32>();
    let cel_index =
        (kozep.trunc() as i64).clamp(i64::from(sulyok[0].0), i64::from(sulyok[sulyok.len() - 1].0))
            as u32;
    if let Some((_, suly)) = sulyok.iter_mut().find(|(index, _)| *index == cel_index) {
        *suly += maradek;
    }
    sulyok
}

fn mitchell_mag(x: f64) -> f64 {
    let tav = x.abs();
    let (b, c) = (0.4_f64, 0.4_f64);
    if tav < 1.0 {
        ((12.0 - 9.0 * b - 6.0 * c) * tav.powi(3)
            + (-18.0 + 12.0 * b + 6.0 * c) * tav.powi(2)
            + (6.0 - 2.0 * b))
            / 6.0
    } else if tav < 2.0 {
        ((-b - 6.0 * c) * tav.powi(3)
            + (6.0 * b + 30.0 * c) * tav.powi(2)
            + (-12.0 * b - 48.0 * c) * tav
            + (8.0 * b + 24.0 * c))
            / 6.0
    } else {
        0.0
    }
}

fn tengely_sulyok_egyhez(bemenet: u32, kimenet: u32, cel: u32) -> Vec<(u32, i32)> {
    let cel_forras = kimenet as f32 / bemenet as f32;
    let skala = 1.0_f32 / cel_forras;
    let sugar = f64::from(0.5_f32 / cel_forras);
    let kozep = (cel as f32 + 0.5_f32) * skala;
    let elso = (f64::from(kozep) - sugar - 0.5).floor() as i64;
    let ablak = (2.0 * sugar).ceil() as usize + 2;

    let ervenyesek: Vec<u32> = (0..ablak)
        .filter_map(|pozicio| {
            let index = elso + pozicio as i64;
            let tap_kozep = index as f32 + 0.5_f32;
            let tav = (tap_kozep - kozep) * cel_forras;
            (tav.abs() < 0.5_f32 && index >= 0 && index < i64::from(bemenet))
                .then_some(index as u32)
        })
        .collect();

    if ervenyesek.is_empty() {
        let index = (kozep.trunc() as i64).clamp(0, i64::from(bemenet - 1)) as u32;
        return vec![(index, SULYEGYSEG)];
    }

    let alapsuly = SULYEGYSEG / ervenyesek.len() as i32;
    let maradek = SULYEGYSEG - alapsuly * ervenyesek.len() as i32;
    let kozepsuly_index = (kozep.trunc() as i64).clamp(
        i64::from(ervenyesek[0]),
        i64::from(*ervenyesek.last().unwrap_or(&ervenyesek[0])),
    ) as u32;
    ervenyesek
        .into_iter()
        .map(|index| {
            let suly = alapsuly + if index == kozepsuly_index { maradek } else { 0 };
            (index, suly)
        })
        .collect()
}

fn sulyozott_pixel(
    kep: &image::RgbImage,
    sulyok: &[(u32, i32)],
    fix_index: u32,
    vizszintes: bool,
    kerekit: bool,
) -> [u8; 3] {
    let mut osszeg = [if kerekit { KEREKITO } else { 0 }; 3];
    for (index, suly) in sulyok {
        let pixel = if vizszintes {
            kep.get_pixel(*index, fix_index)
        } else {
            kep.get_pixel(fix_index, *index)
        };
        for csatorna in 0..3 {
            osszeg[csatorna] += i32::from(pixel[csatorna]) * suly;
        }
    }
    osszeg.map(|ertek| (ertek.clamp(0, OSSZEG_FELSO) >> 14) as u8)
}

pub(super) fn atmeretez_legkozelebbi_szomszeddal(
    kep: &image::RgbImage,
    cel: (u32, u32),
) -> image::RgbImage {
    let skala_x = kep.width() as f32 / cel.0 as f32;
    let skala_y = kep.height() as f32 / cel.1 as f32;
    let start_x = 0.5_f32 * skala_x;
    let q0 = (start_x * 65_536.0_f32).trunc() as i64;
    let dx = (skala_x * 65_536.0_f32).trunc() as i64;

    image::RgbImage::from_fn(cel.0, cel.1, |x, y| {
        let qx = q0 + i64::from(x) * dx;
        let sx = ((qx >> 16) as u32).min(kep.width() - 1);
        let center_y = (y as f32 + 0.5_f32) * skala_y;
        let qy = (center_y * 65_536.0_f32).trunc() as i64;
        let sy = ((qy >> 16) as u32).min(kep.height() - 1);
        *kep.get_pixel(sx, sy)
    })
}

fn kever(
    alap: &image::RgbImage,
    felso: &image::RgbImage,
    beallitas: Beallitas,
) -> image::RgbImage {
    let alpha = (1.0 - beallitas.halvanyitas / 100.0).clamp(0.0, 1.0);
    let alpha32 = alpha as f32;
    let alpha_bitek = alpha32.to_bits();
    let normal_egyezik = alpha_bitek.abs_diff(1.0_f32.to_bits()) < 8;
    let nulla_egyezik = alpha_bitek.abs_diff(0.0_f32.to_bits()) < 8;
    if nulla_egyezik {
        return alap.clone();
    }

    let blended = image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let also = alap.get_pixel(x, y).0;
        let felso_pixel = felso.get_pixel(x, y).0;
        image::Rgb(std::array::from_fn(|csatorna| {
            blend_csatorna(also[csatorna], felso_pixel[csatorna], beallitas.keveresi_mod)
        }))
    });
    if normal_egyezik {
        return blended;
    }

    let mut suly = (alpha32 * 256.0_f32).trunc() as i32;
    if suly > 0 {
        suly -= 1;
    }
    image::RgbImage::from_fn(alap.width(), alap.height(), |x, y| {
        let also = alap.get_pixel(x, y).0;
        let felso_pixel = blended.get_pixel(x, y).0;
        let mut kimenet = [0; 3];
        for csatorna in 0..3 {
            let ertek = (i32::from(also[csatorna]) * (255 - suly)
                + i32::from(felso_pixel[csatorna]) * suly)
                >> 8;
            kimenet[csatorna] = ertek.clamp(0, 255) as u8;
        }
        if alap.width() % 2 == 1 && x == alap.width() - 1 {
            for csatorna in 0..3 {
                let kulonbseg = i32::from(also[csatorna]) - i32::from(felso_pixel[csatorna]);
                kimenet[csatorna] = (i32::from(felso_pixel[csatorna]) + ((kulonbseg * suly) >> 8))
                    .clamp(0, 255) as u8;
            }
        }
        image::Rgb(kimenet)
    })
}

pub(super) fn kever_normal_fade(
    alap: &image::RgbImage,
    felso: &image::RgbImage,
    halvanyitas: f64,
) -> image::RgbImage {
    kever(
        alap,
        felso,
        Beallitas {
            meret: 1.0,
            keveresi_mod: 9,
            halvanyitas,
        },
    )
}

fn blend_csatorna(alap: u8, felso: u8, mod_index: u8) -> u8 {
    let also = i32::from(alap);
    let felso = i32::from(felso);
    match mod_index {
        0 => (also + felso).min(255) as u8,
        1 => also.min(felso) as u8,
        2 => also.abs_diff(felso) as u8,
        3 => overlay(felso, also) as u8,
        4 => also.max(felso) as u8,
        5 => (also * felso / 255) as u8,
        6 => overlay(also, felso) as u8,
        7 => ((65_025 - (255 - also) * (255 - felso)) / 255) as u8,
        8 => (also - felso).max(0) as u8,
        _ => felso as u8,
    }
}

fn overlay(alap: i32, felso: i32) -> i32 {
    if alap <= 127 {
        2 * alap * felso / 255
    } else if alap == 255 && felso == 255 {
        255
    } else {
        (65_024 - 2 * (255 - alap) * (255 - felso)) / 255
    }
}

#[cfg(test)]
mod tesztek {
    use super::{alkalmaz, Beallitas};

    fn tesztkep(minta: &str, szelesseg: u32, magassag: u32) -> image::RgbImage {
        const SZINTEK: [u8; 8] = [0, 1, 126, 127, 128, 129, 254, 255];
        assert!(matches!(minta, "white" | "boundary" | "periodic"));
        image::RgbImage::from_fn(szelesseg, magassag, |x, y| match minta {
            "white" => image::Rgb([255; 3]),
            "boundary" => image::Rgb([
                SZINTEK[((17 * x + 23 * y + 3) % 8) as usize],
                SZINTEK[((7 * x + 47 * y + 19) % 8) as usize],
                SZINTEK[((31 * x + 13 * y + 89) % 8) as usize],
            ]),
            _ => image::Rgb([
                ((17 * x + 23 * y + 3) % 256) as u8,
                ((7 * x + 47 * y + 19) % 256) as u8,
                ((31 * x + 13 * y + 89) % 256) as u8,
            ]),
        })
    }

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn fnv1a64(kep: &image::RgbImage) -> u64 {
        kep.as_raw().iter().fold(14_695_981_039_346_656_037, |hash, bajt| {
            (hash ^ u64::from(*bajt)).wrapping_mul(1_099_511_628_211)
        })
    }

    #[test]
    fn picasapy_teljes_lanc_meresi_tabla_teljes_kepe_bajtra_egyezik() -> Result<(), crate::Hiba> {
        let vart_nevek = [
            "default",
            "lower-1.5",
            "lower-2",
            "nearest-f32-7.5",
            "nearest-f32-40.5",
            "mode-minus-1-skips",
            "mode-minus-half-to-zero",
            "nonfinite-defaults",
            "empty-impact-skips",
            "nonnumeric-impact-skips",
            "mode-10-skips",
            "hardlight-order-boundary",
            "overlay-order-boundary",
            "hardlight-constructed-boundary",
            "overlay-constructed-boundary",
            "overlay-white-special",
            "fade-0.0001-odd",
            "fade-99.99999-odd",
            "limit-150",
            "above-limit-151",
            "large-1280x720",
            "fade-25.5-mode-3",
            "fade-25.5-mode-6",
            "fade-50-mode-3",
            "fade-50-mode-6",
            "fade-weight-1-mode-3",
            "fade-weight-1-mode-6",
            "fade-1e-5-mode-3",
            "fade-1e-5-mode-6",
            "fade-4e-5-mode-3",
            "fade-4e-5-mode-6",
            "fade-4.5e-5-mode-3",
            "fade-4.5e-5-mode-6",
            "fade-100-mode-3",
            "fade-100-mode-6",
            "fade-minus-10-mode-3",
            "fade-minus-10-mode-6",
            "fade-150-mode-3",
            "fade-150-mode-6",
            "mode-0",
            "mode-1",
            "mode-2",
            "mode-3",
            "mode-4",
            "mode-5",
            "mode-6",
            "mode-7",
            "mode-8",
            "mode-9",
        ];
        let mut nevek = Vec::new();
        let mut esetek = 0;
        for sor in include_str!("../pixelate_elvaras.csv").lines() {
            if sor.is_empty() || sor.starts_with('#') || sor.starts_with("name,") {
                continue;
            }
            let mezok: Vec<_> = sor.split(',').collect();
            assert_eq!(mezok.len(), 8, "Hibás Pixelate mérési sor: {sor}");
            let szelesseg = mezok[2].parse::<u32>().unwrap_or_default();
            let magassag = mezok[3].parse::<u32>().unwrap_or_default();
            let lanc = format!("Pixelate=1,{},{},{};", mezok[4], mezok[5], mezok[6]);
            let kep = tesztkep(mezok[1], szelesseg, magassag);
            let eredmeny = crate::alkalmaz(&lanc, &kep)?;
            let vart = u64::from_str_radix(mezok[7], 16).unwrap_or_default();
            assert_eq!(
                fnv1a64(&eredmeny),
                vart,
                "{} teljes képe eltér, lánc: {lanc}",
                mezok[0],
            );
            nevek.push(mezok[0]);
            esetek += 1;
        }
        assert_eq!(esetek, vart_nevek.len(), "A mérési tábla sorszáma eltér");
        assert_eq!(nevek, vart_nevek, "A mérési táblából sor hiányzik vagy átrendeződött");
        Ok(())
    }

    #[test]
    fn parameterek_hianyzo_ures_nem_szam_es_tartomanyon_kivuli_esetei() -> Result<(), crate::Hiba> {
        let kep = tesztkep("periodic", 5, 3);
        let alap = alkalmaz(&kep, &[])?;
        let also_hatar = alkalmaz(&kep, &parameterek(&["2", "9", "0"]))?;
        assert_eq!(alap, alkalmaz(&kep, &parameterek(&["nan", "inf", "-inf"]))?);
        assert_eq!(also_hatar, alkalmaz(&kep, &parameterek(&["1.5", "9", "0"]))?);
        assert!(alkalmaz(&kep, &parameterek(&[""])).is_err());
        assert!(alkalmaz(&kep, &parameterek(&["rossz"])).is_err());
        assert!(alkalmaz(&kep, &parameterek(&["2", "10", "0"])).is_err());
        assert_eq!(
            alkalmaz(&kep, &parameterek(&["2", "9", "0"]))?,
            alkalmaz(&kep, &parameterek(&["2", "9.99", "0"]))?
        );
        assert_eq!(
            alkalmaz(&kep, &parameterek(&["2", "9", "100"]))?,
            kep
        );
        Ok(())
    }

    #[test]
    fn ures_es_egypixeles_kepeken_nem_panikol() -> Result<(), crate::Hiba> {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
            let kep = image::RgbImage::from_pixel(szelesseg, magassag, image::Rgb([1, 2, 3]));
            let parameterek = if szelesseg == 0 || magassag == 0 {
                &["".to_owned()][..]
            } else {
                &[]
            };
            let eredmeny = alkalmaz(&kep, parameterek)?;
            assert_eq!(eredmeny, kep);
        }
        Ok(())
    }

    #[test]
    fn reszleges_lanclepest_a_picarust_szabaly_elvagja() -> Result<(), crate::Hiba> {
        let kep = tesztkep("periodic", 5, 3);

        assert_eq!(crate::alkalmaz("Pixelate=1,2;", &kep)?, kep);
        assert!(matches!(
            crate::alkalmaz_szigoruan("Pixelate=1,2;", &tesztkep("periodic", 5, 3)),
            Err(crate::Hiba::HibasLanc(_))
        ));
        Ok(())
    }

    #[test]
    fn a_harom_alapertelmezes_erteke_rogzitett() {
        assert_eq!(
            super::beallitas(&[]),
            Ok(Beallitas {
                meret: 20.0,
                keveresi_mod: 9,
                halvanyitas: 0.0,
            })
        );
    }
    // Elvárt érték forrása: a PicasaPy test_pixelate_kerekites_4912.py
    // próbája és PicasaPy futtatás: PYTHONPATH=src .venv/bin/python, benne
    // apply_pixelate hívás a kicsinyítő Resize célméret mérésével.
    #[test]
    fn pixelate_celmerete_fel_erteknel_felfele_kerekit_a_picasapy_szerint() {
        assert_eq!(super::kicsi_meret((105, 105), 10.0), (11, 11));
        assert_eq!(super::kicsi_meret((5, 5), 2.0), (3, 3));
        let kep = tesztkep("periodic", 105, 105);
        let eredmeny = alkalmaz(&kep, &parameterek(&["10", "9", "0"]));
        assert_eq!(eredmeny.map(|kep| kep.dimensions()), Ok((105, 105)));
    }

    // Elvárt érték forrása: PicasaPy futtatás apply_pixelate hívással
    // ugyanazzal a képpel, a test_pixelate_kerekites_4912.py eseteire.
    #[test]
    fn pixelate_kicsinyites_keppontjai_a_picasapy_meresevel_egyeznek() {
        for (oldal, meret, vart_hash, vart_kozep) in [
            (105_u32, "10", 0x7fea_428b_e352_09c9_u64, [136, 127, 128]),
            (5, "2", 0x13e7_08b0_daf3_b0ad, [138, 246, 26]),
        ] {
            let kep = image::RgbImage::from_fn(oldal, oldal, |x, y| {
                image::Rgb([
                    ((x * 43 + y * 17 + 19) % 256) as u8,
                    ((x * 11 + y * 71 + 83) % 256) as u8,
                    ((x * 29 + y * 37 + 151) % 256) as u8,
                ])
            });
            let eredmeny = alkalmaz(&kep, &parameterek(&[meret, "9", "0"]));
            assert!(eredmeny.is_ok(), "oldal: {oldal}");
            if let Ok(eredmeny) = eredmeny {
                let hash = eredmeny.pixels().flat_map(|pixel| pixel.0).fold(
                    0xcbf2_9ce4_8422_2325_u64,
                    |hash, bajt| (hash ^ u64::from(bajt)).wrapping_mul(0x100_0000_01b3),
                );
                assert_eq!(hash, vart_hash, "oldal: {oldal}");
                assert_eq!(eredmeny.get_pixel(oldal / 2, oldal / 2).0, vart_kozep);
            }
        }
    }
}
