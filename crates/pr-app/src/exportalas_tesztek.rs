//! Az exportmotor próbái (#603) a PicasaPy futtatásával mért viselkedésre.
use super::*;
use image::RgbImage;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};
struct Tar(PathBuf);
impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        static N: AtomicUsize = AtomicUsize::new(0);
        let gyoker = std::env::temp_dir().join(format!(
            "pr-export-{nev}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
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
/// Színátmenet: balra sötét piros, jobbra világos, hogy a tükrözés látszódjon.
fn kep(ut: &Path, szel: u32, mag: u32) -> Result<(), String> {
    let kep = RgbImage::from_fn(szel, mag, |x, y| {
        image::Rgb([
            (x * 255 / szel.max(1)) as u8,
            (y * 255 / mag.max(1)) as u8,
            128,
        ])
    });
    kep.save(ut).map_err(|e| e.to_string())
}
fn meret(ut: &Path) -> Result<(u32, u32), String> {
    image::image_dimensions(ut).map_err(|e| e.to_string())
}
fn bajtok(ut: &Path) -> Result<Vec<u8>, String> {
    fs::read(ut).map_err(|e| e.to_string())
}
fn elemek(utak: &[PathBuf]) -> Vec<Elem> {
    utak.iter().cloned().map(Elem::uj).collect()
}

#[test]
fn bajthu_masolas_png_jpegge_atmeretezes_kerekit() -> Result<(), String> {
    let tar = Tar::uj("noop")?;
    kep(&tar.f("Nagy.JPG"), 640, 480)?;
    kep(&tar.f("grad.png"), 640, 480)?;
    let regi = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let fajl = fs::File::options().write(true).open(tar.f("Nagy.JPG"));
    fajl.and_then(|f| f.set_modified(regi))
        .map_err(|e| e.to_string())?;
    let j = exportal(
        &elemek(&[tar.f("Nagy.JPG"), tar.f("grad.png")]),
        &tar.cel(),
        &Beallitasok::default(),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    // kisbetűs kiterjesztés, azonos bájtok és mtime (mért); a PNG JPEG-be fordul
    assert_eq!(
        bajtok(&tar.cel().join("Nagy.jpg"))?,
        bajtok(&tar.f("Nagy.JPG"))?
    );
    let mtime = fs::metadata(tar.cel().join("Nagy.jpg")).and_then(|a| a.modified());
    assert_eq!(mtime.map_err(|e| e.to_string())?, regi);
    assert_eq!(meret(&tar.cel().join("grad.jpg"))?, (640, 480));
    // átméretezés: a leghosszabb oldal a korlát, a másik kerekítve (scale_down)
    kep(&tar.f("szeles.jpg"), 1000, 500)?;
    kep(&tar.f("magas.jpg"), 333, 1000)?;
    let b = Beallitasok {
        max_meret: Some(320),
        ..Default::default()
    };
    let cel2 = tar.0.join("cel2");
    let j = exportal(
        &elemek(&[tar.f("szeles.jpg"), tar.f("magas.jpg")]),
        &cel2,
        &b,
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    assert_eq!(meret(&cel2.join("szeles.jpg"))?, (320, 160));
    assert_eq!(meret(&cel2.join("magas.jpg"))?, (107, 320));
    // a képnél nagyobb korlát nem nagyít, de újrakódol (mért)
    let b = Beallitasok {
        max_meret: Some(1600),
        ..Default::default()
    };
    let cel3 = tar.0.join("cel3");
    exportal(&elemek(&[tar.f("Nagy.JPG")]), &cel3, &b);
    assert_eq!(meret(&cel3.join("Nagy.jpg"))?, (640, 480));
    assert_ne!(bajtok(&cel3.join("Nagy.jpg"))?, bajtok(&tar.f("Nagy.JPG"))?);
    Ok(())
}

#[test]
fn utkozes_es_sorszamozas() -> Result<(), String> {
    let tar = Tar::uj("nev")?;
    kep(&tar.f("grad.jpg"), 64, 48)?;
    fs::create_dir_all(tar.cel()).map_err(|e| e.to_string())?;
    fs::write(tar.cel().join("grad.jpg"), b"regi").map_err(|e| e.to_string())?;
    fs::write(tar.cel().join("grad-1.jpg"), b"regi").map_err(|e| e.to_string())?;
    let j = exportal(
        &elemek(&[tar.f("grad.jpg"), tar.f("grad.jpg")]),
        &tar.cel(),
        &Beallitasok::default(),
    );
    let nevek: Vec<_> = j
        .kesz
        .iter()
        .filter_map(|u| u.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .collect();
    assert_eq!(nevek, ["grad-2.jpg", "grad-3.jpg"]);
    assert_eq!(bajtok(&tar.cel().join("grad.jpg"))?, b"regi");
    // 12 elemnél egységesen kétjegyű előtag (mért)
    let sok: Vec<_> = (0..12).map(|_| Elem::uj(tar.f("grad.jpg"))).collect();
    let b = Beallitasok {
        sorszamozas: true,
        ..Default::default()
    };
    let cel2 = tar.0.join("cel2");
    assert_eq!(exportal(&sok, &cel2, &b).kesz.len(), 12);
    assert!(cel2.join("01-grad.jpg").is_file() && cel2.join("12-grad.jpg").is_file());
    Ok(())
}

#[test]
fn minosegfokozatok_es_hibaagak() -> Result<(), String> {
    assert_eq!(MinosegFokozat::Automatikus.minoseg(), 85);
    assert_eq!(MinosegFokozat::Normal.minoseg(), 85);
    assert_eq!(MinosegFokozat::Maximalis.minoseg(), 93);
    assert_eq!(MinosegFokozat::Minimalis.minoseg(), 65);
    assert_eq!(MinosegFokozat::Egyeni(0).minoseg(), 1);
    assert!(MinosegFokozat::Automatikus.automatikus());
    assert_eq!(MERET_ELOBEALLITASOK, [320, 480, 640, 800, 1024, 1200, 1600]);
    let tar = Tar::uj("minoseg")?;
    let mut mag = 7u32;
    let zaj = RgbImage::from_fn(400, 200, |_, _| {
        mag = mag.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        image::Rgb([(mag >> 24) as u8, (mag >> 16) as u8, (mag >> 8) as u8])
    });
    zaj.save(tar.f("zaj.jpg")).map_err(|e| e.to_string())?;
    let mut meretek = Vec::new();
    for fokozat in [
        MinosegFokozat::Minimalis,
        MinosegFokozat::Normal,
        MinosegFokozat::Maximalis,
    ] {
        let cel = tar.0.join(format!("cel-{}", fokozat.minoseg()));
        let b = Beallitasok {
            max_meret: Some(400),
            fokozat,
            ..Default::default()
        };
        exportal(&elemek(&[tar.f("zaj.jpg")]), &cel, &b);
        meretek.push(
            fs::metadata(cel.join("zaj.jpg"))
                .map_err(|e| e.to_string())?
                .len(),
        );
    }
    // zajos képen a fájlméret a fokozattal nő, ahogy a PicasaPy mérése is adta
    assert!(
        meretek[0] < meretek[1] && meretek[1] < meretek[2],
        "{meretek:?}"
    );
    // hibás elem nem állítja le a köteget; fájl-cél minden elemet jelez (mért)
    fs::write(tar.f("rossz.jpg"), b"nem kep").map_err(|e| e.to_string())?;
    kep(&tar.f("jo.jpg"), 64, 48)?;
    let j = exportal(
        &elemek(&[tar.f("rossz.jpg"), tar.f("jo.jpg")]),
        &tar.cel(),
        &Beallitasok::default(),
    );
    assert_eq!(
        (j.kesz.len(), j.hibas.len(), j.okok.len(), j.hiba_fajta),
        (1, 1, 1, "write")
    );
    fs::write(tar.0.join("fajlcel"), b"x").map_err(|e| e.to_string())?;
    let j = exportal(
        &elemek(&[tar.f("jo.jpg")]),
        &tar.0.join("fajlcel"),
        &Beallitasok::default(),
    );
    assert_eq!((j.hibas.len(), j.hiba_fajta), (1, "destdir"));
    Ok(())
}
