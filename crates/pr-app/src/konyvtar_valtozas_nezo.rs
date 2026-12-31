//! A nézőben átnevezett kép (#718): ugyanaz a fotó, ezért a félbehagyott vágás, döntés, retus és
//! a függő képaláírás megmarad; a kép nem töltődik újra, csak az útvonala változik.

use super::Kezelo;
use crate::munkasok::Mappa;
use crate::nezo_eszkuz::MegtartottNezo;
use crate::valtozas_alkalmaz::NezoEredmeny;
use crate::AppWindow;

impl Kezelo {
    pub(super) fn kivett_nezett_megorzese(
        &self,
        app: &AppWindow,
        nezet: &[Mappa],
    ) -> Option<MegtartottNezo> {
        let allapot = self.allapot.borrow();
        app.get_nezo_nyitva()
            .then_some(allapot.nezett)
            .flatten()
            .and_then(|id| allapot.fotok.get(id))
            .filter(|foto| {
                !nezet
                    .iter()
                    .flat_map(|mappa| &mappa.fotok)
                    .any(|marado| marado.ut == foto.ut)
            })
            .map(|_| MegtartottNezo::uj(app))
    }

    pub(super) fn kivett_nezett_visszaallitasa(
        &self,
        app: &AppWindow,
        kivett: Option<MegtartottNezo>,
    ) {
        let Some(kivett) = kivett else { return };
        let van_masik = {
            let allapot = self.allapot.borrow();
            allapot
                .nezett
                .is_some_and(|id| allapot.fotok.get(id).is_some())
        };
        if !van_masik {
            kivett.visszaallit(app, &self.szerkeszto);
        }
    }

    pub(crate) fn atnevezett_nezot_igazit(&self, app: &AppWindow, nezo: &NezoEredmeny) {
        let NezoEredmeny::Atnevezve { id, foto, regi_ut } = nezo else {
            return;
        };
        crate::nezo_dupla_ido::fajl_atnevezve(regi_ut, &foto.ut);
        let betoltve = self.szerkeszto.borrow().foto_ut() == Some(regi_ut.as_path());
        if !betoltve || super::super::nezo_felulet::foto_video_e(foto) {
            // nincs mit megőrizni (a kép még töltődik, vagy videó): a rendes megnyitó úton megy
            self.nezot_igazit(
                app,
                &NezoEredmeny::Ujratoltendo {
                    id: *id,
                    foto: foto.clone(),
                },
            );
            return;
        }
        app.set_nezo_cim(foto.ut.display().to_string().into());
        self.szerkeszto.borrow_mut().atnevezve(*id, &foto.ut);
        crate::nezo_megjelenitett::atnevez(*id, regi_ut, &foto.ut);
        super::super::nezo_felulet::szoveg_atnevezve(regi_ut, &foto.ut);
    }
}
