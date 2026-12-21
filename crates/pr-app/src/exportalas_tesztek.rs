//! Az exportmotor próbái (#603) a PicasaPy futtatásával mért viselkedésre.
use super::MinosegFokozat::*;
use super::*;
use image::RgbImage;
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
        elemek.push(Elem { forras: tar.f(nev) });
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
    // kért vízjel csendben vízjel nélküli kép helyett elemhiba okkal, fájl nélkül
    let mut b = alap();
    b.vizjel = Some("szoveg".to_owned());
    let cel2 = tar.0.join("cel-vizjel");
    let j = fut(&tar, &["jo.jpg"], &cel2, &b);
    assert_eq!((j.kesz.len(), j.hibas.len(), j.hiba_fajta), (0, 1, "write"));
    assert!(j.okok[0].contains("vízjel"), "{:?}", j.okok);
    assert_eq!(darab(&cel2)?, 0);
    let mut b = alap();
    b.vizjel = Some(String::new());
    assert_eq!(fut(&tar, &["jo.jpg"], &cel2, &b).kesz.len(), 1);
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
