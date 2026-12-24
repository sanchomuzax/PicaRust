//! A mentés értesítőjére kattintás (PicasaPy `NotifierCell`, `selectFolder`): a program az
//! albumot és a keresés szűrését elhagyja, megnyitja a mentett kép mappáját, és a fejlécéhez
//! görget. Képet nem jelöl ki.

use slint::ComponentHandle;

use super::Kezelo;
use crate::idorend_felulet::Mappaforras;
use crate::{AppWindow, HibasavAllapot};

impl Kezelo {
    /// Az értesítő a mappát csak kéri (`megnyitando-mappa`), a program itt nyitja meg.
    pub(super) fn ertesito_utem(&mut self, app: &AppWindow) {
        let ablak = app.global::<HibasavAllapot>();
        let ut = ablak.get_megnyitando_mappa();
        if ut.is_empty() {
            return;
        }
        ablak.set_megnyitando_mappa(Default::default());
        self.mentett_mappat_nyit(app, &ut);
    }

    fn mentett_mappat_nyit(&mut self, app: &AppWindow, ut: &str) {
        let szurt_volt = self.kereses.borrow_mut().kilepes(app);
        {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            // az album rácsában a mappa csak a könyvtárba visszaváltva található meg
            oldalsav.albumok.vissza_konyvtarba(
                app,
                &mut self.allapot.borrow_mut(),
                &mut self.kijeloles,
                &self.modell,
            );
            oldalsav.mappa_megnyitva(app, ut);
        }
        let mappa = self.allapot.borrow().mappa_index_ut(ut);
        if let Some(mappa) = mappa {
            self.valassz_mappat(app, mappa);
            if szurt_volt {
                // a teljes rács a mappa helyén álljon meg, ne a keresés előtti görgetésen
                self.kereses
                    .borrow_mut()
                    .teljes_racs_helye(app.get_gorgetes());
            }
        }
        self.kijeloles_kozzetetele(app);
    }
}

#[cfg(test)]
#[path = "felulet_mentes_760_tesztek.rs"]
mod mentes_760_tesztek;
