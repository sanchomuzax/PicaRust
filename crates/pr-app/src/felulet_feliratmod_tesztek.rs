//! A Nézet menü bélyegfelirat-választásának felületi próbái.

use super::racs_tesztek::Proba;
use super::*;
use crate::ures_allapot::tesztek::probaablak;
use crate::MenuAllapot;
use slint::{ComponentHandle, Model};
use std::path::PathBuf;

#[test]
fn a_nezet_menu_belyegfelirataval_atszabja_a_racscellat() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.menupont_kattintas("menuView", "menuViewThumbCaptionFilename")?;
    assert_eq!(
        proba.app.global::<MenuAllapot>().get_nyitott(),
        -1,
        "a feliratmód menüpont nem választódott ki"
    );
    assert_eq!(
        proba.app.get_belyegfelirat_mod().as_str(),
        "filename",
        "a menükattintás nem váltotta át a feliratmódot"
    );

    let cella = proba
        .kezelo
        .modell
        .row_data(1)
        .and_then(|sor| sor.cellak.row_data(0))
        .ok_or("az első kép rácscellája hiányzik")?;
    assert_eq!(cella.felirat.as_str(), "0.jpg");
    assert_eq!(cella.felirat_sav, 16);
    assert_eq!(proba.app.get_racs_sor_magassag(), 178.0);
    Ok(())
}

#[test]
fn bekotott_belyegfelirat_savja_nem_log_a_kovetkezo_sorba() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    assert!(proba
        .kezelo
        .allapot
        .borrow_mut()
        .felirat_mod_beallit("filename"));
    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        proba.kezelo.atmeretezes(&proba.app);

        let sor_magassag = proba.app.get_racs_sor_magassag();
        assert_eq!(sor_magassag, 178.0);
        let Some(cella) = proba
            .kezelo
            .modell
            .row_data(1)
            .and_then(|sor| sor.cellak.row_data(0))
        else {
            return Err("a bélyegfeliratos cellának léteznie kell".to_string());
        };
        let felirat_alja = 9.0 + proba.app.get_cella_meret() + cella.felirat_sav as f32;
        assert_eq!(cella.felirat.as_str(), "0.jpg");
        assert_eq!(cella.felirat_sav, 16);
        assert!(felirat_alja <= sor_magassag);
    }
    Ok(())
}

#[test]
fn a_valodi_menu_kattintasa_a_kivalasztott_pontot_pipalja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.menupont_kattintas("menuView", "menuViewThumbCaptionTags")?;

    proba.app.global::<MenuAllapot>().invoke_nyisd(2);
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let talalt = panelek
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| tetel.azonosito == "menuViewThumbCaptionTags")
        .ok_or("nem található a címkék menüpont")?;
    assert!(
        talalt.pipalt,
        "a kattintott címkék menüpont nem kapott pipát"
    );
    assert_eq!(proba.app.get_belyegfelirat_mod().as_str(), "tags");
    Ok(())
}

#[test]
fn a_nezet_menu_belyegfeliratot_tarol_es_indulaskor_visszatolt() -> Result<(), String> {
    let gyorstar = super::mappalista_felulet_tesztek::TesztGyorstar::uj("felirat_menu")?;
    {
        let iro = crate::beallitas_tar::BeallitasIro::indit(gyorstar.0.clone());
        let mut proba = Proba::uj_beallitassal(680, Some(iro))?;
        proba.menupont_kattintas("menuView", "menuViewThumbCaptionTags")?;
        let iro = proba
            .kezelo
            .oldalsav_kezelo
            .borrow()
            .iro
            .clone()
            .ok_or("hiányzik a feliratmód beállításírója")?;
        iro.kivar();
        assert_eq!(
            crate::beallitas_tar::beolvas(&gyorstar.0)
                .felirat_mod
                .as_deref(),
            Some("tags")
        );
    }

    let gyorstar_ut = gyorstar.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let (_ablak, app) = probaablak()?;
        let _kezelo = Kezelo::teszt_uj(
            &app,
            PathBuf::from("album"),
            gyorstar_ut,
            RendszerMappak::default(),
            Vec::new(),
        );
        assert_eq!(app.get_belyegfelirat_mod().as_str(), "tags");
        assert_eq!(app.get_racs_sor_magassag(), 178.0);
        Ok(())
    })
    .join()
    .map_err(|_| "az újraindítási próbaszál pánikolt".to_owned())??;
    Ok(())
}
