//! Az export felületi próbái valódi billentyű- és egéreseménnyel (#738): a gyorsbillentyű, a
//! felülírás Igen és Nem ága, az üres célmappa, a célmappa megnyitása és a PicasaPy-képek.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use image::RgbImage;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model};

use super::super::exportalas_beallitas::ExportBeallitasok;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::ProjektAllapot;
use crate::lemezen_megkeres::{parancssor, Celpont, Indito, Parancssor, Platform, Varakozas};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::figyelt_gyokerek::feloldott_gyoker;
use crate::{AthelyezesAllapot, AthelyezesLap, HibasavAllapot};

type Eredmeny = Result<(), String>;

// a gombok közepe 1000x680-as ablakban (referencia/picasapy-export-parbeszed)
const EXPORTALAS_GOMB: (f32, f32) = (672.0, 532.0);
const IGEN_GOMB: (f32, f32) = (557.0, 350.0);
const NEM_GOMB: (f32, f32) = (650.0, 350.0);
const OK_GOMB: (f32, f32) = (660.0, 350.0);
const TALLOZAS_GOMB: (f32, f32) = (751.0, 132.0);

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
        // egyetlen mentőszál, mint a programban, különben két írás felülírhatja egymást
        let mut p = Proba::uj_beallitassal(680, Some(BeallitasIro::indit(gyorstar.clone())))?;
        p.kezelo.gyorstar = Some(gyorstar.clone());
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
fn a_nem_ag_semmit_nem_exportal_es_a_hely_nem_tarolodik() -> Eredmeny {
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
    let valasztott = hely.to_string_lossy().into_owned();
    // a beállítások mentődnek, a hely csak elindult exportnál (PicasaPy `startExport`)
    k.var("a beállítások mentése", |k| {
        beallitas_tar::ertek(&k.gyorstar, "export/size").is_some()
    })?;
    assert!(ExportBeallitasok::beolvas(&k.gyorstar).hely.is_empty());
    assert!(cel.join("regi.jpg").is_file());
    assert!(!cel.join("0.jpg").exists());
    assert!(k.nyitottak().is_empty());
    k.nyit()?;
    // ugyanabban a futásban a párbeszéd a választott helyet mutatja
    assert_eq!(f(&k.p).get_export_hely().as_str(), valasztott);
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
    // a hibafajta fejléce, majd a fájlnév a tényleges okkal
    let ok = pr_thumbs::belyegkep::dekodol_tajolva(&k.forras, u16::MAX)
        .err()
        .ok_or("a rossz forrás dekódolható")?;
    let szoveg = f(&k.p).get_szoveg().to_string();
    assert!(szoveg.contains("\nLemezhiba miatt"), "{szoveg}");
    assert!(szoveg.ends_with(&format!("\n0.jpg: {ok}")), "{szoveg}");
    std::thread::sleep(Duration::from_millis(100));
    k.p.kezelo.utem(&k.p.app);
    assert!(k.nyitottak().is_empty());
    Ok(())
}

#[test]
fn a_tallozas_hibaja_a_hibasavba_kerul() -> Eredmeny {
    let mut k = Kornyezet::uj("tallozas")?;
    k.p.kezelo.athelyezes.export_mappa_valaszto = Some(Arc::new(|_: &str, _: &str| {
        Err("nincs mappaválasztó".to_owned())
    }));
    k.nyit()?;
    k.kattint(TALLOZAS_GOMB);
    k.var("a hibasáv", |k| {
        let sav = k.p.app.global::<HibasavAllapot>().get_szoveg();
        sav.contains("nincs mappaválasztó")
    })?;
    assert!(f(&k.p).get_export_nyitva(), "a párbeszéd nyitva marad");
    Ok(())
}

/// Valódi dupla kattintás az első képre: a nézőt nyitja.
fn dupla_kattintas_az_elso_kepre(p: &mut Proba) -> Eredmeny {
    p.menut_rajzol();
    let (x, y) = {
        let a = p.kezelo.allapot.borrow();
        let sor = crate::elrendezes::foto_sora(&a.sorok, 0).ok_or("nincs rácssor")?;
        let meret = p.app.get_cella_meret();
        let racs = p.app.get_racs_szelesseg();
        let szel = crate::elrendezes::cella_kiosztott_szelesseg(racs, meret);
        let teteje = crate::elrendezes::sor_teteje(&a.sorok, sor, a.sor_magassag());
        (272.0 + szel / 2.0, 90.0 + teteje + 9.0 + meret / 2.0)
    };
    p.kattint(x, y, &[]);
    p.kattint(x, y, &[]);
    Ok(())
}

/// A nyitott párbeszédből a megadott hely alá exportál, bezár, és a célmappa fájljait adja.
fn exportalt_fajlok(k: &mut Kornyezet, hely: &str) -> Result<Vec<String>, String> {
    k.var("a párbeszéd", |k| f(&k.p).get_export_nyitva())?;
    k.p.menut_rajzol();
    k.p.menut_rajzol();
    let hely = k.gyoker.join(hely);
    k.exportal_ide(&hely);
    k.var("az összegzés", |k| k.lap() == AthelyezesLap::Osszegzes)?;
    k.kattint(OK_GOMB);
    k.var("a bezárás", |k| k.lap() == AthelyezesLap::Nincs)?;
    let mut nevek = Vec::new();
    for bejegyzes in std::fs::read_dir(hely.join("Nyaralas")).map_err(hiba)? {
        let nev = bejegyzes.map_err(hiba)?.file_name();
        nevek.push(nev.to_string_lossy().into_owned());
    }
    Ok(nevek)
}

#[test]
fn nyitott_nezoben_a_menu_es_a_billentyu_a_latott_kepet_exportalja() -> Eredmeny {
    let mut k = Kornyezet::uj("nezo")?;
    let masodik = k.forras.with_file_name("1.jpg");
    RgbImage::from_pixel(64, 48, image::Rgb([30, 200, 30]))
        .save(&masodik)
        .map_err(hiba)?;
    k.p.kezelo.allapot.borrow_mut().fotok[1].ut = masodik;
    dupla_kattintas_az_elso_kepre(&mut k.p)?;
    assert!(k.p.app.get_nezo_nyitva(), "a néző nem nyílt meg");
    // lapozás a második képre
    let nyil: slint::SharedString = Key::RightArrow.into();
    let ablak = k.p.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: nyil.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: nyil });
    k.p.kezelo.utem(&k.p.app);

    k.p.menupont_kattintas("menuFile", "menuFileExport")?;
    assert_eq!(exportalt_fajlok(&mut k, "menu")?, ["1.jpg"]);
    assert!(k.p.app.get_nezo_nyitva(), "az export nem zárja be a nézőt");

    let s: slint::SharedString = "S".into();
    let ablak = k.p.app.window();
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
    assert_eq!(exportalt_fajlok(&mut k, "billentyu")?, ["1.jpg"]);
    Ok(())
}

fn projektek(p: &Proba) -> Vec<String> {
    let sorok = p.app.global::<ProjektAllapot>().get_mappak();
    sorok.iter().map(|sor| sor.nev.to_string()).collect()
}

/// Az oldalsáv Projektek szakasza a PicasaPy `ProjectsSection.qml` képével (a PicasaPy
/// görgetősávja a jobb szélen kimarad).
fn projektek_osszevetese(sajat: &RgbImage, allapot: &str, y: u32, mag: u32) -> Eredmeny {
    let fajl = format!("picasapy-projektek/{allapot}.png");
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&fajl)?;
    let minta = image::open(ut).map_err(hiba)?.into_rgb8();
    let elteres = crate::kepernyokep::kepek_osszevetese(
        &image::imageops::crop_imm(sajat, 0, y, 226, mag).to_image(),
        &image::imageops::crop_imm(&minta, 0, 0, 226, mag).to_image(),
        64,
    )?;
    let sor = format!(
        "FELULETHUSEG: {allapot}-oldalsav terulet=0,{y},226x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    io::Write::write_all(&mut io::stdout(), sor.as_bytes()).map_err(hiba)?;
    if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
        return Err(sor);
    }
    Ok(())
}

#[test]
fn az_exportalt_mappa_az_oldalsavon_latszik_es_kattintasra_megnyilik() -> Eredmeny {
    let mut k = Kornyezet::uj("oldalsav")?;
    k.p.kezelo.utem(&k.p.app);
    assert!(projektek(&k.p).is_empty());
    k.p.menut_rajzol();
    let alap = k.p.app.get_mappafejlec_y();
    // üresen is látszik a fejléc: „Projektek (0)”
    let ures = k.pillanatkep()?;
    projektek_osszevetese(&ures, "projektek-ures", alap.round() as u32 - 22, 22)?;
    k.nyit()?;
    k.exportal_ide(&k.gyoker.join("ki"));
    k.var("az összegzés", |k| k.lap() == AthelyezesLap::Osszegzes)?;
    k.var("az exportált mappa sora", |k| {
        projektek(&k.p) == ["Nyaralas"]
    })?;
    k.kattint(OK_GOMB);
    k.var("a bezárás", |k| k.lap() == AthelyezesLap::Nincs)?;
    // a képtár a feloldott útvonalat ismeri (Windowson a rövid név helyett a teljeset)
    let cel = feloldott_gyoker(&k.gyoker.join("ki").join("Nyaralas"));
    let cel_szoveg = cel.to_string_lossy().into_owned();

    // a fejléc üresen is ott volt, a gyűjtemény nyitva indul: a sor alatta jelenik meg
    k.p.menut_rajzol();
    let nyitott = k.p.app.get_mappafejlec_y();
    assert_eq!(nyitott, alap + 37.0);
    let oldalsav = k.pillanatkep()?;

    // a sorra kattintva a mappa a rácsba kerül és kijelölt lesz
    k.kattint((60.0, nyitott - 11.0));
    let cel_most = cel_szoveg.clone();
    k.var("a mappa a rácsban, kijelölve", |k| {
        let allapot = k.p.kezelo.allapot.borrow();
        allapot.mappa_index_ut(&cel_most).is_some()
            && k.p.app.global::<ProjektAllapot>().get_aktiv_ut() == cel_most.as_str()
    })?;
    assert!(k
        .p
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .any(|foto| foto.ut == cel.join("0.jpg")));

    // a mappába azóta került kép az újabb kattintásra megjelenik
    let ujabb = cel.join("ujabb.jpg");
    std::fs::copy(cel.join("0.jpg"), &ujabb).map_err(hiba)?;
    k.kattint((60.0, nyitott - 11.0));
    k.var("az újabb kép a rácsban", |k| {
        let allapot = k.p.kezelo.allapot.borrow();
        allapot.fotok.iter().any(|foto| foto.ut == ujabb)
    })?;

    // újraindítás után a lista megmarad, a közben eltűnt mappa nem látszik
    let gyorstar = k.gyorstar.clone();
    let lista = format!("{}|/nincs/ilyen/mappa", cel_szoveg.replace(' ', "%20"));
    std::thread::sleep(Duration::from_millis(100)); // a mentőszál sora kiürül
    beallitas_tar::kiir(
        &gyorstar,
        &[("export/exportedfolders", TaroltErtek::Szoveg(lista))],
    )?;
    std::thread::spawn(move || ujrainditas_utan(gyorstar))
        .join()
        .map_err(|_| "az újraindított program próbája megállt".to_owned())??;

    projektek_osszevetese(&oldalsav, "projektek", nyitott.round() as u32 - 59, 59)
}

/// Szimbolikus linken át megadott célnál is kijelölt lesz a megnyitott mappa sora.
#[cfg(unix)]
#[test]
fn linken_at_exportalt_mappa_sora_is_kijelolt_lesz() -> Eredmeny {
    let mut k = Kornyezet::uj("oldalsav-link")?;
    let (valodi, link) = (k.gyoker.join("valodi"), k.gyoker.join("link"));
    std::fs::create_dir_all(&valodi).map_err(hiba)?;
    std::os::unix::fs::symlink(&valodi, &link).map_err(hiba)?;
    k.nyit()?;
    k.exportal_ide(&link);
    k.var("az összegzés", |k| k.lap() == AthelyezesLap::Osszegzes)?;
    k.var("az exportált mappa sora", |k| {
        projektek(&k.p) == ["Nyaralas"]
    })?;
    k.kattint(OK_GOMB);
    k.var("a bezárás", |k| k.lap() == AthelyezesLap::Nincs)?;
    k.p.menut_rajzol();
    let sor_y = k.p.app.get_mappafejlec_y() - 11.0;
    k.kattint((60.0, sor_y));
    let vart = valodi.join("Nyaralas").to_string_lossy().into_owned();
    k.var("a sor kijelölve", |k| {
        let allapot = k.p.app.global::<ProjektAllapot>();
        allapot.get_aktiv_ut() == vart.as_str()
            && allapot
                .get_mappak()
                .iter()
                .all(|mappa| mappa.ut == vart.as_str())
    })
}

#[path = "exportalas_maradek_tesztek.rs"]
mod maradek_738;

/// A felület szálanként egyszer indítható, ezért ez új szálon fut.
fn ujrainditas_utan(gyorstar: PathBuf) -> Eredmeny {
    let mut p = Proba::uj_gyorstarral(680, gyorstar)?;
    for _ in 0..500 {
        p.kezelo.utem(&p.app);
        if !projektek(&p).is_empty() {
            assert_eq!(projektek(&p), ["Nyaralas"]);
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err("az exportált mappa az újraindítás után nem látszik".to_owned())
}
