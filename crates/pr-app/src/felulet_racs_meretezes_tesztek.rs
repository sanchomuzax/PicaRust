use super::Proba;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};

#[test]
fn csuszka_harom_ablakmagassagon_atmeretezi_a_racsot() -> Result<(), String> {
    let mut proba = Proba::uj(675)?;
    let ablak = proba.app.window();
    // a foglalat a PicasaPy szerint x 598, 127 px széles (#415)
    let csuszka_x = 598.0;
    let csuszka_szelesseg = 127.0;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        for (x, kicsi) in [
            (csuszka_x + 4.0, true),
            (csuszka_x + csuszka_szelesseg - 4.0, false),
        ] {
            let hely = LogicalPosition::new(x, magassag as f32 - 74.0);
            ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
            ablak.dispatch_event(WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            });
            ablak.dispatch_event(WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            });
            proba.kezelo.utem(&proba.app);
            if kicsi {
                assert!(proba.app.get_cella_meret() < 100.0);
                // a 722 px-es rácsban 8 oszlop csak a legkisebb méretnél fér el
                let vart = crate::elrendezes::oszlopok_merettel(
                    proba.app.get_racs_szelesseg(),
                    proba.app.get_cella_meret(),
                );
                assert!(vart >= 7);
                assert_eq!(proba.kezelo.allapot.borrow().oszlop, vart);
            } else {
                assert!(proba.app.get_cella_meret() > 230.0);
                assert_eq!(proba.kezelo.allapot.borrow().oszlop, 2);
            }
        }
    }
    Ok(())
}
