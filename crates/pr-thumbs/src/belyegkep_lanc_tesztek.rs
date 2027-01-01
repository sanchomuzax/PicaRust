//! A szerkesztett bélyegkép gyorstára (#549): a lánc a kulcs része, üres láncnál minden a régi.

use super::*;
use crate::lanczos4::terulet_atmeretez;
use crate::szintek::{betolt_vagy_keszit_szinttel, gyorstar_ut_szinttel, NAGY_MERET};
use image::Rgb;
use std::io::Write;

/// Saját próbamappa a munkafa `.tmp` mappájában, a végén törlődik.
struct Proba(PathBuf);

impl Proba {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-549-belyeg-{nev}-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for Proba {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Színátmenetes minta, hogy a bájtegyezés ne egyszínű képen múljon.
fn mintakep(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8])
    })
}

/// A JPEG-be EXIF APP1 szakaszt tesz a 6-os tájolással (90 fok jobbra).
fn tajolassal_6(jpeg: &[u8]) -> Vec<u8> {
    let app1: &[u8] = &[
        0xFF, 0xE1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0, 0, b'I', b'I', 0x2A, 0, 8, 0, 0, 0, 1,
        0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
    ];
    let mut ki = jpeg.get(..2).unwrap_or_default().to_vec();
    ki.extend_from_slice(app1);
    ki.extend_from_slice(jpeg.get(2..).unwrap_or_default());
    ki
}

#[test]
fn ures_lancnal_a_kulcs_es_a_gyorstar_bajtra_a_regi() -> Result<(), String> {
    let proba = Proba::uj("ures")?;
    let ut = proba.0.join("a.png");
    mintakep(400, 300).save(&ut).map_err(|h| h.to_string())?;
    let (regi_tar, uj_tar) = (proba.0.join("regi"), proba.0.join("uj"));
    assert_eq!(
        gyorstar_ut_lanccal(&uj_tar, &ut, 10, 20, ""),
        gyorstar_ut(&uj_tar, &ut, 10, 20)
    );

    let regi = betolt_vagy_keszit(&ut, 10, 20, &regi_tar, |_| {})?;
    let mut hivas = 0;
    let uj = betolt_vagy_keszit_szerkesztve(
        &ut,
        10,
        20,
        &uj_tar,
        "",
        |kep, _| {
            hivas += 1;
            Some(kep)
        },
        |_| {},
    )?;

    assert_eq!(hivas, 0, "üres láncnál nincs szerkesztés");
    assert_eq!((uj.szel, uj.mag), (regi.szel, regi.mag));
    assert_eq!(uj.rgb, regi.rgb);
    let fajl = |tar: &Path| std::fs::read(gyorstar_ut(tar, &ut, 10, 20)).map_err(|h| h.to_string());
    assert_eq!(fajl(&uj_tar)?, fajl(&regi_tar)?);
    Ok(())
}

#[test]
fn ket_kulonbozo_lanc_ket_kulonbozo_kulcs() {
    let (tar, ut) = (Path::new("tar"), Path::new("a.jpg"));
    let fekete_feher = gyorstar_ut_lanccal(tar, ut, 1, 2, "bw=;");
    let szepia = gyorstar_ut_lanccal(tar, ut, 1, 2, "sepia=;");
    let nyers = gyorstar_ut(tar, ut, 1, 2);

    assert_ne!(fekete_feher, szepia);
    assert_ne!(fekete_feher, nyers);
    assert_ne!(szepia, nyers);
    assert_eq!(fekete_feher, gyorstar_ut_lanccal(tar, ut, 1, 2, "bw=;"));
    // a fájl azonossága a láncos kulcsnak is része
    assert_ne!(fekete_feher, gyorstar_ut_lanccal(tar, ut, 1, 3, "bw=;"));
}

#[test]
fn a_szerkesztes_a_forgatott_nagy_bazison_fut_es_a_lanc_kulcsara_mentodik() -> Result<(), String> {
    let proba = Proba::uj("bazis")?;
    let ut = proba.0.join("a.jpg");
    let mut jpeg = Vec::new();
    mintakep(1920, 1280)
        .write_to(&mut Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .map_err(|h| h.to_string())?;
    std::fs::write(&ut, tajolassal_6(&jpeg)).map_err(|h| h.to_string())?;
    let tar = proba.0.join("tar");

    let mut latott = None;
    let kep = betolt_vagy_keszit_szerkesztve(
        &ut,
        1,
        1,
        &tar,
        "x",
        |bazis, arany| {
            latott = Some((bazis.dimensions(), arany));
            Some(RgbImage::from_pixel(
                bazis.width(),
                bazis.height(),
                Rgb([10, 200, 30]),
            ))
        },
        |_| {},
    )?;

    let (meret, arany) = latott.ok_or("a szerkesztő nem futott")?;
    assert_eq!(meret, (1024, 1536), "EXIF szerint forgatott, 1536-os bázis");
    assert!((arany - 0.8).abs() < 1e-6, "arany: {arany}");
    assert_eq!((kep.szel, kep.mag), (96, 144));
    assert!(gyorstar_ut_lanccal(&tar, &ut, 1, 1, "x").is_file());
    assert!(!gyorstar_ut(&tar, &ut, 1, 1).is_file());

    let mut ujra = 0;
    let masodik = betolt_vagy_keszit_szerkesztve(
        &ut,
        1,
        1,
        &tar,
        "x",
        |kep, _| {
            ujra += 1;
            Some(kep)
        },
        |_| {},
    )?;
    assert_eq!(ujra, 0, "a második betöltés a gyorstárból jön");
    assert_eq!((masodik.szel, masodik.mag), (96, 144));
    Ok(())
}

#[test]
fn sikertelen_szerkesztesnel_a_nyers_kep_jon() -> Result<(), String> {
    let proba = Proba::uj("sikertelen")?;
    let ut = proba.0.join("a.png");
    mintakep(400, 300).save(&ut).map_err(|h| h.to_string())?;
    let tar = proba.0.join("tar");

    let kep = betolt_vagy_keszit_szerkesztve(&ut, 1, 1, &tar, "x", |_, _| None, |_| {})?;
    let nyers = betolt_vagy_keszit(&ut, 1, 1, &proba.0.join("masik"), |_| {})?;

    assert_eq!(kep.rgb, nyers.rgb);
    assert!(!gyorstar_ut_lanccal(&tar, &ut, 1, 1, "x").is_file());
    Ok(())
}

/// A JPEG bélyegképe a Picasa magján készül (#1109): a dekódolt kép legalább a cél kétszerese,
/// és a gyorstárba nem az általános kicsinyítés kerül. A 144-es dekódolásnál a mag nem futna.
/// A minta elcsúsztatott a JPEG rácsától, különben két lépték ugyanazt a bélyegképet adná.
#[test]
fn a_jpeg_belyegkepe_a_picasa_magjan_keszul() -> Result<(), String> {
    let proba = Proba::uj("mag")?;
    let ut = proba.0.join("a.jpg");
    JpegEncoder::new_with_quality(File::create(&ut).map_err(|h| h.to_string())?, 95)
        .encode_image(&suru_minta(1600, 1200))
        .map_err(|h| h.to_string())?;
    // a 144-es szint is a 256-os célra dekódol, ahogy a PicasaPy: 1600x1200-ból 800x600 lesz
    let (dekodolt, _) = jpeg_kicsiben(&ut, Dekodcel::PicasaPy(NAGY_MERET))
        .ok_or("a JPEG nem dekódolható kicsiben")?;
    assert_eq!(dekodolt.dimensions(), (800, 600));
    let altalanos = kicsinyit(dekodolt.clone(), MERET, MERET);
    let kapott = kicsi_belyeg_rgb(&ut, None)?;
    assert_eq!(kapott.dimensions(), (144, 108));
    assert!(
        kapott == belyegre_kicsinyit(dekodolt.clone(), MERET),
        "nem a mag"
    );
    assert!(kapott != altalanos, "az általános kicsinyítés futott");
    let nagy = belyeg_rgb_merettel(&ut, NAGY_MERET)?;
    assert!(
        nagy == belyegre_kicsinyit(dekodolt, NAGY_MERET),
        "a 256-os nem a mag"
    );
    Ok(())
}

/// A JPEG léptéke a PicasaPy-é: a hosszabb oldal lefelé osztva is legalább a cél kétszerese.
/// 4089 képpontnál a felfelé kerekítő dekóder 512-t látna az 1/8-on, a PicasaPy 511-et.
#[test]
fn a_jpeg_lepteke_a_picasapy_e() -> Result<(), String> {
    let proba = Proba::uj("leptek")?;
    // (szélesség, magasság, cél, a dekódolt kép hosszabb oldala)
    for (szel, mag, cel, vart) in [
        (4089, 16, NAGY_MERET, 1023),
        (16, 4089, NAGY_MERET, 1023),
        (4096, 16, NAGY_MERET, 512),
        (2400, 16, NAGY_MERET, 600),
        (1000, 16, NAGY_MERET, 1000),
        (6143, 16, SZERKESZTETT_ALAP, 6143),
        (6144, 16, SZERKESZTETT_ALAP, 3072),
    ] {
        let ut = proba.0.join(format!("{szel}x{mag}.jpg"));
        RgbImage::new(szel, mag)
            .save(&ut)
            .map_err(|h| h.to_string())?;
        let (kep, _) =
            jpeg_kicsiben(&ut, Dekodcel::PicasaPy(cel)).ok_or("a JPEG nem dekódolható")?;
        assert_eq!(kep.width().max(kep.height()), vart, "{szel}x{mag} {cel}");
    }
    Ok(())
}

/// Sűrű, a JPEG rácsáról elcsúsztatott minta: más kicsinyítő más képet ad rajta.
fn suru_minta(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        let sakk = if ((x + 2) / 5 + (y + 1) / 5) % 2 == 0 {
            230
        } else {
            20
        };
        let csik = if (x + 2 * y) % 7 < 3 { 210 } else { 40 };
        Rgb([sakk, (x % 256) as u8, csik])
    })
}

/// A szerkesztett bázis a PicasaPy-é: 3200 képpont felezve 1600 lenne, a 3072-es cél alatt, ezért
/// teljes méretben dekódolunk, és területi átlaggal jövünk le 1536-ra.
#[test]
fn a_szerkesztett_bazis_a_picasapy_e() -> Result<(), String> {
    let proba = Proba::uj("bazis-atlag")?;
    let ut = proba.0.join("a.jpg");
    suru_minta(3200, 200).save(&ut).map_err(|h| h.to_string())?;
    let (teljes, _) =
        jpeg_kicsiben(&ut, Dekodcel::Legalabb(u16::MAX)).ok_or("a JPEG nem dekódolható")?;
    assert_eq!(teljes.dimensions(), (3200, 200));
    let vart = terulet_atmeretez(&teljes, 1536, 96).ok_or("nincs területi átlag")?;
    let mut latott = None;
    betolt_vagy_keszit_szerkesztve(
        &ut,
        1,
        1,
        &proba.0.join("tar"),
        "x",
        |bazis, _| {
            latott = Some(bazis.clone());
            Some(bazis)
        },
        |_| {},
    )?;
    assert!(latott == Some(vart), "nem a PicasaPy bázisa");
    Ok(())
}

/// Bekötés, szerkesztett út: a kész bélyegkép a Picasa magján készül, nem az általános úton.
#[test]
fn a_szerkesztett_belyegkep_a_magon_keszul() -> Result<(), String> {
    let proba = Proba::uj("szerk-mag")?;
    let ut = proba.0.join("a.png");
    let minta = suru_minta(600, 450);
    minta.save(&ut).map_err(|h| h.to_string())?;
    let kapott = betolt_vagy_keszit_szerkesztve(
        &ut,
        1,
        1,
        &proba.0.join("tar"),
        "x",
        |bazis, _| Some(bazis),
        |_| {},
    )?;
    let altalanos = kicsinyit(minta.clone(), MERET, MERET);
    let magon = belyegre_kicsinyit(minta, MERET);
    assert!(magon != altalanos, "a minta nem választja el a két utat");
    assert!(kapott.rgb == magon.into_raw(), "nem a mag");
    Ok(())
}

/// Bekötés, szintlevezetés: a kész 256-osból a 144-es a Picasa magján készül.
#[test]
fn a_levezetett_144es_szint_a_magon_keszul() -> Result<(), String> {
    let proba = Proba::uj("szint-mag")?;
    let ut = proba.0.join("a.png");
    suru_minta(600, 450).save(&ut).map_err(|h| h.to_string())?;
    let tar = proba.0.join("tar");
    betolt_vagy_keszit_szinttel(&ut, 1, 1, &tar, NAGY_MERET, |_| {})?;
    let nagy = image::open(gyorstar_ut_szinttel(&tar, &ut, 1, 1, NAGY_MERET))
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let kapott = betolt_vagy_keszit_szinttel(&ut, 1, 1, &tar, MERET, |_| {})?;
    let altalanos = kicsinyit(nagy.clone(), MERET, MERET);
    let magon = belyegre_kicsinyit(nagy, MERET);
    assert!(magon != altalanos, "a minta nem választja el a két utat");
    assert!(kapott.rgb == magon.into_raw(), "nem a mag");
    Ok(())
}

/// A pontrács a bélyegképen (a mérőszkript `RACS_KEZDET`, `RACS_LEPES` értéke).
const RACS_KEZDET: u32 = 3;
const RACS_LEPES: usize = 11;
/// Átlagos és legnagyobb csatornaeltérés a PicasaPy pontrácsától.
fn racs_elteres(kep: &Pixelek, vart: &[u8]) -> (f64, u8) {
    let mut kapott: Vec<u8> = Vec::with_capacity(vart.len());
    for y in (RACS_KEZDET..kep.mag).step_by(RACS_LEPES) {
        for x in (RACS_KEZDET..kep.szel).step_by(RACS_LEPES) {
            let hely = ((y * kep.szel + x) * 3) as usize;
            kapott.extend(kep.rgb.iter().skip(hely).take(3));
        }
    }
    assert_eq!(kapott.len(), vart.len(), "más a pontrács");
    let elteresek = kapott.iter().zip(vart).map(|(a, b)| a.abs_diff(*b));
    let osszeg: u32 = elteresek.clone().map(u32::from).sum();
    (
        f64::from(osszeg) / vart.len() as f64,
        elteresek.max().unwrap_or_default(),
    )
}

/// Fájlból induló mérés: a minta JPEG-ek gyorstárfájlja a PicasaPy `ThumbnailCache`-éhez mérve.
/// Mért átlagos eltérés: nagy 144-nél 1,17, közepes 144-nél 1,92, 256-nál 2,50 és 2,40 fokozat
/// (a régi, 288 képpontos dekódolási céllal a 144-es sorok 3,65 és 2,90 voltak). A maradék oka:
/// a `jpeg_decoder` kicsinyített IDCT-je más, mint a libjpegé, és a gyorstár JPEG-kódolója is.
#[test]
fn a_belyegkep_a_picasapy_gyorstarahoz_merve() -> Result<(), String> {
    let proba = Proba::uj("merve")?;
    let tar = proba.0.join("tar");
    let mintak = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("referencia")
        .join("picasapy-belyeg-1109");
    let mut hibak = Vec::new();
    for (nev, szint, meret, vart, hatar) in [
        ("nagy", MERET, (144, 36), PICASAPY_NAGY_144, 1.5),
        ("nagy", NAGY_MERET, (256, 64), PICASAPY_NAGY_256, 2.8),
        ("kozepes", MERET, (144, 108), PICASAPY_KOZEPES_144, 2.3),
        ("kozepes", NAGY_MERET, (256, 192), PICASAPY_KOZEPES_256, 2.7),
    ] {
        let ut = mintak.join(format!("{nev}.jpg"));
        // az első hívás készít és ment, a második a gyorstárfájlt olvassa vissza
        betolt_vagy_keszit_szinttel(&ut, 1, 1, &tar, szint, |_| {})?;
        let kep = betolt_vagy_keszit_szinttel(&ut, 1, 1, &tar, szint, |_| {})?;
        assert_eq!((kep.szel, kep.mag), meret, "{nev} {szint}");
        let (atlag, legnagyobb) = racs_elteres(&kep, vart);
        let sor = format!("{nev} {szint} atlag={atlag:.2} legnagyobb={legnagyobb}");
        writeln!(std::io::stdout(), "MERES1109: {sor}").map_err(|h| h.to_string())?;
        if atlag > hatar {
            hibak.push(sor);
        }
    }
    assert!(hibak.is_empty(), "{hibak:?}");
    Ok(())
}

#[test]
fn a_szerkesztett_belyegkep_kerete_aranyos() -> Result<(), String> {
    // A keret a teljes felbontás arányában kerül a kicsinyített
    // bázis képére, nem nyers képpontban, így a bélyegkép sávja a mentett
    // képével egyezik.
    let proba = Proba::uj("keret-arany")?;
    let ut = proba.0.join("nagy.png");
    mintakep(400, 300).save(&ut).map_err(|h| h.to_string())?;
    let arany = bazis_arany(&ut, &RgbImage::new(200, 150));
    assert!((arany - 0.5).abs() < 1e-9, "arany: {arany}");
    // A 20 és 5 képpontos keret fele aránnyal 10 és 2,5 képpont a bázisban.
    assert!((20.0 * arany - 10.0).abs() < 1e-9);
    assert!((5.0 * arany - 2.5).abs() < 1e-9);
    // A bázisnál kisebb képen nincs nagyítás, az arány legfeljebb 1.
    assert!((bazis_arany(&ut, &RgbImage::new(800, 600)) - 1.0).abs() < 1e-9);
    Ok(())
}

// A PicasaPy `ThumbnailCache` gyorstárfájljainak pontrácsa a `referencia/picasapy-belyeg-1109`
// mintáira, a `tests/kicsinyites_meres_1109.py --referencia` kimenete.
// nagy 144: 144x36
const PICASAPY_NAGY_144: &[u8] = &[
    145, 180, 140, 73, 104, 73, 53, 87, 62, 145, 178, 159, 120, 154, 140, 39, 71, 66, 102, 136,
    135, 142, 175, 182, 57, 91, 101, 59, 90, 108, 144, 180, 202, 98, 131, 162, 32, 66, 101, 84, 92,
    53, 133, 140, 107, 135, 144, 117, 90, 99, 78, 117, 128, 112, 152, 162, 154, 94, 103, 100, 91,
    100, 105, 152, 160, 171, 128, 137, 154, 86, 97, 119, 123, 132, 161, 146, 155, 188, 83, 68, 29,
    176, 157, 125, 170, 153, 127, 85, 67, 47, 134, 116, 102, 213, 194, 188, 107, 92, 89, 94, 77,
    83, 207, 190, 200, 163, 146, 162, 79, 64, 85, 157, 138, 168, 201, 184, 220,
];
// nagy 256: 256x64
const PICASAPY_NAGY_256: &[u8] = &[
    99, 137, 98, 47, 82, 49, 133, 168, 136, 117, 156, 127, 40, 78, 53, 82, 120, 97, 107, 144, 126,
    78, 114, 100, 74, 112, 101, 104, 141, 134, 130, 169, 164, 68, 104, 104, 44, 82, 85, 134, 171,
    177, 81, 118, 127, 42, 80, 91, 144, 183, 198, 114, 151, 170, 47, 85, 108, 108, 145, 171, 111,
    148, 175, 64, 100, 134, 73, 111, 148, 85, 107, 68, 125, 147, 109, 92, 116, 84, 47, 70, 41, 142,
    165, 139, 165, 189, 167, 51, 72, 53, 93, 116, 100, 149, 171, 159, 45, 66, 57, 69, 92, 86, 159,
    181, 179, 121, 142, 143, 85, 106, 111, 113, 133, 142, 130, 152, 166, 83, 106, 120, 47, 70, 88,
    132, 154, 177, 152, 173, 200, 58, 81, 112, 124, 149, 180, 162, 184, 221, 121, 129, 90, 87, 93,
    59, 151, 160, 129, 120, 129, 100, 91, 99, 75, 122, 130, 109, 123, 132, 113, 117, 125, 110, 116,
    124, 113, 123, 130, 123, 153, 162, 157, 100, 109, 108, 90, 100, 102, 150, 154, 163, 116, 125,
    134, 90, 98, 111, 156, 165, 182, 129, 137, 156, 86, 94, 117, 129, 139, 166, 125, 134, 163, 100,
    109, 142, 114, 122, 159, 145, 142, 101, 80, 74, 38, 183, 178, 146, 173, 168, 138, 61, 57, 30,
    112, 107, 85, 159, 154, 134, 125, 122, 107, 104, 100, 88, 167, 163, 154, 179, 176, 171, 92, 86,
    86, 79, 75, 76, 182, 177, 183, 116, 110, 120, 76, 73, 84, 201, 197, 212, 175, 171, 188, 73, 70,
    91, 127, 123, 148, 165, 160, 190, 94, 88, 122, 99, 95, 130, 123, 103, 66, 186, 166, 131, 129,
    110, 77, 81, 64, 36, 185, 168, 142, 225, 204, 183, 80, 61, 44, 139, 120, 105, 202, 184, 172,
    83, 65, 55, 91, 74, 67, 214, 194, 193, 171, 153, 153, 109, 90, 94, 159, 139, 148, 180, 162,
    176, 109, 91, 107, 76, 57, 77, 189, 171, 195, 186, 168, 194, 94, 75, 103, 164, 147, 179, 214,
    197, 233, 138, 104, 66, 193, 159, 122, 146, 113, 80, 93, 59, 31, 205, 171, 144, 232, 197, 175,
    91, 58, 39, 151, 118, 103, 223, 189, 177, 102, 68, 59, 105, 72, 67, 224, 190, 189, 187, 156,
    154, 120, 85, 89, 168, 135, 142, 200, 167, 178, 128, 94, 111, 101, 66, 86, 194, 160, 184, 196,
    162, 187, 99, 66, 95, 184, 151, 182, 229, 195, 230,
];
// kozepes 144: 144x108
const PICASAPY_KOZEPES_144: &[u8] = &[
    116, 157, 117, 71, 110, 79, 31, 69, 44, 21, 60, 41, 116, 154, 139, 123, 163, 155, 132, 173,
    169, 134, 173, 178, 30, 68, 79, 45, 84, 101, 42, 83, 105, 100, 139, 168, 155, 193, 229, 59, 89,
    51, 153, 182, 151, 121, 149, 124, 124, 153, 133, 115, 143, 129, 56, 86, 78, 53, 83, 81, 95,
    126, 129, 121, 151, 161, 134, 163, 179, 144, 175, 196, 68, 98, 126, 69, 97, 134, 45, 67, 28,
    174, 195, 162, 131, 154, 128, 136, 157, 138, 120, 140, 128, 44, 65, 58, 54, 76, 74, 86, 107,
    112, 148, 168, 179, 146, 167, 184, 156, 178, 201, 75, 96, 125, 67, 90, 124, 50, 65, 26, 187,
    201, 168, 145, 159, 134, 157, 170, 150, 124, 138, 123, 50, 63, 54, 65, 80, 77, 92, 107, 112,
    156, 170, 181, 155, 168, 185, 170, 185, 208, 76, 90, 119, 84, 98, 133, 93, 100, 59, 152, 157,
    125, 119, 125, 99, 117, 122, 102, 150, 154, 139, 98, 103, 96, 108, 114, 112, 132, 137, 143,
    118, 125, 135, 129, 135, 151, 135, 141, 163, 103, 108, 138, 117, 123, 157, 160, 156, 118, 109,
    104, 72, 67, 61, 35, 68, 66, 45, 158, 155, 140, 174, 170, 161, 174, 170, 167, 179, 177, 182,
    70, 67, 76, 87, 83, 98, 85, 81, 104, 142, 137, 167, 196, 192, 227, 167, 158, 119, 121, 110, 78,
    79, 69, 42, 86, 75, 55, 174, 162, 148, 169, 158, 152, 171, 161, 159, 196, 185, 191, 78, 68, 77,
    97, 86, 102, 88, 79, 100, 148, 137, 167, 183, 173, 208, 173, 154, 114, 127, 107, 74, 78, 58,
    33, 78, 60, 40, 180, 161, 146, 180, 160, 153, 187, 167, 166, 205, 186, 190, 83, 63, 74, 107,
    86, 103, 94, 75, 97, 156, 136, 164, 203, 183, 218, 105, 77, 38, 221, 192, 160, 186, 159, 132,
    194, 167, 146, 171, 143, 129, 106, 77, 71, 108, 80, 77, 143, 114, 119, 187, 160, 169, 204, 175,
    193, 204, 176, 199, 117, 88, 118, 122, 95, 128, 103, 68, 28, 234, 198, 166, 184, 148, 122, 205,
    170, 150, 174, 138, 124, 103, 68, 62, 112, 77, 75, 135, 100, 106, 205, 169, 179, 199, 162, 179,
    228, 195, 216, 125, 90, 120, 136, 101, 134,
];
// kozepes 256: 256x192
const PICASAPY_KOZEPES_256: &[u8] = &[
    122, 162, 125, 29, 69, 34, 68, 105, 74, 118, 157, 130, 27, 65, 40, 126, 165, 144, 118, 157,
    139, 32, 70, 57, 159, 199, 188, 127, 168, 160, 28, 69, 65, 147, 187, 186, 89, 127, 130, 30, 69,
    76, 142, 180, 189, 45, 83, 96, 29, 68, 83, 134, 172, 191, 58, 99, 121, 58, 95, 122, 127, 163,
    195, 63, 101, 137, 125, 165, 201, 34, 69, 29, 126, 160, 123, 165, 200, 167, 34, 69, 39, 122,
    156, 129, 105, 138, 117, 38, 73, 53, 123, 157, 141, 65, 98, 87, 35, 68, 59, 128, 160, 155, 68,
    100, 99, 86, 122, 122, 124, 159, 163, 55, 89, 98, 147, 180, 195, 128, 164, 180, 46, 81, 101,
    148, 183, 205, 99, 135, 161, 38, 73, 101, 160, 195, 227, 33, 67, 104, 57, 87, 49, 120, 150,
    114, 151, 180, 149, 52, 82, 54, 121, 151, 125, 116, 145, 123, 47, 76, 58, 113, 144, 129, 89,
    119, 107, 59, 89, 81, 117, 148, 143, 77, 107, 105, 106, 136, 138, 121, 150, 156, 68, 97, 105,
    142, 172, 183, 122, 154, 169, 61, 92, 112, 146, 177, 198, 98, 128, 154, 47, 77, 105, 155, 184,
    218, 51, 81, 117, 136, 163, 122, 42, 68, 31, 71, 96, 64, 133, 158, 129, 50, 74, 48, 142, 167,
    145, 129, 156, 137, 45, 69, 55, 168, 192, 179, 133, 159, 150, 42, 69, 64, 157, 183, 180, 104,
    130, 131, 44, 69, 74, 152, 177, 184, 62, 86, 98, 44, 70, 85, 138, 163, 183, 70, 95, 117, 69,
    95, 120, 142, 168, 195, 75, 99, 133, 139, 165, 202, 48, 69, 30, 142, 162, 127, 179, 200, 167,
    45, 65, 37, 138, 158, 133, 119, 138, 118, 47, 68, 51, 140, 160, 148, 77, 99, 87, 42, 63, 54,
    137, 157, 155, 81, 101, 100, 103, 124, 125, 137, 157, 164, 64, 84, 93, 163, 182, 196, 141, 160,
    175, 61, 80, 97, 166, 188, 211, 111, 131, 158, 52, 73, 102, 170, 190, 223, 44, 64, 99, 131,
    147, 108, 59, 75, 39, 103, 118, 85, 136, 152, 123, 63, 79, 53, 147, 162, 141, 140, 155, 136,
    60, 77, 61, 171, 187, 174, 144, 159, 152, 67, 82, 77, 168, 182, 182, 99, 114, 117, 60, 77, 84,
    152, 169, 177, 81, 97, 110, 61, 77, 93, 141, 156, 175, 84, 99, 122, 88, 104, 130, 139, 154,
    183, 92, 107, 140, 134, 150, 184, 142, 154, 114, 60, 72, 36, 100, 111, 79, 141, 154, 126, 56,
    69, 43, 156, 168, 148, 150, 163, 145, 59, 71, 57, 193, 205, 195, 161, 172, 164, 56, 68, 64,
    177, 189, 189, 120, 134, 135, 61, 74, 80, 165, 178, 186, 72, 84, 96, 49, 61, 77, 159, 170, 190,
    91, 103, 127, 83, 95, 121, 150, 161, 189, 94, 107, 141, 155, 167, 205, 63, 69, 31, 155, 161,
    125, 196, 203, 170, 67, 73, 45, 157, 162, 139, 129, 137, 116, 65, 72, 54, 154, 160, 146, 90,
    96, 86, 61, 68, 60, 151, 157, 153, 95, 101, 101, 117, 125, 128, 151, 158, 166, 87, 94, 104,
    175, 181, 195, 157, 164, 182, 73, 80, 99, 177, 183, 207, 131, 138, 166, 66, 73, 102, 186, 190,
    225, 60, 68, 104, 159, 161, 122, 68, 70, 33, 100, 101, 69, 159, 159, 131, 78, 78, 52, 164, 166,
    144, 155, 158, 139, 70, 72, 58, 199, 201, 188, 168, 169, 161, 75, 77, 72, 183, 185, 184, 129,
    133, 134, 67, 70, 75, 171, 174, 183, 83, 85, 98, 59, 61, 76, 163, 164, 184, 97, 99, 122, 96,
    98, 123, 158, 159, 189, 104, 107, 140, 158, 160, 198, 164, 162, 123, 71, 69, 31, 115, 112, 79,
    169, 165, 136, 73, 69, 44, 164, 162, 141, 161, 158, 139, 70, 68, 53, 196, 194, 182, 164, 161,
    152, 72, 69, 64, 197, 193, 192, 119, 117, 120, 69, 68, 73, 184, 183, 191, 90, 88, 101, 72, 70,
    84, 174, 171, 190, 95, 91, 114, 101, 98, 125, 165, 162, 191, 101, 100, 132, 159, 157, 194, 77,
    72, 34, 163, 157, 121, 208, 202, 168, 75, 68, 40, 167, 160, 134, 140, 134, 112, 77, 70, 51,
    169, 161, 148, 108, 100, 89, 78, 69, 62, 172, 165, 159, 112, 104, 102, 127, 121, 121, 169, 160,
    165, 100, 90, 99, 186, 180, 192, 171, 164, 180, 91, 83, 104, 194, 186, 209, 133, 128, 151, 83,
    77, 105, 201, 194, 228, 76, 70, 106, 168, 154, 115, 83, 69, 32, 112, 99, 67, 173, 162, 132, 87,
    76, 48, 176, 164, 142, 169, 156, 139, 72, 63, 46, 203, 193, 181, 184, 174, 164, 77, 66, 62,
    196, 184, 184, 141, 129, 131, 80, 69, 75, 193, 181, 191, 99, 87, 99, 78, 66, 80, 189, 176, 194,
    108, 96, 118, 111, 98, 124, 175, 164, 194, 117, 106, 138, 174, 162, 198, 102, 87, 48, 159, 143,
    107, 206, 191, 158, 96, 81, 52, 159, 143, 117, 156, 140, 117, 102, 87, 68, 161, 145, 130, 128,
    112, 99, 97, 83, 74, 163, 148, 143, 132, 116, 116, 131, 117, 117, 157, 142, 147, 120, 104, 114,
    183, 167, 178, 164, 147, 163, 112, 95, 114, 183, 168, 189, 146, 132, 157, 102, 87, 116, 196,
    181, 214, 93, 77, 113, 92, 73, 31, 176, 156, 119, 216, 193, 161, 90, 71, 39, 182, 162, 135,
    161, 140, 119, 91, 70, 51, 173, 154, 140, 114, 94, 83, 89, 71, 61, 180, 161, 155, 122, 102,
    101, 137, 115, 117, 177, 156, 161, 113, 92, 101, 210, 190, 201, 180, 159, 174, 103, 82, 101,
    201, 179, 202, 155, 132, 160, 96, 76, 104, 214, 195, 227, 86, 66, 103, 188, 163, 123, 92, 66,
    31, 130, 106, 72, 181, 156, 126, 95, 69, 44, 191, 165, 142, 182, 155, 136, 99, 73, 58, 230,
    203, 192, 197, 173, 163, 98, 73, 68, 211, 186, 182, 155, 130, 133, 90, 68, 71, 200, 177, 183,
    117, 91, 104, 92, 68, 82, 197, 173, 189, 127, 102, 123, 119, 95, 119, 187, 163, 189, 128, 103,
    135, 186, 160, 195, 96, 66, 28, 188, 158, 122, 236, 205, 174, 96, 67, 37, 190, 160, 132, 167,
    136, 115, 98, 70, 49, 190, 161, 147, 124, 94, 83, 100, 70, 62, 198, 169, 165, 133, 103, 101,
    146, 116, 118, 195, 164, 170, 120, 89, 97, 218, 188, 200, 198, 167, 182, 111, 80, 98, 216, 187,
    209, 164, 134, 160, 104, 74, 102, 225, 195, 229, 91, 61, 97, 95, 60, 20, 195, 159, 123, 233,
    200, 167, 99, 64, 36, 198, 162, 136, 173, 138, 118, 98, 65, 46, 199, 166, 151, 135, 101, 91,
    103, 68, 62, 200, 167, 162, 128, 94, 93, 162, 127, 131, 195, 162, 169, 122, 89, 98, 216, 183,
    194, 193, 160, 177, 115, 82, 101, 231, 197, 221, 170, 137, 164, 102, 69, 98, 229, 194, 226,
    106, 72, 109, 196, 158, 119, 107, 69, 33, 142, 103, 70, 204, 164, 138, 111, 71, 46, 199, 161,
    138, 193, 154, 137, 105, 66, 51, 236, 196, 184, 203, 165, 156, 111, 74, 68, 223, 185, 182, 157,
    121, 121, 107, 68, 73, 223, 183, 191, 121, 80, 94, 107, 66, 82, 213, 172, 190, 138, 99, 120,
    133, 95, 120, 204, 165, 194, 144, 104, 138, 199, 162, 196,
];
