use super::jelek;
use super::CsoportosParancs;
use crate::racsmodell::Allapot;
use crate::{AppWindow, HelyiMenuAllapot};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// A menü műveletéhez tartozó képek; helyi menüben a jobb kattintott kép kerül előtérbe.
pub(super) fn celkepek(
    app: &AppWindow,
    allapot_rc: &Rc<RefCell<Allapot>>,
    azonosito: &str,
) -> Vec<PathBuf> {
    let Ok(allapot) = allapot_rc.try_borrow() else {
        return Vec::new();
    };
    if azonosito == "contextMenuHide" && !app.get_nezo_nyitva() {
        let kijelolt = allapot.kijelolt_utak();
        let cel = usize::try_from(app.global::<HelyiMenuAllapot>().get_kattintott())
            .ok()
            .and_then(|id| allapot.fotok.get(id).map(|foto| foto.ut.clone()));
        return match cel {
            Some(cel) if kijelolt.contains(&cel) => kijelolt,
            Some(cel) => vec![cel],
            None => kijelolt,
        };
    }
    drop(allapot);
    jelek::celkepek(app, allapot_rc, azonosito)
}

/// A helyi menü rejtésműveletét a kattintott kép memóriabeli állapotából választja ki.
pub(super) fn valaszt(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    parancs: CsoportosParancs,
) -> CsoportosParancs {
    if parancs != CsoportosParancs::RejtesValtas {
        return parancs;
    }
    let rejtett = allapot
        .try_borrow()
        .ok()
        .and_then(|allapot| {
            let ut = if app.get_nezo_nyitva() {
                allapot.nezo_celkep_ut()
            } else {
                usize::try_from(app.global::<HelyiMenuAllapot>().get_kattintott())
                    .ok()
                    .and_then(|id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
            }?;
            Some(allapot.sajat_rejtett_e(&ut))
        })
        .unwrap_or(false);
    CsoportosParancs::Rejtes(!rejtett)
}
