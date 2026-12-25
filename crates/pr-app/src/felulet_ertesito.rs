//! A mentés értesítőjére kattintás (PicasaPy `NotifierCell`, `selectFolder`): a program az
//! albumot és a keresés szűrését elhagyja, megnyitja a mentett kép mappáját, és a fejlécéhez
//! görget. Képet nem jelöl ki. A rácsban nem látható mappa is aktívvá válik: a kijelölés
//! elvész, a rács nem mozdul, és ha a mappa hamarosan megjelenik, odagörget.

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use super::Kezelo;
use crate::idorend_felulet::Mappaforras;
use crate::{AppWindow, HibasavAllapot};

/// Ennyi ideig várunk a most létrehozott mappára: a figyelő másodpercenként néz körül.
const MAPPARA_VARAKOZAS: Duration = Duration::from_secs(10);

impl Kezelo {
    /// Az értesítő a mappát csak kéri (`megnyitando-mappa`), a program itt nyitja meg.
    pub(super) fn ertesito_utem(&mut self, app: &AppWindow) {
        let ablak = app.global::<HibasavAllapot>();
        let ut = ablak.get_megnyitando_mappa();
        if !ut.is_empty() {
            ablak.set_megnyitando_mappa(Default::default());
            self.mentett_mappat_nyit(app, &ut);
        }
        self.vart_mappara_gorget(app);
    }

    fn vart_mappara_gorget(&mut self, app: &AppWindow) {
        let allapot = Rc::clone(&self.allapot);
        let ut = self
            .oldalsav_kezelo
            .borrow_mut()
            .vart_mentett_mappa(app, |ut| allapot.borrow().mappa_index_ut(ut).is_some());
        let mappa = ut.and_then(|ut| self.allapot.borrow().mappa_index_ut(&ut));
        if let Some(mappa) = mappa {
            self.valassz_mappat(app, mappa);
            self.kijeloles_kozzetetele(app);
        }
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
            self.regi_kijeloles_elengedese(app, mappa);
            self.valassz_mappat(app, mappa);
            if szurt_volt {
                // a teljes rács a mappa helyén álljon meg, ne a keresés előtti görgetésen
                self.kereses
                    .borrow_mut()
                    .teljes_racs_helye(app.get_gorgetes());
            }
        } else {
            // innentől a felhasználó görgetése elengedi a várt mappát
            app.set_racs_felhasznalo_gorgetett(false);
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav.mappat_nyit(app, ut);
            oldalsav.mentett_mappara_var(ut, Instant::now() + MAPPARA_VARAKOZAS);
            drop(oldalsav);
            self.kijeloles.mappa_valtas();
            self.kijeloles_frissites(app);
        }
        self.kijeloles_kozzetetele(app);
    }
}

#[cfg(test)]
#[path = "felulet_mentes_760_tesztek.rs"]
mod mentes_760_tesztek;
