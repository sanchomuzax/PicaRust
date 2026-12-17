//! A képen húzott fókuszpont egyetlen, kétkoordinátás paramétereseménye.

use std::cell::RefCell;
use std::rc::Rc;

use slint::ComponentHandle;

use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, EffektAllapot};

pub(super) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    munkas: Option<SzerkesztoMunkas>,
) {
    let (gyenge, allapot, szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
    );
    app.global::<EffektAllapot>()
        .on_param_puck(move |x, y| {
            let Some(app) = gyenge.upgrade() else { return };
            super::effekt_param_esemeny(
                &app,
                &allapot,
                &szerkeszto,
                munkas.as_ref(),
                super::EffektParamEsemeny::Puck(f64::from(x), f64::from(y)),
                None,
            );
        });
}
