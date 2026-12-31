//! Az adatbázis tömörítés felülete (#994): a menüpont nyitja az ablakot,
//! a munka háttérszálon fut az index író sorát tartva, így a program közbeni
//! adatbázis-írása sorba áll és nem vész el. A felület szála nem nyúl a
//! lemezhez. A PicasaPy szerint küszöb alatt meg sem indul a munka, siker,
//! megszakítás és hiba üzenete is az övé.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use pr_index::tomorit::{erdemes_tomoriteni, tomorit, HaladasJelzo, TomoritesHiba};
use slint::ComponentHandle;

use crate::felulet_generalt::TomoritAllapot;
use crate::munkasok::INDEX_FAJL;
use crate::AppWindow;

const FUT: &str = "Tömörítés…";
const KESZ: &str = "Kész.";
const NINCS_MIT: &str = "Az adatbázis már tömör - nincs teendő.";
const MEGSZAKITVA: &str = "A tömörítés megszakítva. Az adatbázis változatlan.";

/// A háttérszál üzenetei a felületnek.
enum Uzenet {
    Indult,
    Haladas(u64),
    Kesz,
    NincsMit,
    Megszakitva,
    Hiba(String),
}

struct Allapot {
    be: Option<Receiver<Uzenet>>,
    megszakitas: Arc<AtomicBool>,
}

/// Életben tartja az üzeneteket figyelő időzítőt.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
}

/// A párbeszéd bekötése: a menüpont a nyitást kéri, a gomb futás közben
/// megszakít. A gyorstár az index fájljának mappája.
type Munkas = fn(PathBuf, Arc<AtomicBool>, Sender<Uzenet>);

pub(crate) fn bekot(app: &AppWindow, gyorstar: PathBuf) -> Orzo {
    bekot_munkassal(app, gyorstar, munka)
}

fn bekot_munkassal(app: &AppWindow, gyorstar: PathBuf, munkas: Munkas) -> Orzo {
    let allapot = Rc::new(RefCell::new(Allapot {
        be: None,
        megszakitas: Arc::new(AtomicBool::new(false)),
    }));
    let g = app.global::<TomoritAllapot>();
    let (gyenge, a) = (app.as_weak(), Rc::clone(&allapot));
    let gyorstar2 = gyorstar.clone();
    g.on_nyitas_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            nyitas(&app, &a, &gyorstar2, munkas);
        }
    });
    let a = Rc::clone(&allapot);
    g.on_megse_kerve(move || {
        a.borrow().megszakitas.store(true, Ordering::SeqCst);
    });
    let gyenge = app.as_weak();
    let idozito = slint::Timer::default();
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            if let Some(app) = gyenge.upgrade() {
                utem(&app, &allapot);
            }
        },
    );
    Orzo { _idozito: idozito }
}

/// Az ablak nyitása és a munka indítása háttérszálon. Futó munka mellett
/// új nyitás nem indul, csak az ablak látszik újra.
fn nyitas(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    gyorstar: &std::path::Path,
    munkas: Munkas,
) {
    let g = app.global::<TomoritAllapot>();
    g.set_nyitva(true);
    if allapot.borrow().be.is_some() {
        return;
    }
    // a küszöböt a háttérszál nézi meg előbb, a haladásjelző az Indult után látszik;
    // a szöveg a PicasaPy kezdő szövege, így az ablak egy pillanatra sem üres
    g.set_fut(false);
    g.set_hiba(false);
    g.set_haladas(0);
    g.set_allapot_szoveg(FUT.into());
    let megszakitas = Arc::new(AtomicBool::new(false));
    let (ki, be) = mpsc::channel();
    {
        let mut a = allapot.borrow_mut();
        a.be = Some(be);
        a.megszakitas = Arc::clone(&megszakitas);
    }
    let index_ut = gyorstar.join(INDEX_FAJL);
    std::thread::spawn(move || munkas(index_ut, megszakitas, ki));
}

/// A háttérszál: küszöb alatt nem indul, különben futó állapotot jelez,
/// az index író sorára vár, sorra kerülve a megszakítást is nézi, majd
/// tömörít és a haladást jelzi.
fn munka(index_ut: PathBuf, megszakitas: Arc<AtomicBool>, ki: Sender<Uzenet>) {
    // a PicasaPy sorrendje: előbb a küszöb a háttérszálon, utána azonnal
    // futó állapot, csak ezután a sorra várás, így a Mégse és az Esc a
    // várakozás alatt is megszakít, nem csak elrejti az ablakot
    if !erdemes_tomoriteni(&index_ut) {
        let _ = ki.send(Uzenet::NincsMit);
        return;
    }
    let _ = ki.send(Uzenet::Indult);
    let _sor = crate::index_sor::sorra_var(&index_ut);
    if megszakitas.load(Ordering::SeqCst) {
        let _ = ki.send(Uzenet::Megszakitva);
        return;
    }
    let haladas_ki = ki.clone();
    let haladas: HaladasJelzo = Arc::new(move |jelzes| {
        let _ = haladas_ki.send(Uzenet::Haladas(jelzes));
    });
    let uzenet = match tomorit(&index_ut, megszakitas, Some(haladas)) {
        Ok(_) => Uzenet::Kesz,
        Err(TomoritesHiba::Megszakitva) => Uzenet::Megszakitva,
        Err(TomoritesHiba::Hiba(szoveg)) => Uzenet::Hiba(szoveg),
    };
    let _ = ki.send(uzenet);
}

/// A háttérszál üzeneteinek átvétele az ablakba.
fn utem(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) {
    loop {
        let uzenet = {
            let a = allapot.borrow();
            match &a.be {
                Some(be) => be.try_recv(),
                None => return,
            }
        };
        match uzenet {
            Ok(Uzenet::Indult) => {
                let g = app.global::<TomoritAllapot>();
                g.set_fut(true);
                g.set_allapot_szoveg(FUT.into());
            }
            Ok(Uzenet::Haladas(jelzes)) => {
                app.global::<TomoritAllapot>()
                    .set_haladas(i32::try_from(jelzes).unwrap_or(i32::MAX));
            }
            Ok(uzenet) => {
                let g = app.global::<TomoritAllapot>();
                g.set_fut(false);
                match uzenet {
                    Uzenet::Kesz => g.set_allapot_szoveg(KESZ.into()),
                    Uzenet::NincsMit => g.set_allapot_szoveg(NINCS_MIT.into()),
                    Uzenet::Megszakitva => g.set_allapot_szoveg(MEGSZAKITVA.into()),
                    Uzenet::Hiba(szoveg) => {
                        g.set_hiba(true);
                        g.set_allapot_szoveg(szoveg.into());
                    }
                    Uzenet::Indult | Uzenet::Haladas(_) => {}
                }
                allapot.borrow_mut().be = None;
                return;
            }
            Err(TryRecvError::Empty) => {
                // a haladásjelző csíkok a sorra várás alatt is mozognak
                let g = app.global::<TomoritAllapot>();
                if g.get_fut() {
                    g.set_haladas(g.get_haladas().wrapping_add(1));
                }
                return;
            }
            Err(TryRecvError::Disconnected) => {
                let g = app.global::<TomoritAllapot>();
                g.set_fut(false);
                g.set_hiba(true);
                g.set_allapot_szoveg("A tömörítés váratlanul megszakadt.".into());
                allapot.borrow_mut().be = None;
                return;
            }
        }
    }
}

#[cfg(test)]
#[path = "tomorit_kep_tesztek.rs"]
mod kep_tesztek;

#[cfg(test)]
mod tesztek {
    use super::*;
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, PhysicalSize};
    use std::time::Instant;

    /// Sok szabad helyet tartalmazó adatbázis a gyorstárban, az index fájl nevén.
    fn pazarlo_gyorstar(nev: &str) -> Result<PathBuf, String> {
        let gyorstar =
            std::env::temp_dir().join(format!("picarust-994-felulet-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyorstar);
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        let ut = gyorstar.join(INDEX_FAJL);
        let mut index = pr_index::Index::megnyit(&ut).map_err(|h| h.to_string())?;
        let mappak: Vec<pr_scan::Mappa> = (0..2000)
            .map(|i| pr_scan::Mappa {
                ut: PathBuf::from(format!("/keptar/mappa-{i:04}-hosszu-nevvel")),
                nev: format!("mappa-{i:04}"),
                fotok: vec![pr_scan::Foto {
                    ut: PathBuf::from(format!("/keptar/mappa-{i:04}-hosszu-nevvel/kep.jpg")),
                    meret: 100,
                    mtime_ns: 0,
                }],
            })
            .collect();
        index.frissit(&mappak).map_err(|h| h.to_string())?;
        index.frissit(&mappak[..10]).map_err(|h| h.to_string())?;
        drop(index);
        Ok(gyorstar)
    }

    pub(super) fn rajzol(ablak: &slint::platform::software_renderer::MinimalSoftwareWindow) {
        slint::platform::update_timers_and_animations();
        let meret = ablak.size();
        let szel = meret.width as usize;
        let mut puffer = vec![slint::Rgb8Pixel::default(); szel * meret.height as usize];
        ablak.request_redraw();
        ablak.draw_if_needed(|r| {
            r.render(&mut puffer, szel);
        });
    }

    pub(super) fn kattint(app: &AppWindow, x: f32, y: f32) {
        let hely = LogicalPosition::new(x, y);
        let ablak = app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Left,
        });
    }

    fn varj(
        ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
        app: &AppWindow,
        feltetel: impl Fn(&TomoritAllapot) -> bool,
    ) -> Result<(), String> {
        let hatarido = Instant::now() + Duration::from_secs(20);
        while Instant::now() < hatarido {
            rajzol(ablak);
            if feltetel(&app.global::<TomoritAllapot>()) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err("időtúllépés a tömörítés ablakán".to_owned())
    }

    /// Valódi kattintások a menüben: Eszközök, Kísérleti, Adatbázis
    /// tömörítése. A sorok helyét a menü tesztkapuja mondja meg.
    fn menubol_nyit(
        ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
        app: &AppWindow,
    ) -> Result<(), String> {
        use slint::Model;
        let rajzoltak = Rc::new(RefCell::new(Vec::<(i32, i32, f32, f32, f32)>::new()));
        let jegyzet = Rc::clone(&rajzoltak);
        let menu = app.global::<crate::felulet_generalt::MenuAllapot>();
        menu.on_megjelent(move |panel, sor, _, _, x, y, _, magassag| {
            jegyzet.borrow_mut().push((panel, sor, x, y, magassag));
        });
        menu.set_jelentsen(true);
        let sorra_kattint = |panel: i32, sor: i32| -> Result<(), String> {
            for _ in 0..100 {
                let hely = rajzoltak
                    .borrow()
                    .iter()
                    .rev()
                    .find(|r| r.0 == panel && r.1 == sor)
                    .map(|&(_, _, x, y, magassag)| (x + 12.0, y + magassag / 2.0));
                if let Some((x, y)) = hely {
                    kattint(app, x, y);
                    rajzol(ablak);
                    std::thread::sleep(Duration::from_millis(3));
                    slint::platform::update_timers_and_animations();
                    return Ok(());
                }
                rajzol(ablak);
                std::thread::sleep(Duration::from_millis(3));
                slint::platform::update_timers_and_animations();
            }
            Err(format!("nincs kirajzolt menüsor: {panel}/{sor}"))
        };
        let tetel = |panel: i32, azonosito: &str| -> Result<(i32, i32, bool), String> {
            let panelek = app
                .global::<crate::felulet_generalt::MenuAllapot>()
                .get_panelek();
            let tetelek = usize::try_from(panel)
                .ok()
                .and_then(|i| panelek.row_data(i))
                .ok_or_else(|| format!("nincs ilyen panel: {panel}"))?
                .tetelek;
            (0..tetelek.row_count())
                .filter_map(|i| Some((i32::try_from(i).ok()?, tetelek.row_data(i)?)))
                .find(|(_, tetel)| tetel.azonosito == azonosito)
                .map(|(sor, tetel)| (sor, tetel.almenu, tetel.tiltott))
                .ok_or_else(|| format!("nincs ilyen menütétel: {azonosito}"))
        };
        rajzol(ablak);
        // az Eszközök a menüsor hetedik címe
        sorra_kattint(-1, 6)?;
        let panel = app
            .global::<crate::felulet_generalt::MenuAllapot>()
            .get_cimek()
            .row_data(6)
            .ok_or("nincs Eszközök cím")?
            .panel;
        let (sor, almenu, _) = tetel(panel, "menuToolsExperimental")?;
        sorra_kattint(panel, sor)?;
        let (sor, _, tiltott) = tetel(almenu, "menuToolsCompactDatabase")?;
        if tiltott {
            return Err("a tömörítés menütétele szürke".to_owned());
        }
        sorra_kattint(almenu, sor)
    }

    #[test]
    fn a_menu_ablaka_tomorit_es_a_gomb_zar() -> Result<(), String> {
        let gyorstar = pazarlo_gyorstar("siker")?;
        let elotte = std::fs::metadata(gyorstar.join(INDEX_FAJL))
            .map_err(|h| h.to_string())?
            .len();
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let _orzo = bekot(&app, gyorstar.clone());
        crate::menusor_felulet::bekot(&app);
        // valódi menükattintás nyitja az ablakot: Eszközök, Kísérleti
        menubol_nyit(&ablak, &app)?;
        rajzol(&ablak);
        assert!(app.global::<TomoritAllapot>().get_nyitva());
        varj(&ablak, &app, |g| g.get_allapot_szoveg().as_str() == "Kész.")?;
        let g = app.global::<TomoritAllapot>();
        assert_eq!(g.get_allapot_szoveg().as_str(), "Kész.");
        assert!(!g.get_hiba());
        let utana = std::fs::metadata(gyorstar.join(INDEX_FAJL))
            .map_err(|h| h.to_string())?
            .len();
        assert!(utana < elotte, "a tömörítés kisebb fájlt ad");
        // a Bezárás gomb valódi kattintással zár, az ablak közepe 500, 340,
        // a gomb a keret jobb alsó sarkában van
        kattint(
            &app,
            500.0 - 230.0 + 366.0 + 40.0,
            340.0 - 134.0 + 28.0 + 201.0 + 12.0,
        );
        rajzol(&ablak);
        assert!(!app.global::<TomoritAllapot>().get_nyitva());
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }

    #[test]
    fn tomor_adatbazisnal_nincs_mit_tenni() -> Result<(), String> {
        let gyorstar =
            std::env::temp_dir().join(format!("picarust-994-felulet-ures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyorstar);
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        let mut index =
            pr_index::Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
        index.frissit(&[]).map_err(|h| h.to_string())?;
        drop(index);
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let _orzo = bekot(&app, gyorstar.clone());
        app.global::<TomoritAllapot>().invoke_nyitas_kerve();
        varj(&ablak, &app, |g| {
            g.get_allapot_szoveg().as_str() == "Az adatbázis már tömör - nincs teendő."
        })?;
        assert!(!app.global::<TomoritAllapot>().get_fut());
        assert_eq!(
            app.global::<TomoritAllapot>().get_allapot_szoveg().as_str(),
            "Az adatbázis már tömör - nincs teendő."
        );
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }

    fn lassu_munka(_ut: PathBuf, megszakitas: Arc<AtomicBool>, ki: Sender<Uzenet>) {
        let _ = ki.send(Uzenet::Indult);
        while !megszakitas.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = ki.send(Uzenet::Megszakitva);
    }

    #[test]
    fn a_megse_gomb_megszakit() -> Result<(), String> {
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let _orzo = bekot_munkassal(&app, PathBuf::from("gyorstar"), lassu_munka);
        app.global::<TomoritAllapot>().invoke_nyitas_kerve();
        varj(&ablak, &app, |g| g.get_fut())?;
        // a Mégse gomb valódi kattintással szakít meg
        kattint(
            &app,
            500.0 - 230.0 + 366.0 + 40.0,
            340.0 - 134.0 + 28.0 + 201.0 + 12.0,
        );
        varj(&ablak, &app, |g| {
            g.get_allapot_szoveg().as_str() == "A tömörítés megszakítva. Az adatbázis változatlan."
        })?;
        Ok(())
    }

    fn hibas_munka(_ut: PathBuf, _megszakitas: Arc<AtomicBool>, ki: Sender<Uzenet>) {
        let _ = ki.send(Uzenet::Hiba("próba hiba".to_owned()));
    }

    #[test]
    fn a_hiba_uzenete_piros_allapotban_latszik() -> Result<(), String> {
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let _orzo = bekot_munkassal(&app, PathBuf::from("gyorstar"), hibas_munka);
        app.global::<TomoritAllapot>().invoke_nyitas_kerve();
        varj(&ablak, &app, |g| g.get_hiba())?;
        assert_eq!(
            app.global::<TomoritAllapot>().get_allapot_szoveg().as_str(),
            "próba hiba"
        );
        assert!(!app.global::<TomoritAllapot>().get_fut());
        Ok(())
    }

    #[test]
    fn az_esc_futas_kozben_megszakit() -> Result<(), String> {
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let _orzo = bekot_munkassal(&app, PathBuf::from("gyorstar"), lassu_munka);
        app.global::<TomoritAllapot>().invoke_nyitas_kerve();
        varj(&ablak, &app, |g| g.get_fut())?;
        rajzol(&ablak);
        app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        varj(&ablak, &app, |g| {
            g.get_allapot_szoveg().as_str() == "A tömörítés megszakítva. Az adatbázis változatlan."
        })?;
        Ok(())
    }

    #[test]
    fn a_fogott_sor_mellett_a_megse_megszakit_es_az_adatbazis_valtozatlan() -> Result<(), String> {
        let gyorstar = pazarlo_gyorstar("fogott-sor")?;
        let index_ut = gyorstar.join(INDEX_FAJL);
        let elotte = std::fs::read(&index_ut).map_err(|h| h.to_string())?;
        let fajlok = std::fs::read_dir(&gyorstar)
            .map_err(|h| h.to_string())?
            .count();
        // az index sora fogva van, a munka csak sorra kerülés után indulna
        let sor = crate::index_sor::sorra_var(&index_ut);
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let _orzo = bekot(&app, gyorstar.clone());
        app.global::<TomoritAllapot>().invoke_nyitas_kerve();
        assert_eq!(
            app.global::<TomoritAllapot>().get_allapot_szoveg(),
            "Tömörítés…",
            "nyitáskor üres az állapotsor"
        );
        // futó állapot már a sorra várás alatt látszik, a gomb Mégse
        varj(&ablak, &app, |g| g.get_fut())?;
        kattint(
            &app,
            500.0 - 230.0 + 366.0 + 40.0,
            340.0 - 134.0 + 28.0 + 201.0 + 12.0,
        );
        drop(sor);
        varj(&ablak, &app, |g| {
            g.get_allapot_szoveg().as_str() == "A tömörítés megszakítva. Az adatbázis változatlan."
        })?;
        let utana = std::fs::read(&index_ut).map_err(|h| h.to_string())?;
        assert_eq!(elotte, utana, "az adatbázis bájtra változatlan");
        let maradek = std::fs::read_dir(&gyorstar)
            .map_err(|h| h.to_string())?
            .count();
        assert_eq!(maradek, fajlok, "félkész fájl maradt");
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }
}
