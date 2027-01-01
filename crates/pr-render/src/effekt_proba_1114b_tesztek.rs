//! A négy próba fájl maradék esetei a PicasaPy futtatásából (#1114). A várt
//! értékeket a generáló szkript által írt elvárásfájl adja, a próba azt olvassa.
use image::{Rgb, RgbImage};
const ELVARAS: &str = include_str!("../tests/effekt_proba_1114b_elvaras.txt");
fn rekordok() -> Vec<Vec<String>> {
    ELVARAS
        .lines()
        .map(|sor| sor.split_whitespace().map(str::to_owned).collect())
        .collect()
}
// Hiányos elvárásfájlnál a próba bukjon, ne nulla esettel legyen zöld.
fn darab(rekordok: &[Vec<String>], cimke: &str) -> usize {
    rekordok.iter().filter(|r| r[0] == cimke).count()
}
fn egy<'a>(rekordok: &'a [Vec<String>], cimke: &str) -> Result<&'a Vec<String>, String> {
    rekordok
        .iter()
        .find(|r| r[0] == cimke)
        .ok_or_else(|| format!("hiányzó {cimke}"))
}
fn szam<T: std::str::FromStr>(szoveg: &str) -> Result<T, String> {
    szoveg.parse().map_err(|_| format!("hibás szám: {szoveg}"))
}
fn fnv1a64(bajtok: &[u8]) -> u64 {
    bajtok.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, bajt| {
        (hash ^ u64::from(*bajt)).wrapping_mul(0x100_0000_01b3)
    })
}
fn mintakep(szelesseg: u32, magassag: u32) -> RgbImage {
    RgbImage::from_fn(szelesseg, magassag, |x, y| {
        Rgb([
            ((x * 41 + y * 23 + 19) % 256) as u8,
            ((x * 13 + y * 67 + 83) % 256) as u8,
            ((x * 97 + y * 31 + 7) % 256) as u8,
        ])
    })
}
// test_focalzoom_kernel_3884 maradéka: sor végén maradó szélességek, kis kép
// szélső fókusszal, és a 16.16 mintavétel a mag kimenetén át mérve.
#[test]
fn fokuszzoom_sormaradek_szelso_fokusz_es_kis_kep_egyezik() -> Result<(), String> {
    let rekordok = rekordok();
    assert_eq!(darab(&rekordok, "mag3884b"), 18);
    for rekord in rekordok.iter().filter(|r| r[0] == "mag3884b") {
        let (szelesseg, magassag) = (szam::<u32>(&rekord[1])?, szam::<u32>(&rekord[2])?);
        let kep = mintakep(szelesseg, magassag);
        let (x, y, impact) = (
            szam::<f64>(&rekord[3])?,
            szam::<f64>(&rekord[4])?,
            szam::<f64>(&rekord[5])?,
        );
        let nyers = rekord[5].clone();
        let pixelek = super::zoom_elmosas(&kep, x, y, impact, Some(&nyers))
            .map_err(|hiba| format!("mag3884b: {hiba}"))?;
        assert_eq!(pixelek.len(), (szelesseg * magassag) as usize, "{rekord:?}");
        let bajtok: Vec<u8> = pixelek.iter().flat_map(|pixel| *pixel).collect();
        assert_eq!(
            fnv1a64(&bajtok),
            u64::from_str_radix(&rekord[6], 16).map_err(|_| "hibás szám".to_owned())?,
            "{rekord:?}"
        );
    }
    Ok(())
}
// test_noise_mt19937_3736 maradéka: szürke ág, tartomány vágás, csatorna
// maszk és hibás tartomány, a zaj réteg saját függvényén át.
#[test]
fn zaj_reteg_szurke_vagas_maszk_es_hibas_tartomany_egyezik() -> Result<(), String> {
    use super::super::_effekt_sixties::zaj_reteg;
    let rekordok = rekordok();
    let esetek: [(&str, Option<Vec<[u8; 3]>>); 3] = [
        ("zajszurke3736", zaj_reteg(6, 1, 30, 0.0, 180.0, true, 7)),
        ("zajvagott3736", zaj_reteg(6, 1, 30, 250.0, 300.0, false, 7)),
        ("zajmaszk3736", zaj_reteg(6, 1, 30, 0.0, 180.0, false, 5)),
    ];
    for (cimke, reteg) in esetek {
        let rekord = egy(&rekordok, cimke)?;
        let reteg = reteg.ok_or_else(|| format!("{cimke}: nincs réteg"))?;
        let kapott: Vec<u8> = if cimke == "zajszurke3736" {
            assert!(reteg.iter().all(|p| p[0] == p[1] && p[1] == p[2]));
            reteg.iter().map(|p| p[0]).collect()
        } else {
            reteg.iter().flat_map(|pixel| *pixel).collect()
        };
        assert_eq!(kapott.len(), rekord.len() - 1, "{cimke}");
        for (index, ertek) in kapott.iter().enumerate() {
            assert_eq!(*ertek, szam::<u8>(&rekord[index + 1])?, "{cimke} {index}");
        }
    }
    let rekord = egy(&rekordok, "zajszelek3736")?;
    let reteg = zaj_reteg(50, 40, 5, 235.0, 255.0, true, 7)
        .ok_or_else(|| "zajszelek3736: nincs réteg".to_owned())?;
    let bajtok: Vec<u8> = reteg.iter().flat_map(|pixel| *pixel).collect();
    assert_eq!(bajtok.iter().min().copied(), Some(szam::<u8>(&rekord[1])?));
    assert_eq!(bajtok.iter().max().copied(), Some(szam::<u8>(&rekord[2])?));
    assert_eq!(
        fnv1a64(&bajtok),
        u64::from_str_radix(&rekord[3], 16).map_err(|_| "hibás szám".to_owned())?
    );
    assert_eq!(darab(&rekordok, "zaj700b"), 2);
    for rekord in rekordok.iter().filter(|r| r[0] == "zaj700b") {
        let szurke = szam::<u8>(&rekord[1])? == 1;
        let reteg = zaj_reteg(28, 25, 7, 10.0, 30.0, szurke, 7)
            .ok_or_else(|| "zaj700b: nincs réteg".to_owned())?;
        let bajtok: Vec<u8> = reteg.iter().flat_map(|pixel| *pixel).collect();
        assert_eq!(
            fnv1a64(&bajtok),
            u64::from_str_radix(&rekord[2], 16).map_err(|_| "hibás szám".to_owned())?,
            "{rekord:?}"
        );
    }
    assert_eq!(darab(&rekordok, "zajhibas3736"), 2);
    for rekord in rekordok.iter().filter(|r| r[0] == "zajhibas3736") {
        let (also, felso) = (szam::<f64>(&rekord[1])?, szam::<f64>(&rekord[2])?);
        assert_eq!(rekord[3], "hiba", "{rekord:?}");
        assert!(
            zaj_reteg(2, 2, 1, also, felso, true, 7).is_none(),
            "{rekord:?}"
        );
    }
    Ok(())
}
// A jelölő sáv mért középvonala a valódi lánc kimenetében, a PicasaPy
// próba módszerével: gradiens háttér, enyhe sáv, különbség profil.
fn forras(sav: Option<bool>) -> RgbImage {
    RgbImage::from_fn(80, 60, |x, y| {
        let fuggoleges = 30.0_f32 + (220.0 - 30.0) * y as f32 / 59.0;
        let vizszintes = -20.0_f32 + 40.0 * x as f32 / 79.0;
        let mut szurke = (fuggoleges + vizszintes).clamp(0.0, 255.0) as u8;
        let jelolt = match sav {
            Some(true) => (22..25).contains(&y),
            Some(false) => (30..33).contains(&x),
            None => false,
        };
        if jelolt {
            szurke = (i16::from(szurke) + 18).clamp(0, 255) as u8;
        }
        Rgb([szurke, szurke, szurke])
    })
}
fn profil_kozep(profil: &[f64]) -> f64 {
    let mut rendezett = profil.to_vec();
    rendezett.sort_by(|a, b| a.total_cmp(b));
    let hely = 0.6 * (rendezett.len() - 1) as f64;
    let also = hely.floor() as usize;
    let felso = hely.ceil() as usize;
    let kuszob = rendezett[also] + (rendezett[felso] - rendezett[also]) * (hely - also as f64);
    let (mut suly_osszeg, mut hely_osszeg) = (0.0, 0.0);
    for (index, ertek) in profil.iter().enumerate() {
        let suly = (ertek - kuszob).max(0.0);
        suly_osszeg += suly;
        hely_osszeg += index as f64 * suly;
    }
    hely_osszeg / suly_osszeg
}
fn mert_kozepvonal(lanc: &str, vizszintes: bool) -> Result<f64, String> {
    let vel = crate::alkalmaz(lanc, &forras(Some(vizszintes)))
        .map_err(|hiba| format!("{lanc}: {hiba}"))?;
    let nelkul = crate::alkalmaz(lanc, &forras(None)).map_err(|hiba| format!("{lanc}: {hiba}"))?;
    assert_eq!(vel.dimensions(), nelkul.dimensions(), "{lanc}");
    let (szelesseg, magassag) = vel.dimensions();
    let mut profil = vec![0.0_f64; if vizszintes { magassag } else { szelesseg } as usize];
    for y in 0..magassag {
        for x in 0..szelesseg {
            let elteres: f64 = (0..3)
                .map(|csatorna| {
                    (f64::from(vel.get_pixel(x, y)[csatorna])
                        - f64::from(nelkul.get_pixel(x, y)[csatorna]))
                    .abs()
                })
                .sum();
            profil[if vizszintes { y } else { x } as usize] += elteres;
        }
    }
    Ok(profil_kozep(&profil))
}
// test_keret_geometria_3166 maradéka: a jelölők helye, az eltolás és a kép
// elhelyezése a keretes kimenetben, a geometria mátrixával együtt.
#[test]
fn keret_jelolok_helye_eltolas_es_elhelyezes_egyezik() -> Result<(), String> {
    use crate::geometria::{lepes_matrixa, lepes_merete, szorzat, AZONOSSAG};
    let rekordok = rekordok();
    let lancok = [
        "Border=1,20,5,0,000000,ffffff,0",
        "MuseumMatte=1,25,40,1a0e03,f0eae4",
        "DropShadow=1,4,90,10,000000,ffffff,30",
        "Polaroid=1,5,e2e2e2",
        "Cinemascope=1",
        "RoundedEdges=1",
    ];
    assert_eq!(darab(&rekordok, "keretgeo3166"), 6);
    for rekord in rekordok.iter().filter(|r| r[0] == "keretgeo3166") {
        let lanc = lancok[szam::<usize>(&rekord[1])?];
        let mut meret = (80_u32, 60_u32);
        let mut matrix = AZONOSSAG;
        for lepes in crate::lanc::ertelmez(lanc).lepesek {
            let uj_meret = lepes_merete(&lepes, meret);
            matrix = szorzat(lepes_matrixa(&lepes, meret, uj_meret), matrix);
            meret = uj_meret;
        }
        assert_eq!(
            meret,
            (szam::<u32>(&rekord[2])?, szam::<u32>(&rekord[3])?),
            "{lanc}"
        );
        for index in 0..6 {
            let vart = szam::<f64>(&rekord[4 + index])?;
            assert!((matrix[index] - vart).abs() < 1e-9, "{lanc} matrix {index}");
        }
        // A kép elhelyezése a mátrixból: középpont, méret arány és szög.
        let (a, b, c, d, e, f) = (
            matrix[0], matrix[1], matrix[2], matrix[3], matrix[4], matrix[5],
        );
        let kozep_x = (a * 40.0 + b * 30.0 + c) / f64::from(meret.0);
        let kozep_y = (d * 40.0 + e * 30.0 + f) / f64::from(meret.1);
        let hely = [
            kozep_x,
            kozep_y,
            80.0 * a.hypot(d) / f64::from(meret.0),
            60.0 * b.hypot(e) / f64::from(meret.1),
            d.atan2(a).to_degrees(),
        ];
        for index in 0..5 {
            let vart = szam::<f64>(&rekord[10 + index])?;
            assert!((hely[index] - vart).abs() < 1e-9, "{lanc} hely {index}");
        }
        // A jelölő sávok mért helye a valódi kimenetben, a PicasaPy mérésével.
        let mert_x = mert_kozepvonal(lanc, false)?;
        let mert_y = mert_kozepvonal(lanc, true)?;
        assert!(
            (mert_x - szam::<f64>(&rekord[15])?).abs() <= 1.5,
            "{lanc} x"
        );
        assert!(
            (mert_y - szam::<f64>(&rekord[16])?).abs() <= 1.5,
            "{lanc} y"
        );
    }
    let kulon = [
        "Border=1,20,5,0,000000,ffffff,0;Border=1,10,0,0,000000,ffffff,0",
        "sepia=1;",
        "",
        "crop64=1,3fff3fffbfffbfff;Border=1,20,5,0,000000,ffffff,0",
    ];
    assert_eq!(darab(&rekordok, "keretkulon3166"), 4);
    for rekord in rekordok.iter().filter(|r| r[0] == "keretkulon3166") {
        let lanc = kulon[szam::<usize>(&rekord[1])?];
        let mut meret = (80_u32, 60_u32);
        let mut matrix = AZONOSSAG;
        for lepes in crate::lanc::ertelmez(lanc).lepesek {
            let uj_meret = lepes_merete(&lepes, meret);
            matrix = szorzat(lepes_matrixa(&lepes, meret, uj_meret), matrix);
            meret = uj_meret;
        }
        assert_eq!(
            meret,
            (szam::<u32>(&rekord[2])?, szam::<u32>(&rekord[3])?),
            "{lanc}"
        );
        for index in 0..6 {
            let vart = szam::<f64>(&rekord[4 + index])?;
            assert!((matrix[index] - vart).abs() < 1e-9, "{lanc} matrix {index}");
        }
    }
    assert_eq!(darab(&rekordok, "polaroid3166"), 4);
    for rekord in rekordok.iter().filter(|r| r[0] == "polaroid3166") {
        let lanc = format!("Polaroid=1,{},e2e2e2", rekord[1]);
        let lepesek = crate::lanc::ertelmez(&lanc).lepesek;
        let lepes = lepesek.first().ok_or_else(|| "hiányzó lépés".to_owned())?;
        let meret = lepes_merete(lepes, (400, 300));
        assert_eq!(
            meret,
            (szam::<u32>(&rekord[2])?, szam::<u32>(&rekord[3])?),
            "{lanc}"
        );
        let matrix = lepes_matrixa(lepes, (400, 300), meret);
        for index in 0..6 {
            let vart = szam::<f64>(&rekord[4 + index])?;
            assert!((matrix[index] - vart).abs() < 1e-9, "{lanc} matrix {index}");
        }
    }
    Ok(())
}
// test_glimmer_resize_4188 maradéka: a simított átméretezés, doboz és
// Mitchell ágban is, a PicasaPy futtatásának várt értékével.
#[test]
fn simitott_atmeretezes_doboz_es_mitchell_agban_egyezik() -> Result<(), String> {
    use super::super::_effekt_pixelate::atmeretez_dobozzal;
    let rekordok = rekordok();
    let rekord = egy(&rekordok, "simitott4188")?;
    let forras_kep = RgbImage::from_fn(2, 2, |x, y| {
        let ertek = [[0_u8, 60], [120, 255]][y as usize][x as usize];
        Rgb([ertek, ertek, ertek])
    });
    let kapott = atmeretez_dobozzal(&forras_kep, (3, 3));
    assert_eq!(kapott.dimensions(), (3, 3));
    for y in 0..3_u32 {
        for x in 0..3_u32 {
            assert_eq!(
                kapott.get_pixel(x, y)[0],
                szam::<u8>(&rekord[(y * 3 + x) as usize + 1])?,
                "simitott4188 {x} {y}"
            );
        }
    }
    assert_eq!(darab(&rekordok, "simitottmeret4188"), 8);
    for rekord in rekordok.iter().filter(|r| r[0] == "simitottmeret4188") {
        let (sw, sh, w, h) = (
            szam::<u32>(&rekord[1])?,
            szam::<u32>(&rekord[2])?,
            szam::<u32>(&rekord[3])?,
            szam::<u32>(&rekord[4])?,
        );
        let kep = RgbImage::from_fn(sw, sh, |x, y| {
            let alap = (y * sw + x) * 3;
            Rgb([
                (alap % 256) as u8,
                ((alap + 1) % 256) as u8,
                ((alap + 2) % 256) as u8,
            ])
        });
        let kapott = atmeretez_dobozzal(&kep, (w, h));
        assert_eq!(kapott.dimensions(), (w, h), "{rekord:?}");
        assert_eq!(
            fnv1a64(kapott.as_raw()),
            u64::from_str_radix(&rekord[5], 16).map_err(|_| "hibás szám".to_owned())?,
            "{rekord:?} első képpont {:?}",
            kapott.get_pixel(0, 0).0
        );
        for csatorna in 0..3 {
            assert_eq!(
                kapott.get_pixel(0, 0)[csatorna],
                szam::<u8>(&rekord[6 + csatorna])?,
                "{rekord:?} csatorna {csatorna}"
            );
        }
    }
    Ok(())
}
