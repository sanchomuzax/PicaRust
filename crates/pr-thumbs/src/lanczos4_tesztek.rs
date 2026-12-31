use super::*;

fn minta_kep(szelesseg: u32, magassag: u32) -> image::RgbImage {
    image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
        image::Rgb([
            ((x * 7 + y * 13) % 256) as u8,
            ((x * 3 + y * 29) % 256) as u8,
            ((x * 17 + y * 5) % 256) as u8,
        ])
    })
}

/// A legnagyobb képponteltérés a PicasaPy futtatott kimenetétől.
fn legnagyobb_elteres(kapott: &image::RgbImage, vart: &[u8]) -> i32 {
    assert_eq!(kapott.as_raw().len(), vart.len(), "eltérő képméret");
    let legnagyobb = kapott
        .as_raw()
        .iter()
        .zip(vart)
        .map(|(kapott, vart)| (i32::from(*kapott) - i32::from(*vart)).abs())
        .max();
    legnagyobb.unwrap_or_default()
}

#[test]
fn a_suly_ismert_ertekei() {
    let esetek = [
        (0.0, 1.0),
        (0.5, 0.6203830132406946),
        (1.5, -0.16641523160350802),
        (2.5, 0.05990948337726289),
        (3.5, -0.012660877821238668),
    ];
    for (x, vart) in esetek {
        assert!((lanczos4_suly(x) - vart).abs() < 1e-12, "x={x}");
    }
    for x in [1.0, 2.0, 3.0] {
        assert!(lanczos4_suly(x).abs() < 1e-12, "egész helyen nulla: {x}");
    }
    for x in [4.0, 4.5, -7.25] {
        assert_eq!(lanczos4_suly(x), 0.0, "kívül nulla: {x}");
    }
    for x in [0.25, 0.5, 1.5, 2.5, 3.5] {
        assert_eq!(lanczos4_suly(-x), lanczos4_suly(x), "páros függvény: {x}");
    }
    for (be, ki) in [(16, 8), (12, 5), (4, 6), (16, 1)] {
        for sor in tengely_sulyok(be, ki) {
            let osszeg: f32 = sor.iter().map(|(_, suly)| suly).sum();
            assert!(
                (osszeg - 1.0).abs() < 1e-5,
                "a súlyok összege: {be} -> {ki}"
            );
        }
    }
}

#[test]
fn azonos_meret_valtozatlan_es_egyenletes_marad() -> Result<(), String> {
    let kep = minta_kep(16, 12);
    assert_eq!(lanczos4_kicsinyites(&kep, 16, 12), Some(kep));
    let egyenletes = image::RgbImage::from_pixel(64, 48, image::Rgb([137, 137, 137]));
    let kicsi = lanczos4_kicsinyites(&egyenletes, 16, 12)
        .ok_or("az egyenletes kép kicsinyítése nem sikerült")?;
    assert_eq!(kicsi.dimensions(), (16, 12));
    assert!(kicsi.pixels().all(|keppont| keppont.0 == [137, 137, 137]));
    // A bélyegkép útján sem változik az egyenletes kép, az előszűrés után sem.
    let nagy = image::RgbImage::from_pixel(800, 800, image::Rgb([42, 42, 42]));
    let uton = picasa_kicsinyites(&nagy, 100, 100).ok_or("a bélyegkép útja nem sikerült")?;
    assert!(uton.pixels().all(|keppont| keppont.0 == [42, 42, 42]));
    Ok(())
}

#[test]
fn harom_arany_a_picasapy_kimenetehez_merve() -> Result<(), String> {
    let kep = minta_kep(16, 12);
    for (szelesseg, magassag, vart) in [
        (8, 6, VART_MAG_8_6),
        (4, 3, VART_MAG_4_3),
        (5, 4, VART_MAG_5_4),
    ] {
        let kapott =
            lanczos4_kicsinyites(&kep, szelesseg, magassag).ok_or("a kicsinyítés nem sikerült")?;
        assert_eq!(kapott.dimensions(), (szelesseg, magassag));
        assert_eq!(
            legnagyobb_elteres(&kapott, vart),
            0,
            "{szelesseg}x{magassag}"
        );
    }
    Ok(())
}

#[test]
fn nagyitas_es_egy_keppont_a_picasapy_kimenetehez_merve() -> Result<(), String> {
    let nagy = lanczos4_kicsinyites(&minta_kep(4, 3), 6, 5).ok_or("a nagyítás nem sikerült")?;
    assert_eq!(nagy.dimensions(), (6, 5));
    assert_eq!(
        legnagyobb_elteres(&nagy, VART_MAG_NAGYITAS),
        0,
        "6x5 nagyítás"
    );
    let egy = lanczos4_kicsinyites(&minta_kep(16, 12), 1, 1)
        .ok_or("az egy képpontra kicsinyítés nem sikerült")?;
    assert_eq!(egy.dimensions(), (1, 1));
    assert_eq!(egy.as_raw().as_slice(), &[124, 106, 116]);
    Ok(())
}

#[test]
fn a_belyegkep_utja_a_picasapy_kimenetehez_merve() -> Result<(), String> {
    // 2x alatt területi átlag fut, pontos tört alakban számolva.
    let enyhe = picasa_kicsinyites(&minta_kep(16, 12), 12, 9).ok_or("az enyhe út nem sikerült")?;
    assert_eq!(enyhe.dimensions(), (12, 9));
    assert_eq!(legnagyobb_elteres(&enyhe, VART_UT_12_9), 0, "2x alatti sáv");
    // Pontosan 2x-nél csak a 16 csap magja felez, ez pontosan egyezik.
    let kettes = picasa_kicsinyites(&minta_kep(16, 12), 8, 6).ok_or("a 2x út nem sikerült")?;
    assert_eq!(legnagyobb_elteres(&kettes, VART_UT_8_6), 0, "pontosan 2x");
    // Legalább 2x-nél előszűrés is van, a cél a célméret kétszerese.
    let eloszurt =
        picasa_kicsinyites(&minta_kep(40, 30), 8, 6).ok_or("az előszűrt út nem sikerült")?;
    assert_eq!(eloszurt.dimensions(), (8, 6));
    assert_eq!(
        legnagyobb_elteres(&eloszurt, VART_UT_40_30),
        0,
        "előszűrt sáv"
    );
    // Nagyítás esetén a területi átlag ága fut, egy képpontos cél is készül.
    let nagyitott =
        picasa_kicsinyites(&minta_kep(4, 3), 6, 5).ok_or("a nagyítás útja nem sikerült")?;
    assert!(
        legnagyobb_elteres(&nagyitott, VART_UT_NAGYITAS) <= 1,
        "nagyítás"
    );
    let egy = picasa_kicsinyites(&minta_kep(40, 30), 1, 1).ok_or("az 1x1 út nem sikerült")?;
    assert_eq!(egy.dimensions(), (1, 1));
    assert_eq!(egy.as_raw().as_slice(), &[126, 124, 130], "1x1 cél");
    Ok(())
}

#[test]
fn kontroll_terulet_atlag_elbukik() -> Result<(), String> {
    // Kontroll mérés: a puszta területi átlag ugyanazon a mintán nem adja a bélyegkép-út
    // várt értékeit, a próba tehát a magot méri, nem üres.
    let kep = minta_kep(40, 30);
    let terulet = terulet_atmeretez(&kep, 8, 6).ok_or("a kontroll nem sikerült")?;
    assert!(
        legnagyobb_elteres(&terulet, VART_UT_40_30) > 1,
        "a területi átlag nem bukik el a kontrollon"
    );
    // A legközelebbi szomszédos mintavétel is elbukik a mag várt értékeit.
    let kozeli = image::RgbImage::from_fn(8, 6, |x, y| {
        *minta_kep(16, 12).get_pixel(2 * x + 1, 2 * y + 1)
    });
    assert!(
        legnagyobb_elteres(&kozeli, VART_MAG_8_6) > 1,
        "kontrollmérés"
    );
    Ok(())
}

#[test]
fn a_felezo_mag_16_csap_es_egyre_osszegzodik() {
    let mag = felezo_mag();
    assert_eq!(mag.len(), 16);
    let osszeg: f32 = mag.iter().sum();
    assert!((osszeg - 1.0).abs() < 1e-6, "a súlyok összege: {osszeg}");
    for i in 0..8 {
        assert!((mag[i] - mag[15 - i]).abs() < 1e-7, "szimmetrikus mag");
    }
    assert!(
        mag.iter().any(|suly| *suly < 0.0),
        "negatív lebenyek is vannak"
    );
}

#[test]
fn hibas_bemenetre_nincs_eredmeny() {
    let kep = minta_kep(16, 12);
    assert_eq!(lanczos4_kicsinyites(&kep, 0, 6), None);
    assert_eq!(lanczos4_kicsinyites(&kep, 8, 0), None);
    assert_eq!(lanczos4_kicsinyites_nyers(&kep, 0, 0), None);
    assert_eq!(picasa_kicsinyites(&kep, 0, 6), None);
    assert_eq!(picasa_kicsinyites(&kep, 8, 0), None);
    assert_eq!(terulet_atmeretez(&kep, 0, 0), None);
    let ures = image::RgbImage::new(0, 4);
    assert_eq!(lanczos4_kicsinyites(&ures, 2, 2), None);
    assert_eq!(lanczos4_kicsinyites_nyers(&ures, 2, 2), None);
    assert_eq!(picasa_kicsinyites(&ures, 2, 2), None);
    assert_eq!(terulet_atmeretez(&ures, 2, 2), None);
}

#[test]
fn a_mag_szelesebb_lesz_kicsinyiteskor() -> Result<(), String> {
    // Egyetlen világos sor 8-szoros kicsinyítésnél több cél sorra jut.
    let mut kep = image::RgbImage::new(64, 256);
    for x in 0..64 {
        kep.put_pixel(x, 128, image::Rgb([255, 255, 255]));
    }
    let nyers = lanczos4_kicsinyites_nyers(&kep, 8, 32).ok_or("a nyers jel nem készült el")?;
    let erintett = (0..32)
        .filter(|sor| nyers[(sor * 8 * 3) as usize].abs() > 0.5)
        .count();
    assert!(erintett >= 5, "érintett cél sorok: {erintett}");
    Ok(())
}

#[test]
fn a_nyers_ertek_kilep_a_forras_ertekei_kozul() -> Result<(), String> {
    let kep = image::RgbImage::from_fn(64, 64, |x, _| {
        if x < 32 {
            image::Rgb([0, 0, 0])
        } else {
            image::Rgb([255, 255, 255])
        }
    });
    let nyers = lanczos4_kicsinyites_nyers(&kep, 16, 16).ok_or("a nyers jel nem készült el")?;
    let legkisebb = nyers.iter().copied().fold(f32::INFINITY, f32::min);
    let legnagyobb = nyers.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(legkisebb < -1.0, "legkisebb nyers érték: {legkisebb}");
    assert!(legnagyobb > 256.0, "legnagyobb nyers érték: {legnagyobb}");
    // A vágott kimenet a 0 és a 255 szélét is eléri, a területi átlag nem lép ki.
    let vagott = lanczos4_kicsinyites(&kep, 16, 16).ok_or("a vágott kép nem készült el")?;
    assert_eq!(vagott.as_raw().iter().min(), Some(&0));
    assert_eq!(vagott.as_raw().iter().max(), Some(&255));
    Ok(())
}

// A várt értékek a futtatott PicasaPy kimenetei a minta_kep képre, a mérőszkript a próbák
// mellett van. A minta képpontja:
// ((x*7+y*13)%256, (x*3+y*29)%256, (x*17+y*5)%256).
const VART_MAG_8_6: &[u8] = &[
    10, 15, 11, 24, 22, 45, 38, 27, 79, 52, 34, 113, 66, 40, 148, 80, 46, 176, 94, 52, 227, 108,
    58, 187, 36, 77, 21, 50, 83, 55, 64, 89, 89, 78, 95, 123, 92, 97, 159, 106, 103, 183, 120, 109,
    244, 134, 115, 113, 62, 123, 31, 76, 129, 65, 90, 135, 99, 104, 142, 133, 118, 158, 166, 132,
    165, 202, 146, 171, 233, 160, 177, 40, 88, 213, 41, 102, 218, 75, 116, 225, 109, 130, 229, 144,
    144, 202, 172, 158, 206, 223, 172, 213, 170, 186, 218, 17, 114, 120, 51, 128, 125, 85, 142,
    133, 119, 156, 131, 156, 170, 35, 177, 184, 34, 248, 198, 42, 127, 212, 47, 6, 140, 28, 61,
    154, 34, 95, 168, 40, 129, 182, 47, 163, 196, 70, 195, 210, 78, 235, 224, 83, 83, 238, 90, 32,
];
const VART_MAG_4_3: &[u8] = &[
    29, 41, 33, 58, 54, 97, 85, 73, 179, 114, 86, 188, 81, 177, 54, 110, 187, 114, 138, 173, 209,
    167, 183, 117, 134, 92, 72, 163, 101, 140, 190, 69, 213, 219, 78, 73,
];
const VART_MAG_5_4: &[u8] = &[
    20, 29, 23, 43, 39, 80, 65, 46, 128, 87, 52, 197, 110, 63, 192, 60, 124, 38, 83, 132, 96, 105,
    150, 140, 127, 168, 221, 150, 177, 122, 98, 187, 53, 121, 205, 109, 143, 174, 159, 165, 143,
    222, 188, 160, 65, 138, 53, 69, 161, 67, 121, 183, 57, 184, 205, 47, 204, 228, 60, 42,
];
const VART_MAG_NAGYITAS: &[u8] = &[
    0, 0, 0, 2, 0, 7, 7, 2, 20, 12, 4, 31, 17, 6, 43, 21, 7, 52, 3, 8, 0, 7, 9, 9, 12, 12, 22, 16,
    14, 32, 22, 16, 45, 25, 17, 54, 13, 29, 4, 16, 30, 12, 21, 33, 25, 26, 34, 36, 31, 37, 49, 34,
    38, 57, 22, 50, 7, 25, 51, 16, 31, 53, 29, 35, 55, 39, 40, 58, 52, 44, 59, 61, 26, 60, 9, 30,
    61, 18, 35, 63, 30, 40, 65, 41, 45, 68, 54, 48, 69, 62,
];
const VART_UT_12_9: &[u8] = &[
    5, 8, 6, 14, 12, 27, 22, 16, 48, 33, 20, 74, 42, 24, 95, 50, 28, 116, 61, 32, 142, 70, 36, 163,
    78, 40, 184, 89, 44, 210, 98, 48, 231, 106, 52, 204, 21, 44, 12, 30, 48, 33, 39, 52, 54, 49,
    56, 80, 58, 60, 101, 67, 64, 122, 77, 68, 148, 86, 72, 169, 95, 76, 190, 105, 80, 216, 114, 84,
    237, 123, 88, 66, 38, 80, 18, 46, 84, 39, 55, 88, 60, 66, 92, 86, 74, 96, 107, 83, 100, 128,
    94, 104, 154, 102, 108, 175, 111, 112, 196, 122, 116, 222, 130, 120, 243, 139, 124, 72, 57,
    124, 26, 66, 128, 47, 74, 132, 68, 85, 136, 94, 94, 140, 115, 102, 144, 136, 113, 148, 162,
    122, 152, 183, 130, 156, 204, 141, 160, 230, 150, 164, 123, 158, 168, 16, 73, 160, 32, 82, 164,
    53, 91, 168, 74, 101, 172, 100, 110, 176, 121, 119, 180, 142, 129, 184, 168, 138, 188, 189,
    147, 192, 210, 157, 196, 236, 166, 200, 129, 175, 204, 22, 90, 196, 38, 98, 200, 59, 107, 204,
    80, 118, 208, 106, 126, 212, 127, 135, 216, 148, 146, 220, 174, 154, 224, 195, 163, 228, 216,
    174, 232, 194, 182, 236, 39, 191, 240, 28, 109, 176, 46, 118, 180, 67, 126, 184, 88, 137, 188,
    114, 146, 192, 135, 154, 196, 156, 165, 8, 182, 174, 12, 203, 182, 16, 224, 193, 20, 186, 202,
    24, 15, 210, 28, 36, 125, 20, 52, 134, 24, 73, 143, 28, 94, 153, 32, 120, 162, 36, 141, 171,
    40, 162, 181, 44, 188, 190, 48, 209, 199, 52, 230, 209, 56, 192, 218, 60, 21, 227, 64, 42, 142,
    56, 58, 150, 60, 79, 159, 64, 100, 170, 68, 126, 178, 72, 147, 187, 76, 168, 198, 80, 194, 206,
    84, 215, 215, 88, 236, 226, 92, 54, 234, 96, 27, 243, 100, 48,
];
const VART_UT_8_6: &[u8] = &[
    10, 15, 11, 24, 22, 45, 38, 27, 79, 52, 34, 113, 66, 40, 148, 80, 46, 176, 94, 52, 227, 108,
    58, 187, 36, 77, 21, 50, 83, 55, 64, 89, 89, 78, 95, 123, 92, 97, 159, 106, 103, 183, 120, 109,
    244, 134, 115, 113, 62, 123, 31, 76, 129, 65, 90, 135, 99, 104, 142, 133, 118, 158, 166, 132,
    165, 202, 146, 171, 233, 160, 177, 40, 88, 213, 41, 102, 218, 75, 116, 225, 109, 130, 229, 144,
    144, 202, 172, 158, 206, 223, 172, 213, 170, 186, 218, 17, 114, 120, 51, 128, 125, 85, 142,
    133, 119, 156, 131, 156, 170, 35, 177, 184, 34, 248, 198, 42, 127, 212, 47, 6, 140, 28, 61,
    154, 34, 95, 168, 40, 129, 182, 47, 163, 196, 70, 195, 210, 78, 235, 224, 83, 83, 238, 90, 32,
];
const VART_UT_40_30: &[u8] = &[
    40, 75, 42, 76, 94, 133, 104, 114, 195, 142, 125, 61, 195, 139, 127, 214, 146, 196, 136, 152,
    61, 49, 157, 124, 101, 147, 62, 137, 139, 171, 189, 130, 155, 213, 129, 51, 152, 119, 173, 73,
    119, 159, 46, 108, 58, 89, 104, 157, 179, 118, 88, 211, 123, 193, 174, 127, 114, 77, 130, 70,
    41, 136, 199, 79, 143, 111, 123, 158, 75, 165, 141, 184, 185, 136, 119, 82, 127, 200, 42, 124,
    72, 74, 112, 110, 120, 117, 200, 159, 104, 71, 206, 106, 109, 196, 117, 205, 44, 130, 155, 65,
    130, 174, 118, 139, 51, 153, 151, 154, 195, 153, 180, 204, 142, 54, 137, 147, 150, 50, 130,
    189, 110, 130, 186, 151, 106, 132, 177, 115, 60, 216, 89, 192, 152, 96, 131, 53, 99, 60, 49,
    109, 190, 95, 112, 130,
];
const VART_UT_NAGYITAS: &[u8] = &[
    0, 0, 0, 4, 2, 9, 7, 3, 17, 14, 6, 34, 18, 8, 43, 21, 9, 51, 4, 10, 2, 8, 11, 10, 11, 12, 19,
    18, 15, 36, 22, 17, 44, 25, 18, 52, 13, 29, 5, 17, 31, 14, 20, 32, 22, 27, 35, 39, 31, 37, 48,
    34, 38, 56, 22, 48, 8, 25, 50, 17, 28, 51, 25, 36, 54, 42, 39, 56, 51, 43, 57, 59, 26, 58, 10,
    30, 60, 19, 33, 61, 27, 40, 64, 44, 44, 66, 53, 47, 67, 61,
];

type Pont = (u32, u32, [u8; 3]);
/// Forrásméret, célméret és a mért pontok.
type Eset = ((u32, u32), (u32, u32), &'static [Pont]);

/// A bélyegkép útja teljes képen a futó PicasaPy `scale_down_picasa_mag` kimenetéhez mérve:
/// pontosan 4x-es forrás (az előszűrés 2x-es lépése), félre végződő célméret, vegyes arány.
#[test]
fn a_belyegkep_kepe_a_picasapy_kimenetehez_merve() {
    let esetek: [Eset; 3] = [
        (
            (576, 432),
            (144, 108),
            &[
                (0, 0, [29, 44, 34]),
                (141, 0, [132, 190, 156]),
                (94, 33, [48, 152, 190]),
                (47, 66, [166, 78, 209]),
                (0, 99, [40, 121, 206]),
                (141, 99, [160, 172, 65]),
            ],
        ),
        (
            (288, 201),
            (144, 100),
            &[
                (0, 0, [10, 15, 11]),
                (141, 0, [190, 95, 194]),
                (94, 33, [140, 210, 217]),
                (47, 66, [88, 40, 244]),
                (0, 99, [34, 157, 221]),
                (141, 99, [215, 235, 168]),
            ],
        ),
        (
            (900, 700),
            (144, 112),
            &[
                (0, 0, [50, 98, 52]),
                (141, 0, [67, 143, 188]),
                (94, 33, [202, 129, 65]),
                (47, 66, [57, 127, 189]),
                (0, 99, [180, 125, 76]),
                (141, 99, [205, 126, 183]),
            ],
        ),
    ];
    for ((szel, mag), cel, pontok) in esetek {
        let kicsi = belyegre_kicsinyit(minta_kep(szel, mag), 144);
        assert_eq!(kicsi.dimensions(), cel, "{szel}x{mag}");
        for &(x, y, vart) in pontok {
            let kapott = kicsi.get_pixel(x, y).0;
            let elteres = (0..3).map(|i| kapott[i].abs_diff(vart[i])).max();
            assert!(
                elteres <= Some(1),
                "{szel}x{mag} ({x}, {y}): {kapott:?} != {vart:?}"
            );
        }
    }
}

/// Az OpenCV 2x2-es átlaga a felet felfelé kerekíti: (1 + 1 + 0 + 0) / 4 = 0,5, ebből 1.
#[test]
fn a_ketszeres_teruleti_atlag_felfele_kerekit() {
    let kep = image::RgbImage::from_fn(4, 2, |x, _| image::Rgb([(x % 2) as u8; 3]));
    let kicsi = terulet_atmeretez(&kep, 2, 1);
    assert_eq!(
        kicsi,
        Some(image::RgbImage::from_pixel(2, 1, image::Rgb([1; 3])))
    );
}
