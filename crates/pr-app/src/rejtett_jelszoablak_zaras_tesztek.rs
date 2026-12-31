//! A jelszóablak bezárásának (Mégse gomb, Esc) valódi bevitellel futó próbái.

use super::super::Proba;
use super::{proba, rejtett_menupont_kattintasa, Torles};
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::gyujtemeny_jelszo::{GyujtemenyAllapot, Jelszo, Lenyomat};
use slint::ComponentHandle;

fn jelszo_megse_gomb_helye(proba: &Proba) -> Result<(f32, f32, f32, f32), String> {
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
            // más, rejtett párbeszédnek is van ekkora gombja (#1206)
            if !elem.is_visible() {
                return None;
            }
            let geometria = elem.geometry();
            if geometria.size.width != 80.0 || geometria.size.height != 25.0 {
                return None;
            }
            let eredet = elem.map_to_window(geometria.origin);
            Some((
                eredet.x,
                eredet.y,
                geometria.size.width,
                geometria.size.height,
            ))
        })
        .next()
        .ok_or_else(|| "a jelszópárbeszéd Mégse gombjának kattintási területe hiányzik".to_owned())
}

#[test]
fn a_jelszoablak_megse_gombja_nem_kapcsolja_be_a_rejtetteket() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };
    rejtett_menupont_kattintasa(&mut proba)?;
    let (x, y, szelesseg, magassag) = jelszo_megse_gomb_helye(&proba)?;
    proba.kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
    proba.kezelo.utem(&proba.app);

    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());
    assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);
    Ok(())
}

#[test]
fn a_jelszoablak_esce_nem_kapcsolja_be_a_rejtetteket() -> Result<(), String> {
    let (mut proba, gyoker) = proba()?;
    let _tak = Torles(&gyoker);
    *proba.kezelo.rejtett_jelszo.borrow_mut() = GyujtemenyAllapot {
        lenyomat: Lenyomat::picasa(&Jelszo::uj("titok")),
        ..GyujtemenyAllapot::default()
    };
    rejtett_menupont_kattintasa(&mut proba)?;
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: slint::platform::Key::Escape.into(),
        });
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased {
            text: slint::platform::Key::Escape.into(),
        });
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);

    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    assert!(!proba
        .app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());
    assert_eq!(proba.kezelo.allapot.borrow().lathato_db(), 5);
    Ok(())
}
