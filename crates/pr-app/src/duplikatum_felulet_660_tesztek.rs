//! A #660 mappa-hatókör próbái: gyökér- és évsornál az utoljára megnyitott mappa marad aktív.

use std::path::Path;

use slint::{Model, ModelRc, VecModel};

use super::*;

#[test]
fn a_mappa_hatokor_gyoker_es_ev_sorrol_is_a_legutobbi_mappat_keresi() -> Result<(), String> {
    for (magassag, sorfajta) in [(675, "root"), (680, "year"), (685, "root")] {
        let alap = TesztKonyvtar::uj(&format!("legutobbi-{magassag}"))?;
        let (mut proba, lib, _gyorstar) = betolt(magassag, &alap, None, |lib| {
            let mappa = lib.join("B");
            masol_minta("a1.jpg", &mappa.join("b1.jpg"))?;
            masol_minta("a1.jpg", &mappa.join("b2.jpg"))
        })?;
        let b = lib.join("B");
        let b_index = proba
            .kezelo
            .allapot
            .borrow()
            .mappa_index_ut(&b.to_string_lossy())
            .ok_or("hiányzik a B mappa")?;
        proba.kezelo.valassz_mappat(&proba.app, b_index);
        proba.kezelo.utem(&proba.app);

        proba
            .app
            .set_mappak(ModelRc::new(VecModel::from(vec![crate::MappaElem {
                fajta: sorfajta.into(),
                nev: "Próba sor".into(),
                ..crate::MappaElem::default()
            }])));
        proba.app.set_aktiv_mappa(0);
        valodi_eszközok_duplikatum_menu(&mut proba)?;
        varj_feltetelre(&mut proba, |p| {
            let g = p.app.global::<DuplikatumAllapot>();
            !g.get_keres_folyamatban()
                && (g.get_csoportok().row_count() > 0 || !g.get_hiba_szoveg().is_empty())
        })?;

        let g = proba.app.global::<DuplikatumAllapot>();
        assert_eq!(
            g.get_csoportok().row_count(),
            1,
            "a {sorfajta} sor az aktív mappa útvonalát felülírta: {}",
            g.get_hiba_szoveg()
        );
        let csoport = g.get_csoportok().row_data(0).ok_or("hiányzó csoport")?;
        assert!(
            csoport
                .kepek
                .iter()
                .all(|kep| Path::new(kep.ut.as_str()).starts_with(&b)),
            "nem a legutóbbi B mappát vizsgálta {sorfajta} sornál"
        );
        kattints_a_bezarasra(&mut proba);
        assert!(!g.get_nyitva(), "a próba párbeszéd nem zárult be");
    }
    Ok(())
}
