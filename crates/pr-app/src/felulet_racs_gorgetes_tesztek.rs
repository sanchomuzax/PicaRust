//! A rács görgetése: a `viewport-y` valódi képpont, mert a sorok magassága eltér (#400).

use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};

use super::{Proba, RACS_BAL, RACS_TETEJE};

#[test]
fn hosszu_mappaban_kepre_kattintas_nem_gorget_es_dupla_kattintas_megnyitja() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    let cel = 30;
    let mut utolso_hely = (0.0, 0.0);
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        let (sor, oszlop, sor_magassag, sorok) = {
            let allapot = proba.kezelo.allapot.borrow();
            let sor = crate::elrendezes::foto_sora(&allapot.sorok, cel)
                .ok_or_else(|| "a célképnek nincs rácssora".to_string())?;
            let Some(crate::elrendezes::SorTipus::Kepek { elso, .. }) = allapot.sorok.get(sor)
            else {
                return Err("a célkép sora nem képsor".to_string());
            };
            (
                sor,
                cel - elso,
                allapot.sor_magassag(),
                allapot.sorok.clone(),
            )
        };
        let gorgetes = crate::elrendezes::gorgetes_sorhoz(
            &sorok,
            sor,
            proba.app.get_racs_magassag(),
            sor_magassag,
        );
        proba.app.set_gorgetes(gorgetes);
        let gorgetes_kattintas_elott = proba.app.get_gorgetes();
        let meret = proba.app.get_cella_meret();
        let cella_szel =
            crate::elrendezes::cella_kiosztott_szelesseg(proba.app.get_racs_szelesseg(), meret);
        let x = RACS_BAL + oszlop as f32 * cella_szel + cella_szel / 2.0;
        let y = RACS_TETEJE
            + crate::elrendezes::sor_teteje(&sorok, sor, sor_magassag)
            + 9.0
            + meret / 2.0
            + gorgetes;
        utolso_hely = (x, y);

        proba.kattint(x, y, &[]);
        assert_eq!(proba.app.get_gorgetes(), gorgetes_kattintas_elott);
    }
    proba.dupla_kattintas(utolso_hely.0, utolso_hely.1);
    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.app.get_nezo_cim().as_str(), "album/30.jpg");
    Ok(())
}

#[test]
fn a_tulgorgetett_racs_a_lista_vegere_all_vissza() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    proba.kezelo.utem(&proba.app);
    slint::platform::update_timers_and_animations();
    let vege = proba.app.get_racs_magassag() - proba.kezelo.allapot.borrow().teljes_magassag();
    assert!(vege < 0.0, "a hosszú mappa nem görgethető");

    proba.app.set_gorgetes(-100_000.0);
    slint::platform::update_timers_and_animations();

    assert_eq!(proba.app.get_gorgetes(), vege);
    assert_eq!(
        proba.app.get_racs_tartalom(),
        proba.app.get_racs_magassag() - vege
    );
    Ok(())
}

#[test]
fn az_egerkerek_keppontra_pontosan_gorgeti_a_racsot() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    proba.kezelo.utem(&proba.app);
    let position = LogicalPosition::new(RACS_BAL + 100.0, RACS_TETEJE + 200.0);

    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: -120.0,
        });

    assert_eq!(proba.app.get_gorgetes(), -120.0);
    Ok(())
}
