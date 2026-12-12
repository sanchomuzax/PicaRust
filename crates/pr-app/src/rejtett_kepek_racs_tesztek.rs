//! A rejtett nézet valódi menükattintásos próbái.

use super::Proba;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::MenuAllapot;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn proba() -> Result<(Proba, PathBuf), String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("pr-461-rejtett-{}", std::process::id()));
    if gyoker.exists() {
        std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let proba = Proba::uj_beallitassal(680, Some(BeallitasIro::indit(gyoker.clone())))?;
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .rejtettek_beallit(std::collections::HashSet::from([PathBuf::from("album/2.jpg")]));
    Ok((proba, gyoker))
}

fn mentes_megvarasa(proba: &Proba) {
    if let Some(iro) = proba.kezelo.oldalsav_kezelo.borrow().iro.as_ref() {
        assert!(iro.varj_hataridovel(Duration::from_secs(2)));
    }
}

fn rejtett_menupont_kattintasa(proba: &mut Proba) -> Result<(), String> {
    let menu = proba.app.global::<MenuAllapot>();
    let hely = menu
        .get_panelek()
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .position(|tetel| tetel.azonosito == "menuViewHidden")
                .map(|sor| (panel as i32, sor as i32))
        })
        .ok_or("hiányzik a Rejtett képek menüpont")?;
    proba.menupontok.borrow_mut().clear();
    menu.invoke_nyisd(2);
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.menut_rajzol();
        let pont = proba
            .menupontok
            .borrow()
            .iter()
            .find(|(panel, sor, ..)| (*panel, *sor) == hely)
            .copied();
        if let Some((_, _, x, y, szelesseg, magassag)) = pont {
            proba.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err("a Rejtett képek menüpont nem rajzolódott ki".to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_rejtett_kepek_menu_kattintasa_a_racsban_lathatova_teszi_es_elmenti() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    let allapot = std::rc::Rc::clone(&proba.kezelo.allapot);
    assert_eq!(allapot.borrow().lathato_db(), 5);
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());

    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(allapot.borrow().lathato_db(), 6);
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker).rejtettek_latszanak.as_deref(),
            Some("true")
        );

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(allapot.borrow().lathato_db(), 5);
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker).rejtettek_latszanak.as_deref(),
            Some("false")
        );
    }
    Ok(())
}

struct Torles<'a>(&'a std::path::Path);

impl Drop for Torles<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0);
    }
}
