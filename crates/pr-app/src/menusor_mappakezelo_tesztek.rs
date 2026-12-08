//! A Néző Eszközök menüjében tiltott Mappakezelő valódi egérpróbája.

use std::cell::Cell;
use std::rc::Rc;

use super::probapad::Proba;

#[test]
fn alkalmazas_a_meresi_alapcsalad_open_sans_betut_agyazza_be() {
    let app = include_str!("../ui/app.slint");
    assert!(app.contains("default-font-family: \"Open Sans\""));
    assert!(app.contains("import \"fonts/OpenSans-Regular.ttf\";"));
    assert!(app.contains("import \"fonts/OpenSans-Bold.ttf\";"));
}

#[test]
fn nezoben_a_mappakezelo_tiltott_es_valodi_kattintasra_nem_nyilik_meg() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        std::thread::spawn(move || -> Result<(), String> {
            let proba = Proba::uj_magassag(magassag)?;
            proba.app.set_nezo_nyitva(true);
            let nyitasok = Rc::new(Cell::new(0));
            let szamlalo = Rc::clone(&nyitasok);
            proba
                .app
                .on_mappakezelo_kerve(move || szamlalo.set(szamlalo.get() + 1));

            let sorok = proba.menut_nyit(6)?;
            let mappakezelo = proba.keresd(&sorok, "menuToolsFolderManager")?;
            assert!(
                proba.tetel(mappakezelo.panel, mappakezelo.sor)?.tiltott,
                "{magassag} px-en a Nézőben engedélyezett a Mappakezelő"
            );
            let elotte = proba.lenyomat();
            proba.sorra_kattint(&mappakezelo);

            assert_eq!(
                nyitasok.get(),
                0,
                "tiltott Mappakezelő-kattintás megnyitott"
            );
            assert_eq!(
                proba.lenyomat(),
                elotte,
                "a tiltott kattintás állapotot változtatott"
            );
            assert_eq!(
                proba.nyitott(),
                6,
                "a tiltott kattintás bezárta az Eszközök menüt"
            );
            Ok(())
        })
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())??;
    }
    Ok(())
}
