//! Az exportmotor próbái (#603) a PicasaPy futtatásával mért viselkedésre.
use super::MinosegFokozat::*;
use super::*;
use image::{codecs::jpeg::JpegEncoder, RgbImage};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};
struct Tar(PathBuf);
impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let gyoker = std::env::temp_dir().join(format!("pr-exp-{nev}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(gyoker.join("forras")).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }
    fn f(&self, nev: &str) -> PathBuf {
        self.0.join("forras").join(nev)
    }
    fn cel(&self) -> PathBuf {
        self.0.join("cel")
    }
}
impl Drop for Tar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn kep(ut: &Path, szel: u32, mag: u32) -> Result<(), String> {
    let kep = RgbImage::from_fn(szel, mag, |x, y| {
        let (r, g) = ((x * 255 / szel.max(1)) as u8, (y * 255 / mag.max(1)) as u8);
        image::Rgb([r, g, 128])
    });
    kep.save(ut).map_err(|e| e.to_string())
}
fn meret(ut: &Path) -> Result<(u32, u32), String> {
    image::image_dimensions(ut).map_err(|e| e.to_string())
}
fn bajtok(ut: &Path) -> Result<Vec<u8>, String> {
    fs::read(ut).map_err(|e| e.to_string())
}
fn fut(tar: &Tar, nevek: &[&str], cel: &Path, b: &Beallitasok) -> Jelentes {
    let mut elemek = Vec::new();
    for nev in nevek {
        elemek.push(Elem {
            forras: tar.f(nev),
            taken_at_override: None,
        });
    }
    exportal(&elemek, cel, b)
}
fn darab(mappa: &Path) -> Result<usize, String> {
    Ok(fs::read_dir(mappa).map_err(|e| e.to_string())?.count())
}
fn alap() -> Beallitasok {
    Beallitasok::default()
}
fn merettel(max: u32) -> Beallitasok {
    let mut b = alap();
    b.max_meret = Some(max);
    b
}
#[test]
fn bajthu_masolas_png_jpegge_atmeretezes_kerekit() -> Result<(), String> {
    let tar = Tar::uj("noop")?;
    kep(&tar.f("Nagy.JPG"), 640, 480)?;
    kep(&tar.f("grad.png"), 640, 480)?;
    let regi = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let fajl = fs::File::options().write(true).open(tar.f("Nagy.JPG"));
    let fajl = fajl.map_err(|e| e.to_string())?;
    fajl.set_modified(regi).map_err(|e| e.to_string())?;
    let j = fut(&tar, &["Nagy.JPG", "grad.png"], &tar.cel(), &alap());
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let kapott = bajtok(&tar.cel().join("Nagy.jpg"))?;
    assert_eq!(kapott, bajtok(&tar.f("Nagy.JPG"))?);
    let mtime = fs::metadata(tar.cel().join("Nagy.jpg")).and_then(|a| a.modified());
    assert_eq!(mtime.map_err(|e| e.to_string())?, regi);
    assert_eq!(meret(&tar.cel().join("grad.jpg"))?, (640, 480));
    kep(&tar.f("szeles.jpg"), 1000, 500)?;
    kep(&tar.f("magas.jpg"), 333, 1000)?;
    let b = merettel(320);
    let cel2 = tar.0.join("cel2");
    let j = fut(&tar, &["szeles.jpg", "magas.jpg"], &cel2, &b);
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    assert_eq!(meret(&cel2.join("szeles.jpg"))?, (320, 160));
    assert_eq!(meret(&cel2.join("magas.jpg"))?, (107, 320));
    let b = merettel(1600);
    let cel3 = tar.0.join("cel3");
    fut(&tar, &["Nagy.JPG"], &cel3, &b);
    assert_eq!(meret(&cel3.join("Nagy.jpg"))?, (640, 480));
    assert_ne!(bajtok(&cel3.join("Nagy.jpg"))?, bajtok(&tar.f("Nagy.JPG"))?);
    Ok(())
}
#[test]
fn teruletatlag_a_picasapy_futasabol_mentett_ertekekkel() {
    // Elvárt értékek a PicasaPy scale_down (cv2.INTER_AREA) tényleges futásából,
    // kódolás előtt mérve; az arány nem egész (8/5, illetve 5/3).
    let minta = RgbImage::from_fn(8, 5, |x, y| {
        let f = |a, b| ((x * a + y * b) % 256) as u8;
        image::Rgb([f(37, 11), f(17, 53), f(91, 29)])
    });
    let kicsi = terulet_atmeretez(&minta, 5, 3);
    let vart = [
        18, 28, 46, 74, 53, 150, 134, 81, 74, 194, 108, 158, 90, 134, 102, 36, 112, 92, 91, 138,
        165, 152, 166, 121, 212, 180, 76, 107, 167, 149, 53, 197, 139, 109, 203, 83, 169, 97, 167,
        191, 99, 91, 67, 47, 195,
    ];
    assert_eq!(kicsi.as_raw(), &vart);
}
#[test]
fn utkozes_sorszamozas_es_ideiglenes_fajl() -> Result<(), String> {
    let tar = Tar::uj("nev")?;
    kep(&tar.f("grad.jpg"), 64, 48)?;
    fs::create_dir_all(tar.cel()).map_err(|e| e.to_string())?;
    fs::write(tar.cel().join("grad.jpg"), b"regi").map_err(|e| e.to_string())?;
    fs::write(tar.cel().join("grad-1.jpg"), b"regi").map_err(|e| e.to_string())?;
    // a régi ideiglenes névvel egyező felhasználói fájl érintetlen marad
    fs::write(tar.cel().join("grad.jpg.tmp"), b"felhasznalo").map_err(|e| e.to_string())?;
    let j = fut(&tar, &["grad.jpg", "grad.jpg"], &tar.cel(), &alap());
    assert!(j.kesz[0].ends_with("grad-2.jpg") && j.kesz[1].ends_with("grad-3.jpg"));
    assert_eq!(bajtok(&tar.cel().join("grad.jpg"))?, b"regi");
    assert_eq!(bajtok(&tar.cel().join("grad.jpg.tmp"))?, b"felhasznalo");
    assert_eq!(darab(&tar.cel())?, 5);
    let cel2 = tar.0.join("cel2");
    fs::create_dir_all(&cel2).map_err(|e| e.to_string())?;
    fs::write(cel2.join("grad.jpg.tmp"), b"felhasznalo").map_err(|e| e.to_string())?;
    let b = merettel(32);
    assert_eq!(fut(&tar, &["grad.jpg"], &cel2, &b).kesz.len(), 1);
    assert_eq!(bajtok(&cel2.join("grad.jpg.tmp"))?, b"felhasznalo");
    assert_eq!(darab(&cel2)?, 2);
    assert!(masol(&tar.0.join("forras"), &cel2.join("x.jpg")).is_err());
    assert_eq!(darab(&cel2)?, 2);
    let mut b = alap();
    b.sorszamozas = true;
    let cel3 = tar.0.join("cel3");
    assert_eq!(fut(&tar, &["grad.jpg"; 12], &cel3, &b).kesz.len(), 12);
    assert!(cel3.join("01-grad.jpg").is_file() && cel3.join("12-grad.jpg").is_file());
    Ok(())
}

#[test]
fn minosegfokozatok_es_hibaagak() -> Result<(), String> {
    for (fokozat, vart) in [
        (Automatikus, 85),
        (Normal, 85),
        (Maximalis, 93),
        (Minimalis, 65),
    ] {
        assert_eq!(fokozat.minoseg(), vart);
    }
    assert_eq!(Egyeni(0).minoseg(), 1);
    assert_eq!(MERET_ELOBEALLITASOK, [320, 480, 640, 800, 1024, 1200, 1600]);
    let tar = Tar::uj("minoseg")?;
    let mut mag = 7u32;
    let zaj = RgbImage::from_fn(400, 200, |_, _| {
        mag = mag.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        image::Rgb([(mag >> 24) as u8, (mag >> 16) as u8, (mag >> 8) as u8])
    });
    zaj.save(tar.f("zaj.jpg")).map_err(|e| e.to_string())?;
    let mut meretek = Vec::new();
    for fokozat in [Minimalis, Normal, Maximalis] {
        let cel = tar.0.join(format!("cel-{}", fokozat.minoseg()));
        let mut b = merettel(400);
        b.fokozat = fokozat;
        fut(&tar, &["zaj.jpg"], &cel, &b);
        let a = fs::metadata(cel.join("zaj.jpg")).map_err(|e| e.to_string())?;
        meretek.push(a.len());
    }
    assert!(meretek[0] < meretek[1] && meretek[1] < meretek[2]);
    fs::write(tar.f("rossz.jpg"), b"nem kep").map_err(|e| e.to_string())?;
    kep(&tar.f("jo.jpg"), 64, 48)?;
    let j = fut(&tar, &["rossz.jpg", "jo.jpg"], &tar.cel(), &alap());
    assert_eq!((j.kesz.len(), j.hibas.len(), j.okok.len()), (1, 1, 1));
    assert_eq!(j.hiba_fajta, "write");
    fs::write(tar.0.join("fajlcel"), b"x").map_err(|e| e.to_string())?;
    let j = fut(&tar, &["jo.jpg"], &tar.0.join("fajlcel"), &alap());
    assert_eq!((j.hibas.len(), j.hiba_fajta), (1, "destdir"));
    assert!(j.okok[0].starts_with("célmappa nem hozható létre: "));
    assert!(j.okok[0].len() > 32);
    // nem üres vízjel sikeresen exportál és újrakódol, az üres változatlanul másol (#785)
    let mut b = alap();
    b.vizjel = Some("szoveg".to_owned());
    let cel2 = tar.0.join("cel-vizjel");
    let j = fut(&tar, &["jo.jpg"], &cel2, &b);
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    assert_eq!(j.kesz.len(), 1);
    assert_ne!(bajtok(&cel2.join("jo.jpg"))?, bajtok(&tar.f("jo.jpg"))?);
    let mut b = alap();
    b.vizjel = Some(String::new());
    let cel_ures_vizjel = tar.0.join("cel-ures-vizjel");
    assert_eq!(fut(&tar, &["jo.jpg"], &cel_ures_vizjel, &b).kesz.len(), 1);
    assert_eq!(
        bajtok(&cel_ures_vizjel.join("jo.jpg"))?,
        bajtok(&tar.f("jo.jpg"))?
    );
    // a PicasaPy ExportSettings elutasítja a 0 méretkorlátot és a 100 fölötti minőséget
    let mut rossz = [merettel(0), alap()];
    rossz[1].fokozat = Egyeni(101);
    for b in rossz {
        let j = fut(&tar, &["jo.jpg"], &tar.0.join("cel-ervenytelen"), &b);
        assert_eq!((j.kesz.len(), j.hibas.len()), (0, 1));
        assert!(j.okok[0].starts_with("Érvénytelen"), "{:?}", j.okok);
    }
    let mut b = merettel(1);
    b.fokozat = Egyeni(100);
    assert!(b.ellenoriz().is_ok());
    Ok(())
}

#[test]
fn automatikus_minoseg_a_forras_tablait_koveti() -> Result<(), String> {
    // A PicasaPy futtatásával mérve: Automatikus fokozatban átméretezéskor
    // is a forrás táblái kerülnek a kimenetre, 50-es és 95-ös forrásnál
    // is. Normál fokozatban a 85 táblái állnak elő, PNG forrásnál az
    // Automatikus is a 85-re esik vissza.
    let tar = Tar::uj("automatikus")?;
    let mut mag = 11u32;
    let zaj = RgbImage::from_fn(640, 480, |_, _| {
        mag = mag.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        image::Rgb([(mag >> 24) as u8, (mag >> 16) as u8, (mag >> 8) as u8])
    });
    for minoseg in [50u8, 95] {
        let nev = format!("forras{minoseg}.jpg");
        let mut forras_bajtok = Vec::new();
        JpegEncoder::new_with_quality(&mut forras_bajtok, minoseg)
            .encode_image(&zaj)
            .map_err(|e| e.to_string())?;
        fs::write(tar.f(&nev), &forras_bajtok).map_err(|e| e.to_string())?;
        let cel = tar.0.join(format!("cel{minoseg}"));
        let j = fut(&tar, &[&nev], &cel, &merettel(320));
        assert!(j.hibas.is_empty(), "{:?}", j.okok);
        let ki = bajtok(&cel.join(&nev))?;
        assert_eq!(meret(&cel.join(&nev))?, (320, 240));
        assert_eq!(jpeg_tablak(&ki), jpeg_tablak(&forras_bajtok), "{minoseg}");
        assert_eq!(forras_minoseg(&tar.f(&nev)), Some(minoseg));
    }
    let mut b = merettel(320);
    b.fokozat = Normal;
    let cel = tar.0.join("cel-normal");
    fut(&tar, &["forras50.jpg"], &cel, &b);
    let ki = bajtok(&cel.join("forras50.jpg"))?;
    assert_ne!(
        jpeg_tablak(&ki),
        jpeg_tablak(&bajtok(&tar.f("forras50.jpg"))?)
    );
    zaj.save(tar.f("zaj.png")).map_err(|e| e.to_string())?;
    assert_eq!(forras_minoseg(&tar.f("zaj.png")), None);
    let cel = tar.0.join("cel-png");
    fut(&tar, &["zaj.png"], &cel, &merettel(320));
    let png_ki = bajtok(&cel.join("zaj.jpg"))?;
    assert_eq!(jpeg_tablak(&png_ki), jpeg_tablak(&ki));
    Ok(())
}

fn szegmens(marker: u8, torzs: &[u8]) -> Vec<u8> {
    let mut ki = vec![0xFF, marker];
    ki.extend_from_slice(&u16::try_from(torzs.len() + 2).unwrap_or(0).to_be_bytes());
    ki.extend_from_slice(torzs);
    ki
}
fn szegmensekkel(jpeg: &[u8], szegmensek: &[Vec<u8>]) -> Vec<u8> {
    let pont = 4 + usize::from(u16::from_be_bytes([jpeg[4], jpeg[5]]));
    let mut ki = jpeg[..pont].to_vec();
    szegmensek.iter().for_each(|s| ki.extend_from_slice(s));
    ki.extend_from_slice(&jpeg[pont..]);
    ki
}
fn bejegyzes(tag: u16, tipus: u16, darab: u32, ertek: &[u8]) -> Vec<u8> {
    let mut ki = [tag.to_le_bytes(), tipus.to_le_bytes()].concat();
    ki.extend_from_slice(&darab.to_le_bytes());
    ki.extend_from_slice(ertek);
    ki.resize(12, 0);
    ki
}
fn tiff_szm(tiff: &[u8], h: usize, n: usize) -> u32 {
    let mut e = 0;
    for x in tiff[h..h + n].iter().rev() {
        e = (e << 8) | u32::from(*x);
    }
    e
}
fn mezo_hely(tiff: &[u8], ifd: usize, tag: u32) -> Option<usize> {
    (0..tiff_szm(tiff, ifd, 2) as usize).find_map(|i| {
        let h = ifd + 2 + i * 12;
        (tiff_szm(tiff, h, 2) == tag).then_some(h + 8)
    })
}
/// EXIF: Make, tájolás, DateTime az IFD0-ban, tájolás az IFD1-ben (82. bájt).
fn exif_szegmens(tajolas: u16) -> Vec<u8> {
    let torzs = [
        b"II*\0\x08\0\0\0".as_slice(),
        &3u16.to_le_bytes(),
        &bejegyzes(0x010F, 2, 12, &50u32.to_le_bytes()),
        &bejegyzes(0x0112, 3, 1, &tajolas.to_le_bytes()),
        &bejegyzes(0x0132, 2, 20, &62u32.to_le_bytes()),
        &82u32.to_le_bytes(),
        b"TesztKamera\0".as_slice(),
        b"2020:01:02 03:04:05\0".as_slice(),
        &1u16.to_le_bytes(),
        &bejegyzes(0x0112, 3, 1, &3u16.to_le_bytes()),
        &0u32.to_le_bytes(),
    ]
    .concat();
    szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat())
}
#[test]
fn metaadat_atvitel_tajolas_xmp_iptc() -> Result<(), String> {
    // A várt alak a PicasaPy export_metadata.py leírása szerint.
    let tar = Tar::uj("metaadat")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let xmp = concat!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" ",
        "xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" ",
        "xmp:ModifyDate=\"2020-01-02T03:04:05+01:00\"><dc:subject><rdf:Bag><rdf:li>macska</rdf:li>",
        "</rdf:Bag></dc:subject></rdf:Description></rdf:RDF></x:xmpmeta>\n<?xpacket end=\"w\"?>"
    );
    let iptc = szegmens(0xED, b"Photoshop 3.0\0teszt-iptc");
    let ismeretlen = szegmens(0xE1, b"IsmeretlenAPP1Adat123");
    let forras = szegmensekkel(
        &bajtok(&tar.f("alap.jpg"))?,
        &[
            exif_szegmens(6),
            szegmens(
                0xE1,
                &[b"http://ns.adobe.com/xap/1.0/\0".as_slice(), xmp.as_bytes()].concat(),
            ),
            iptc.clone(),
            ismeretlen.clone(),
        ],
    );
    fs::write(tar.f("kep.jpg"), &forras).map_err(|e| e.to_string())?;
    let j = fut(&tar, &["kep.jpg"], &tar.cel(), &merettel(320));
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let kapott = bajtok(&tar.cel().join("kep.jpg"))?;
    // a 6-os tájolás képpontjai elfordulnak (240x320), a tag ezért lesz 1
    assert_eq!(meret(&tar.cel().join("kep.jpg"))?, (240, 320));
    let szegmensek = super::metaadat::szegmensek(&kapott);
    let markerek: Vec<u8> = szegmensek.iter().take(5).map(|(m, _)| *m).collect();
    assert_eq!(markerek, [0xE0, 0xE1, 0xE1, 0xED, 0xE1]);
    // az EXIF tájolása 1, a mezők frissülnek, a Make megmarad, bélyegkép nem megy át
    let exif = String::from_utf8_lossy(szegmensek[1].1);
    assert!(
        exif.contains("TesztKamera") && exif.contains("PicaRust"),
        "{exif}"
    );
    assert!(exif.contains("0220"), "{exif}");
    let tiff = &szegmensek[1].1[10..];
    let ifd0 = tiff_szm(tiff, 4, 4) as usize;
    let darab = tiff_szm(tiff, ifd0, 2) as usize;
    assert_eq!(tiff_szm(tiff, ifd0 + 2 + darab * 12, 4), 0);
    let mezo = |tag| mezo_hely(tiff, ifd0, tag);
    assert_eq!(mezo(0x0112).map(|h| tiff_szm(tiff, h, 2)), Some(1));
    let d = mezo(0x0132)
        .map(|h| tiff_szm(tiff, h, 4) as usize)
        .ok_or("dátum")?;
    let datum = String::from_utf8_lossy(&tiff[d..d + 19]);
    assert!(
        datum.starts_with("20") && !datum.starts_with("2020"),
        "{datum}"
    );
    let kapott_xmp = String::from_utf8_lossy(szegmensek[2].1);
    assert!(!kapott_xmp.contains("2020-01-02T03:04:05"), "{kapott_xmp}");
    assert!(kapott_xmp.contains("xmp:ModifyDate=\"20"), "{kapott_xmp}");
    assert!(kapott_xmp.contains("macska"), "{kapott_xmp}");
    assert_eq!(szegmensek[3].1, iptc.as_slice());
    assert_eq!(szegmensek[4].1, ismeretlen.as_slice());
    Ok(())
}
#[test]
fn metaadat_hibanal_bajtmasolas_es_nem_jpeg_forras() -> Result<(), String> {
    let tar = Tar::uj("metaadat-hiba")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    kep(&tar.f("kep.png"), 640, 480)?;
    let serult = szegmens(0xE1, b"Exif\0\0nem-tiff-adat");
    let xmp = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
        xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
        <rdf:Description rdf:about=\"\"/></rdf:RDF></x:xmpmeta>";
    let forras = szegmensekkel(
        &bajtok(&tar.f("alap.jpg"))?,
        &[
            serult.clone(),
            szegmens(
                0xE1,
                &[b"http://ns.adobe.com/xap/1.0/\0".as_slice(), xmp.as_bytes()].concat(),
            ),
        ],
    );
    fs::write(tar.f("kep.jpg"), &forras).map_err(|e| e.to_string())?;
    let j = fut(&tar, &["kep.jpg", "kep.png"], &tar.cel(), &merettel(320));
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let kapott = bajtok(&tar.cel().join("kep.jpg"))?;
    let szegmensek = super::metaadat::szegmensek(&kapott);
    assert_eq!(szegmensek[1].1, serult.as_slice());
    let kapott_xmp = String::from_utf8_lossy(szegmensek[2].1);
    assert!(kapott_xmp.contains("xmlns:xmp="), "{kapott_xmp}");
    assert!(kapott_xmp.contains("xmp:ModifyDate=\"20"), "{kapott_xmp}");
    let cel2 = tar.0.join("cel2");
    fut(&tar, &["kep.png"], &cel2, &merettel(320));
    let png = bajtok(&cel2.join("kep.jpg"))?;
    assert!(super::metaadat::szegmensek(&png)
        .iter()
        .all(|(m, _)| *m != 0xE1 && *m != 0xED));
    let cel3 = tar.0.join("cel3");
    fut(&tar, &["kep.jpg"], &cel3, &alap());
    assert_eq!(bajtok(&cel3.join("kep.jpg"))?, forras);
    // az XMP dátuma minden alakban frissül, a régi érték nem marad meg
    for regi in [
        "<rdf:Description><xmp:ModifyDate>2020-01-02</xmp:ModifyDate></rdf:Description>",
        "<rdf:Description xmp:ModifyDate='2020-01-02'/>",
        "<rdf:Description xap:ModifyDate=\"2020-01-02\"/>",
        "<rdf:Description xmp:ModifyDate=\"2020-01-02\"/><rdf:Description xmp:ModifyDate=\"2020-01-02\"/>",
    ] {
        let csomag = format!("<x:xmpmeta><rdf:RDF>{regi}</rdf:RDF></x:xmpmeta>");
        let friss = super::metaadat::frissitett_xmp(csomag.as_bytes(), "2026-12-20T07:30:00+01:00")
            .ok_or("nincs frissített XMP")?;
        let friss = String::from_utf8(friss).map_err(|e| e.to_string())?;
        assert!(!friss.contains("2020-01-02"), "{friss}");
        assert_eq!(friss.matches("2026-12-20T07:30:00+01:00").count(), regi.matches("2020-01-02").count());
    }
    Ok(())
}
#[test]
fn metaadat_hianyzo_exif_letrejon() -> Result<(), String> {
    let tar = Tar::uj("metaadat-uj")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    // Csak XMP van, előtte rövid APP1: az új EXIF beszúrása nem tolhatja el az XMP-t
    let xmp = "<x:xmpmeta><rdf:RDF><rdf:Description xmp:ModifyDate=\"2020-01-02\"/></rdf:RDF></x:xmpmeta>";
    let xmp_t = [b"http://ns.adobe.com/xap/1.0/\0".as_slice(), xmp.as_bytes()].concat();
    let xmp_sz = szegmens(0xE1, &xmp_t);
    let forras = szegmensekkel(
        &bajtok(&tar.f("alap.jpg"))?,
        &[szegmens(0xE1, b"Rovid"), xmp_sz],
    );
    fs::write(tar.f("ures.jpg"), &forras).map_err(|e| e.to_string())?;
    let j = fut(&tar, &["ures.jpg"], &tar.cel(), &merettel(320));
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ures = bajtok(&tar.cel().join("ures.jpg"))?;
    let sz = super::metaadat::szegmensek(&ures);
    let exif = String::from_utf8_lossy(sz[1].1);
    assert!(exif.contains("PicaRust") && exif.contains("0220"), "{exif}");
    let tiff = &sz[1].1[10..];
    let ifd0 = tiff_szm(tiff, 4, 4) as usize;
    assert!(mezo_hely(tiff, ifd0, 0x0132).is_some());
    let kapott_xmp = String::from_utf8_lossy(sz[3].1);
    assert!(!kapott_xmp.contains("2020-01-02"), "{kapott_xmp}");
    Ok(())
}
#[test]
fn metaadat_mutato_makernote_belyeg_es_megosztott_ertek() -> Result<(), String> {
    // Valódi Exif IFD, Artist nélkül: mindkét IFD újraépül, a MakerNote a helyén marad.
    let tar = Tar::uj("metaadat-mutato")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    let mut mezok = vec![(0x010F, 2, 12, 74), (0x010E, 2, 20, 86), (0x0112, 3, 1, 1)];
    mezok.extend([
        (0x0132, 2, 20, 86),
        (0x8769, 4, 1, 106),
        (0xA002, 3, 1, 9999),
    ]);
    mezok.extend([
        (0xA003, 3, 1, 8888),
        (0x9003, 2, 20, 160),
        (0x927C, 7, 16, 180),
    ]);
    mezok.extend([
        (0x0201, 4, 1, 238),
        (0x0202, 4, 1, 18),
        (0x9999, 13, 1, 0x1234),
    ]);
    let tabla = |mezok: &[(u16, u16, u32, u32)], kov: u32| {
        let mut ki = (mezok.len() as u16).to_le_bytes().to_vec();
        for (tag, tipus, db, ertek) in mezok {
            ki.extend(bejegyzes(*tag, *tipus, *db, &ertek.to_le_bytes()));
        }
        ki.extend(kov.to_le_bytes());
        ki
    };
    let torzs = [
        b"II*\0\x08\0\0\0".as_slice(),
        &tabla(&mezok[..5], 196),
        b"TesztKamera\0".as_slice(),
        b"2020:01:02 03:04:05\0".as_slice(),
        &tabla(&mezok[5..9], 0),
        b"2019:05:06 07:08:09\0".as_slice(),
        b"MAKERNOTE-BAJTOK".as_slice(),
        &tabla(&mezok[9..], 0),
        b"BELYEGBAJTOK-12345".as_slice(),
    ]
    .concat();
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    fs::write(
        tar.f("kep.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[exif]),
    )
    .map_err(|e| e.to_string())?;
    let j = fut(&tar, &["kep.jpg"], &tar.cel(), &merettel(320));
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let kapott = bajtok(&tar.cel().join("kep.jpg"))?;
    let sz = super::metaadat::szegmensek(&kapott);
    let tiff = &sz[1].1[10..];
    let sz = String::from_utf8_lossy(tiff);
    assert!(sz.contains("PicaRust") && sz.contains("0220"), "{sz}");
    assert!(!sz.contains("BELYEGBAJTOK"), "{sz}");
    assert_eq!(&tiff[180..196], b"MAKERNOTE-BAJTOK");
    assert_eq!(&tiff[86..105], b"2020:01:02 03:04:05");
    assert_eq!(&tiff[160..179], b"2019:05:06 07:08:09");
    let ifd0 = tiff_szm(tiff, 4, 4) as usize;
    let ei = mezo_hely(tiff, ifd0, 0x8769)
        .map(|h| tiff_szm(tiff, h, 4) as usize)
        .ok_or("mutató")?;
    let ertek = |tag| mezo_hely(tiff, ei, tag).map(|h| tiff_szm(tiff, h, 4));
    assert_eq!((ertek(0xA002), ertek(0xA003)), (Some(320), Some(240)));
    assert_eq!(ertek(0x927C), Some(180));
    assert!(mezo_hely(tiff, ifd0, 0x013B).is_some());
    Ok(())
}

fn felezett(ut: &Path) -> Result<(), String> {
    // Bal fél piros, jobb fél kék, alsó negyed zöld: a forgatás és a
    // tükrözés iránya is leolvasható róla.
    let kep = RgbImage::from_fn(64, 48, |x, y| {
        if y >= 36 {
            image::Rgb([0, 255, 0])
        } else if x < 32 {
            image::Rgb([255, 0, 0])
        } else {
            image::Rgb([0, 0, 255])
        }
    });
    kep.save(ut).map_err(|e| e.to_string())
}
fn ini(tar: &Tar, tartalom: &str) -> Result<(), String> {
    fs::write(tar.f(".picasa.ini"), tartalom).map_err(|e| e.to_string())
}
fn minta(ut: &Path, x: u32, y: u32) -> Result<[u8; 3], String> {
    let kep = image::open(ut).map_err(|e| e.to_string())?.to_rgb8();
    Ok(kep.get_pixel(x, y).0)
}
#[test]
fn szerkesztesek_beleegnek_az_exportba() -> Result<(), String> {
    // Várt alak a PicasaPy export_photos tényleges futásából mérve (#737):
    // forgatásnál a méret felcserélődik, tükrözés után a kék fél kerül balra,
    // a crop= kulcs a láncbeli crop64 helyén érvényesül.
    let tar = Tar::uj("szerkesztes")?;
    felezett(&tar.f("forgatott.jpg"))?;
    felezett(&tar.f("tukrozott.jpg"))?;
    felezett(&tar.f("vagott.jpg"))?;
    felezett(&tar.f("szepia.jpg"))?;
    felezett(&tar.f("erintetlen.jpg"))?;
    felezett(&tar.f("hibas-lanc.jpg"))?;
    ini(
        &tar,
        "[forgatott.jpg]\nrotate=rotate(1)\n\
         [tukrozott.jpg]\nflipped=flipped(1)\n\
         [vagott.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,00000000ffffffff;\n\
         [szepia.jpg]\nfilters=sepia=1;\n\
         [erintetlen.jpg]\nstar=yes\n\
         [hibas-lanc.jpg]\nfilters=ismeretlen=1;\n",
    )?;
    let nevek = [
        "forgatott.jpg",
        "tukrozott.jpg",
        "vagott.jpg",
        "szepia.jpg",
        "erintetlen.jpg",
        "hibas-lanc.jpg",
    ];
    let j = fut(&tar, &nevek, &tar.cel(), &alap());
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    // negyedfordulat: 48x64, felül a piros fél, alul a kék
    assert_eq!(meret(&tar.cel().join("forgatott.jpg"))?, (48, 64));
    let [r, _, b] = minta(&tar.cel().join("forgatott.jpg"), 24, 8)?;
    assert!(r > 200 && b < 60, "forgatott felül: {r} {b}");
    let [r, _, b] = minta(&tar.cel().join("forgatott.jpg"), 24, 56)?;
    assert!(b > 200 && r < 60, "forgatott alul: {r} {b}");
    // vízszintes tükrözés: balra a kék, jobbra a piros
    assert_eq!(meret(&tar.cel().join("tukrozott.jpg"))?, (64, 48));
    let [r, _, b] = minta(&tar.cel().join("tukrozott.jpg"), 16, 12)?;
    assert!(b > 200 && r < 60, "tükrözött bal: {r} {b}");
    let [r, _, b] = minta(&tar.cel().join("tukrozott.jpg"), 48, 12)?;
    assert!(r > 200 && b < 60, "tükrözött jobb: {r} {b}");
    // a crop= kulcs a bal felet tartja meg, a láncbeli teljes vágás helyett
    assert_eq!(meret(&tar.cel().join("vagott.jpg"))?, (32, 48));
    let [r, _, b] = minta(&tar.cel().join("vagott.jpg"), 16, 12)?;
    assert!(r > 200 && b < 60, "vágott: {r} {b}");
    // szépia a piros félen: a csatornák sorrendje r>g>b, nem az eredeti piros
    let [r, g, b] = minta(&tar.cel().join("szepia.jpg"), 16, 12)?;
    assert!(r > g && g > b && r < 200, "szépia: {r} {g} {b}");
    // szerkesztés nélküli kép ini-szakasszal is bájthű másolat
    assert_eq!(
        bajtok(&tar.cel().join("erintetlen.jpg"))?,
        bajtok(&tar.f("erintetlen.jpg"))?
    );
    // nem üres, de kihagyott tagú lánc is újrakódol, nem másol
    assert_ne!(
        bajtok(&tar.cel().join("hibas-lanc.jpg"))?,
        bajtok(&tar.f("hibas-lanc.jpg"))?
    );
    Ok(())
}
#[test]
fn tukrozes_es_forgatas_sorrendje() -> Result<(), String> {
    // Mért sorrend: előbb tükrözés, utána forgatás. Negyedekkel a két
    // sorrend eltérő sarkot ad a bal felső helyre.
    let tar = Tar::uj("sorrend")?;
    felezett(&tar.f("kep.jpg"))?;
    ini(&tar, "[kep.jpg]\nflipped=flipped(1)\nrotate=rotate(1)\n")?;
    let j = fut(&tar, &["kep.jpg"], &tar.cel(), &alap());
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    assert_eq!(meret(&tar.cel().join("kep.jpg"))?, (48, 64));
    // tükrözve balra kerül a kék, forgatva felülre: bal felül kék
    let [r, _, b] = minta(&tar.cel().join("kep.jpg"), 12, 8)?;
    assert!(b > 200 && r < 60, "bal felül: {r} {b}");
    Ok(())
}
#[test]
fn olvashatatlan_ini_mellett_a_kep_hibas_es_nem_szerkesztetlen_masolat() -> Result<(), String> {
    let tar = Tar::uj("olvashatatlan-ini")?;
    felezett(&tar.f("kep.jpg"))?;
    // a mappa rendszergazdaként és Windowson sem olvasható fájlként
    fs::create_dir(tar.f(".picasa.ini")).map_err(|e| e.to_string())?;
    let j = fut(&tar, &["kep.jpg"], &tar.cel(), &alap());
    assert_eq!(j.hibas, vec![tar.f("kep.jpg")]);
    assert!(
        j.okok[0].contains("szerkesztései nem olvashatók"),
        "{:?}",
        j.okok
    );
    assert!(!tar.cel().join("kep.jpg").exists());
    Ok(())
}
#[test]
fn felfordulat_haromnegyed_fordulat_es_fuggoleges_tukrozes() -> Result<(), String> {
    let tar = Tar::uj("fordulatok")?;
    for nev in ["r2.jpg", "r3.jpg", "f2.jpg", "f3.jpg"] {
        felezett(&tar.f(nev))?;
    }
    ini(
        &tar,
        "[r2.jpg]\nrotate=rotate(2)\n[r3.jpg]\nrotate=rotate(3)\n\
         [f2.jpg]\nflipped=flipped(2)\n[f3.jpg]\nflipped=flipped(3)\n",
    )?;
    let j = fut(
        &tar,
        &["r2.jpg", "r3.jpg", "f2.jpg", "f3.jpg"],
        &tar.cel(),
        &alap(),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    // a bal fél piros, a jobb kék: félfordulat után felcserélődnek
    let bal_kek = |nev: &str| -> Result<bool, String> {
        let [r, _, b] = minta(&tar.cel().join(nev), 16, 12)?;
        Ok(b > 200 && r < 60)
    };
    assert!(bal_kek("r2.jpg")? && !bal_kek("f2.jpg")? && bal_kek("f3.jpg")?);
    // háromnegyed fordulat: felül a kék, alul a piros
    assert_eq!(meret(&tar.cel().join("r3.jpg"))?, (48, 64));
    let [r, _, b] = minta(&tar.cel().join("r3.jpg"), 24, 8)?;
    assert!(b > 200 && r < 60, "r3 felül: {r} {b}");
    Ok(())
}

fn vilagos_db(kep: &RgbImage, [x, y, szel, mag]: [u32; 4]) -> usize {
    image::imageops::crop_imm(kep, x, y, szel, mag)
        .to_image()
        .pixels()
        .filter(|p| p.0[0] > 180 && p.0[1] > 180 && p.0[2] > 180)
        .count()
}

#[test]
fn vizjel_a_picasapy_exportjaval_osszevetve() -> Result<(), String> {
    use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
    use std::io::Write;

    let tar = Tar::uj("vizjel-picasapy")?;
    let forras_ref = picasapy_referencia_fajl("picasapy-vizjel/forras.png")?;
    let alacsony_ref = picasapy_referencia_fajl("picasapy-vizjel/forras_alacsony.png")?;
    let eredeti_ref = picasapy_referencia_fajl("picasapy-vizjel/eredeti.jpg")?;
    let atmeretezett_ref = picasapy_referencia_fajl("picasapy-vizjel/atmeretezett.jpg")?;
    let alacsony_ki_ref = picasapy_referencia_fajl("picasapy-vizjel/alacsony.jpg")?;
    fs::copy(&forras_ref, tar.f("forras.png")).map_err(|e| e.to_string())?;
    fs::copy(&alacsony_ref, tar.f("alacsony.png")).map_err(|e| e.to_string())?;

    let mut b_eredeti = alap();
    b_eredeti.fokozat = Normal;
    b_eredeti.vizjel = Some("PicaPy 2026".to_owned());

    let mut b_atmeretezett = b_eredeti.clone();
    b_atmeretezett.max_meret = Some(400);

    let cel_eredeti = tar.0.join("eredeti");
    let j1 = fut(&tar, &["forras.png"], &cel_eredeti, &b_eredeti);
    assert!(j1.hibas.is_empty(), "eredeti vizjel hiba: {:?}", j1.okok);

    let cel_atmeretezett = tar.0.join("atmeretezett");
    let j2 = fut(&tar, &["forras.png"], &cel_atmeretezett, &b_atmeretezett);
    assert!(
        j2.hibas.is_empty(),
        "atmeretezett vizjel hiba: {:?}",
        j2.okok
    );

    let cel_alacsony = tar.0.join("alacsony");
    let j3 = fut(&tar, &["alacsony.png"], &cel_alacsony, &b_eredeti);
    assert!(j3.hibas.is_empty(), "alacsony vizjel hiba: {:?}", j3.okok);

    let esetek: [(&str, PathBuf, PathBuf, [u32; 4], usize); 2] = [
        (
            "eredeti",
            cel_eredeti.join("forras.jpg"),
            eredeti_ref,
            [860, 706, 124, 28],
            300,
        ),
        (
            "atmeretezett",
            cel_atmeretezett.join("forras.jpg"),
            atmeretezett_ref,
            [316, 272, 76, 18],
            100,
        ),
    ];

    for (nev, rust_ut, py_ut, doboz, min_vilagos) in esetek {
        let rust_kep = image::open(&rust_ut)
            .map_err(|e| e.to_string())?
            .into_rgb8();
        let py_kep = image::open(&py_ut).map_err(|e| e.to_string())?.into_rgb8();
        let teljes = kepek_osszevetese(&rust_kep, &py_kep, 64)?;
        assert!(
            teljes.eltero_arany() <= 0.005,
            "{nev} teljes eltérés: {teljes:?}"
        );
        let [dx, dy, dsz, dm] = doboz;
        let rust_doboz = image::imageops::crop_imm(&rust_kep, dx, dy, dsz, dm).to_image();
        let py_doboz = image::imageops::crop_imm(&py_kep, dx, dy, dsz, dm).to_image();
        let szoros = kepek_osszevetese(&rust_doboz, &py_doboz, 64)?;
        let sor = format!(
            "FELULETHUSEG: vizjel-{nev} terulet={dx},{dy},{dsz}x{dm} kuszob=64 eltero={}/{}\n",
            szoros.eltero_pixel, szoros.osszes_pixel
        );
        let _ = std::io::stdout().write_all(sor.as_bytes());
        let vilagos = vilagos_db(&rust_kep, doboz);
        assert!(
            vilagos >= min_vilagos,
            "{nev}: túl kevés világos vízjel-képpont ({vilagos} < {min_vilagos})"
        );
        let hatar = if cfg!(windows) { 0.35 } else { 0.05 };
        assert!(
            szoros.eltero_arany() <= hatar,
            "{nev} vízjel-terület eltérés ({:.2}% > {:.2}%): {szoros:?}",
            szoros.eltero_arany() * 100.0,
            hatar * 100.0
        );
    }

    let rust_alacsony = image::open(cel_alacsony.join("alacsony.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let py_alacsony = image::open(alacsony_ki_ref)
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let alacsony_e = kepek_osszevetese(&rust_alacsony, &py_alacsony, 16)?;
    assert!(
        alacsony_e.eltero_arany() <= 0.005,
        "alacsony kép eltérés: {alacsony_e:?}"
    );
    assert_eq!(vilagos_db(&rust_alacsony, [0, 0, 200, 24]), 0);

    // JPEG forráson vízjellel nem másolhat bájthűen
    fs::copy(cel_alacsony.join("alacsony.jpg"), tar.f("alap.jpg")).map_err(|e| e.to_string())?;
    let cel_noop = tar.0.join("noop-tiltva");
    b_eredeti.fokozat = Automatikus;
    let j_jpg = fut(&tar, &["forras.png"], &cel_noop, &b_eredeti);
    assert!(j_jpg.hibas.is_empty(), "{:?}", j_jpg.okok);
    let forras_jpg = cel_noop.join("forras.jpg");
    fs::copy(&forras_jpg, tar.f("tiszta.jpg")).map_err(|e| e.to_string())?;
    let cel_jpg2 = tar.0.join("jpg2");
    let mut b_uj = alap();
    b_uj.vizjel = Some("Masik".to_owned());
    let j_jpg2 = fut(&tar, &["tiszta.jpg"], &cel_jpg2, &b_uj);
    assert!(j_jpg2.hibas.is_empty(), "{:?}", j_jpg2.okok);
    assert_ne!(
        bajtok(&cel_jpg2.join("tiszta.jpg"))?,
        bajtok(&tar.f("tiszta.jpg"))?
    );
    Ok(())
}
