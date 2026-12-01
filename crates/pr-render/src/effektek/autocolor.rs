pub const NEV: &str = "autocolor";
pub const LANC_NEV: &str = "autocolor";

pub fn alkalmaz(
    kep: &image::RgbImage,
    _parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let (voros, kek) = megvilagitas_becsles(kep);
    Ok(super::_effekt_whitept::alkalmaz_szin(kep, (voros, 128, kek)))
}

fn megvilagitas_becsles(kep: &image::RgbImage) -> (u8, u8) {
    const REKESZEK: usize = 64;
    const KOZEP: i32 = 32;
    let par_tabla = par_rekesz_tabla();
    let mut hisztogram = [0_u128; REKESZEK * REKESZEK];

    let (pixelek, _) = kep.as_raw().as_chunks::<3>();
    for pixel in pixelek {
        let voros = usize::from(pixel[0]);
        let zold = usize::from(pixel[1]);
        let kek = usize::from(pixel[2]);
        let voros_rekesz = par_tabla[voros * 256 + zold];
        let kek_rekesz = par_tabla[kek * 256 + zold];
        if voros_rekesz != u8::MAX && kek_rekesz != u8::MAX {
            let index = usize::from(kek_rekesz) * REKESZEK + usize::from(voros_rekesz);
            hisztogram[index] += 1;
        }
    }

    let mut osszes_suly = 0_u128;
    let mut voros_eltolas_suly = 0_i128;
    let mut kek_eltolas_suly = 0_i128;
    for kek_rekesz in 0..REKESZEK {
        for voros_rekesz in 0..REKESZEK {
            let x = voros_rekesz as i32 - KOZEP;
            let y = kek_rekesz as i32 - KOZEP;
            let tavolsag = x.abs().max(y.abs());
            let sugar = (KOZEP - tavolsag).max(0) as u128;
            let suly = (sugar * sugar * sugar) >> 5;
            let index = kek_rekesz * REKESZEK + voros_rekesz;
            let darab = (hisztogram[index] * suly) >> 8;
            hisztogram[index] = darab;
            osszes_suly += darab;
            voros_eltolas_suly += darab as i128 * i128::from(x);
            kek_eltolas_suly += darab as i128 * i128::from(y);
        }
    }

    if osszes_suly == 0 {
        return (128, 128);
    }
    let voros_eltolas = (voros_eltolas_suly / osszes_suly as i128).clamp(-32, 32) as i32;
    let kek_eltolas = (kek_eltolas_suly / osszes_suly as i128).clamp(-32, 32) as i32;
    (nyereseg(voros_eltolas), nyereseg(kek_eltolas))
}

fn par_rekesz_tabla() -> [u8; 256 * 256] {
    let mut tabla = [u8::MAX; 256 * 256];
    for voros in 0_i32..=255 {
        for zold in 0_i32..=255 {
            if !(32..=224).contains(&zold) || 2 * voros <= zold || 2 * zold <= voros {
                continue;
            }
            let szazalek = 32 * (voros - zold) / voros.min(zold).max(1);
            let rekesz = (szazalek + 32).clamp(0, 63) as u8;
            tabla[voros as usize * 256 + zold as usize] = rekesz;
        }
    }
    tabla
}

fn nyereseg(eltolas: i32) -> u8 {
    let nyereseg = if eltolas >= 0 {
        (32 + eltolas) * 4
    } else {
        16_384 / ((32 - eltolas) * 4)
    };
    nyereseg.clamp(0, 255) as u8
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};
    use std::error::Error;

    const BEMENET: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/alakzatok.png");
    const ALAKZATOK: &[u8] = include_bytes!("../../../../elvarasok/effekt/autocolor/alap__alakzatok.png");
    const BORTON_BEMENET: &[u8] = include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png");
    const BORTON_ELVARAS: &[u8] = include_bytes!("../../../../elvarasok/effekt/autocolor/alap__borton.png");
    const MERESI_TABLA: &str = include_str!("../../tests/autocolor_elvaras.csv");
    const PIXELHATAR: usize = 1 << 24;
    const PIXELHATAR_FELETTI_KOZEP: usize = PIXELHATAR + 1;
    const PIXELHATAR_FELETTI_ELTERES: usize = 20_379_442;

    #[test]
    fn a_roegzitett_teljes_lanc_elvarasok_egyeznek() -> Result<(), Box<dyn Error>> {
        let bemenet = image::load_from_memory(BEMENET)?.to_rgb8();
        let esetek = [
            (
                "alakzatok",
                bemenet,
                image::load_from_memory(ALAKZATOK)?.to_rgb8(),
            ),
            (
                "borton",
                image::load_from_memory(BORTON_BEMENET)?.to_rgb8(),
                image::load_from_memory(BORTON_ELVARAS)?.to_rgb8(),
            ),
        ];
        for (nev, bemenet, elvaras) in esetek {
            let kimenet = crate::alkalmaz("autocolor=1;", &bemenet)?;
            assert_kepegyezik(&kimenet, &elvaras, nev);
        }
        Ok(())
    }

    #[test]
    fn a_handler_minden_parametert_figyelmen_kivul_hagy() -> Result<(), Box<dyn Error>> {
        let bemenet = image::load_from_memory(BEMENET)?.to_rgb8();
        let elvaras = image::load_from_memory(ALAKZATOK)?.to_rgb8();
        assert_ne!(bemenet, elvaras, "a mérce nem gyakorolná az effektet");
        let alap = super::alkalmaz(&bemenet, &[])?;
        assert_kepegyezik(&alap, &elvaras, "hiányzó paraméter");
        for parameter in ["", "nemszaam", "NaN", "inf", "-inf", "999999", "-999999"] {
            let kimenet = super::alkalmaz(&bemenet, &[parameter.to_owned()])?;
            assert_kepegyezik(&kimenet, &elvaras, parameter);
        }
        Ok(())
    }

    #[test]
    fn a_nev_es_a_lancnev_a_picasapy_kanonikus_azonositoja() {
        assert_eq!(super::NEV, "autocolor");
        assert_eq!(super::LANC_NEV, "autocolor");
    }

    #[test]
    fn a_nyereseg_csonkolasa_es_korlatozasa_a_picasapy_kepletet_tartja() {
        assert_eq!(super::nyereseg(-32), 64);
        assert_eq!(super::nyereseg(-1), 124);
        assert_eq!(super::nyereseg(0), 128);
        assert_eq!(super::nyereseg(1), 132);
        assert_eq!(super::nyereseg(32), 255);
    }

    #[test]
    fn a_rekesz_tabla_a_picasapy_szigoru_hatarait_tartja() {
        let tabla = super::par_rekesz_tabla();
        let rekesz = |voros: usize, zold: usize| tabla[voros * 256 + zold];

        assert_eq!(rekesz(31, 31), u8::MAX);
        assert_eq!(rekesz(32, 32), 32);
        assert_eq!(rekesz(40, 32), 40);
        assert_eq!(rekesz(224, 224), 32);
        assert_eq!(rekesz(240, 224), 34);
        assert_eq!(rekesz(225, 225), u8::MAX);
        assert_eq!(rekesz(64, 128), u8::MAX);
        assert_eq!(rekesz(65, 128), 1);
        assert_eq!(rekesz(65, 129), 1);
        assert_eq!(rekesz(254, 127), u8::MAX);
        assert_eq!(rekesz(253, 127), 63);
    }

    #[test]
    fn a_picasapy_teljes_lanc_meresi_tabla_pixelre_egyezik() -> Result<(), Box<dyn Error>> {
        let mut nev = "";
        let mut sorok = Vec::new();
        for sor in MERESI_TABLA.lines() {
            if sor.is_empty() || sor.starts_with('#') {
                continue;
            }
            let mezok: Vec<_> = sor.split(',').collect();
            assert_eq!(mezok.len(), 7, "hibás mérési sor: {sor}");
            if nev != mezok[1] && !sorok.is_empty() {
                meresi_eset_ellenorzese(nev, &sorok)?;
                sorok.clear();
            }
            nev = mezok[1];
            sorok.push(mezok);
        }
        if !sorok.is_empty() {
            meresi_eset_ellenorzese(nev, &sorok)?;
        }
        Ok(())
    }

    fn meresi_eset_ellenorzese(
        nev: &str,
        sorok: &[Vec<&str>],
    ) -> Result<(), Box<dyn Error>> {
        let szelesseg = sorok[0][2].parse::<u32>()?;
        let magassag = sorok[0][3].parse::<u32>()?;
        let bemenet = RgbImage::from_fn(szelesseg, magassag, |x, y| {
            Rgb(minta_pixel(nev, (y * szelesseg + x) as usize))
        });
        let kimenet = crate::alkalmaz(lanc(nev), &bemenet)?;
        assert_eq!(kimenet.dimensions(), bemenet.dimensions(), "{nev}: méret");
        for mezok in sorok {
            let index = mezok[4].parse::<usize>()?;
            let vart_bemenet = hex_szin(mezok[5])?;
            let vart_kimenet = hex_szin(mezok[6])?;
            let x = (index % szelesseg as usize) as u32;
            let y = (index / szelesseg as usize) as u32;
            assert_eq!(
                bemenet.get_pixel(x, y).0,
                vart_bemenet,
                "{nev}, bemenet indexe: {index}"
            );
            assert_eq!(
                kimenet.get_pixel(x, y).0,
                vart_kimenet,
                "{nev}, kimenet indexe: {index}"
            );
        }
        Ok(())
    }

    fn lanc(nev: &str) -> &'static str {
        match nev {
            "zaroures_param" => "autocolor=1,;",
            "hibas_arity_prefix" => "autocolor=1,999;Invert=1;",
            _ => "autocolor=1;",
        }
    }

    #[test]
    fn a_tavoli_rekesz_128_autocolor_meresi_sorai_pixelre_egyeznek()
    -> Result<(), Box<dyn Error>> {
        let sorok: Vec<Vec<_>> = MERESI_TABLA
            .lines()
            .filter(|sor| sor.starts_with("P,tavoli_rekesz_128,"))
            .map(|sor| sor.split(',').collect())
            .collect();
        assert_eq!(sorok.len(), 213, "a távoli rekesz mérési esete hiányos");
        meresi_eset_ellenorzese("tavoli_rekesz_128", &sorok)
    }

    fn assert_kepegyezik(aktualis: &RgbImage, vart: &RgbImage, eset: &str) {
        assert_eq!(aktualis.dimensions(), vart.dimensions(), "{eset}: méret");
        let elteres = aktualis
            .pixels()
            .zip(vart.pixels())
            .filter(|(aktualis, vart)| aktualis != vart)
            .count();
        assert_eq!(elteres, 0, "{eset}: eltérő képpontok száma");
    }

    fn minta_pixel(nev: &str, index: usize) -> [u8; 3] {
        match nev {
            "fel_kerekites_pozitiv" => [if index == 0 { 132 } else { 136 }, 128, 128],
            "fel_kerekites_negativ" => [if index == 0 { 124 } else { 120 }, 128, 128],
            "rekesz_hatarok" => {
                let szinek = [
                    [40, 31, 40],
                    [40, 32, 32],
                    [240, 224, 224],
                    [240, 225, 240],
                    [64, 128, 128],
                    [65, 128, 128],
                    [254, 127, 127],
                    [253, 127, 127],
                    [128, 128, 128],
                ];
                szinek[(index / 8) % szinek.len()]
            }
            "ervenytelen_parok" => {
                if index.is_multiple_of(2) {
                    [40, 31, 40]
                } else {
                    [240, 225, 240]
                }
            }
            "szazalek_szorzo_hatar" => {
                let szinek = [
                    [48, 65, 159],
                    [49, 125, 76],
                    [180, 42, 108],
                    [85, 122, 106],
                ];
                szinek[index % szinek.len()]
            }
            "paratlan_zold_voros_hatar" => [65, 129, 129],
            "tavoli_rekesz_128" => {
                if index < 128 {
                    [18, 34, 34]
                } else {
                    [55, 34, 34]
                }
            }
            "pixelhatar_2pow24" => [if index < PIXELHATAR / 2 { 132 } else { 136 }, 128, 128],
            "pixelhatar_felett" => {
                if index < PIXELHATAR_FELETTI_KOZEP {
                    [128, 128, 128]
                } else if index < PIXELHATAR_FELETTI_KOZEP + PIXELHATAR_FELETTI_ELTERES {
                    [136, 128, 128]
                } else {
                    [0, 0, 0]
                }
            }
            _ => {
                let voros = [128, 132, 132, 136, 136][index % 5];
                [voros, 128, 128]
            }
        }
    }

    fn hex_szin(ertek: &str) -> Result<[u8; 3], Box<dyn Error>> {
        if ertek.len() != 6 {
            return Err(std::io::Error::other("a mérési RGB hex értéke nem 6 jegyű").into());
        }
        let bajtok = ertek.as_bytes();
        let mut szin = [0; 3];
        for index in 0..3 {
            let jegyek = std::str::from_utf8(&bajtok[index * 2..index * 2 + 2])?;
            szin[index] = u8::from_str_radix(jegyek, 16)?;
        }
        Ok(szin)
    }
}
