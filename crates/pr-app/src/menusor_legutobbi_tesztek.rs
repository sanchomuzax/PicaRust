//! A Mappa ▸ Rendezés ▸ Legutóbbi változtatások kapcsolója (#1066): be- és kikapcsolás valódi
//! menükattintással, a hasáb rendezése, újraindítás, mappafigyelő-változás és betöltés közbeni
//! kattintás.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use pr_scan::Valtozasok;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, Rgb8Pixel, SharedString};

use super::*;
use crate::mappalista_nezet::RendszerMappak;
use crate::munkasok::InduloAdat;
use crate::oldalsav::rendezesi_sorok_mappakbol;
use crate::ures_allapot::tesztek::probaablak;
use crate::MenuAllapot;

#[path = "racs_indulas_1112_tesztek.rs"]
mod indulas_1112;

type Sorok = Rc<RefCell<Vec<(String, f32, f32)>>>;

// Unix-idők nanomásodpercben
const Y2019: i128 = 1_546_300_800_000_000_000;
const Y2020: i128 = 1_577_836_800_000_000_000;
const Y2021: i128 = 1_609_459_200_000_000_000;
const Y2023: i128 = 1_672_531_200_000_000_000;
const Y2023_JUN: i128 = 1_685_577_600_000_000_000;
const Y2024: i128 = 1_704_067_200_000_000_000;
const Y2024_NOV: i128 = 1_730_419_200_000_000_000;
const Y2025: i128 = 1_746_057_600_000_000_000;
const Y2026: i128 = 1_767_225_600_000_000_000;

/// Az ideiglenes beállításmappa bukáskor sem marad meg.
struct Ideiglenes(PathBuf);

impl Ideiglenes {
    fn uj() -> Result<Self, String> {
        let egyedi = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|hiba| hiba.to_string())?
            .as_nanos();
        let ut = std::env::temp_dir().join(format!("picarust-1066-{egyedi}"));
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Ideiglenes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mappa(helye: &str, nev: &str, idok: &[i128]) -> Mappa {
    let ut = PathBuf::from("/")
        .join("teszt")
        .join("keptar")
        .join(helye)
        .join(nev);
    Mappa {
        nev: nev.to_owned(),
        fotok: idok
            .iter()
            .enumerate()
            .map(|(i, &mtime_ns)| Foto {
                ut: ut.join(format!("kep-{i}.jpg")),
                meret: 100,
                mtime_ns,
            })
            .collect(),
        ut,
    }
}

/// Útvonal szerint: zebra, alma, mokus (ahogy a bejárás adja). Név szerint: alma, mokus, zebra.
/// Változtatás szerint: zebra, mokus, alma. A legrégebbi fájlidő szerint: alma, zebra, mokus.
/// A felvétel ideje (a hasáb dátuma) szerint: mokus, zebra, alma.
fn mappak() -> Vec<Mappa> {
    vec![
        mappa("1", "zebra", &[Y2021, Y2025]),
        mappa("2", "alma", &[Y2023, Y2023_JUN]),
        mappa("3", "mokus", &[Y2019, Y2024_NOV]),
    ]
}

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    sorok: Sorok,
    /// A menüsor címei: a felület csak az első rajznál jelenti őket.
    cimek: Vec<(String, f32, f32)>,
}

impl Proba {
    fn ures(gyorstar: &Path) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        let kezelo = Kezelo::teszt_uj(
            &app,
            PathBuf::from("/").join("teszt"),
            gyorstar.to_path_buf(),
            RendszerMappak::default(),
            Vec::new(),
        );
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        let sorok = Sorok::default();
        let jegyzet = Rc::clone(&sorok);
        app.global::<MenuAllapot>().on_megjelent(
            move |_, _, felirat: SharedString, _, x, y, _, magassag| {
                jegyzet
                    .borrow_mut()
                    .push((felirat.into(), x + 12.0, y + magassag / 2.0));
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        let mut proba = Self {
            ablak,
            app,
            kezelo,
            sorok,
            cimek: Vec::new(),
        };
        proba.rajzol();
        proba.cimek = proba.sorok.borrow().clone();
        Ok(proba)
    }

    /// Betöltött képtár; a hasáb dátuma az indexé (felvételi idő), nem a fájlidő.
    fn indit(gyorstar: &Path) -> Result<Self, String> {
        let mut proba = Self::ures(gyorstar)?;
        proba
            .kezelo
            .teszt_betolt_figyelo_nelkul(&proba.app, mappak())?;
        let felvetel = rendezesi_sorok_mappakbol(&mappak())
            .into_iter()
            .map(|sor| {
                let datum = match sor.nev.as_str() {
                    "mokus" => "2024-01-01T10:00:00",
                    "zebra" => "2022-01-01T10:00:00",
                    _ => "2020-01-01T10:00:00",
                };
                pr_index::mappa_rendezes::MappaRendezesiSor {
                    datum: Some(datum.to_owned()),
                    ..sor
                }
            })
            .collect();
        // a felvételi dátum a hasábot és a rácsot is rendezi, ahogy az index friss sorai
        proba.kezelo.nezet_adat_es_racs(&proba.app, felvetel);
        proba.utem();
        Ok(proba)
    }

    fn rajzol(&self) {
        slint::platform::update_timers_and_animations();
        let meret = self.ablak.size();
        let (szeles, magas) = (meret.width as usize, meret.height as usize);
        let mut puffer = vec![Rgb8Pixel::default(); szeles * magas];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, szeles);
        });
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
    }

    fn utem(&mut self) {
        for _ in 0..4 {
            self.kezelo.utem(&self.app);
            self.rajzol();
        }
    }

    fn sor(&self, felirat: &str) -> Option<(f32, f32)> {
        self.sorok
            .borrow()
            .iter()
            .rev()
            .find(|(nev, _, _)| nev == felirat)
            .map(|(_, x, y)| (*x, *y))
    }

    fn mutat(&self, pont: (f32, f32)) {
        self.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(pont.0, pont.1),
        });
    }

    fn kattint(&mut self, pont: (f32, f32)) {
        self.mutat(pont);
        let position = LogicalPosition::new(pont.0, pont.1);
        for esemeny in [
            WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            },
            WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            },
        ] {
            self.app.window().dispatch_event(esemeny);
        }
        self.utem();
    }

    /// Menü és almenü nyitása valódi egérrel: címre kattint, az almenü fölé mutat, és
    /// visszaadja a keresett tétel helyét.
    fn almenu_nyit(
        &mut self,
        fomenu: &str,
        almenu: &str,
        tetel: &str,
    ) -> Result<(f32, f32), String> {
        self.sorok.borrow_mut().clear();
        self.rajzol();
        let cim = self
            .cimek
            .iter()
            .find(|(nev, _, _)| nev == fomenu)
            .map(|(_, x, y)| (*x, *y))
            .ok_or_else(|| format!("nincs {fomenu} főmenü: {:?}", self.cimek))?;
        self.kattint(cim);
        let hatarido = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(pont) = self.sor(almenu) {
                self.mutat(pont);
            }
            self.rajzol();
            if self.sor(tetel).is_some() {
                break;
            }
            if Instant::now() >= hatarido {
                return Err(format!("nem nyílt meg az almenü: {almenu} -> {tetel}"));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.sor(tetel)
            .ok_or_else(|| format!("nincs menütétel: {tetel}"))
    }

    fn menupont(&mut self, fomenu: &str, almenu: &str, tetel: &str) -> Result<(), String> {
        let pont = self.almenu_nyit(fomenu, almenu, tetel)?;
        self.kattint(pont);
        Ok(())
    }

    fn legutobbi_kattintas(&mut self) -> Result<(), String> {
        self.menupont("Mappa", "Rendezés", "Legutóbbi változtatások")
    }

    fn racs_sorrend(&self) -> Vec<String> {
        self.kezelo
            .allapot
            .borrow()
            .mappak
            .iter()
            .map(|mappa| mappa.nev.clone())
            .collect()
    }

    fn hasab_sorrend(&self) -> Vec<String> {
        self.app
            .get_mappak()
            .iter()
            .filter(|elem| elem.fajta == "folder")
            .map(|elem| elem.nev.to_string())
            .collect()
    }

    fn pipa(&self) -> bool {
        self.app.get_nezet_menu().legutobbi_pipa
    }

    /// A mappafigyelő útja: útvonal szerint rendezett teljes lista és a változás.
    fn figyelo_valtozas(&mut self, mappak: Vec<Mappa>, uj_kep: PathBuf) {
        let valtozasok = Valtozasok {
            uj_kepek: vec![uj_kep],
            ..Valtozasok::default()
        };
        self.kezelo
            .valtozasok_erkeztek(&self.app, valtozasok, mappak);
        self.utem();
    }
}

fn beallitas_var(gyorstar: &Path, vart: &str) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(10);
    loop {
        let tartalom =
            std::fs::read_to_string(gyorstar.join("beallitasok.ini")).unwrap_or_default();
        if tartalom.contains(vart) {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err(format!(
                "a beállítás nem mentődött: {vart}, tartalom: {tartalom}"
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn szakasz(gyorstar: PathBuf, elso: bool) -> Result<(), String> {
    let mut proba = Proba::indit(&gyorstar)?;
    if elso {
        assert!(!proba.pipa());
        proba.legutobbi_kattintas()?;
        assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
        assert!(proba.pipa());
        beallitas_var(&gyorstar, "view/folderSort=changed")?;
        proba.legutobbi_kattintas()?;
        // kikapcsolva a rács a hasáb dátumát követi, nem a legrégebbi fájlidőt
        assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
        assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
        assert!(!proba.pipa());
        beallitas_var(&gyorstar, "view/folderSort=date")?;
        proba.legutobbi_kattintas()?;
        assert!(proba.pipa());
        // a hasáb rendezésének választása kikapcsolja, a rács a név szerinti sorrendet követi
        proba.menupont("Nézet", "Mappanézet", "Rendezés név alapján")?;
        assert_eq!(proba.racs_sorrend(), ["alma", "mokus", "zebra"]);
        assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
        assert!(!proba.pipa());
        proba.legutobbi_kattintas()?;
        assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
        beallitas_var(&gyorstar, "view/folderSort=changed")?;
    } else {
        // újraindítás után a tárolt mód rendez, a pipa áll
        assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
        assert!(proba.pipa());
        proba.legutobbi_kattintas()?;
        // kikapcsolva a hasáb név szerinti sorrendje érvényes a rácson is
        assert_eq!(proba.racs_sorrend(), ["alma", "mokus", "zebra"]);
        assert!(!proba.pipa());
    }
    Ok(())
}

#[test]
fn a_legutobbi_valtoztatasok_menupont_kattintassal_kapcsol_es_megmarad() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    for elso in [true, false] {
        let ut = gyorstar.0.clone();
        std::thread::spawn(move || szakasz(ut, elso))
            .join()
            .map_err(|_| "a próba elszállt".to_string())??;
    }
    Ok(())
}

#[test]
fn a_figyelo_valtozasa_a_valasztott_rendezesben_marad() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::indit(&gyorstar.0)?;
    proba.legutobbi_kattintas()?;
    assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);

    // új kép az "alma" mappába: a legfrissebb lesz, a rács a módosítás szerint áll tovább
    let mut uj = mappak();
    uj[1] = mappa("2", "alma", &[Y2023, Y2023_JUN, Y2026]);
    let uj_kep = uj[1].ut.join("kep-2.jpg");
    proba.figyelo_valtozas(uj.clone(), uj_kep);
    assert_eq!(proba.racs_sorrend(), ["alma", "zebra", "mokus"]);
    assert!(proba.pipa());

    // kikapcsolás után egy újabb változás sem állítja vissza az útvonal szerinti sorrendet
    proba.legutobbi_kattintas()?;
    assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
    let mut ujabb = uj;
    ujabb[0] = mappa("1", "zebra", &[Y2021, Y2025, Y2026]);
    let ujabb_kep = ujabb[0].ut.join("kep-2.jpg");
    proba.figyelo_valtozas(ujabb, ujabb_kep);
    assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
    assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
    Ok(())
}

#[test]
fn a_betoltes_kozbeni_rendezes_nem_vagja_ketto_a_mappat() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    // a középső mappa több ütemben töltődik, és az első ütem után a sorrendben előre kerül
    let kepek = [Y2024; 300];
    let mappak = vec![
        mappa("1", "elso", &[Y2020]),
        mappa("2", "nagy", &kepek),
        mappa("3", "utolso", &[Y2025]),
    ];
    let rendezesi_sorok = rendezesi_sorok_mappakbol(&mappak);
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::NezetAdat { rendezesi_sorok })
        .map_err(|hiba| hiba.to_string())?;
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::Indulo(Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok: HashSet::new(),
        })))
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.eredmenyek(&proba.app);
    proba.kezelo.figyelot_indito_mappak = None;
    proba.kezelo.utem(&proba.app);
    assert!(!proba.kezelo.kesz_az_indulas(), "a betöltés még tart");

    proba
        .app
        .invoke_nezet_menu_valasztva("menuFolderSortByChanged".into());
    let hatarido = Instant::now() + Duration::from_secs(20);
    while !proba.kezelo.kesz_az_indulas() {
        proba.kezelo.utem(&proba.app);
        if Instant::now() >= hatarido {
            return Err("a betöltés nem ért véget".to_string());
        }
    }
    proba.utem();

    assert_eq!(proba.racs_sorrend(), ["utolso", "nagy", "elso"]);
    let db: Vec<usize> = proba
        .kezelo
        .allapot
        .borrow()
        .mappak
        .iter()
        .map(|mappa| mappa.tartomany.db)
        .collect();
    assert_eq!(db, [1, 300, 1]);
    assert!(proba.pipa());
    Ok(())
}

#[test]
fn a_legutobbi_valtoztatasok_mellett_a_forditott_sorrend_csak_a_hasabot_forditja(
) -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::indit(&gyorstar.0)?;
    proba.legutobbi_kattintas()?;
    assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
    assert_eq!(proba.hasab_sorrend(), ["mokus", "zebra", "alma"]);

    // a hasáb fordítása a rács változtatás szerinti sorrendjét nem fordítja meg
    proba.menupont("Nézet", "Mappanézet", "Rendezés megfordítása")?;
    assert_eq!(proba.hasab_sorrend(), ["alma", "zebra", "mokus"]);
    assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
    assert!(proba.pipa());

    proba.menupont("Nézet", "Mappanézet", "Rendezés megfordítása")?;
    assert_eq!(proba.hasab_sorrend(), ["mokus", "zebra", "alma"]);
    assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);

    // kikapcsolva a rács újra a hasáb sorrendjét követi
    proba.legutobbi_kattintas()?;
    assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
    assert!(!proba.pipa());
    Ok(())
}

#[test]
fn az_atrendezes_utan_a_shift_tartomany_a_horgony_regi_sorszamarol_indul() -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::indit(&gyorstar.0)?;
    // a rács dátum szerint áll: mokus, zebra, alma, mappánként két kép
    assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
    assert_eq!(proba.racs_sorrend(), proba.hasab_sorrend());
    let ut = |proba: &Proba, sor: usize| proba.kezelo.allapot.borrow().fotok[sor].ut.clone();
    // a mokus második képe; a mappák rendezése a mappán belüli sorrendet nem érinti
    let horgony = ut(&proba, 1);
    proba.app.invoke_kep_kattintas(1, false, false);
    proba.utem();
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[1]);

    // a legutóbbi változtatások szerint zebra kerül előre, a mokus képei a 2. és 3. helyre
    proba.legutobbi_kattintas()?;
    assert_eq!(proba.racs_sorrend(), ["zebra", "mokus", "alma"]);
    assert_eq!(ut(&proba, 3), horgony);
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[3]);

    // a kijelölés a képet követi, a horgony viszont a régi sorszámán marad (#935), ezért a
    // tartomány a helyére került zebra-képről indul, és annak a mappájában áll meg
    proba.app.invoke_kep_kattintas(3, false, true);
    proba.utem();
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[1]);

    // a már kijelölt dátum szerinti rendezés újraválasztása kikapcsolja a módot
    assert!(proba.pipa());
    proba.menupont("Nézet", "Mappanézet", "Rendezés létrehozási dátum alapján")?;
    assert!(!proba.pipa());
    assert_eq!(proba.racs_sorrend(), ["mokus", "zebra", "alma"]);
    Ok(())
}

#[test]
fn a_nagy_mappa_darabolt_betoltese_kozben_a_legutobbi_valtoztatasok_nem_szakitanak(
) -> Result<(), String> {
    let gyorstar = Ideiglenes::uj()?;
    let mut proba = Proba::ures(&gyorstar.0)?;
    // a nagy mappa legrégebbi képe régi, a többi a legfrissebb: dátum szerint hátul,
    // változtatás szerint elöl áll
    let mut idok = vec![Y2026; 700];
    idok[0] = Y2019;
    let mappak = vec![
        mappa("1", "elso", &[Y2020]),
        mappa("2", "nagy", &idok),
        mappa("3", "utolso", &[Y2025]),
    ];
    let rendezesi_sorok = rendezesi_sorok_mappakbol(&mappak);
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::NezetAdat { rendezesi_sorok })
        .map_err(|hiba| hiba.to_string())?;
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::Indulo(Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok: HashSet::new(),
        })))
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.eredmenyek(&proba.app);
    proba.kezelo.figyelot_indito_mappak = None;
    proba.kezelo.utem(&proba.app);
    assert!(!proba.kezelo.kesz_az_indulas(), "a betöltés még tart");

    proba
        .app
        .invoke_nezet_menu_valasztva("menuFolderSortByChanged".into());
    let hatarido = Instant::now() + Duration::from_secs(20);
    while !proba.kezelo.kesz_az_indulas() {
        proba.kezelo.utem(&proba.app);
        let most = proba.racs_sorrend();
        let egyedi: HashSet<&String> = most.iter().collect();
        assert_eq!(
            egyedi.len(),
            most.len(),
            "egy mappa két blokkra szakadt: {most:?}"
        );
        if Instant::now() >= hatarido {
            return Err("a betöltés nem ért véget".to_string());
        }
    }
    proba.utem();

    assert_eq!(proba.racs_sorrend(), ["nagy", "utolso", "elso"]);
    let db: Vec<usize> = proba
        .kezelo
        .allapot
        .borrow()
        .mappak
        .iter()
        .map(|mappa| mappa.tartomany.db)
        .collect();
    assert_eq!(db, [700, 1, 1]);
    assert!(proba.pipa());

    // a Shift-tartomány a darabokban betöltött mappa elejétől a végéig ér
    proba.app.invoke_kep_kattintas(0, false, false);
    proba.utem();
    proba.app.invoke_kep_kattintas(699, false, true);
    proba.utem();
    let kijelolt = proba.kezelo.kijeloles.kijelolt();
    assert_eq!(kijelolt.len(), 700);
    assert_eq!(kijelolt.first(), Some(&0));
    assert_eq!(kijelolt.last(), Some(&699));
    Ok(())
}
