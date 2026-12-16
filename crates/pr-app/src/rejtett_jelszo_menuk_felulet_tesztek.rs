//! A Rejtett mappák helyi menüjéből nyíló jelszókezelő valódi kattintásos próbái.

use std::time::{Duration, Instant};

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};

use super::Torles;
use super::{proba_magassag, Proba};
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::gyujtemeny_jelszo::{GyujtemenyAllapot, Jelszo, Lenyomat};
fn jelszoablak_megvarasa(proba: &mut Proba) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.kezelo.utem(&proba.app);
        proba.menut_rajzol();
        if proba.app.global::<RejtettJelszoAllapot>().get_nyitva() {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err("a helyi menüpont nem nyitotta meg a jelszóablakot".to_owned());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn jelszoablak_megse(proba: &mut Proba) -> Result<(), String> {
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: slint::platform::Key::Escape.into(),
    });
    proba.app.window().dispatch_event(WindowEvent::KeyReleased {
        text: slint::platform::Key::Escape.into(),
    });
    proba.kezelo.utem(&proba.app);
    if proba.app.global::<RejtettJelszoAllapot>().get_nyitva() {
        return Err("a jelszóablak bezárási kérése nem zárta be az ablakot".to_owned());
    }
    Ok(())
}

fn rejtett_csoport_jelszohelyi_menu(magassag: u32) -> Result<(), String> {
    let (mut proba, gyoker) = proba_magassag(magassag)?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        feloldva: true,
        ..GyujtemenyAllapot::default()
    };
    {
        let mut oldalsav = proba.kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.rejtett_adatok_beallit(
            &proba.app,
            std::collections::HashSet::from([std::path::PathBuf::from("album")]),
            std::collections::HashSet::new(),
        );
        oldalsav.rejtettek_latszanak(&proba.app, true);
    }

    proba.menut_rajzol();
    let lista = proba.kezelo.oldalsav_lista();
    let sor = (0..lista.row_count())
        .find(|&index| {
            lista
                .row_data(index)
                .is_some_and(|elem| elem.fajta == "year" && elem.nev == "Rejtett mappák")
        })
        .ok_or("hiányzik a Rejtett mappák csoport fejléc")?;
    let y = proba.app.get_mappafejlec_y() + 33.0 + 22.0 * sor as f32;
    let hely = LogicalPosition::new(60.0, y);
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
    proba.kezelo.utem(&proba.app);
    proba.menut_rajzol();

    let allapot = proba.app.global::<crate::MenuAllapot>();
    let (panel, sor) = allapot
        .get_panelek()
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .position(|tetel| tetel.azonosito == "collectionMenuPassword")
                .map(|sor| (panel, sor))
        })
        .ok_or("a Rejtett mappák helyi menüje nem tartalmaz jelszókezelőt")?;
    let tetel = allapot
        .get_panelek()
        .row_data(panel)
        .and_then(|adat| adat.tetelek.row_data(sor))
        .ok_or("hiányzik a jelszókezelő menüsor")?;
    assert!(!tetel.tiltott, "a jelszókezelő menüpont szürke");
    assert_eq!(tetel.felirat.as_str(), "Jelszó megadása/módosítása...");
    let (x, y, szelesseg, magassag) = proba
        .menupontok
        .borrow()
        .iter()
        .find(|(rajzolt_panel, rajzolt_sor, ..)| {
            *rajzolt_panel == panel as i32 && *rajzolt_sor == sor as i32
        })
        .map(|(_, _, x, y, szelesseg, magassag)| (*x, *y, *szelesseg, *magassag))
        .ok_or("a jelszókezelő menüpont nem rajzolódott ki")?;
    proba.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
    jelszoablak_megvarasa(&mut proba)?;

    let felulet = proba.app.global::<RejtettJelszoAllapot>();
    assert_eq!(felulet.get_uzemmod().as_str(), "manage");
    assert_eq!(felulet.get_cim().as_str(), "Jelszó megadása");
    assert!(felulet.get_kezelo_gombok_latszanak());
    jelszoablak_megse(&mut proba)
}

#[test]
fn a_rejtett_csoport_jobbkattintasos_jelszomenuje_feloldva_675_magassagon_mukodik(
) -> Result<(), String> {
    rejtett_csoport_jelszohelyi_menu(675)
}

#[test]
fn a_rejtett_csoport_jobbkattintasos_jelszomenuje_feloldva_680_magassagon_mukodik(
) -> Result<(), String> {
    rejtett_csoport_jelszohelyi_menu(680)
}

#[test]
fn a_rejtett_csoport_jobbkattintasos_jelszomenuje_feloldva_685_magassagon_mukodik(
) -> Result<(), String> {
    rejtett_csoport_jelszohelyi_menu(685)
}
