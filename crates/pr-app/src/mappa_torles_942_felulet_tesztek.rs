//! A mappa törlése, eltávolítása, elrejtése és bélyegképfrissítése a valódi `Kezelo`-n (#942):
//! valódi képtár a lemezen, a helyi menü és a Mappa főmenü valódi kattintással, a kérdés egérrel
//! és billentyűvel, utána a lemez, az ini, a mentett listák és a felület állapota.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, SharedString};

use super::super::*;
use crate::felulet::mappalista_felulet_tesztek::{rajz, TesztGyorstar};
use crate::felulet_generalt::{KeresoAllapot, MappaMuveletAllapot, MappaParbeszedFajta};
use crate::mappa_muveletek::{eltavolitas_kerdese, torles_kerdese};
use crate::mappalista_nezet::RendszerMappak;
use crate::ures_allapot::tesztek::probaablak;
use crate::{MenuAllapot, TarsitasAllapot};

type Eredmeny942 = Result<(), String>;

#[path = "mappa_torles_942_kep_tesztek.rs"]
mod kep;

const NEM_X: f32 = 636.0;
const MEGSE_X: f32 = 631.0;

#[derive(Debug, Clone, Copy)]
struct Rajzolt {
    panel: i32,
    sor: i32,
    x: f32,
    y: f32,
    magassag: f32,
}

fn hibaszoveg(hiba: impl std::fmt::Display) -> String {
    hiba.to_string()
}

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    rajzoltak: Rc<RefCell<Vec<Rajzolt>>>,
    cimek: Vec<Rajzolt>,
}

impl Proba {
    fn indit(gyoker: &Path, gyorstar: &Path, kuka: &Path, mappa_db: usize) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        let kezelo = Kezelo::teszt_uj(
            &app,
            gyoker.to_path_buf(),
            gyorstar.to_path_buf(),
            RendszerMappak::default(),
            Vec::new(),
        );
        crate::mappa_muveletek_felulet::bekot_kukaval(
            &app,
            &kezelo.felulet_ki,
            Some(kuka.to_path_buf()),
        );
        crate::munkasok::indit_belyegkep_szalak(1, &kezelo.munkak, &kezelo.eredmeny_ki, gyorstar);
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        let rajzoltak = Rc::new(RefCell::new(Vec::new()));
        let jegyzet = Rc::clone(&rajzoltak);
        app.global::<MenuAllapot>()
            .on_megjelent(move |panel, sor, _, _, x, y, _, magassag| {
                jegyzet.borrow_mut().push(Rajzolt {
                    panel,
                    sor,
                    x,
                    y,
                    magassag,
                });
            });
        app.global::<MenuAllapot>().set_jelentsen(true);
        crate::munkasok::indit_indulo_beolvasas_csak_gyokerrel(
            gyoker.to_path_buf(),
            gyorstar.to_path_buf(),
            gyorstar.join("arcnaplo.txt"),
            kezelo.eredmeny_ki.clone(),
            false,
        );
        let mut proba = Self {
            ablak,
            app,
            kezelo,
            rajzoltak,
            cimek: Vec::new(),
        };
        proba.var("a mappalista betöltése", |p| p.mappak().len() == mappa_db)?;
        proba.cimek = proba
            .rajzoltak
            .borrow()
            .iter()
            .filter(|r| r.panel == -1)
            .copied()
            .collect();
        Ok(proba)
    }

    fn rajzol(&self) {
        slint::platform::update_timers_and_animations();
        rajz(&self.ablak);
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
    }

    fn var(&mut self, mire: &str, feltetel: impl Fn(&Self) -> bool) -> Eredmeny942 {
        let hatarido = Instant::now() + Duration::from_secs(20);
        loop {
            self.kezelo.utem(&self.app);
            self.rajzol();
            if feltetel(self) {
                return Ok(());
            }
            if Instant::now() > hatarido {
                return Err(format!(
                    "nem történt meg: {mire}; mappák: {:?}; hiba: {}",
                    self.mappak(),
                    self.hiba()
                ));
            }
        }
    }

    fn figyelo_korok(&mut self) {
        let vege = Instant::now() + Duration::from_millis(2500);
        while Instant::now() < vege {
            self.kezelo.utem(&self.app);
            self.rajzol();
        }
    }

    fn kattint(&mut self, (x, y): (f32, f32), button: PointerEventButton) {
        let position = LogicalPosition::new(x, y);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.kezelo.utem(&self.app);
        self.rajzol();
    }

    fn billentyu(&mut self, text: impl Into<SharedString>) {
        let text = text.into();
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        self.kezelo.utem(&self.app);
        self.rajzol();
    }

    /// A mappalista mappasorainak nevei, rendezve.
    fn mappak(&self) -> Vec<String> {
        let mut nevek: Vec<String> = self
            .app
            .get_mappak()
            .iter()
            .filter(|sor| sor.fajta == "folder")
            .map(|sor| sor.nev.to_string())
            .collect();
        nevek.sort();
        nevek
    }

    fn sor_pontja(&self, nev: &str) -> Result<(f32, f32), String> {
        let index = self
            .app
            .get_mappak()
            .iter()
            .position(|sor| sor.fajta == "folder" && sor.nev == nev)
            .ok_or_else(|| format!("nincs mappasor: {nev}; mappák: {:?}", self.mappak()))?;
        let index = u16::try_from(index).map_or(0.0, f32::from);
        Ok((60.0, self.app.get_mappafejlec_y() + 33.0 + 22.0 * index))
    }

    fn valaszd_a_mappat(&mut self, nev: &str) -> Eredmeny942 {
        let pont = self.sor_pontja(nev)?;
        self.kattint(pont, PointerEventButton::Left);
        Ok(())
    }

    /// A rácsban látszó képek száma.
    fn lathato(&self) -> usize {
        self.kezelo.allapot.borrow().lathato_db()
    }

    fn foto_utak(&self) -> Vec<PathBuf> {
        self.kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .map(|foto| foto.ut.clone())
            .collect()
    }

    fn kijelolt_utak(&self) -> Vec<PathBuf> {
        let allapot = self.kezelo.allapot.borrow();
        self.kezelo
            .kijeloles
            .kijelolt()
            .iter()
            .filter_map(|&id| allapot.fotok.get(id))
            .map(|foto| foto.ut.clone())
            .collect()
    }

    /// A mappasor helyi menüje valódi jobb kattintással.
    fn helyi_menu(&mut self, nev: &str) -> Eredmeny942 {
        let pont = self.sor_pontja(nev)?;
        self.rajzoltak.borrow_mut().clear();
        self.kattint(pont, PointerEventButton::Right);
        self.rajzol();
        Ok(())
    }

    fn sorra_kattint(&mut self, sor: Rajzolt) {
        self.kattint(
            (sor.x + 12.0, sor.y + sor.magassag / 2.0),
            PointerEventButton::Left,
        );
    }

    /// A Mappa főmenü a címére kattintva.
    fn mappa_fomenu(&mut self) -> Eredmeny942 {
        let sorszam = crate::menusor::fomenuk()
            .iter()
            .position(|menu| menu.azonosito == "menuFolder")
            .ok_or("nincs Mappa főmenü")?;
        let sorszam = i32::try_from(sorszam).map_err(hibaszoveg)?;
        let cim = self
            .cimek
            .iter()
            .find(|r| r.sor == sorszam)
            .copied()
            .ok_or("nincs kirajzolt Mappa cím")?;
        self.rajzoltak.borrow_mut().clear();
        self.sorra_kattint(cim);
        self.rajzol();
        Ok(())
    }

    /// A nyitott menü kirajzolt tétele az azonosítója szerint, és hogy le van-e tiltva.
    fn tetel(&self, azonosito: &str) -> Result<(Rajzolt, bool), String> {
        let panelek = self.app.global::<MenuAllapot>().get_panelek();
        self.rajzoltak
            .borrow()
            .iter()
            .rev()
            .filter_map(|r| {
                let panel = panelek.row_data(usize::try_from(r.panel).ok()?)?;
                let tetel = panel.tetelek.row_data(usize::try_from(r.sor).ok()?)?;
                (tetel.azonosito == azonosito).then_some((*r, tetel.tiltott))
            })
            .next()
            .ok_or_else(|| format!("nincs kirajzolt tétel: {azonosito}"))
    }

    fn valaszt(&mut self, azonosito: &str) -> Eredmeny942 {
        let (sor, tiltott) = self.tetel(azonosito)?;
        if tiltott {
            return Err(format!("letiltott tétel: {azonosito}"));
        }
        self.sorra_kattint(sor);
        Ok(())
    }

    fn fomenubol(&mut self, azonosito: &str) -> Eredmeny942 {
        self.mappa_fomenu()?;
        self.valaszt(azonosito)
    }

    /// Le van-e tiltva a Mappa főmenü tétele; a menü utána bezárul.
    fn fomenu_tiltott(&mut self, azonosito: &str) -> Result<bool, String> {
        self.mappa_fomenu()?;
        let (_, tiltott) = self.tetel(azonosito)?;
        self.app.global::<MenuAllapot>().invoke_zarj();
        self.rajzol();
        Ok(tiltott)
    }

    fn helyi_menubol(&mut self, nev: &str, azonosito: &str) -> Eredmeny942 {
        self.helyi_menu(nev)?;
        self.valaszt(azonosito)
    }

    fn parbeszed(&self) -> MappaParbeszedFajta {
        self.app.global::<MappaMuveletAllapot>().get_parbeszed()
    }

    fn kerdes(&self) -> String {
        self.app.global::<MappaMuveletAllapot>().get_kerdes().into()
    }

    fn hiba(&self) -> String {
        self.app.global::<TarsitasAllapot>().get_hiba().into()
    }

    /// A párbeszéd zöld gombjának közepe: a zöld képpontok befoglalója a középre tett doboz
    /// sávjában (a mappalista nyilai is zöldek, ezért nem a teljes ablak).
    fn zold_gomb(&self) -> Result<(f32, f32), String> {
        let puffer = rajz(&self.ablak);
        let szeles = self.ablak.size().width as usize;
        let zoldek: Vec<(usize, usize)> = puffer
            .iter()
            .enumerate()
            .filter(|(_, p)| (58..=75).contains(&p.r) && (142..=178).contains(&p.g) && p.b < 10)
            .map(|(i, _)| (i % szeles, i / szeles))
            .filter(|(x, _)| (334..666).contains(x))
            .collect();
        let kozep = |ertekek: Vec<usize>| -> Result<f32, String> {
            let eleje = ertekek.iter().min().ok_or("nincs zöld gomb")?;
            let vege = ertekek.iter().max().ok_or("nincs zöld gomb")?;
            u16::try_from((eleje + vege).div_ceil(2))
                .map(f32::from)
                .map_err(hibaszoveg)
        };
        Ok((
            kozep(zoldek.iter().map(|p| p.0).collect())?,
            kozep(zoldek.iter().map(|p| p.1).collect())?,
        ))
    }
}

/// Képtár a megadott almappákkal, mindegyikben egy valódi képpel.
fn keptar(nev: &str, mappak: &[&str]) -> Result<TesztGyorstar, String> {
    let gyoker = TesztGyorstar::uj(nev)?;
    for (sorszam, mappa) in (0_u8..).zip(mappak) {
        let ut = gyoker.0.join(mappa);
        std::fs::create_dir_all(&ut).map_err(hibaszoveg)?;
        // a kék csatorna soha nem 40 alatti: a bélyegkép nem keveredhet a zöld gombbal
        RgbImage::from_fn(320, 240, |x, y| {
            Rgb([
                60 + 60 * sorszam,
                160_u8.saturating_add((y / 4) as u8),
                40_u8.saturating_add((x / 2) as u8),
            ])
        })
        .save(ut.join("kep.jpg"))
        .map_err(hibaszoveg)?;
    }
    Ok(gyoker)
}

type Fajl = (Vec<String>, Vec<u8>);

/// A mappa minden fájlja, rendezve.
fn lenyomat(mappa: &Path) -> Result<Vec<Fajl>, String> {
    let mut fajlok = Vec::new();
    let mut verem = vec![mappa.to_path_buf()];
    while let Some(aktualis) = verem.pop() {
        for elem in std::fs::read_dir(&aktualis).map_err(hibaszoveg)? {
            let ut = elem.map_err(hibaszoveg)?.path();
            if ut.is_dir() {
                verem.push(ut);
                continue;
            }
            let viszonylagos = ut
                .strip_prefix(mappa)
                .map_err(hibaszoveg)?
                .components()
                .map(|resz| resz.as_os_str().to_string_lossy().into_owned())
                .collect();
            fajlok.push((viszonylagos, std::fs::read(&ut).map_err(hibaszoveg)?));
        }
    }
    fajlok.sort();
    Ok(fajlok)
}

/// Az újraindítás külön szálon fut: a Slint platformja szálanként egyszer állítható be.
fn uj_munkamenetben(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    kuka: PathBuf,
    mappa_db: usize,
    proba: impl FnOnce(Proba) -> Eredmeny942 + Send + 'static,
) -> Eredmeny942 {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || proba(Proba::indit(&gyoker, &gyorstar, &kuka, mappa_db)?))
        .map_err(hibaszoveg)?
        .join()
        .map_err(|_| "az újraindított munkamenet elszállt".to_string())?
}

#[test]
fn mappa_torles_942_a_helyi_menubol_a_mappa_a_lomtarba_kerul() -> Eredmeny942 {
    let gyoker = keptar("942-torles", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-torles-adat")?;
    let kuka = TesztGyorstar::uj("942-torles-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    std::fs::write(
        gyorstar.0.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[mappa.to_string_lossy().into_owned()]),
    )
    .map_err(hibaszoveg)?;
    std::fs::write(mappa.join("jegyzet.txt"), b"nem kep").map_err(hibaszoveg)?;
    std::fs::create_dir(mappa.join("al")).map_err(hibaszoveg)?;
    std::fs::copy(mappa.join("kep.jpg"), mappa.join("al").join("belso.jpg")).map_err(hibaszoveg)?;
    let elotte = lenyomat(&mappa)?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 3)?;
    proba.var("a három kép", |p| p.lathato() == 3)?;

    // a Nem gomb semmit nem töröl
    proba.helyi_menubol("2025-tel", "folderMenuDeleteFolder")?;
    assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Torles);
    assert_eq!(proba.kerdes(), torles_kerdese(&mappa));
    let (_, y) = proba.zold_gomb()?;
    proba.kattint((NEM_X, y), PointerEventButton::Left);
    assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Nincs);
    assert_eq!(lenyomat(&mappa)?, elotte);

    // a zöld gomb a teljes mappát a Lomtárba teszi
    proba.helyi_menubol("2025-tel", "folderMenuDeleteFolder")?;
    let gomb = proba.zold_gomb()?;
    proba.kattint(gomb, PointerEventButton::Left);
    assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Nincs);
    proba.var("a törölt mappa lekerül", |p| {
        p.mappak() == ["2026-nyar"] && p.lathato() == 1
    })?;
    assert!(!mappa.exists());
    assert_eq!(lenyomat(&kuka.0.join("files").join("2025-tel"))?, elotte);
    let adat = std::fs::read_to_string(kuka.0.join("info").join("2025-tel.trashinfo"))
        .map_err(hibaszoveg)?;
    assert!(
        adat.lines()
            .any(|sor| sor.starts_with("Path=") && sor.ends_with("2025-tel")),
        "{adat}"
    );
    assert!(proba.kezelo.kijeloles.kijelolt().is_empty());
    proba.var("a törölt mappa az indexből is eltűnik", |_| {
        pr_index::Index::megnyit(&gyorstar.0.join(crate::munkasok::INDEX_FAJL))
            .and_then(|index| index.mappak())
            .is_ok_and(|mappak| mappak.iter().all(|indexelt| indexelt.ut != mappa))
    })?;
    // a mappafigyelő nem hozza vissza
    proba.figyelo_korok();
    assert_eq!(proba.mappak(), ["2026-nyar"]);
    assert_eq!(proba.hiba(), "");
    Ok(())
}

#[test]
fn mappa_torles_942_a_fomenubol_a_billentyuk_a_picasapy_szerint_hatnak() -> Eredmeny942 {
    let gyoker = keptar("942-billentyu", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-billentyu-adat")?;
    let kuka = TesztGyorstar::uj("942-billentyu-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let elotte = lenyomat(&mappa)?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.valaszd_a_mappat("2025-tel")?;

    // a törlés kérdésén a Nem a fókusz: Esc, Enter és szóköz nem töröl
    for billentyu in [
        SharedString::from(Key::Escape),
        SharedString::from(Key::Return),
        SharedString::from(" "),
    ] {
        proba.fomenubol("menuFolderDelete")?;
        assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Torles);
        proba.billentyu(billentyu.clone());
        assert_eq!(
            proba.parbeszed(),
            MappaParbeszedFajta::Nincs,
            "{billentyu:?}"
        );
        assert_eq!(lenyomat(&mappa)?, elotte, "{billentyu:?}");
    }
    // a Tab az igen gombra lép, az Enter ott töröl
    proba.fomenubol("menuFolderDelete")?;
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    proba.var("a törölt mappa lekerül", |p| p.mappak() == ["2026-nyar"])?;
    assert!(!mappa.exists());
    assert_eq!(lenyomat(&kuka.0.join("files").join("2025-tel"))?, elotte);

    // keresés közben a törlés tiltott, ahogy a PicasaPy-ban
    proba.valaszd_a_mappat("2026-nyar")?;
    assert!(!proba.fomenu_tiltott("menuFolderDelete")?);
    proba
        .app
        .global::<KeresoAllapot>()
        .set_mezo_elhagyva(false);
    proba.app.global::<KeresoAllapot>().set_szoveg("kep".into());
    assert!(proba.fomenu_tiltott("menuFolderDelete")?);
    proba.app.global::<KeresoAllapot>().set_szoveg("   ".into());
    assert!(!proba.fomenu_tiltott("menuFolderDelete")?);
    proba.app.global::<KeresoAllapot>().set_szoveg("kep".into());
    proba
        .app
        .global::<KeresoAllapot>()
        .set_mezo_elhagyva(true);
    assert!(!proba.fomenu_tiltott("menuFolderDelete")?);
    assert!(!proba.fomenu_tiltott("menuFolderRemoveFromPicasa")?);
    Ok(())
}

#[test]
fn mappa_torles_942_az_eltavolitas_a_lemezt_nem_erinti_es_ujraindulas_utan_is_hat() -> Eredmeny942 {
    let gyoker = keptar("942-eltavolitas", &["2025-tel", "2026-nyar", "2027-osz"])?;
    let gyorstar = TesztGyorstar::uj("942-eltavolitas-adat")?;
    let kuka = TesztGyorstar::uj("942-eltavolitas-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let elotte = lenyomat(&gyoker.0)?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 3)?;
    proba.var("a három kép", |p| p.lathato() == 3)?;
    proba.valaszd_a_mappat("2025-tel")?;

    proba.fomenubol("menuFolderRemoveFromPicasa")?;
    assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Eltavolitas);
    assert_eq!(proba.kerdes(), eltavolitas_kerdese(&mappa));
    // a Tab a Mégsére lép, ott az Enter nem tesz semmit
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Eltavolitas);
    proba.billentyu(Key::Escape);
    assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Nincs);
    // a Mégse gomb sem távolít el
    proba.fomenubol("menuFolderRemoveFromPicasa")?;
    let (_, y) = proba.zold_gomb()?;
    proba.kattint((MEGSE_X, y), PointerEventButton::Left);
    assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Nincs);
    assert_eq!(proba.mappak().len(), 3);
    // nyitáskor az igen gomb a fókusz: az Enter eltávolít
    proba.fomenubol("menuFolderRemoveFromPicasa")?;
    proba.billentyu(Key::Return);
    assert_eq!(proba.parbeszed(), MappaParbeszedFajta::Nincs);
    proba.var("az eltávolított mappa lekerül", |p| {
        p.mappak() == ["2026-nyar", "2027-osz"] && p.lathato() == 2
    })?;

    // a helyi menüből, a zöld gombbal
    proba.helyi_menubol("2027-osz", "folderMenuRemoveFromPicasa")?;
    let gomb = proba.zold_gomb()?;
    proba.kattint(gomb, PointerEventButton::Left);
    proba.var("a második eltávolított mappa lekerül", |p| {
        p.mappak() == ["2026-nyar"] && p.lathato() == 1
    })?;
    proba.figyelo_korok();
    assert_eq!(proba.mappak(), ["2026-nyar"]);
    assert_eq!(lenyomat(&gyoker.0)?, elotte);
    let lista = crate::beallitas_tar::scanlista_beolvas(&gyorstar.0);
    assert_eq!(lista.excluded.len(), 2, "{:?}", lista.excluded);
    assert!(lista.excluded.iter().any(|ut| ut.ends_with("2025-tel")));
    drop(proba);

    uj_munkamenetben(
        gyoker.0.clone(),
        gyorstar.0.clone(),
        kuka.0.clone(),
        1,
        |mut proba| {
            proba.figyelo_korok();
            assert_eq!(proba.mappak(), ["2026-nyar"]);
            Ok(())
        },
    )
}

#[test]
fn mappa_torles_942_elrejtes_es_megjelenites_a_mappa_fomenubol() -> Eredmeny942 {
    let gyoker = keptar("942-rejtes", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-rejtes-adat")?;
    let kuka = TesztGyorstar::uj("942-rejtes-kuka")?;
    let ini = gyoker.0.join("2025-tel").join(".picasa.ini");
    let olvas = move |ut: &Path| std::fs::read_to_string(ut).unwrap_or_default();
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    assert!(proba.fomenu_tiltott("menuFolderShow")?);

    proba.fomenubol("menuFolderHide")?;
    let fajl = ini.clone();
    proba.var("a mappa elrejtve", move |p| {
        p.mappak() == ["2026-nyar"] && olvas(&fajl).contains("P2category=Hidden Folders")
    })?;

    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a rejtett mappa a listán", |p| {
        p.mappak() == ["2025-tel", "2026-nyar"]
    })?;
    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderShow")?;
    let fajl = ini.clone();
    proba.var("a besorolás visszaállt", move |_| {
        olvas(&fajl).contains("P2category=Folders on Disk")
    })
}

#[test]
fn mappa_torles_942_az_indexkepek_frissitese_ujrakesziti_a_mappa_belyegkepet() -> Eredmeny942 {
    let gyoker = keptar("942-belyeg", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-belyeg-adat")?;
    let kuka = TesztGyorstar::uj("942-belyeg-kuka")?;
    let kep = gyoker.0.join("2025-tel").join("kep.jpg");
    let adat = std::fs::metadata(&kep).map_err(hibaszoveg)?;
    let foto = crate::munkasok::Foto {
        ut: kep.clone(),
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    let belyeg = crate::belyeg_szerkesztes::gyorstar_ut(
        &foto,
        &gyorstar.0,
        &crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(&kep),
    );
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("az első bélyegkép", |_| belyeg.is_file())?;
    proba.valaszd_a_mappat("2025-tel")?;

    for fomenu in [false, true] {
        std::fs::write(&belyeg, b"szemet").map_err(hibaszoveg)?;
        if fomenu {
            proba.fomenubol("refresh-thumbnails")?;
        } else {
            proba.helyi_menubol("2025-tel", "folderMenuRefreshThumbnails")?;
        }
        let leiras = if fomenu {
            "a főmenü után a bélyegkép újrakészül"
        } else {
            "a helyi menü után a bélyegkép újrakészül"
        };
        proba.var(leiras, |_| {
            std::fs::read(&belyeg).is_ok_and(|bajtok| image::load_from_memory(&bajtok).is_ok())
        })?;
    }
    Ok(())
}

#[test]
fn mappa_torles_942_a_frissites_helyi_es_fomenubol_ujraolvassa_a_mappakat() -> Eredmeny942 {
    let gyoker = keptar("942-ujraolvas", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-ujraolvas-adat")?;
    let kuka = TesztGyorstar::uj("942-ujraolvas-kuka")?;
    let helyi = gyoker.0.join("2025-tel").join("uj-helyi.jpg");
    let masik = gyoker.0.join("2026-nyar").join("uj-fomenui.jpg");
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két induló kép", |p| p.lathato() == 2)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();

    image::RgbImage::from_pixel(8, 8, image::Rgb([21, 31, 41]))
        .save(&helyi)
        .map_err(hibaszoveg)?;
    image::RgbImage::from_pixel(8, 8, image::Rgb([51, 61, 71]))
        .save(&masik)
        .map_err(hibaszoveg)?;
    proba.helyi_menubol("2025-tel", "folderMenuRefreshThumbnails")?;
    proba.var("a helyi frissítés új képe", |p| {
        p.foto_utak().contains(&helyi)
    })?;

    proba.fomenubol("refresh-thumbnails")?;
    proba.var("a főmenü teljes újraolvasása", |p| {
        p.foto_utak().contains(&helyi) && p.foto_utak().contains(&masik)
    })?;
    proba.var("a főmenü újraírta az indexet", |_| {
        pr_index::Index::megnyit(&gyorstar.0.join(crate::munkasok::INDEX_FAJL))
            .and_then(|index| index.kepek(&gyoker.0.join("2026-nyar")))
            .is_ok_and(|kepek| kepek.iter().any(|kep| kep.ut == masik))
    })?;
    Ok(())
}

#[test]
fn mappa_torles_942_torles_es_eltavolitas_a_masik_mappa_kijeloleset_megtartja() -> Eredmeny942 {
    let gyoker = keptar("942-kijeloles", &["2025-tel", "2026-nyar", "2027-osz"])?;
    let gyorstar = TesztGyorstar::uj("942-kijeloles-adat")?;
    let kuka = TesztGyorstar::uj("942-kijeloles-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 3)?;
    proba.var("a három kép", |p| p.lathato() == 3)?;

    let kijelol = |p: &mut Proba, cel: &Path, masik: &Path| -> Eredmeny942 {
        let allapot = p.kezelo.allapot.borrow();
        let cel_id = allapot
            .fotok
            .iter()
            .position(|foto| foto.ut == cel)
            .ok_or_else(|| format!("nincs kijelölendő kép: {}", cel.display()))?;
        let masik_id = allapot
            .fotok
            .iter()
            .position(|foto| foto.ut == masik)
            .ok_or_else(|| format!("nincs megmaradó kép: {}", masik.display()))?;
        drop(allapot);
        p.kezelo.kijeloles.kijelol_listat(vec![cel_id, masik_id]);
        p.kezelo.kijeloles_frissites(&p.app);
        Ok(())
    };

    let torlendo = gyoker.0.join("2025-tel").join("kep.jpg");
    let megmarado = gyoker.0.join("2027-osz").join("kep.jpg");
    kijelol(&mut proba, &torlendo, &megmarado)?;
    proba.helyi_menubol("2025-tel", "folderMenuDeleteFolder")?;
    let gomb = proba.zold_gomb()?;
    proba.kattint(gomb, PointerEventButton::Left);
    proba.var("a törölt mappa eltűnik", |p| !p.mappak().contains(&"2025-tel".to_owned()))?;
    assert_eq!(
        proba.kijelolt_utak().as_slice(),
        std::slice::from_ref(&megmarado)
    );

    proba.valaszd_a_mappat("2026-nyar")?;
    let eltavolitando = gyoker.0.join("2026-nyar").join("kep.jpg");
    let megmarado = gyoker.0.join("2027-osz").join("kep.jpg");
    kijelol(&mut proba, &eltavolitando, &megmarado)?;
    proba.helyi_menubol("2026-nyar", "folderMenuRemoveFromPicasa")?;
    let gomb = proba.zold_gomb()?;
    proba.kattint(gomb, PointerEventButton::Left);
    proba.var("az eltávolított mappa eltűnik", |p| {
        !p.mappak().contains(&"2026-nyar".to_owned())
    })?;
    assert_eq!(proba.kijelolt_utak(), [megmarado]);

    proba.var("az indexből is eltűnik mindkét mappa", |_| {
        pr_index::Index::megnyit(&gyorstar.0.join(crate::munkasok::INDEX_FAJL))
            .and_then(|index| index.mappak())
            .is_ok_and(|mappak| {
                mappak.iter().all(|mappa| {
                    mappa.ut != gyoker.0.join("2025-tel")
                        && mappa.ut != gyoker.0.join("2026-nyar")
                })
            })
    })?;
    Ok(())
}

#[test]
fn mappa_torles_942_reszleges_hiba_utan_a_megmaradt_mappa_ujraolvasodik() -> Eredmeny942 {
    let gyoker = keptar("942-reszleges", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-reszleges-adat")?;
    let kuka = TesztGyorstar::uj("942-reszleges-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let kep = mappa.join("kep.jpg");
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    let marad = mappa.join("marad.jpg");
    RgbImage::from_pixel(8, 8, Rgb([33, 44, 55]))
        .save(&marad)
        .map_err(hibaszoveg)?;
    proba.var("a három induló kép", |p| p.lathato() == 3)?;
    std::fs::remove_file(&kep).map_err(hibaszoveg)?;

    proba.kezelo.mappa_esemeny(
        &proba.app,
        crate::mappa_muveletek::MappaEsemeny::Torolve(
            mappa.clone(),
            Err("A program a mappában lévő képeket törölte, de magát a mappát nem, mert más fájlok és/vagy mappák is vannak benne.".to_owned()),
        ),
    );

    proba.var("a megmaradt mappát újraolvasta", |p| {
        p.mappak().contains(&"2025-tel".to_owned())
            && p.foto_utak().contains(&marad)
            && !p.foto_utak().contains(&kep)
    })?;
    assert!(mappa.is_dir());
    assert!(proba.hiba().contains("A program a mappában lévő képeket törölte"));
    Ok(())
}

#[test]
fn mappa_torles_942_sikertelen_torlesnel_hibauzenet_jon_es_minden_fajl_marad() -> Eredmeny942 {
    let gyoker = keptar("942-hiba", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-hiba-adat")?;
    let akadaly = TesztGyorstar::uj("942-hiba-kuka")?;
    // a kuka útjában egy fájl áll, a Lomtár nem hozható létre
    std::fs::write(akadaly.0.join("fajl.txt"), b"akadaly").map_err(hibaszoveg)?;
    let kuka = akadaly.0.join("fajl.txt").join("kuka");
    let elotte = lenyomat(&gyoker.0)?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka, 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderDelete")?;
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    proba.var("a hibaüzenet", |p| !p.hiba().is_empty())?;
    assert_eq!(lenyomat(&gyoker.0)?, elotte);
    assert_eq!(proba.mappak(), ["2025-tel", "2026-nyar"]);

    // a kérdés közben eltűnt mappa: üzenet, más nem változik
    proba.app.global::<TarsitasAllapot>().set_hiba("".into());
    proba.fomenubol("menuFolderDelete")?;
    let felreteve = akadaly.0.join("felreteve");
    std::fs::rename(gyoker.0.join("2025-tel"), &felreteve).map_err(hibaszoveg)?;
    proba.billentyu(Key::Tab);
    proba.billentyu(Key::Return);
    proba.var("az eltűnt mappa üzenete", |p| {
        p.hiba().contains("már nem található")
    })?;
    assert!(felreteve.join("kep.jpg").is_file());
    Ok(())
}
