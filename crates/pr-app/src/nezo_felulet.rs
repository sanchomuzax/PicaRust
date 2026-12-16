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
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::AppWindow;

impl Kezelo {
    pub(crate) fn nyiss_nezot(&self, app: &AppWindow, id: usize) -> bool {
        megnyitas_frissitessel(
            app,
            &self.allapot,
            id,
            &self.eredmeny_ki,
            &self.sav.prioritas(),
            &self.szerkeszto,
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
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
) -> bool {
    let megnyitotta = racs_felulet::kep_megnyitasa(app, allapot, id, ki);
    if megnyitotta {
        szerkeszto.borrow_mut().betoltes_kezdese(id);
        app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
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
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    szerkeszto_munkas: Option<SzerkesztoMunkas>,
) {
    let (gyenge, a, nyitas_ki, nyitas_prioritas, nyitas_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_kep_megnyitva(move |id| {
        let Some(app) = gyenge.upgrade() else { return };
        megnyitas_frissitessel(
            &app,
            &a,
            id as usize,
            &nyitas_ki,
            &nyitas_prioritas,
            &nyitas_szerkeszto,
        );
    });

    let (gyenge, a, lapozas_ki, lapozas_prioritas, lapozas_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_nezo_lapozas(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(id) = a.borrow().nezo_szomszed(irany) else {
            return;
        };
        megnyitas_frissitessel(
            &app,
            &a,
            id,
            &lapozas_ki,
            &lapozas_prioritas,
            &lapozas_szerkeszto,
        );
    });

    let (gyenge, a, esc_ki, esc_prioritas, esc_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        felulet_ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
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
        esc_szerkeszto.borrow_mut().uresre();
        app.set_szerkeszto_allapot(esc_szerkeszto.borrow().feluleti_allapot());
        // a közben törölt kép nem kijelölhető, ilyenkor a rács összesítése jár a sávra
        let kijelolt: Vec<usize> = nezet_id
            .filter(|&id| id < a.borrow().fotok.len())
            .into_iter()
            .collect();
        allapotsor::esemenykori_frissites(&app, &a.borrow(), &esc_prioritas, &kijelolt);
    });

    let (gyenge, a, szerkeszto, munkas) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas,
    );
    app.on_szerkeszto_esemeny(move |muvelet, ertek| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(munkas) = munkas.as_ref() else {
            return;
        };
        let Some(id) = a.borrow().nezett else { return };
        let Some(foto) = a.borrow().fotok.get(id).cloned() else {
            return;
        };

        let (lanc, verzio, eredeti, mentes) = {
            let mut szerkeszto = szerkeszto.borrow_mut();
            if szerkeszto.kep_id() != Some(id) {
                return;
            }
            let Some(eredeti) = szerkeszto.eredeti() else {
                return;
            };
            let mentes = match muvelet.as_str() {
                "enhance" | "autolight" | "autocolor" => {
                    szerkeszto.effekt_alkalmazasa(muvelet.as_str())
                }
                "fill-preview" => {
                    let lanc = szerkeszto.deritofeny_elonezet(f64::from(ertek));
                    let verzio = szerkeszto.verzio();
                    app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                    munkas.render(id, verzio, eredeti, lanc);
                    return;
                }
                "fill-commit" => szerkeszto.deritofeny_veglegesitese(f64::from(ertek)),
                "undo" => szerkeszto.visszavonas(),
                "redo" => szerkeszto.ujra(),
                _ => false,
            };
            if !mentes {
                app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                return;
            }
            (
                szerkeszto.lanc().to_owned(),
                szerkeszto.verzio(),
                eredeti,
                mentes,
            )
        };
        app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
        munkas.render(id, verzio, eredeti, lanc.clone());
        if mentes {
            munkas.mentes(id, &foto, lanc);
        }
    });
}
