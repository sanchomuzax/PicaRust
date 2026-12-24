//! Az export felületi próbái valódi billentyű- és egéreseménnyel (#738): a gyorsbillentyű, a
//! felülírás Igen és Nem ága, az üres célmappa, a célmappa megnyitása és a PicasaPy-képek.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use image::RgbImage;
use slint::platform::{Key, WindowEvent};
use slint::ComponentHandle;

use super::super::exportalas_beallitas::ExportBeallitasok;
use crate::felulet::racs_tesztek::Proba;
use crate::lemezen_megkeres::{parancssor, Celpont, Indito, Parancssor, Platform, Varakozas};
use crate::{AthelyezesAllapot, AthelyezesLap};

type Eredmeny = Result<(), String>;

// a gombok közepe 1000x680-as ablakban (referencia/picasapy-export-parbeszed)
const EXPORTALAS_GOMB: (f32, f32) = (672.0, 532.0);
const IGEN_GOMB: (f32, f32) = (557.0, 350.0);
const NEM_GOMB: (f32, f32) = (650.0, 350.0);
const OK_GOMB: (f32, f32) = (660.0, 350.0);

/// A fájlkezelő helyett csak feljegyzi a parancsot.
struct HamisNyito(Arc<Mutex<Vec<Parancssor>>>);

impl Indito for HamisNyito {
    fn indit(&self, parancs: &Parancssor) -> io::Result<Varakozas> {
        if let Ok(mut lista) = self.0.lock() {
            lista.push(parancs.clone());
        }
        Ok(Box::new(|| Ok(0)))
    }
}

/// Próbaprogram egy kijelölt képpel a `Nyaralas` mappából.
struct Kornyezet {
    p: Proba,
    gyoker: PathBuf,
    gyorstar: PathBuf,
    forras: PathBuf,
    nyitott: Arc<Mutex<Vec<Parancssor>>>,
}

impl Drop for Kornyezet {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.gyoker);
    }
}

fn f(p: &Proba) -> AthelyezesAllapot<'_> {
    p.app.global()
}

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Kornyezet {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-export-738-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        let forras = gyoker.join("Nyaralas").join("0.jpg");
        let gyorstar = gyoker.join("gyorstar");
        std::fs::create_dir_all(gyoker.join("Nyaralas")).map_err(hiba)?;
        std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
        RgbImage::from_pixel(320, 240, image::Rgb([200, 30, 30]))
            .save(&forras)
            .map_err(hiba)?;
        let mut p = Proba::uj_gyorstarral(680, gyorstar.clone())?;
        let nyitott = Arc::new(Mutex::new(Vec::new()));
        p.kezelo.athelyezes.export_mappa_nyito = Some(Arc::new(HamisNyito(Arc::clone(&nyitott))));
        p.kezelo.allapot.borrow_mut().fotok[0].ut = forras.clone();
        Ok(Self {
            p,
            gyoker,
            gyorstar,
            forras,
            nyitott,
        })
    }

    fn var(&mut self, mit: &str, kesz: impl Fn(&Self) -> bool) -> Eredmeny {
        for _ in 0..500 {
            self.p.kezelo.utem(&self.p.app);
            if kesz(self) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(format!("nem állt elő: {mit}"))
    }

    fn lap(&self) -> AthelyezesLap {
        f(&self.p).get_lap()
    }

    /// Kijelöli a képet, majd valódi Ctrl+Shift+S billentyűvel nyitja a párbeszédet.
    fn nyit(&mut self) -> Eredmeny {
        self.p.kep_kattintas(0, &[])?;
        self.p.kezelo.utem(&self.p.app);
        let ablak = self.p.app.window();
        let s: slint::SharedString = "S".into();
        for billentyu in [Key::Control, Key::Shift] {
            ablak.dispatch_event(WindowEvent::KeyPressed {
                text: billentyu.into(),
            });
        }
        ablak.dispatch_event(WindowEvent::KeyPressed { text: s.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: s });
        for billentyu in [Key::Shift, Key::Control] {
            ablak.dispatch_event(WindowEvent::KeyReleased {
                text: billentyu.into(),
            });
        }
        self.var("a párbeszéd a Ctrl+Shift+S után", |k| {
            f(&k.p).get_export_nyitva()
        })?;
        // a párbeszéd az első képkockával jön létre
        self.p.menut_rajzol();
        self.p.menut_rajzol();
        Ok(())
    }

    fn kattint(&mut self, (x, y): (f32, f32)) {
        self.p.menut_rajzol();
        self.p.kattint(x, y, &[]);
    }

    /// Beállítja a helyet, és az Exportálás gombra kattint.
    fn exportal_ide(&mut self, hely: &Path) {
        f(&self.p).set_export_hely(hely.to_string_lossy().into_owned().into());
        self.kattint(EXPORTALAS_GOMB);
    }

    fn nyitottak(&self) -> Vec<Parancssor> {
        self.nyitott.lock().map(|l| l.clone()).unwrap_or_default()
    }

    fn pillanatkep(&self) -> Result<RgbImage, String> {
        self.p.menut_rajzol();
        self.p.ablak.request_redraw();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        self.p.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let nyers = puffer.iter().flat_map(|px| [px.r, px.g, px.b]).collect();
        RgbImage::from_raw(1000, 680, nyers).ok_or_else(|| "hibás puffer".to_owned())
    }
}

/// Célmappa egy régi fájllal.
fn regi_cel(hely: &Path) -> Result<PathBuf, String> {
    let cel = hely.join("Nyaralas");
    std::fs::create_dir_all(&cel).map_err(hiba)?;
    std::fs::write(cel.join("regi.jpg"), "régi").map_err(hiba)?;
    Ok(cel)
}

/// Azonos terület a PicaRust- és a PicasaPy-képen; a mért sort kiírja, 5% fölött hiba.
fn osszevet(allapot: &str, sajat: &RgbImage, (x, y, szel, mag): (u32, u32, u32, u32)) -> Eredmeny {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-export-parbeszed/{allapot}.png"
    ))?;
    let minta = image::open(ut).map_err(hiba)?.into_rgb8();
    let elteres = crate::kepernyokep::kepek_osszevetese(
        &image::imageops::crop_imm(sajat, x, y, szel, mag).to_image(),
        &image::imageops::crop_imm(&minta, x, y, szel, mag).to_image(),
        64,
    )?;
    let sor = format!(
        "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(hiba)?;
    if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
        return Err(sor);
    }
    Ok(())
}

#[test]
fn a_gyorsbillentyu_nyitja_a_parbeszedet_es_a_kep_a_picasapyval_egyezik() -> Eredmeny {
    let mut k = Kornyezet::uj("parbeszed")?;
    k.nyit()?;
    assert_eq!(f(&k.p).get_export_nev(), "Nyaralas");
    f(&k.p).set_export_hely("/kepek/Exportálások".into());
    let kep = k.pillanatkep()?;
    osszevet("export-parbeszed", &kep, (195, 83, 610, 474))
}

#[test]
fn a_felulirasi_kerdes_igen_aga_urit_exportal_es_megnyitja_a_celt() -> Eredmeny {
    let mut k = Kornyezet::uj("igen")?;
    let cel = regi_cel(&k.gyoker.join("ki"))?;
    k.nyit()?;
    k.exportal_ide(&k.gyoker.join("ki"));
    k.var("a felülírás kérdése", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    let kerdes = k.pillanatkep()?;
    assert!(cel.join("regi.jpg").is_file(), "a válasz előtt törölt");
    k.kattint(IGEN_GOMB);
    k.var("az összegzés", |k| k.lap() == AthelyezesLap::Osszegzes)?;
    let eredmeny = k.pillanatkep()?;
    assert!(f(&k.p).get_szoveg().contains("1 kép exportálva."));
    assert!(!cel.join("regi.jpg").exists(), "az Igen nem ürített");
    assert!(cel.join("0.jpg").is_file());
    k.var("a célmappa megnyitása", |k| !k.nyitottak().is_empty())?;
    assert_eq!(
        k.nyitottak(),
        [parancssor(Platform::futo(), &Celpont::Mappa(cel.clone()))]
    );
    k.kattint(OK_GOMB);
    k.var("a bezárás", |k| k.lap() == AthelyezesLap::Nincs)?;
    let kerdes_eredmeny = osszevet("felulirasi-kerdes", &kerdes, (304, 272, 392, 95));
    let eredmeny_eredmeny = osszevet("eredmeny", &eredmeny, (284, 272, 432, 95));
    kerdes_eredmeny.and(eredmeny_eredmeny)
}

#[test]
fn a_nem_ag_semmit_nem_exportal_es_a_hely_megmarad() -> Eredmeny {
    let mut k = Kornyezet::uj("nem")?;
    let hely = k.gyoker.join("masik");
    let cel = regi_cel(&hely)?;
    k.nyit()?;
    k.exportal_ide(&hely);
    k.var("a felülírás kérdése", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.kattint(NEM_GOMB);
    k.var("a bezárás", |k| k.lap() == AthelyezesLap::Nincs)?;
    let elfogadott = hely.to_string_lossy().into_owned();
    k.var("a hely elmentése", |k| {
        ExportBeallitasok::beolvas(&k.gyorstar).hely == elfogadott
    })?;
    assert!(cel.join("regi.jpg").is_file());
    assert!(!cel.join("0.jpg").exists());
    assert!(k.nyitottak().is_empty());
    k.nyit()?;
    assert_eq!(f(&k.p).get_export_hely().as_str(), elfogadott);
    Ok(())
}

#[test]
fn az_ures_letezo_celmappara_nem_jon_kerdes() -> Eredmeny {
    let mut k = Kornyezet::uj("ures")?;
    let hely = k.gyoker.join("ures-hely");
    std::fs::create_dir_all(hely.join("Nyaralas")).map_err(hiba)?;
    k.nyit()?;
    k.exportal_ide(&hely);
    k.var("az összegzés", |k| {
        assert_ne!(k.lap(), AthelyezesLap::Megerosites, "kérdés jött");
        k.lap() == AthelyezesLap::Osszegzes
    })?;
    assert!(hely.join("Nyaralas").join("0.jpg").is_file());
    Ok(())
}

#[test]
fn a_hibas_export_utan_nem_nyilik_meg_a_celmappa() -> Eredmeny {
    let mut k = Kornyezet::uj("hibas")?;
    std::fs::write(&k.forras, "nem kép").map_err(hiba)?;
    k.nyit()?;
    k.exportal_ide(&k.gyoker.join("ki"));
    k.var("a hiba", |k| k.lap() == AthelyezesLap::Hiba)?;
    assert!(f(&k.p).get_szoveg().contains("0.jpg: "));
    std::thread::sleep(Duration::from_millis(100));
    k.p.kezelo.utem(&k.p.app);
    assert!(k.nyitottak().is_empty());
    Ok(())
}
