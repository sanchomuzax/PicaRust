//! A nagyítás a kétképes nézet fókuszváltásakor (#965), valódi kattintással.

use super::*;
use crate::felulet_generalt::NezoNagyitasAllapot;

#[test]
fn tdd965_ketkepes_nezetben_a_fokuszvaltas_megtartja_a_nagyitast() -> Result<(), String> {
    // a PicasaPy futtatva: a nagyítás marad, az eltolás az új kép határára vágódik; a mintakép
    // tényleges mérete kisebb a félnél, ezért itt nullára (A/B és A/A)
    for (gomb, nezet, utana) in [(AB, 1, 1), (AA, 2, 0)] {
        Keptar::uj(&format!("965-fokusz-{nezet}"))?.futtat(move |mut pad| {
            pad.kattint(gomb);
            pad.varj_allasra(nezet, false, 0)?;
            pad.proba.app.global::<NezoNagyitasAllapot>().set_ertek(0.5);
            pad.proba.varj("egy ütem", |_| true)?;
            if nezet == 1 {
                assert!(pad.jelveny_itt(489, 136), "nagyítva is a helyén a jelvény");
            }
            let nagyitas = pad.proba.app.global::<NezoNagyitasAllapot>();
            nagyitas.set_pan_x(-7.0);
            nagyitas.set_pan_y(5.0);
            assert_eq!(nagyitas.get_pan_x(), -7.0, "van mit vágni");
            pad.kattint(FOKUSZ_GOMB);
            pad.varj_allasra(nezet, true, utana)?;
            // a vágás a kép fájlméretének megérkezése utáni ütemben fut
            pad.proba.varj("az eltolás a kép határán", |proba| {
                proba.app.global::<NezoNagyitasAllapot>().get_pan_x() == 0.0
            })?;
            let nagyitas = pad.proba.app.global::<NezoNagyitasAllapot>();
            assert_eq!(nagyitas.get_ertek(), 0.5, "mód {nezet}: a nagyítás marad");
            assert_eq!((nagyitas.get_pan_x(), nagyitas.get_pan_y()), (0.0, 0.0));
            Ok(())
        })?;
    }
    Ok(())
}
