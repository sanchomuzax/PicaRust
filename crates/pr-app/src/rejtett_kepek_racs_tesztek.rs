//! A rejtett nézet valódi menükattintásos próbái.

use super::Proba;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::gyujtemeny_jelszo::{GyujtemenyAllapot, Jelszo, Lenyomat};
use crate::felulet_generalt::RejtettJelszoAllapot;
use slint::{ComponentHandle, Model};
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
    let menu = proba.app.global::<crate::MenuAllapot>();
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

fn jelszo_gomb_helye(proba: &Proba) -> Result<(f32, f32, f32, f32), String> {
    use slint::private_unstable_api::re_exports::{
        vtable::VRc, ItemRc, ItemTreeNode, TouchArea, WindowInner,
    };

    let komponens = WindowInner::from_pub(proba.app.window()).component();
    let komponens_pin = VRc::borrow_pin(&komponens);
    komponens_pin
        .as_ref()
        .get_item_tree()
        .as_slice()
        .iter()
        .enumerate()
        .filter_map(|(index, csomopont)| {
            if !matches!(csomopont, ItemTreeNode::Item { .. }) {
                return None;
            }
            let elem = ItemRc::new(komponens.clone(), u32::try_from(index).ok()?);
            elem.downcast::<TouchArea>()?;
            let geometria = elem.geometry();
            (geometria.size.width >= 80.0
                && geometria.size.width <= 110.0
                && geometria.size.height >= 25.0
                && geometria.size.height <= 35.0)
                .then(|| {
                    let eredet = elem.map_to_window(geometria.origin);
                    (
                        eredet.x,
                        eredet.y,
                        geometria.size.width,
                        geometria.size.height,
                    )
                })
        })
        .max_by(|bal, jobb| bal.0.total_cmp(&jobb.0))
        .ok_or_else(|| "a jelszópárbeszéd gombjának helye nem található".to_owned())
}

fn jelszo_gombra_kattint(proba: &mut Proba) -> Result<(), String> {
    let (x, y, szelesseg, magassag) = jelszo_gomb_helye(proba)?;
    proba.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
    Ok(())
}

fn jelszo_ellenorzes_megvarasa(proba: &mut Proba) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.kezelo.utem(&proba.app);
        if !proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_folyamatban()
        {
            return Ok(());
        }
        if Instant::now() >= hatarido {
            return Err("a jelszó ellenőrzése nem fejeződött be".to_owned());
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

#[test]
fn a_jelszokapu_a_helytelent_elutasitja_es_kikapcsolas_utan_feloldva_marad() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };

    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(
            proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_nyitva(),
            "jelszó nélkül a kapu nem nyílt meg"
        );
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);

        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .set_jelszo("hibas".into());
        jelszo_gombra_kattint(&mut proba)?;
        jelszo_ellenorzes_megvarasa(&mut proba)?;
        assert!(
            proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_nyitva(),
            "a hibás jelszó bezárta a kaput"
        );
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);

        proba
            .app
            .global::<RejtettJelszoAllapot>()
            .set_jelszo("titok".into());
        jelszo_gombra_kattint(&mut proba)?;
        jelszo_ellenorzes_megvarasa(&mut proba)?;
        assert!(
            !proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_nyitva(),
            "a helyes jelszó nem zárta be a kaput"
        );
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 6);
        mentes_megvarasa(&proba);

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(!proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert!(
            proba.kezelo.rejtett_jelszo.borrow().feloldva,
            "a kikapcsolás a PicasaPy-tól eltérően visszazárta a jelszót"
        );
        mentes_megvarasa(&proba);
        assert_eq!(
            beallitas_tar::beolvas(&gyoker).rejtettek_latszanak.as_deref(),
            Some("false")
        );

        rejtett_menupont_kattintasa(&mut proba)?;
        assert!(proba
            .app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak());
        assert!(
            !proba
                .app
                .global::<RejtettJelszoAllapot>()
                .get_nyitva(),
            "a már feloldott jelszót újra kérte"
        );
        rejtett_menupont_kattintasa(&mut proba)?;
    }
    Ok(())
}

struct Torles<'a>(&'a std::path::Path);

impl Drop for Torles<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0);
    }
}
