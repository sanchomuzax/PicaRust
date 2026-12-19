//! A színmezőből választott pontot az effekt piszkozatába továbbítja.

use std::cell::RefCell;
use std::rc::Rc;

use slint::ComponentHandle;

use crate::beallitas_tar::BeallitasIro;
use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, EffektAllapot};

pub(super) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    munkas: Option<SzerkesztoMunkas>,
    iro: Option<Rc<BeallitasIro>>,
) {
    let (gyenge, allapot, szerkeszto) = (app.as_weak(), Rc::clone(allapot), Rc::clone(szerkeszto));
    app.global::<EffektAllapot>()
        .on_param_spektrum(move |index, x, y| {
            let Some(app) = gyenge.upgrade() else { return };
            let szin = crate::effekt_szinpaletta::szin_at(x as u32, y as u32);
            super::effekt_param_esemeny(
                &app,
                &allapot,
                &szerkeszto,
                munkas.as_ref(),
                super::EffektParamEsemeny::Szin(index as usize, &szin),
                iro.as_deref(),
            );
        });
}
