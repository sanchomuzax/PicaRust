//! A gyorsnéző hiányzó kattintásos próbái (#932).

use super::gyorsnezo_932_felulet_tesztek::{gyorsnezo, kozep, varj};
use super::gyorsnezo_indulas_tesztek::{gyorsnezoben, hely, mappak, utemben_varj};
use super::racs_tesztek::Proba;
use crate::{GyorsNezoAllapot, HibasavAllapot, MenuAllapot};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model};
use std::path::Path;

fn menupont_kattint(proba: &mut Proba, azonosito: &str) -> Result<(), String> {
    let (panel, sor) = proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .position(|tetel| tetel.azonosito == azonosito)
                .map(|sor| (panel, sor))
        })
        .ok_or_else(|| format!("nincs {azonosito} a megnyitott menüben"))?;
    proba.menupontok.borrow_mut().clear();
    proba.menut_rajzol();
    let (_, _, x, y, szel, mag) = proba
        .menupontok
        .borrow()
        .iter()
        .rfind(|(rajzolt_panel, rajzolt_sor, ..)| {
            *rajzolt_panel == panel as i32 && *rajzolt_sor == sor as i32
        })
        .copied()
        .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} menüpont"))?;
    proba.kattint(x + szel / 2.0, y + mag / 2.0, &[]);
    Ok(())
}

fn ctrl_r(proba: &Proba) {
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed { text: "r".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: "r".into() });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
}

fn varj_forgatas(proba: &mut Proba, ini: &Path, negyedes: u8, muvelet: &str) -> Result<(), String> {
    varj(&format!("{muvelet} forgatás mentése {negyedes}"), || {
        proba.kezelo.utem(&proba.app);
        proba.app.get_nezo_forgatas() == i32::from(negyedes)
            && std::fs::read_to_string(ini)
                .is_ok_and(|szoveg| szoveg.contains(&format!("rotate=rotate({negyedes})")))
    })
}

#[test]
fn a_gyorsnezo_ablakbezarasa_elrejti_az_ablakot() -> Result<(), String> {
    let (proba, _alap, _mappa) = gyorsnezo(800, 0)?;
    assert!(proba.app.window().is_visible());
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::CloseRequested);
    assert!(!proba.app.window().is_visible());
    Ok(())
}

#[test]
fn a_gyorsnezo_mentesi_hibaja_a_forgatast_visszaallitja_es_jelzi() -> Result<(), String> {
    let (mut proba, _alap, mappa) = gyorsnezo(800, 0)?;
    let _orzo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    let ini = mappa.join(".picasa.ini");
    let irj = |negyedes: u8| {
        std::fs::write(&ini, format!("[0.jpg]\r\nrotate=rotate({negyedes})\r\n"))
            .map_err(|hiba| hiba.to_string())
    };
    irj(1)?;
    // a biztonsági másolat helyén mappa áll: az ini olvasható, az írása nem sikerülhet
    std::fs::create_dir(mappa.join(".picasa.ini.bak")).map_err(|hiba| hiba.to_string())?;
    varj_allasra(&mut proba, 1, "a lemez szerinti kiinduló állás")?;

    let jobb = kozep(800, 668.0, 744.0, 28.0, 19.0);
    proba.kattint(jobb.0, jobb.1, &[]);
    varj("a forgatás mentési hibája", || {
        proba.kezelo.utem(&proba.app);
        proba
            .app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .starts_with("A forgatás nem menthető:")
    })?;
    assert_eq!(proba.app.get_nezo_forgatas(), 1);
    // a sikertelen mentés után a nézet újra a lemezt követi
    irj(3)?;
    varj_allasra(&mut proba, 3, "a lemez követése a hiba után")
}

fn varj_allasra(proba: &mut Proba, negyedes: i32, mit: &str) -> Result<(), String> {
    varj(mit, || {
        proba.kezelo.utem(&proba.app);
        proba.app.get_nezo_forgatas() == negyedes
    })
}

#[test]
fn a_gombos_forgatas_utan_a_ctrl_r_es_a_nezomenu_is_forgat() -> Result<(), String> {
    let (mut proba, alap, mappa) = gyorsnezo(800, 0)?;
    // a Ctrl+R és a nézőmenü a csoportos szerkesztésen megy át, a program ezt is beköti
    let _csoportos = crate::felulet::csoportos_szerkesztes_felulet::bekot_kezelo(
        &proba.app,
        &proba.kezelo,
        &alap.0,
    );
    let _orzo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    let ini = mappa.join(".picasa.ini");
    let jobb = kozep(800, 668.0, 744.0, 28.0, 19.0);
    proba.kattint(jobb.0, jobb.1, &[]);
    varj_forgatas(&mut proba, &ini, 1, "gombos")?;

    ctrl_r(&proba);
    varj_forgatas(&mut proba, &ini, 2, "Ctrl+R")?;

    let tobb = kozep(800, 737.0, 743.0, 34.0, 21.0);
    proba.kattint(tobb.0, tobb.1, &[]);
    menupont_kattint(&mut proba, "viewerMenuRotateRight")?;
    varj_forgatas(&mut proba, &ini, 3, "nézőmenü")?;
    Ok(())
}

#[test]
fn a_tovabbi_lehetosegek_visszater_a_konyvtarba() -> Result<(), String> {
    let hely = hely("932-tovabbi-konyvtar")?;
    let mut proba = gyorsnezoben(&hely, &hely.kepek.join("a.jpg"))?;
    assert!(proba.app.global::<GyorsNezoAllapot>().get_aktiv());
    let tobb = kozep(800, 737.0, 743.0, 34.0, 21.0);
    proba.kattint(tobb.0, tobb.1, &[]);
    menupont_kattint(&mut proba, "viewerMenuBackToLibrary")?;

    utemben_varj(&mut proba, "a könyvtár betöltése", |p| {
        p.kezelo.kesz_az_indulas() && mappak(p) == std::slice::from_ref(&hely.figyelt)
    })?;
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_aktiv());
    assert!(!proba.app.get_nezo_nyitva());
    assert!(!proba.app.window().is_fullscreen());
    Ok(())
}
