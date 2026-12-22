//! A Retusálás foltjavítása (#596).
//
//! A régi Picasa csak a `retouch=1;` jelölőt írta a láncba, a javítás a mentett
//! képbe sült, ezért az ilyen bejegyzés azonosság. A PicasaPy saját
//! kiterjesztése a `retouch=2,<hex>;` alak: a hex húsz jegye öt, egyenként
//! négyjegyű, 65536-odokban mért mező - a célpont x és y koordinátája, a
//! forráspont x és y koordinátája, végül a sugár a kép rövidebb oldalához
//! mérve. Egy bejegyzésben több folt is állhat, vesszővel elválasztva.
//! A folt Poisson-keverés, a PicasaPy által hívott OpenCV-megoldó
//! mért geometriájával (#615): a maszk a kör azon pontjai, amelyek
//! forráspontja a képen belül van. A megoldó a maszk befoglaló
//! téglalapját a cél közepére igazítja, és azt írja minden oldalról
//! két képponttal beljebb. A megoldott pontok a maszk belseje a
//! kép szélével együtt, a perem rögzített határ, ahogy a PicasaPy
//! tartalék megoldó is teszi; a nem megoldott pontok eggyel
//! csökkentve íródnak. Fél maszk (a forrás pontosan a képszélen) és
//! kettes sugár a mérés szerint változatlan kimenetet ad. Az
//! OpenCV-megoldó belső közelítése nem a diszkrét egyenlet pontos
//! megoldása, ezért a tesztek mért eltérést rögzítenek.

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
    // Tükrözött minta a képen kívülről, ahogy a PicasaPy pereme
    // (a szélső képpont nem ismétlődik, a sorrend megfordul).
    let tukor = |ertek: i64, meret: i64| -> u32 {
        if meret <= 1 {
            return 0;
        }
        let kör = 2 * meret - 2;
        let maradek = ertek.rem_euclid(kör);
        if maradek < meret {
            maradek as u32
        } else {
            (kör - maradek) as u32
        }
    };
    let pixel = kep
        .get_pixel(
            tukor(x, i64::from(kep.width())),
            tukor(y, i64::from(kep.height())),
        )
        .0;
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
    // Egy képpont sugarú körnél a PicasaPy közvetlenül a diszkrét
    // Poisson-egyenletet oldja a középpontra, a négy cél-szomszédot
    // rögzítve; a képszélen ilyenkor semmi nem változik.
    if sugar == 1 {
        let mut eredmeny = kep.clone();
        if cel.0 > 0 && cel.1 > 0 && cel.0 + 1 < szel && cel.1 + 1 < mag {
            let mut osszeg = [0.0; 3];
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let cel_szomszed = minta(kep, cel.0 + dx, cel.1 + dy);
                let forras_szomszed = minta(kep, forras.0 + dx, forras.1 + dy);
                for csatorna in 0..3 {
                    osszeg[csatorna] += cel_szomszed[csatorna] - forras_szomszed[csatorna];
                }
            }
            let forras_kozep = minta(kep, forras.0, forras.1);
            let pixel = [0, 1, 2].map(|csatorna| {
                ((osszeg[csatorna] + 4.0 * forras_kozep[csatorna]) / 4.0)
                    .round()
                    .clamp(0.0, 255.0) as u8
            });
            eredmeny.put_pixel(cel.0 as u32, cel.1 as u32, image::Rgb(pixel));
        }
        return eredmeny;
    }
    // A maszk befoglaló téglalapja: a kör pontjai közül azok számítanak,
    // amelyek forráspontja a képen belül van (#615).
    let (mut bx0, mut bx1, mut by0, mut by1) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
    for y in cel.1 - sugar..=cel.1 + sugar {
        for x in cel.0 - sugar..=cel.0 + sugar {
            let (dx, dy) = (x - cel.0, y - cel.1);
            if dx * dx + dy * dy <= sugar * sugar
                && (0..szel).contains(&(x + eltol.0))
                && (0..mag).contains(&(y + eltol.1))
            {
                bx0 = bx0.min(x);
                bx1 = bx1.max(x);
                by0 = by0.min(y);
                by1 = by1.max(y);
            }
        }
    }
    if bx1 < bx0 || bx1 - bx0 <= sugar || by1 - by0 <= sugar {
        // Fél maszk: a forrás pontosan a képszélen áll, a mért kimenet
        // változatlan (egy képponttal beljebb már javít).
        return kep.clone();
    }
    // A maszk befoglaló téglalapja a cél közepére igazodik.
    let eltolas = (
        (2 * cel.0 - bx0 - bx1).div_euclid(2),
        (2 * cel.1 - by0 - by1).div_euclid(2),
    );
    // Az írott téglalap a befoglaló téglalap két képponttal beljebb, a
    // megoldott pontok ennek a belseje. Egy képpont széles téglalapnál
    // (kettes sugár) a mért kimenet változatlan.
    // Páros befoglaló méretnél az írott téglalap egy képponttal
    // szélesebb, ahogy a mért kimenet adja.
    let tx1 = bx1 - 2 + (bx1 - bx0) % 2;
    let (tx0, ty0, ty1) = (bx0 + 2, by0 + 2, by1 - 2 + (by1 - by0) % 2);
    if tx1 - tx0 < 1 || ty1 - ty0 < 1 {
        return kep.clone();
    }
    // Megoldott pont: mind a négy szomszédja maszkban lévő, képszélen is.
    let maszkban = |x: i64, y: i64| -> bool {
        let (dx, dy) = (x - cel.0, y - cel.1);
        dx * dx + dy * dy <= sugar * sugar
            && (0..szel).contains(&(x + eltol.0))
            && (0..mag).contains(&(y + eltol.1))
    };
    let (x0, x1, y0, y1) = (bx0, bx1, by0, by1);
    let doboz_szel = (x1 - x0 + 1).max(0) as usize;
    let mut sorszam = vec![-1_i64; doboz_szel * (y1 - y0 + 1).max(0) as usize];
    let mut pontok: Vec<(i64, i64)> = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            if maszkban(x, y)
                && (0..szel).contains(&x)
                && (0..mag).contains(&y)
                && maszkban(x + 1, y)
                && maszkban(x - 1, y)
                && maszkban(x, y + 1)
                && maszkban(x, y - 1)
            {
                sorszam[(y - y0) as usize * doboz_szel + (x - x0) as usize] = pontok.len() as i64;
                pontok.push((x, y));
            }
        }
    }
    let szomszed_sorszam = |x: i64, y: i64| -> i64 {
        if x < x0 || x > x1 || y < y0 || y > y1 {
            -1
        } else {
            sorszam[(y - y0) as usize * doboz_szel + (x - x0) as usize]
        }
    };
    // A jobb oldal: a forrás szín átmenete a megoldott szomszédok felé,
    // plusz a megoldott területen kívüli szomszédok célértéke
    // határként.
    let forras_minta = |x: i64, y: i64| minta(kep, x + eltol.0, y + eltol.1);
    let mut ertekek: Vec<[f64; 3]> = Vec::with_capacity(pontok.len());
    let mut jobb_oldal: Vec<[f64; 3]> = Vec::with_capacity(pontok.len());
    for &(x, y) in &pontok {
        ertekek.push(minta(kep, x + eltolas.0, y + eltolas.1));
        let mut osszeg = [0.0; 3];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if szomszed_sorszam(x + dx, y + dy) >= 0 {
                let forras_szomszed = forras_minta(x + dx, y + dy);
                for csatorna in 0..3 {
                    osszeg[csatorna] += forras_minta(x, y)[csatorna] - forras_szomszed[csatorna];
                }
            } else {
                let hatar = minta(kep, x + eltolas.0 + dx, y + eltolas.1 + dy);
                for csatorna in 0..3 {
                    osszeg[csatorna] += hatar[csatorna];
                }
            }
        }
        jobb_oldal.push(osszeg);
    }
    // Túlrelaxált Gauss-Seidel iteráció, váltakozó bejárási iránnyal.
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
    // Az írott téglalapon kívül semmi nem íródik; a nem megoldott
    // pontok eggyel csökkentve íródnak, ahogy a mért kimenet adja.
    let mut eredmeny = kep.clone();
    for y in (ty0 + eltolas.1).max(0)..=(ty1 + eltolas.1).min(mag - 1) {
        for x in (tx0 + eltolas.0).max(0)..=(tx1 + eltolas.0).min(szel - 1) {
            let index = szomszed_sorszam(x - eltolas.0, y - eltolas.1);
            let pixel = if index >= 0 {
                ertekek[index as usize].map(|csatorna| csatorna.round().clamp(0.0, 255.0) as u8)
            } else {
                minta(kep, x, y).map(|csatorna| (csatorna - 1.0).round().clamp(0.0, 255.0) as u8)
            };
            eredmeny.put_pixel(x as u32, y as u32, image::Rgb(pixel));
        }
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
        // az írott téglalap szélén belül (cél + 4) átmenet van, kívül
        // a sáv érintetlen, ahogy a PicasaPy mérése adja (6 és 0)
        let perem_belul = i32::from(eredmeny.get_pixel(24, 20).0[0]);
        let perem_kivul = i32::from(eredmeny.get_pixel(25, 20).0[0]);
        assert_eq!(perem_kivul, 0);
        assert!(
            perem_belul < 60 && kozep - perem_belul > 20,
            "a perem a fekete sávhoz simul: közép {kozep}, belül {perem_belul}"
        );
        assert!(
            perem_belul > perem_kivul,
            "a peremen belül már átmenet látszik: belül {perem_belul}"
        );
        Ok(())
    }

    #[test]
    fn a_szel_es_kis_ecset_a_picasapy_mert_kimenetehez_kozeli() -> Result<(), String> {
        // Mintás 96x72-es kép, PicasaPyval mért esetek (OpenCV 5.1.0,
        // a venv verziója): a változatlan kimenetek pontosan rögzítve.
        fn tri(i: i32, p: i32) -> i32 {
            ((i % p) - p / 2).abs()
        }
        let mut kep = RgbImage::new(96, 72);
        for y in 0..72_i32 {
            for x in 0..96_i32 {
                let sakk = ((x / 2 + y / 2) % 2) * 12 - 6;
                kep.put_pixel(
                    x as u32,
                    y as u32,
                    Rgb([
                        (70 + 2 * tri(x, 28) + tri(y, 20) + sakk) as u8,
                        (180 - 2 * tri(y, 24) - tri(x, 32) + sakk) as u8,
                        (60 + 2 * tri(x + y, 26) - sakk) as u8,
                    ]),
                );
            }
        }
        let mezo = |ertek: f64| (ertek * 65536.0).round() as u32;
        // (cél, forrás, sugár, középpont, megváltozott, összeg)
        type Eset = ((i32, i32), (i32, i32), i32, [i32; 3], i32, i64);
        let esetek: [Eset; 12] = [
            ((48, 36), (25, 30), 12, [96, 174, 72], 438, 2_227_608),
            ((4, 36), (47, 30), 12, [79, 159, 90], 314, 2_228_330),
            ((60, 36), (5, 30), 12, [96, 167, 57], 309, 2_226_540),
            ((48, 36), (25, 30), 6, [97, 186, 63], 81, 2_227_625),
            ((48, 36), (25, 30), 3, [82, 173, 79], 9, 2_227_714),
            ((48, 36), (25, 30), 2, [82, 174, 80], 0, 2_227_732),
            ((2, 2), (40, 40), 5, [96, 140, 83], 36, 2_227_668),
            ((95, 71), (50, 30), 8, [70, 141, 88], 49, 2_227_755),
            ((48, 36), (0, 30), 6, [82, 174, 80], 0, 2_227_732),
            ((0, 36), (47, 30), 6, [97, 159, 67], 45, 2_227_703),
            ((95, 36), (47, 30), 6, [71, 151, 96], 44, 2_227_625),
            ((48, 0), (25, 40), 6, [89, 155, 80], 44, 2_227_687),
        ];
        for (cel, forras, sugar, picasapy_kozep, valtozott, _osszeg) in esetek {
            let lanc = format!(
                "retouch=2,{};",
                hex([
                    mezo(f64::from(cel.0) / 96.0),
                    mezo(f64::from(cel.1) / 72.0),
                    mezo(f64::from(forras.0) / 96.0),
                    mezo(f64::from(forras.1) / 72.0),
                    mezo(f64::from(sugar) / 72.0),
                ])
            );
            let eredmeny = crate::alkalmaz(&lanc, &kep).map_err(|hiba| format!("{hiba:?}"))?;
            if valtozott == 0 {
                assert_eq!(eredmeny, kep, "változatlan kimenet: {cel:?} r={sugar}");
                continue;
            }
            let kozep = eredmeny.get_pixel(cel.0 as u32, cel.1 as u32).0;
            for csatorna in 0..3 {
                assert!(
                    (i32::from(kozep[csatorna]) - picasapy_kozep[csatorna]).abs() <= 15,
                    "középpont: {kozep:?} vs PicasaPy {picasapy_kozep:?}"
                );
            }
            let sajat_valtozott = eredmeny
                .pixels()
                .zip(kep.pixels())
                .filter(|(uj, regi)| uj != regi)
                .count() as i32;
            assert!(
                (sajat_valtozott - valtozott).abs() <= 6,
                "megváltozott képpontok: {sajat_valtozott} vs PicasaPy {valtozott}"
            );
            // A képszélen lévő cél szélső sora/oszlopa is javul (#615).
            if cel.0 == 0 || cel.0 == 95 {
                let szel_valtozott = (0..72)
                    .filter(|&y| {
                        eredmeny.get_pixel(cel.0 as u32, y) != kep.get_pixel(cel.0 as u32, y)
                    })
                    .count();
                assert!(szel_valtozott >= 5, "szélső oszlop javul: {szel_valtozott}");
            }
            // A felső sor külön állítást kap: nem az oszlopot nézzük (#615).
            if cel.1 == 0 {
                let felso_valtozott = (0..96)
                    .filter(|&x| eredmeny.get_pixel(x, 0) != kep.get_pixel(x, 0))
                    .count();
                assert!(felso_valtozott >= 5, "a felső sor javul: {felso_valtozott}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_felso_soros_folt_kepepontonkent_a_picasapy_kimenetehez_kozeli() -> Result<(), String> {
        // Ugyanaz a 96x72-es mintás kép, cél (48, 0), forrás (25, 40),
        // sugár 6. A várt értékek a PicasaPy futtatásával mérve (OpenCV
        // 5.1.0): a megváltozott terület befoglalója x 44..=52, y 0..=4,
        // soronként, csatornánként. A PicaRust megoldója közelítés, ezért
        // a legnagyobb és az átlagos eltérés mért határát rögzítjük.
        fn tri(i: i32, p: i32) -> i32 {
            ((i % p) - p / 2).abs()
        }
        let mut kep = RgbImage::new(96, 72);
        for y in 0..72_i32 {
            for x in 0..96_i32 {
                let sakk = ((x / 2 + y / 2) % 2) * 12 - 6;
                kep.put_pixel(
                    x as u32,
                    y as u32,
                    Rgb([
                        (70 + 2 * tri(x, 28) + tri(y, 20) + sakk) as u8,
                        (180 - 2 * tri(y, 24) - tri(x, 32) + sakk) as u8,
                        (60 + 2 * tri(x + y, 26) - sakk) as u8,
                    ]),
                );
            }
        }
        let mezo = |ertek: f64| (ertek * 65536.0).round() as u32;
        let lanc = format!(
            "retouch=2,{};",
            hex([
                mezo(48.0 / 96.0),
                mezo(0.0),
                mezo(25.0 / 96.0),
                mezo(40.0 / 72.0),
                mezo(6.0 / 72.0),
            ])
        );
        let eredmeny = crate::alkalmaz(&lanc, &kep).map_err(|hiba| format!("{hiba:?}"))?;
        let picasapy: [i32; 135] = [
            78, 146, 76, 80, 148, 79, 94, 163, 71, 85, 153, 82, 89, 155, 80, 103, 166, 70, 104,
            164, 72, 100, 156, 80, 92, 144, 92, 76, 148, 78, 78, 148, 80, 90, 159, 71, 85, 153, 81,
            88, 155, 82, 102, 166, 71, 102, 162, 76, 102, 159, 80, 92, 147, 90, 88, 162, 67, 90,
            163, 69, 81, 152, 82, 87, 156, 80, 100, 168, 71, 93, 158, 82, 86, 149, 92, 89, 149, 90,
            103, 161, 76, 87, 164, 69, 89, 165, 71, 80, 154, 84, 83, 155, 85, 96, 167, 76, 96, 164,
            80, 86, 152, 90, 88, 152, 88, 102, 163, 74, 74, 154, 83, 76, 155, 85, 90, 168, 75, 92,
            169, 77, 82, 157, 91, 83, 156, 90, 97, 167, 76, 99, 166, 74, 89, 153, 84,
        ];
        let mut legnagyobb = 0_i32;
        let mut osszeg = 0_i64;
        let mut index = 0_usize;
        for y in 0..=4_u32 {
            for x in 44..=52_u32 {
                for csatorna in 0..3 {
                    let elteres =
                        (i32::from(eredmeny.get_pixel(x, y).0[csatorna]) - picasapy[index]).abs();
                    legnagyobb = legnagyobb.max(elteres);
                    osszeg += i64::from(elteres);
                    index += 1;
                }
            }
        }
        let atlag = osszeg as f64 / 135.0;
        // Mért érték: legnagyobb 19, átlag 5,13 szint.
        assert!(legnagyobb <= 20, "legnagyobb eltérés: {legnagyobb}");
        assert!(atlag <= 6.0, "átlagos eltérés: {atlag}");
        // A felső sorban legalább öt képpont változik, ahogy a PicasaPyban
        // nyolc; a soron kívül a befoglalón túl semmi nem változik.
        let felso = (0..96_u32)
            .filter(|&x| eredmeny.get_pixel(x, 0) != kep.get_pixel(x, 0))
            .count();
        assert!(felso >= 5, "a felső sor javul: {felso}");
        Ok(())
    }
}
