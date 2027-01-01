//! A főablak mérete a program valódi indulási útján (#1014): a `felulet_futtat` hívásai
//! nélkül ezek elbuknak.

use super::gyorsnezo_indulasi_ut_tesztek::{beallitas, gep};
use super::indulas;
use crate::beallitas_tar::BEALLITAS_FAJL;
use crate::picasa_atvetel_felulet::segedek::TesztPicasa;
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, MenuAllapot};
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, PhysicalSize, Rgb8Pixel};
use std::cell::RefCell;
use std::rc::Rc;

const MENTETT: &str = "discovery/startupOfferDone=true\nwindow/width=1100\nwindow/height=760\n";

/// Egy menüsor jegyzete: panel, sor, felirat, hely és méret.
type MenuSor = (i32, i32, String, f32, f32, f32, f32);

/// Lefuttatja a programot a mentett beállítással; a `menet` az eseményhurok helyén, a
/// megjelenés pillanatában fut. A zárás utáni beállításfájlt adja vissza.
fn a_programban(
    gyorsnezo: bool,
    menet: impl FnOnce(&AppWindow) -> Result<(), String>,
) -> Result<String, String> {
    a_programban_ablakkal(gyorsnezo, |app, _ablak| menet(app))
}

fn a_programban_ablakkal(
    gyorsnezo: bool,
    menet: impl FnOnce(&AppWindow, &Rc<MinimalSoftwareWindow>) -> Result<(), String>,
) -> Result<String, String> {
    let picasa = TesztPicasa::uj(true)?;
    let mut beallitas = beallitas(&picasa)?;
    if !gyorsnezo {
        beallitas.gyorsnezo_kep = None;
    }
    let beallitas_fajl = picasa.gyorstar.join(BEALLITAS_FAJL);
    std::fs::write(&beallitas_fajl, MENTETT).map_err(|hiba| hiba.to_string())?;
    let (ablak, app) = probaablak()?;
    let mut eredmeny = Err("az eseményhurok nem indult el".to_owned());
    indulas(&app, &beallitas, gep(&picasa), || {
        eredmeny = menet(&app, &ablak);
        Ok(())
    })
    .map_err(|hiba| hiba.to_string())?;
    eredmeny?;
    std::fs::read_to_string(beallitas_fajl).map_err(|hiba| hiba.to_string())
}

fn sor(fajl: &str, kulcs: &str) -> String {
    fajl.lines()
        .find_map(|sor| sor.strip_prefix(kulcs)?.strip_prefix('='))
        .unwrap_or_default()
        .to_owned()
}

fn ellenoriz(fajl: &str, maximalizalt: &str, szelesseg: &str, magassag: &str) {
    assert_eq!(
        (
            sor(fajl, "window/maximized").as_str(),
            sor(fajl, "window/width").as_str(),
            sor(fajl, "window/height").as_str()
        ),
        (maximalizalt, szelesseg, magassag),
        "{fajl}"
    );
}

#[test]
fn a_mentett_meret_a_megjelenes_elott_all_vissza_es_zaraskor_mentodik() -> Result<(), String> {
    let fajl = a_programban(false, |app| {
        // időzítő még nem futott: a méret a megjelenéskor már a mentett
        assert_eq!(app.window().size(), PhysicalSize::new(1100, 760));
        app.window().set_size(PhysicalSize::new(1150, 700));
        Ok(())
    })?;
    ellenoriz(&fajl, "false", "1150", "700");
    Ok(())
}

#[test]
fn maximalizalt_zaraskor_a_lemezen_a_normal_meret_marad() -> Result<(), String> {
    let fajl = a_programban(false, |app| {
        app.window().set_maximized(true);
        app.window().set_size(PhysicalSize::new(1920, 1080));
        Ok(())
    })?;
    ellenoriz(&fajl, "true", "1100", "760");
    Ok(())
}

#[test]
fn gyorsnezobol_indulva_is_visszaall_es_mentodik() -> Result<(), String> {
    let fajl = a_programban(true, |app| {
        assert!(app.window().is_fullscreen());
        assert_eq!(app.window().size(), PhysicalSize::new(1100, 760));
        // a könyvtárba lépés után átméretezve zárul
        app.window().set_fullscreen(false);
        app.window().set_size(PhysicalSize::new(1150, 700));
        Ok(())
    })?;
    ellenoriz(&fajl, "false", "1150", "700");
    Ok(())
}

#[test]
fn bezarasi_esemenynel_a_rejtett_allapot_elotti_geometria_mentodik() -> Result<(), String> {
    let fajl = a_programban(false, |app| {
        app.window().set_maximized(true);
        app.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        // szimulálja, hogy a HideWindow a hurok vége előtt elrejti / törli a nagyra nyitott jelzőt
        app.window().set_maximized(false);
        app.window().set_size(PhysicalSize::new(1000, 680));
        Ok(())
    })?;
    ellenoriz(&fajl, "true", "1100", "760");
    Ok(())
}

#[test]
fn elso_zaraskor_maximalizalt_ablak_ujraindulaskor_is_maximalizalt() -> Result<(), String> {
    let picasa = TesztPicasa::uj(true)?;
    let mut b = beallitas(&picasa)?;
    b.gyorsnezo_kep = None;
    let beallitas_fajl = picasa.gyorstar.join(BEALLITAS_FAJL);
    std::fs::write(&beallitas_fajl, "discovery/startupOfferDone=true\n")
        .map_err(|hiba| hiba.to_string())?;
    let (_ablak, app) = probaablak()?;
    indulas(&app, &b, gep(&picasa), || {
        app.window().set_maximized(true);
        app.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        app.window().set_maximized(false);
        Ok(())
    })
    .map_err(|hiba| hiba.to_string())?;
    drop(app);
    let fajl = std::fs::read_to_string(&beallitas_fajl).map_err(|hiba| hiba.to_string())?;
    ellenoriz(&fajl, "true", "", "");

    let picasa2 = TesztPicasa::uj(true)?;
    let mut b2 = beallitas(&picasa2)?;
    b2.gyorsnezo_kep = None;
    std::fs::write(picasa2.gyorstar.join(BEALLITAS_FAJL), &fajl)
        .map_err(|hiba| hiba.to_string())?;
    let app2 = AppWindow::new().map_err(|hiba| hiba.to_string())?;
    app2.show().map_err(|hiba| hiba.to_string())?;
    app2.window().set_maximized(false);
    let mut maximalizalt = false;
    indulas(&app2, &b2, gep(&picasa2), || {
        maximalizalt = app2.window().is_maximized();
        Ok(())
    })
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        maximalizalt,
        "a második indulásnak maximalizáltnak kell lennie"
    );
    Ok(())
}

#[test]
fn valodi_close_requested_lemezre_ir_es_uj_kezelo_visszaallit() -> Result<(), String> {
    let picasa = TesztPicasa::uj(true)?;
    let mut b = beallitas(&picasa)?;
    b.gyorsnezo_kep = None;
    let beallitas_fajl = picasa.gyorstar.join(BEALLITAS_FAJL);
    std::fs::write(&beallitas_fajl, "discovery/startupOfferDone=true\n")
        .map_err(|hiba| hiba.to_string())?;

    let (_ablak, app1) = probaablak()?;
    indulas(&app1, &b, gep(&picasa), || {
        app1.window().set_size(PhysicalSize::new(1240, 740));
        app1.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        // A CloseRequested már mentett, így a hurok végi méretváltozás nem írja felül.
        app1.window().set_size(PhysicalSize::new(1000, 680));
        Ok(())
    })
    .map_err(|hiba| hiba.to_string())?;
    drop(app1);

    assert!(beallitas_fajl.is_file(), "a beállításfájl nem jött létre");
    let fajl = std::fs::read_to_string(&beallitas_fajl).map_err(|hiba| hiba.to_string())?;
    ellenoriz(&fajl, "false", "1240", "740");

    let app2 = AppWindow::new().map_err(|hiba| hiba.to_string())?;
    app2.show().map_err(|hiba| hiba.to_string())?;
    app2.window().set_size(PhysicalSize::new(1000, 680));
    app2.window().set_maximized(false);
    let mut visszaallt = PhysicalSize::default();
    indulas(&app2, &b, gep(&picasa), || {
        visszaallt = app2.window().size();
        Ok(())
    })
    .map_err(|hiba| hiba.to_string())?;
    assert_eq!(visszaallt, PhysicalSize::new(1240, 740));
    Ok(())
}

#[test]
fn atmeretezesi_es_bezarasi_esemeny_utan_a_felhasznalo_merete_mentodik() -> Result<(), String> {
    let fajl = a_programban(false, |app| {
        assert_eq!(app.window().size(), PhysicalSize::new(1100, 760));
        // húzáskor az ablakkezelő előbb átállítja a méretet, utána küldi az
        // átméretezési eseményt; a próbaablak mérete az esemény után is a régi marad
        app.window().set_size(PhysicalSize::new(1150, 700));
        app.window()
            .dispatch_event(slint::platform::WindowEvent::Resized {
                size: LogicalSize::new(1150.0, 700.0),
            });
        assert_eq!(app.window().size(), PhysicalSize::new(1150, 700));
        // valódi bezárási esemény, ahogy a címsor zárás gombja küldi
        app.window()
            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
        Ok(())
    })?;
    ellenoriz(&fajl, "false", "1150", "700");
    Ok(())
}

#[test]
fn fajl_menu_kilepes_kattintasra_menti_a_meretet() -> Result<(), String> {
    let fajl = a_programban_ablakkal(false, |app, ablak| {
        app.window().set_size(PhysicalSize::new(1150, 700));
        let sorok: Rc<RefCell<Vec<MenuSor>>> = Rc::new(RefCell::new(Vec::new()));
        let jegyzet = Rc::clone(&sorok);
        app.global::<MenuAllapot>().on_megjelent(
            move |panel, sor, felirat, _billentyu, x, y, szel, mag| {
                jegyzet
                    .borrow_mut()
                    .push((panel, sor, felirat.into(), x, y, szel, mag));
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        let rajz = |app: &AppWindow, ablak: &Rc<MinimalSoftwareWindow>| {
            let meret = app.window().size();
            let mut puffer = vec![Rgb8Pixel::default(); (meret.width * meret.height) as usize];
            ablak.request_redraw();
            ablak.draw_if_needed(|rajzolo| {
                rajzolo.render(&mut puffer, meret.width as usize);
            });
            std::thread::sleep(std::time::Duration::from_millis(3));
            slint::platform::update_timers_and_animations();
        };
        let kattint = |app: &AppWindow, x: f32, y: f32| {
            let position = LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            app.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            app.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            app.window()
                .dispatch_event(WindowEvent::PointerReleased { position, button });
        };
        rajz(app, ablak);
        let fajl_cim = sorok
            .borrow()
            .iter()
            .find(|(panel, sor, ..)| *panel == -1 && *sor == 0)
            .cloned()
            .ok_or_else(|| "nincs Fájl menücím a sávon".to_owned())?;
        kattint(
            app,
            fajl_cim.3 + fajl_cim.5 / 2.0,
            fajl_cim.4 + fajl_cim.6 / 2.0,
        );
        rajz(app, ablak);
        let kilepes = sorok
            .borrow()
            .iter()
            .find(|(_, _, felirat, ..)| felirat.contains("Kilépés"))
            .cloned()
            .ok_or_else(|| "nincs Kilépés sor a Fájl menüben".to_owned())?;
        kattint(app, kilepes.3 + 12.0, kilepes.4 + kilepes.6 / 2.0);
        // a kattintás már mentett: a hurok végi méret nem írja felül
        app.window().set_size(PhysicalSize::new(1000, 680));
        Ok(())
    })?;
    // a próbaablak helyet nem tárol, a hely mentését hamis ablakos próba fedi
    ellenoriz(&fajl, "false", "1150", "700");
    Ok(())
}
