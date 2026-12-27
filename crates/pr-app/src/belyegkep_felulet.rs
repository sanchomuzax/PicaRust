//! A késve érkező bélyegképek és a filmszalag összehangolása.

use std::collections::BTreeSet;

use pr_thumbs::belyegkep::Pixelek;
use slint::ComponentHandle;

use super::{nezo_felulet, oldalsav_felulet, Kezelo};
use crate::munkasok::Foto;
use crate::AppWindow;

pub(super) fn feldolgoz(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    id: usize,
    foto: Foto,
    kep: Option<Pixelek>,
    szerkesztett: bool,
    erintett: &mut BTreeSet<usize>,
) -> bool {
    let aktualis_id =
        crate::nezo_eszkuz::aktualis_foto_id(&kezelo.allapot.borrow().fotok, id, &foto);
    let filmszalagban = app.get_nezo_nyitva()
        && aktualis_id
            .is_some_and(|aktualis_id| nezo_felulet::filmszalag_tartalmazza(app, aktualis_id));
    let jelvaltas = kezelo
        .allapot
        .borrow_mut()
        .szerkesztett_erkezett(id, &foto, szerkesztett);
    if jelvaltas.is_some() {
        // a szerkesztettség változott: a Mentés engedélyét újra kell vizsgálni (#872)
        let mentes = app.global::<crate::MentesAllapot>();
        mentes.set_tartalom(mentes.get_tartalom().wrapping_add(1));
    }
    erintett.extend(jelvaltas);
    let (sor, borito) = oldalsav_felulet::belyegkep_erkezett(
        &kezelo.allapot,
        &kezelo.oldalsav_kezelo,
        id,
        &foto,
        kep,
    );
    erintett.extend(sor);
    if let Some(aktualis_id) = aktualis_id {
        crate::keptalca::felulet::belyegkep_erkezett(aktualis_id, &foto.ut);
    }
    if filmszalagban {
        nezo_felulet::filmszalag_frissites(app, &kezelo.allapot);
    }
    borito
}
