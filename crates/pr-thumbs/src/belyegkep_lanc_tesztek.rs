//! A szerkesztett bélyegkép gyorstára (#549): a lánc a kulcs része, üres láncnál minden a régi.

use super::*;
use image::Rgb;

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
#[test]
fn a_jpeg_belyegkepe_a_picasa_magjan_keszul() -> Result<(), String> {
    let proba = Proba::uj("mag")?;
    let ut = proba.0.join("a.jpg");
    let minta = RgbImage::from_fn(1600, 1200, |x, y| {
        let feher = (x / 24 + y / 24) % 2 == 0;
        Rgb([if feher { 255 } else { 0 }; 3])
    });
    JpegEncoder::new_with_quality(File::create(&ut).map_err(|h| h.to_string())?, 95)
        .encode_image(&minta)
        .map_err(|h| h.to_string())?;
    let (dekodolt, _) = jpeg_kicsiben(&ut, 288).ok_or("a JPEG nem dekódolható kicsiben")?;
    assert!(dekodolt.width() >= 288, "{:?}", dekodolt.dimensions());
    let altalanos = kicsinyit(dekodolt.clone(), MERET, MERET);
    let kapott = kicsi_belyeg_rgb(&ut, None)?;
    assert_eq!(kapott.dimensions(), (144, 108));
    assert!(kapott == belyegre_kicsinyit(dekodolt, MERET), "nem a mag");
    assert!(kapott != altalanos, "az általános kicsinyítés futott");
    let nagy = belyeg_rgb_merettel(&ut, 256)?;
    assert_eq!(nagy.dimensions(), (256, 192));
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
