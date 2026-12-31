//! A diavetítő képernyővédő módja (#996), a PicasaPy `SlideshowView.qml` `startScreensaver`
//! szerint: a kiválasztott hatás, képidő és felirat, körbefutó lejátszás, vezérlősáv nélkül.
//! Az indulás után 250 ms-mal bármely billentyű, egérmozgás, kattintás vagy görgetés zár.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use slint::ComponentHandle;

use super::DiavetitesKezelo;
use crate::diavetites::DiaElem;
use crate::felulet::kepernyovedo_felulet::forrasok::HATASOK;
use crate::DiavetitesAllapot;

impl DiavetitesKezelo {
    /// Elindítja a képernyővédő vetítést; üres listánál vagy futó vetítésnél hamis.
    pub(crate) fn indits_kepernyovedo(
        &mut self,
        utak: Vec<PathBuf>,
        hatas: &str,
        masodperc: u8,
        felirat: bool,
    ) -> bool {
        let Some(app) = self.app.upgrade() else {
            return false;
        };
        if self.modell.nyitva() || utak.is_empty() {
            return false;
        }
        let Ok(allapot) = self.allapot.try_borrow() else {
            return false;
        };
        let diak: Vec<DiaElem> = utak
            .into_iter()
            .map(|ut| DiaElem {
                grid_id: None,
                felirat: allapot.felirat_utja(&ut),
                ut,
                forgatas: 0,
            })
            .collect();
        drop(allapot);
        let hatas = HATASOK
            .iter()
            .find(|ismert| **ismert == hatas)
            .copied()
            .unwrap_or("dissolve");
        self.volt_teljes_kepernyo = app.window().is_fullscreen();
        app.window().set_fullscreen(true);
        if !self
            .modell
            .kepernyovedo_indit(diak, hatas, masodperc, felirat)
        {
            app.window().set_fullscreen(self.volt_teljes_kepernyo);
            return false;
        }
        self.generacio = self.generacio.wrapping_add(1);
        (self.atmenet, self.elozo_mozgas) = (None, None);
        app.global::<DiavetitesAllapot>().set_kepernyovedo(true);
        self.felulet_szinkronizal(&app, false);
        true
    }

    /// Az album tagjai az Előnézet forrásaihoz; a rejtett képeket az index szűri ki.
    pub(crate) fn album_tagjai(&self, token: &str) -> Vec<PathBuf> {
        self.oldalsav
            .as_ref()
            .and_then(|oldalsav| oldalsav.try_borrow().ok())
            .map(|oldalsav| oldalsav.albumok.albumlista.tagok(token, true))
            .unwrap_or_default()
    }
}

/// Képernyővédő módban a bemenet csak zárhat (élesítés után); igaz, ha elnyelte.
pub(super) fn bemenet(kezelo: &Rc<RefCell<DiavetitesKezelo>>) -> bool {
    let mut kezelo = kezelo.borrow_mut();
    if !kezelo.modell.kepernyovedo_fut() {
        return false;
    }
    if kezelo.modell.kepernyovedo_elesitve() {
        kezelo.kilepes();
    }
    true
}

pub(super) fn bekot(felulet: &DiavetitesAllapot<'_>, kezelo: &Rc<RefCell<DiavetitesKezelo>>) {
    let k = Rc::clone(kezelo);
    felulet.on_kepernyovedo_elesit(move || k.borrow_mut().modell.kepernyovedo_elesit());
    let k = Rc::clone(kezelo);
    felulet.on_kepernyovedo_bemenet(move || {
        bemenet(&k);
    });
}

pub(super) fn kilepes(felulet: &DiavetitesAllapot<'_>) {
    felulet.set_kepernyovedo(false);
    felulet.set_fatyol_opacitas(0.0);
}
