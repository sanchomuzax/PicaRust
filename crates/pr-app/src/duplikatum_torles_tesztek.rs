//! A Másodpéldányok végleges törlésének kérdése (#722): egérrel is elérhető, legfelül látszik, és
//! a bezárt ablakból indult törlés nem kérdez többet.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Rgb8Pixel};

use super::{DuplikatumKezelo, HatterUzenet};
use crate::felulet_generalt::DuplikatumAllapot;
use crate::lemezen_megkeres_felulet::torles_windows;
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, AthelyezesAllapot};

/// A PicasaPy képéről mért gombok közepe az 1000x680-as ablakban.
const TORLES_PONT: (f32, f32) = (567.0, 377.0);
const MEGSE_PONT: (f32, f32) = (631.0, 377.0);

fn kirajzol(ablak: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
    slint::platform::update_timers_and_animations();
    ablak.request_redraw();
    let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    puffer
}

fn kattint(app: &AppWindow, (x, y): (f32, f32)) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    for esemeny in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        app.window().dispatch_event(esemeny);
    }
}

fn kerdez(kezelo: &mut DuplikatumKezelo, app: &AppWindow) -> Result<Receiver<bool>, String> {
    let (valasz, be) = mpsc::channel();
    kezelo
        .hatter_ki
        .send(HatterUzenet::VeglegesTorlesKerdes { valasz })
        .map_err(|h| h.to_string())?;
    kezelo.utem(app);
    Ok(be)
}

#[test]
fn a_kerdes_a_masodpeldanyok_folott_latszik_es_egerrel_valaszolhato() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    app.global::<DuplikatumAllapot>().set_nyitva(true);
    kirajzol(&ablak);

    let be = kerdez(&mut kezelo, &app)?;
    let kep = kirajzol(&ablak);
    // a Törlés gomb zöld kitöltése a szöveg mellett
    let gomb = kep[(377 * 1000) + 545];
    assert!(
        gomb.g > 120 && gomb.r < 100 && gomb.b < 60,
        "a kérdés nem a Másodpéldányok ablaka fölött látszik: {gomb:?}"
    );
    // a Másodpéldányok Törlés gombjára szánt dupla kattintás második fele nem törölhet
    kattint(&app, TORLES_PONT);
    assert!(
        be.try_recv().is_err(),
        "a frissen nyílt kérdés azonnal törölt"
    );
    kattint(&app, MEGSE_PONT);
    assert_eq!(be.try_recv(), Ok(false), "a Mégse kattintása nem ért célba");

    // a dupla kattintás második fele nem válaszolhat a következő képre
    let be = kerdez(&mut kezelo, &app)?;
    kirajzol(&ablak);
    kattint(&app, MEGSE_PONT);
    kattint(&app, TORLES_PONT);
    assert!(be.try_recv().is_err(), "a dupla kattintás is válaszolt");
    std::thread::sleep(Duration::from_millis(450));
    kattint(&app, TORLES_PONT);
    assert_eq!(be.try_recv(), Ok(true), "a Törlés kattintása nem ért célba");
    assert!(!app.global::<AthelyezesAllapot>().get_torles_azonnali());
    Ok(())
}

#[test]
fn a_bezart_ablak_torlese_az_ujranyitas_utan_sem_kerdez() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let duplikatum = app.global::<DuplikatumAllapot>();
    duplikatum.set_nyitva(true);
    kezelo.muvelet_folyamatban = true;
    let be = kerdez(&mut kezelo, &app)?;
    kezelo.bezaras(&app);
    assert_eq!(be.try_recv(), Ok(false), "a bezárás nem Mégse");

    duplikatum.set_nyitva(true);
    let be = kerdez(&mut kezelo, &app)?;
    assert_eq!(be.try_recv(), Ok(false), "a régi törlés tovább kérdezett");
    assert!(!duplikatum.get_vegleges_torles_kerdes());
    Ok(())
}

/// Hibaablak alatt a kérdés félreáll, és a bezárása után ugyanarra a képre nyílik meg újra.
#[test]
fn a_hibaablak_ala_kerult_kerdes_ujra_megnyilik() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let duplikatum = app.global::<DuplikatumAllapot>();
    let hiba = app.global::<crate::TarsitasAllapot>();
    duplikatum.set_nyitva(true);
    let be = kerdez(&mut kezelo, &app)?;
    assert!(duplikatum.get_vegleges_torles_kerdes());

    hiba.set_hiba("Másik művelet hibája".into());
    assert!(!torles_windows::azonnali_kerdes_nyilhat(&app));
    assert!(!duplikatum.get_vegleges_torles_kerdes());
    kezelo.utem(&app);
    assert!(be.try_recv().is_err(), "a félretett kérdés válaszolt");

    hiba.set_hiba("".into());
    kezelo.utem(&app);
    assert!(duplikatum.get_vegleges_torles_kerdes(), "nem nyílt újra");
    kirajzol(&ablak);
    kattint(&app, MEGSE_PONT);
    assert_eq!(be.try_recv(), Ok(false));
    Ok(())
}

/// A jelszóablak a kérdés fölött van: alatta a kérdés félreáll, a billentyű nem válaszol rá.
#[test]
fn a_jelszoablak_alatt_a_kerdes_nem_kap_billentyut() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let mut kezelo = DuplikatumKezelo::uj(&app);
    let duplikatum = app.global::<DuplikatumAllapot>();
    let jelszo = app.global::<crate::felulet_generalt::RejtettJelszoAllapot>();
    duplikatum.set_nyitva(true);
    let be = kerdez(&mut kezelo, &app)?;
    kirajzol(&ablak);
    std::thread::sleep(Duration::from_millis(450));

    jelszo.set_nyitva(true);
    for gomb in [slint::platform::Key::Tab, slint::platform::Key::Return] {
        app.window()
            .dispatch_event(WindowEvent::KeyPressed { text: gomb.into() });
    }
    assert!(be.try_recv().is_err(), "a takart kérdés választ kapott");
    assert!(!torles_windows::azonnali_kerdes_nyilhat(&app));
    kezelo.utem(&app);
    assert!(!duplikatum.get_vegleges_torles_kerdes(), "nem állt félre");

    jelszo.set_nyitva(false);
    kezelo.utem(&app);
    assert!(duplikatum.get_vegleges_torles_kerdes(), "nem nyílt újra");
    Ok(())
}

/// A jóváhagyásra várva eltűnt megtartandó fájl után a másik példány már nem törölhető.
#[test]
fn a_varakozas_alatt_eltunt_megtartando_utan_nincs_vegleges_torles() -> Result<(), String> {
    let mappa = std::env::temp_dir().join(format!("picarust-722-eltunt-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let (megtartando, masolat) = (mappa.join("a.jpg"), mappa.join("b.jpg"));
    for ut in [&megtartando, &masolat] {
        std::fs::write(ut, b"jpeg").map_err(|h| h.to_string())?;
    }
    let kerdes = |valasz: bool, eltunik: bool| {
        let (ki, be) = mpsc::channel();
        let (egyik, masik) = (megtartando.clone(), masolat.clone());
        let szal = std::thread::spawn(move || {
            super::torles::vegleges_torles_jovahagyva(&egyik, &masik, &ki)
        });
        if let Ok(HatterUzenet::VeglegesTorlesKerdes { valasz: ide }) = be.recv() {
            if eltunik {
                let _ = std::fs::remove_file(&megtartando);
            }
            let _ = ide.send(valasz);
        }
        szal.join().map_err(|_| "a háttérszál pánikolt".to_owned())
    };
    let megse = kerdes(false, false)?;
    let torles = kerdes(true, false)?;
    let eltunt = kerdes(true, true)?;
    let _ = std::fs::remove_dir_all(&mappa);
    assert_eq!(megse, Ok(false));
    assert_eq!(torles, Ok(true));
    assert!(eltunt.is_err(), "az utolsó példány törölhető maradt");
    Ok(())
}
