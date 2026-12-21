//! A Retusálás foltjavítása (#596).
//
//! A régi Picasa csak a `retouch=1;` jelölőt írta a láncba, a javítás a mentett
//! képbe sült, ezért az ilyen bejegyzés azonosság. A PicasaPy saját
//! kiterjesztése a `retouch=2,<hex>;` alak: a hex húsz jegye öt, egyenként
//! négyjegyű, 65536-odokban mért mező - a célpont x és y koordinátája, a
//! forráspont x és y koordinátája, végül a sugár a kép rövidebb oldalához
//! mérve. Egy bejegyzésben több folt is állhat, vesszővel elválasztva.
//! A folt körmaszkos Poisson-keverés: a forrás területének színátmenetei
//! kerülnek a célra úgy, hogy a kör peremén a célkép értékei maradnak,
//! ahogy a PicasaPy seamlessClone útja teszi.

struct Folt {
    cel: (f64, f64),
    forras: (f64, f64),
    sugar: f64,
}

pub(crate) fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let mut eredmeny = kep.clone();
    for nyers in parameterek {
        let folt = dekodol(nyers).ok_or_else(|| crate::Hiba::HibasParameter {
            effekt: "retouch".to_owned(),
            ok: nyers.clone(),
        })?;
        eredmeny = folt_alkalmazasa(&eredmeny, &folt);
    }
    Ok(eredmeny)
}

fn dekodol(nyers: &str) -> Option<Folt> {
    let nyers = nyers.trim();
    if nyers.len() != 20 || !nyers.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
        return None;
    }
    let mezo = |index: usize| -> Option<f64> {
        let ertek = u32::from_str_radix(&nyers[index * 4..index * 4 + 4], 16).ok()?;
        Some(f64::from(ertek) / 65536.0)
    };
    Some(Folt {
        cel: (mezo(0)?, mezo(1)?),
        forras: (mezo(2)?, mezo(3)?),
        sugar: mezo(4)?,
    })
}

fn minta(kep: &image::RgbImage, x: i64, y: i64) -> [f64; 3] {
    let x = x.clamp(0, i64::from(kep.width().max(1)) - 1) as u32;
    let y = y.clamp(0, i64::from(kep.height().max(1)) - 1) as u32;
    let pixel = kep.get_pixel(x, y).0;
    [
        f64::from(pixel[0]),
        f64::from(pixel[1]),
        f64::from(pixel[2]),
    ]
}

fn folt_alkalmazasa(kep: &image::RgbImage, folt: &Folt) -> image::RgbImage {
    let (szel, mag) = (i64::from(kep.width()), i64::from(kep.height()));
    if szel == 0 || mag == 0 {
        return kep.clone();
    }
    let rovidebb = f64::from(kep.width().min(kep.height()));
    let sugar = ((folt.sugar * rovidebb).round() as i64).max(1);
    let cel = (
        (folt.cel.0 * szel as f64).round() as i64,
        (folt.cel.1 * mag as f64).round() as i64,
    );
    let forras = (
        (folt.forras.0 * szel as f64).round() as i64,
        (folt.forras.1 * mag as f64).round() as i64,
    );
    let eltol = (forras.0 - cel.0, forras.1 - cel.1);

    // A kör befoglaló téglalapja a képre vágva, benne a maszk képpontjainak sorszáma.
    let x0 = (cel.0 - sugar).max(0);
    let x1 = (cel.0 + sugar).min(szel - 1);
    let y0 = (cel.1 - sugar).max(0);
    let y1 = (cel.1 + sugar).min(mag - 1);
    if x1 < x0 || y1 < y0 {
        return kep.clone();
    }
    let doboz_szel = (x1 - x0 + 1) as usize;
    let doboz_mag = (y1 - y0 + 1) as usize;
    let mut sorszam = vec![-1_i64; doboz_szel * doboz_mag];
    let mut pontok: Vec<(i64, i64)> = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x - cel.0, y - cel.1);
            if dx * dx + dy * dy <= sugar * sugar {
                sorszam[(y - y0) as usize * doboz_szel + (x - x0) as usize] = pontok.len() as i64;
                pontok.push((x, y));
            }
        }
    }
    if pontok.is_empty() {
        return kep.clone();
    }
    let szomszed_sorszam = |x: i64, y: i64| -> i64 {
        if x < x0 || x > x1 || y < y0 || y > y1 {
            -1
        } else {
            sorszam[(y - y0) as usize * doboz_szel + (x - x0) as usize]
        }
    };

    // A Poisson-egyenlet jobb oldala: a maszkon kívüli szomszéd célértéke és a
    // forrás terület színátmeneteinek összege. A kezdőérték maga a forrásfolt.
    let mut ertekek: Vec<[f64; 3]> = Vec::with_capacity(pontok.len());
    let mut jobb_oldal: Vec<[f64; 3]> = Vec::with_capacity(pontok.len());
    for &(x, y) in &pontok {
        let forras_pixel = minta(kep, x + eltol.0, y + eltol.1);
        ertekek.push(forras_pixel);
        let mut osszeg = [0.0; 3];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            let forras_szomszed = minta(kep, nx + eltol.0, ny + eltol.1);
            for csatorna in 0..3 {
                osszeg[csatorna] += forras_pixel[csatorna] - forras_szomszed[csatorna];
                if szomszed_sorszam(nx, ny) < 0 {
                    osszeg[csatorna] += minta(kep, nx, ny)[csatorna];
                }
            }
        }
        jobb_oldal.push(osszeg);
    }

    // Túlrelaxált Gauss-Seidel iteráció, váltakozó bejárási iránnyal. A kör
    // méretéhez igazított relaxációval a peremfeltétel gyorsan beér a kör közepére.
    let omega =
        (2.0 / (1.0 + (std::f64::consts::PI / (2.0 * sugar as f64 + 1.0)).sin())).clamp(1.0, 1.95);
    let max_iteracio = (60_000_000_usize / pontok.len().max(1)).clamp(50, 3000);
    for iteracio in 0..max_iteracio {
        let mut legnagyobb_valtozas = 0.0_f64;
        let forditva = iteracio % 2 == 1;
        for lepes in 0..pontok.len() {
            let index = if forditva {
                pontok.len() - 1 - lepes
            } else {
                lepes
            };
            let (x, y) = pontok[index];
            let mut osszeg = jobb_oldal[index];
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let szomszed = szomszed_sorszam(x + dx, y + dy);
                if szomszed >= 0 {
                    let szomszed_ertek = ertekek[szomszed as usize];
                    for csatorna in 0..3 {
                        osszeg[csatorna] += szomszed_ertek[csatorna];
                    }
                }
            }
            for csatorna in 0..3 {
                let uj = osszeg[csatorna] / 4.0;
                let valtozas = omega * (uj - ertekek[index][csatorna]);
                ertekek[index][csatorna] += valtozas;
                legnagyobb_valtozas = legnagyobb_valtozas.max(valtozas.abs());
            }
        }
        if legnagyobb_valtozas < 0.02 {
            break;
        }
    }

    let mut eredmeny = kep.clone();
    for (index, &(x, y)) in pontok.iter().enumerate() {
        let pixel = ertekek[index].map(|ertek| ertek.round().clamp(0.0, 255.0) as u8);
        eredmeny.put_pixel(x as u32, y as u32, image::Rgb(pixel));
    }
    eredmeny
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;
    use image::{Rgb, RgbImage};

    fn hex(mezo: [u32; 5]) -> String {
        mezo.iter().map(|ertek| format!("{ertek:04x}")).collect()
    }

    #[test]
    fn a_jelolo_bejegyzes_azonossag_es_a_hibas_folt_kimarad() {
        let kep = RgbImage::from_pixel(9, 9, Rgb([10, 20, 30]));
        assert_eq!(crate::alkalmaz("retouch=1;", &kep), Ok(kep.clone()));
        assert_eq!(
            crate::alkalmaz("retouch=2,nemhex;Invert=1;", &kep),
            crate::alkalmaz("Invert=1;", &kep)
        );
        assert!(alkalmaz(&kep, &["1234".to_owned()]).is_err());
    }

    #[test]
    fn a_folt_a_forrasteruletrol_javitja_a_celt() -> Result<(), String> {
        // Szürke háttér, fekete szennyeződés középen; a forrás a tiszta bal oldal.
        let mut kep = RgbImage::from_pixel(41, 41, Rgb([180, 180, 180]));
        for y in 17..25 {
            for x in 17..25 {
                kep.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
        // cél (20,20), forrás (8,20), sugár 6 képpont a 41-es rövidebb oldalhoz mérve
        let mezo = |ertek: f64| (ertek * 65536.0).round() as u32;
        let lanc = format!(
            "retouch=2,{};",
            hex([
                mezo(20.0 / 41.0),
                mezo(20.0 / 41.0),
                mezo(8.0 / 41.0),
                mezo(20.0 / 41.0),
                mezo(6.0 / 41.0),
            ])
        );
        let eredmeny = crate::alkalmaz(&lanc, &kep).map_err(|hiba| format!("{hiba:?}"))?;
        let kozep = eredmeny.get_pixel(20, 20).0;
        assert!(
            kozep.iter().all(|csatorna| *csatorna > 170),
            "a folt közepe a szürke háttérre javul: {kozep:?}"
        );
        // a körön kívül semmi nem változik
        assert_eq!(*eredmeny.get_pixel(20, 4), Rgb([180, 180, 180]));
        assert_eq!(*eredmeny.get_pixel(2, 2), Rgb([180, 180, 180]));
        Ok(())
    }

    #[test]
    fn tobb_folt_egy_bejegyzesben_es_kulon_bejegyzesben_is_lefut() -> Result<(), String> {
        let mut kep = RgbImage::from_pixel(41, 21, Rgb([200, 200, 200]));
        kep.put_pixel(10, 10, Rgb([0, 0, 0]));
        kep.put_pixel(30, 10, Rgb([0, 0, 0]));
        let mezo = |ertek: f64| (ertek * 65536.0).round() as u32;
        let folt = |cel_x: f64| {
            hex([
                mezo(cel_x / 41.0),
                mezo(10.0 / 21.0),
                mezo(20.0 / 41.0),
                mezo(10.0 / 21.0),
                mezo(3.0 / 21.0),
            ])
        };
        let egyutt = format!("retouch=2,{},{};", folt(10.0), folt(30.0));
        let kulon = format!("retouch=2,{};retouch=2,{};", folt(10.0), folt(30.0));
        let a = crate::alkalmaz(&egyutt, &kep).map_err(|hiba| format!("{hiba:?}"))?;
        let b = crate::alkalmaz(&kulon, &kep).map_err(|hiba| format!("{hiba:?}"))?;
        assert_eq!(a, b);
        assert!(a.get_pixel(10, 10).0[0] > 190);
        assert!(a.get_pixel(30, 10).0[0] > 190);
        Ok(())
    }

    #[test]
    fn a_folt_pereme_a_kornyezethez_simul() -> Result<(), String> {
        // Szürke kép, fekete sáv a cél sorában a körön túlra is: a peremhez
        // közeli belső pontnak a fekete környezethez kell simulnia, nem a
        // forrás szürkéjét kell mutatnia, különben látható ugrás keletkezne
        // a kör határán. A sáv 20..41 x 17..24, a cél (20, 20), a forrás
        // (8, 20), a sugár 6 képpont.
        let mut kep = RgbImage::from_pixel(41, 41, Rgb([180, 180, 180]));
        for y in 17..24 {
            for x in 20..41 {
                kep.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
        let mezo = |ertek: f64| (ertek * 65536.0).round() as u32;
        let lanc = format!(
            "retouch=2,{};",
            hex([
                mezo(20.0 / 41.0),
                mezo(20.0 / 41.0),
                mezo(8.0 / 41.0),
                mezo(20.0 / 41.0),
                mezo(6.0 / 41.0),
            ])
        );
        let eredmeny = crate::alkalmaz(&lanc, &kep).map_err(|hiba| format!("{hiba:?}"))?;
        let kozep = i32::from(eredmeny.get_pixel(20, 20).0[0]);
        // a körön belül, a peremtől egy képpontra, a fekete sávon
        let perem_belul = i32::from(eredmeny.get_pixel(25, 20).0[0]);
        // a körön kívül a sáv érintetlenül fekete
        let perem_kivul = i32::from(eredmeny.get_pixel(27, 20).0[0]);
        assert_eq!(perem_kivul, 0);
        assert!(
            perem_belul < 140 && kozep - perem_belul > 20,
            "a perem a fekete sávhoz simul: közép {kozep}, belül {perem_belul}"
        );
        assert!(
            perem_belul > perem_kivul,
            "a peremen belül már átmenet látszik: belül {perem_belul}"
        );
        Ok(())
    }
}
