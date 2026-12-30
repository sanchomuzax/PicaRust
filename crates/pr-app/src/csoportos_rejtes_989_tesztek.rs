//! Képek elrejtése a Kép menüből és a két helyi menüből (#989).

use super::*;
use crate::MenuAllapot;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, Model};

fn helyi_menupont_kattintas(proba: &mut Proba, pont: (f32, f32), azonosito: &str) -> Eredmeny {
    let hely = LogicalPosition::new(pont.0, pont.1);
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: PointerEventButton::Right,
    });
    utemek(proba, 2);
    proba.menut_rajzol();

    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let (panel, sor, tetel) = panelek
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .enumerate()
                .find(|(_, tetel)| tetel.azonosito == azonosito)
                .map(|(sor, tetel)| (panel, sor, tetel))
        })
        .ok_or_else(|| format!("nincs {azonosito} a nyitott helyi menüben"))?;
    assert!(!tetel.tiltott, "a(z) {azonosito} menüpont szürke");
    let (_, _, x, y, szel, mag) = proba
        .menupontok
        .borrow()
        .iter()
        .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
        .copied()
        .ok_or_else(|| format!("a(z) {azonosito} menüpont nem rajzolódott ki"))?;
    proba.kattint(x + szel / 2.0, y + mag / 2.0, &[]);
    Ok(())
}

fn rejtett_az_ini(mappa: &Path, kep: &str, rejtett: bool) -> bool {
    let ini = ini(mappa);
    let szakasz = ini.split(&format!("[{kep}]" )).nth(1).unwrap_or_default();
    szakasz.lines().any(|sor| sor.trim() == "hidden=yes") == rejtett
}

#[test]
fn a_kep_menu_elrejti_es_megjeleniti_a_kijelolt_kepeket() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("989-kep-menu")?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    assert!(elerheto(&proba, "menuPictureHide"));
    proba.menupont_kattintas("menuPicture", "menuPictureHide")?;
    var(&mut proba, "a kijelölt képek elrejtése", |_| {
        rejtett_az_ini(&mappa, "a.jpg", true) && rejtett_az_ini(&mappa, "b.jpg", true)
    })?;
    assert!(!proba.app.get_van_kijeloles(), "az elrejtett kijelölés megmaradt");

    proba.menupont_kattintas("menuView", "menuViewHidden")?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    assert!(elerheto(&proba, "menuPictureUnhide"));
    proba.menupont_kattintas("menuPicture", "menuPictureUnhide")?;
    var(&mut proba, "a kijelölt rejtett képek megjelenítése", |_| {
        !rejtett_az_ini(&mappa, "a.jpg", true) && !rejtett_az_ini(&mappa, "b.jpg", true)
    })
}

#[test]
fn a_racs_helyi_menuje_elrejti_a_kattintott_kepek_kijeloleset() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("989-racs-menu")?;
    let pont = proba.cella_kozepe(0)?;
    helyi_menupont_kattintas(&mut proba, pont, "contextMenuHide")?;
    var(&mut proba, "a rács helyi menüjének elrejtése", |_| {
        rejtett_az_ini(&mappa, "a.jpg", true)
    })?;
    proba.menupont_kattintas("menuView", "menuViewHidden")?;
    let pont = proba.cella_kozepe(0)?;
    helyi_menupont_kattintas(&mut proba, pont, "contextMenuHide")?;
    var(&mut proba, "a rács helyi menüjének megjelenítése", |_| {
        !rejtett_az_ini(&mappa, "a.jpg", true)
    })
}

#[test]
fn a_nezo_helyi_menuje_elrejti_a_nezett_keppet() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("989-nezo-menu")?;
    proba.app.invoke_kep_megnyitva(0);
    utemek(&mut proba, 3);
    let pont = (
        proba.app.get_nezo_kepterulet_szel() / 2.0,
        proba.app.get_nezo_kepterulet_mag() / 2.0 + 80.0,
    );
    helyi_menupont_kattintas(&mut proba, pont, "viewerMenuHide")?;
    var(&mut proba, "a néző helyi menüjének elrejtése", |_| {
        rejtett_az_ini(&mappa, "a.jpg", true)
    })
}

#[test]
fn a_nezo_helyi_menuje_megjeleniti_a_rejtett_nezett_keppet() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("989-nezo-megjelenit")?;
    proba.app.invoke_kep_megnyitva(0);
    utemek(&mut proba, 3);
    let pont = (
        proba.app.get_nezo_kepterulet_szel() / 2.0,
        proba.app.get_nezo_kepterulet_mag() / 2.0 + 80.0,
    );
    helyi_menupont_kattintas(&mut proba, pont, "viewerMenuHide")?;
    var(&mut proba, "a kép elrejtése a nézőből", |_| {
        rejtett_az_ini(&mappa, "a.jpg", true)
    })?;
    proba.app.invoke_nezet_menu_valasztva("menuViewHidden".into());
    utemek(&mut proba, 3);
    proba.app.invoke_kep_megnyitva(0);
    utemek(&mut proba, 3);
    let pont = (
        proba.app.get_nezo_kepterulet_szel() / 2.0,
        proba.app.get_nezo_kepterulet_mag() / 2.0 + 80.0,
    );
    helyi_menupont_kattintas(&mut proba, pont, "viewerMenuHide")?;
    var(&mut proba, "a néző helyi menüjének megjelenítése", |_| {
        !rejtett_az_ini(&mappa, "a.jpg", true)
    })
}

#[test]
fn a_nezo_elrejtes_utan_a_kovetkezo_kepre_lep() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("989-nezo-tovabblep")?;
    proba.app.invoke_kep_megnyitva(0);
    utemek(&mut proba, 3);
    let pont = (
        proba.app.get_nezo_kepterulet_szel() / 2.0,
        proba.app.get_nezo_kepterulet_mag() / 2.0 + 80.0,
    );
    helyi_menupont_kattintas(&mut proba, pont, "viewerMenuHide")?;
    var(&mut proba, "a nézett kép elrejtése", |p| {
        rejtett_az_ini(&mappa, "a.jpg", true)
            && p.kezelo.allapot.borrow().nezo_celkep_ut().is_some_and(|ut| {
                ut.file_name().is_some_and(|nev| nev != "a.jpg")
            })
    })
}
