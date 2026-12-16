//! A néző (nagy nézet) eseménykezelőinek bekötése: megnyitás, lapozás és bezárás (#391).
//! A megnyitás és a lapozás után az állapotsor azonnal a néző sorát írja.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Image};

use super::allapotsor::{self, StatusPrioritas};
use super::racs_felulet::{self, FeluletiEsemeny};
use super::Kezelo;
use crate::munkasok::Eredmeny;
use crate::racsmodell::Allapot;
use crate::AppWindow;

impl Kezelo {
    pub(crate) fn nyiss_nezot(&self, app: &AppWindow, id: usize) -> bool {
        megnyitas_frissitessel(
            app,
            &self.allapot,
            id,
            &self.eredmeny_ki,
            &self.sav.prioritas(),
        )
    }
}

/// Megnyitja a képet a nézőben, és ha sikerült, az állapotsort is azonnal frissíti.
fn megnyitas_frissitessel(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    id: usize,
    ki: &Sender<Eredmeny>,
    prioritas: &StatusPrioritas,
) -> bool {
    let megnyitotta = racs_felulet::kep_megnyitasa(app, allapot, id, ki);
    if megnyitotta {
        allapotsor::esemenykori_frissites(app, &allapot.borrow(), prioritas, &[]);
    }
    megnyitotta
}

/// A kép megnyitása (kattintás), a lapozás (nyilak) és a bezárás (Esc) visszahívásai.
pub(super) fn bekot_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<Eredmeny>,
    felulet_ki: &Sender<FeluletiEsemeny>,
    prioritas: &StatusPrioritas,
) {
    let (gyenge, a, nyitas_ki, nyitas_prioritas) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
    );
    app.on_kep_megnyitva(move |id| {
        let Some(app) = gyenge.upgrade() else { return };
        megnyitas_frissitessel(&app, &a, id as usize, &nyitas_ki, &nyitas_prioritas);
    });

    let (gyenge, a, lapozas_ki, lapozas_prioritas) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
    );
    app.on_nezo_lapozas(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        let album_nezet = !app.get_aktiv_album().is_empty();
        let Some(id) = a.borrow().nezo_szomszed(irany, album_nezet) else {
            return;
        };
        megnyitas_frissitessel(&app, &a, id, &lapozas_ki, &lapozas_prioritas);
    });

    let (gyenge, a, esc_ki, esc_prioritas) = (
        app.as_weak(),
        Rc::clone(allapot),
        felulet_ki.clone(),
        Rc::clone(prioritas),
    );
    app.on_vissza(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let nezo_nyitva = app.get_nezo_nyitva();
        let nezet_id = a.borrow().nezett;
        // nyitott néző nélkül ez az Esc a könyvtárban: a kijelölést törli
        if nezo_nyitva {
            if let Some(id) = nezet_id {
                let _ = esc_ki.send(FeluletiEsemeny::KepKattintas(id, false, false));
            }
        } else {
            let _ = esc_ki.send(FeluletiEsemeny::KijelolesTorlese);
        }
        a.borrow_mut().nezett = None;
        app.set_nezo_nyitva(false);
        app.set_nezo_kep(Image::default());
        // a közben törölt kép nem kijelölhető, ilyenkor a rács összesítése jár a sávra
        let kijelolt: Vec<usize> = nezet_id
            .filter(|&id| id < a.borrow().fotok.len())
            .into_iter()
            .collect();
        allapotsor::esemenykori_frissites(&app, &a.borrow(), &esc_prioritas, &kijelolt);
    });
}
