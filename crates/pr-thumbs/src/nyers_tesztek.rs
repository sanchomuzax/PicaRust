//! Az előnézet nélküli nyers kép megnyitásának próbái (#1025).
use super::demozaikol;
type Bejegyzes = (u16, u16, u32, Vec<u8>);
fn rovid(ertekek: &[u16]) -> Bejegyzes {
    let bajtok = ertekek.iter().flat_map(|e| e.to_le_bytes()).collect();
    (0, 3, ertekek.len() as u32, bajtok)
}
fn hosszu(ertekek: &[u32]) -> Bejegyzes {
    let bajtok = ertekek.iter().flat_map(|e| e.to_le_bytes()).collect();
    (0, 4, ertekek.len() as u32, bajtok)
}
fn tort(ertekek: &[(u32, u32)]) -> Bejegyzes {
    let bajtok = ertekek
        .iter()
        .flat_map(|(szamlalo, nevezo)| [szamlalo.to_le_bytes(), nevezo.to_le_bytes()].concat())
        .collect();
    (0, 5, ertekek.len() as u32, bajtok)
}
fn elojeles_tort(ertekek: &[(i32, i32)]) -> Bejegyzes {
    let bajtok = ertekek
        .iter()
        .flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat())
        .collect();
    (0, 10, ertekek.len() as u32, bajtok)
}
fn cimke(mut bejegyzes: Bejegyzes, cimke: u16) -> Bejegyzes {
    bejegyzes.0 = cimke;
    bejegyzes
}

fn tiff(mut bejegyzesek: Vec<Bejegyzes>, resz_cimke: u16, reszek: &[Vec<u8>]) -> Vec<u8> {
    let darab = bejegyzesek.len() + 1;
    let ifd_vege = 8 + 2 + darab * 12 + 4;
    let kulso: usize = bejegyzesek
        .iter()
        .map(|b| if b.3.len() > 4 { b.3.len() } else { 0 })
        .sum::<usize>()
        + if reszek.len() > 1 {
            reszek.len() * 4
        } else {
            0
        };
    let kep_kezdet = ifd_vege + kulso;
    let mut eltolas = kep_kezdet;
    let mut helyek = Vec::new();
    for resz in reszek {
        helyek.push(eltolas as u32);
        eltolas += resz.len();
    }
    bejegyzesek.push(cimke(hosszu(&helyek), resz_cimke));
    bejegyzesek.sort_by_key(|bejegyzes| bejegyzes.0);
    let mut ki = b"II*\0".to_vec();
    ki.extend(8_u32.to_le_bytes());
    ki.extend((darab as u16).to_le_bytes());
    let mut kulso_hely = ifd_vege;
    let mut kulso_bajtok: Vec<u8> = Vec::new();
    for (cimke, tipus, mennyiseg, bajtok) in &bejegyzesek {
        ki.extend(cimke.to_le_bytes());
        ki.extend(tipus.to_le_bytes());
        ki.extend(mennyiseg.to_le_bytes());
        if bajtok.len() <= 4 {
            let mut hely = [0_u8; 4];
            hely[..bajtok.len()].copy_from_slice(bajtok);
            ki.extend(hely);
        } else {
            ki.extend((kulso_hely as u32).to_le_bytes());
            kulso_hely += bajtok.len();
            kulso_bajtok.extend(bajtok);
        }
    }
    ki.extend(0_u32.to_le_bytes());
    ki.extend(kulso_bajtok);
    for resz in reszek {
        ki.extend(resz);
    }
    ki
}

fn alap(szel: u32, mag: u32) -> Vec<Bejegyzes> {
    vec![
        cimke(hosszu(&[szel]), 256),
        cimke(hosszu(&[mag]), 257),
        cimke(rovid(&[16]), 258),
        cimke(rovid(&[1]), 259),
        cimke(rovid(&[32803]), 262),
        cimke(rovid(&[1]), 277),
        cimke(hosszu(&[mag]), 278),
        cimke(rovid(&[2, 2]), 33421),
        (33422, 1, 4, vec![0, 1, 1, 2]),
    ]
}

fn mintak(ertekek: &[u16]) -> Vec<u8> {
    ertekek.iter().flat_map(|e| e.to_le_bytes()).collect()
}

#[test]
fn az_elonezet_nelkuli_nyers_kep_demozaikolva_nyilik_meg_1025() -> Result<(), String> {
    let mut ertekek = vec![0_u16; 16];
    for y in 0..4 {
        for x in 0..4 {
            if x % 2 == 0 && y % 2 == 0 {
                ertekek[y * 4 + x] = u16::MAX;
            }
        }
    }
    let bajtok = tiff(alap(4, 4), 273, &[mintak(&ertekek)]);
    let (kep, _) = demozaikol(&bajtok)?;
    assert_eq!(kep.dimensions(), (4, 4));
    assert_eq!(kep.get_pixel(1, 1).0, [255, 0, 0]);
    assert_eq!(kep.get_pixel(2, 2).0, [255, 0, 0]);
    Ok(())
}

#[test]
fn a_fekete_es_feher_szint_es_a_feheregyensuly_szamit_1025() -> Result<(), String> {
    let mut bejegyzesek = alap(4, 4);
    bejegyzesek.push(cimke(hosszu(&[1000]), 50714));
    bejegyzesek.push(cimke(hosszu(&[11000]), 50717));
    bejegyzesek.push(cimke(tort(&[(1, 2), (1, 1), (1, 4)]), 50728));
    let bajtok = tiff(bejegyzesek, 273, &[mintak(&[3000_u16; 16])]);
    let (kep, _) = demozaikol(&bajtok)?;
    let [piros, zold, kek] = kep.get_pixel(1, 1).0;
    assert!(kek > piros && piros > zold, "sorrend: {piros} {zold} {kek}");
    let mut bejegyzesek = alap(2, 2);
    bejegyzesek.push(cimke(hosszu(&[1000]), 50714));
    bejegyzesek.push(cimke(hosszu(&[11000]), 50717));
    let bajtok = tiff(bejegyzesek, 273, &[mintak(&[1000, 11000, 11000, 1000])]);
    let (kep, _) = demozaikol(&bajtok)?;
    assert_eq!(kep.get_pixel(0, 0).0[0], 0);
    assert_eq!(kep.get_pixel(0, 0).0[1], 255);
    Ok(())
}

#[test]
fn a_csomagolt_12_bites_es_a_csempes_nyers_kep_is_nyilik_1025() -> Result<(), String> {
    let mut bejegyzesek = alap(4, 2);
    bejegyzesek[2] = cimke(rovid(&[12]), 258);
    let csomagolt = |ertekek: [u16; 4]| -> Vec<u8> {
        let mut ki = Vec::new();
        let mut puffer = 0_u32;
        let mut bitek = 0;
        for ertek in ertekek {
            puffer = (puffer << 12) | u32::from(ertek);
            bitek += 12;
            while bitek >= 8 {
                bitek -= 8;
                ki.push((puffer >> bitek) as u8);
            }
        }
        ki
    };
    let sor1 = csomagolt([4095, 0, 4095, 0]);
    let sor2 = csomagolt([0, 0, 0, 0]);
    let bajtok = tiff(bejegyzesek, 273, &[[sor1, sor2].concat()]);
    let (kep, _) = demozaikol(&bajtok)?;
    assert_eq!(kep.get_pixel(1, 1).0, [255, 0, 0]);
    let mut bejegyzesek = alap(4, 4);
    bejegyzesek.push(cimke(hosszu(&[2]), 322));
    bejegyzesek.push(cimke(hosszu(&[2]), 323));
    let csempe = mintak(&[32768_u16; 4]);
    let bajtok = tiff(
        bejegyzesek,
        324,
        &[csempe.clone(), csempe.clone(), csempe.clone(), csempe],
    );
    let (kep, _) = demozaikol(&bajtok)?;
    let [piros, zold, kek] = kep.get_pixel(2, 2).0;
    assert_eq!((piros, zold), (zold, kek));
    assert!(piros > 180, "középszürke gamma után: {piros}");
    Ok(())
}

#[test]
fn a_linearis_rgb_nyers_terkep_es_a_tajolas_mukodik_1025() -> Result<(), String> {
    let bejegyzesek = vec![
        cimke(hosszu(&[2]), 256),
        cimke(hosszu(&[1]), 257),
        cimke(rovid(&[16]), 258),
        cimke(rovid(&[1]), 259),
        cimke(rovid(&[34892]), 262),
        cimke(rovid(&[6]), 274),
        cimke(rovid(&[3]), 277),
        cimke(hosszu(&[1]), 278),
    ];
    let bajtok = tiff(
        bejegyzesek,
        273,
        &[mintak(&[u16::MAX, 0, 0, 0, u16::MAX, 0])],
    );
    let (kep, tajolas) = demozaikol(&bajtok)?;
    assert_eq!(kep.get_pixel(0, 0).0, [255, 0, 0]);
    assert_eq!(kep.get_pixel(1, 0).0, [0, 255, 0]);
    assert_eq!(tajolas, image::metadata::Orientation::Rotate90);
    Ok(())
}

#[test]
fn a_tomoritett_es_a_nem_tiff_nyers_fajl_okot_nevez_meg_1025() -> Result<(), String> {
    let mut bejegyzesek = alap(4, 4);
    bejegyzesek[3] = cimke(rovid(&[7]), 259);
    let bajtok = tiff(bejegyzesek, 273, &[mintak(&[0_u16; 16])]);
    let hiba = demozaikol(&bajtok)
        .err()
        .ok_or("tömörített kép nem nyílhat")?;
    assert!(hiba.contains("tömörített"), "{hiba}");
    let hiba = demozaikol(b"nem kep")
        .err()
        .ok_or("hibás fájl nem nyílhat")?;
    assert!(hiba.contains("nem TIFF"), "{hiba}");
    Ok(())
}

#[test]
fn az_elonezet_nelkuli_dng_a_megnyitasi_uton_is_kepet_ad_1025() -> Result<(), String> {
    let mappa = std::env::temp_dir().join(format!("picarust-1025-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let ut = mappa.join("elonezet_nelkul.dng");
    let bajtok = tiff(alap(4, 4), 273, &[mintak(&[32768_u16; 16])]);
    std::fs::write(&ut, bajtok).map_err(|hiba| hiba.to_string())?;
    let kep = crate::belyegkep::dekodol_tajolva(&ut, 144);
    let _ = std::fs::remove_dir_all(&mappa);
    assert_eq!(kep?.dimensions(), (4, 4));
    Ok(())
}

fn ifd0_hozza(mut bajtok: Vec<u8>, mut bejegyzesek: Vec<Bejegyzes>) -> Vec<u8> {
    let hely = bajtok.len();
    bejegyzesek.push(cimke(hosszu(&[8]), 330));
    bejegyzesek.sort_by_key(|bejegyzes| bejegyzes.0);
    let darab = bejegyzesek.len();
    bajtok[4..8].copy_from_slice(&(hely as u32).to_le_bytes());
    bajtok.extend((darab as u16).to_le_bytes());
    let mut eltolas = hely + 2 + darab * 12 + 4;
    let mut kulso: Vec<u8> = Vec::new();
    for (cimke, tipus, mennyiseg, ertek) in &bejegyzesek {
        bajtok.extend(cimke.to_le_bytes());
        bajtok.extend(tipus.to_le_bytes());
        bajtok.extend(mennyiseg.to_le_bytes());
        if ertek.len() <= 4 {
            let mut sor = [0_u8; 4];
            sor[..ertek.len()].copy_from_slice(ertek);
            bajtok.extend(sor);
        } else {
            bajtok.extend((eltolas as u32).to_le_bytes());
            eltolas += ertek.len();
            kulso.extend(ertek);
        }
    }
    bajtok.extend(0_u32.to_le_bytes());
    bajtok.extend(kulso);
    bajtok
}

#[test]
fn a_semleges_pont_es_a_matrix_az_ifd0_ban_is_megtalalhato_1025() -> Result<(), String> {
    let mut bejegyzesek = alap(4, 4);
    bejegyzesek.push(cimke(hosszu(&[1000]), 50714));
    bejegyzesek.push(cimke(hosszu(&[11000]), 50717));
    let nyers = tiff(bejegyzesek, 273, &[mintak(&[3000_u16; 16])]);
    let bajtok = ifd0_hozza(nyers, vec![cimke(tort(&[(1, 2), (1, 1), (1, 4)]), 50728)]);
    let (kep, _) = demozaikol(&bajtok)?;
    let [piros, zold, kek] = kep.get_pixel(1, 1).0;
    assert!(kek > piros && piros > zold, "sorrend: {piros} {zold} {kek}");
    // Mátrix csak az IFD0-ban, dcraw normálása.
    let mut matrix = [(0, 1); 9];
    matrix[0] = (2, 1);
    matrix[4] = (1, 1);
    matrix[8] = (1, 1);
    let szurke = tiff(alap(4, 4), 273, &[mintak(&[32768_u16; 16])]);
    let bajtok = ifd0_hozza(szurke, vec![cimke(elojeles_tort(&matrix), 50721)]);
    let (kep, _) = demozaikol(&bajtok)?;
    let [piros, zold, kek] = kep.get_pixel(1, 1).0;
    assert_eq!((piros, zold), (zold, kek), "semleges: {piros} {zold} {kek}");
    let ertekek: Vec<u16> = (0..16)
        .map(|hely| match (hely % 2, hely / 4 % 2) {
            (0, 0) => u16::MAX,
            (1, 1) => 0,
            _ => 32768,
        })
        .collect();
    let szines = tiff(alap(4, 4), 273, &[mintak(&ertekek)]);
    let bajtok = ifd0_hozza(szines, vec![cimke(elojeles_tort(&matrix), 50721)]);
    let (kep, _) = demozaikol(&bajtok)?;
    let [piros, zold, kek] = kep.get_pixel(1, 1).0;
    assert_eq!((piros, kek), (0, 0), "színes: {piros} {zold} {kek}");
    assert!((140..=165).contains(&zold), "normált zöld: {zold}");
    Ok(())
}

#[test]
fn az_utolso_rovidebb_csik_csak_a_hatralevo_sorokat_olvassa_1025() -> Result<(), String> {
    let mut bejegyzesek = alap(4, 5);
    bejegyzesek[6] = cimke(hosszu(&[2]), 278);
    let csikok = [
        mintak(&[u16::MAX, 0, 0, 0, 0, 0, 0, 0]),
        mintak(&[0; 8]),
        mintak(&[u16::MAX, 0, u16::MAX, 0]),
    ];
    let bajtok = tiff(bejegyzesek, 273, &csikok);
    let (kep, _) = demozaikol(&bajtok)?;
    assert_eq!(kep.dimensions(), (4, 5));
    assert_eq!(kep.get_pixel(1, 4).0, [255, 0, 0]);
    Ok(())
}
