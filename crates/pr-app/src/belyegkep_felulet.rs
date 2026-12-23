//! A késve érkező bélyegképek és a filmszalag összehangolása.

use std::collections::BTreeSet;

use pr_thumbs::belyegkep::Pixelek;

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
    erintett.extend(
        kezelo
            .allapot
            .borrow_mut()
            .szerkesztett_erkezett(id, &foto, szerkesztett),
    );
    let (sor, borito) = oldalsav_felulet::belyegkep_erkezett(
        &kezelo.allapot,
        &kezelo.oldalsav_kezelo,
        id,
        &foto,
        kep,
    );
    erintett.extend(sor);
    if filmszalagban {
        nezo_felulet::filmszalag_frissites(app, &kezelo.allapot);
    }
    borito
}
