//! A Másodpéldányok Lomtár nélküli meghajtón történő törlésének megerősítése (#722).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use slint::ComponentHandle;

use crate::felulet_generalt::DuplikatumAllapot;
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap, TarsitasAllapot};

pub(super) fn bekot(app: &AppWindow, vegleges_torles_valasz: &Rc<RefCell<Option<Sender<bool>>>>) {
    let valasz = Rc::clone(vegleges_torles_valasz);
    let gyenge = app.as_weak();
    app.global::<DuplikatumAllapot>()
        .on_vegleges_torles_valasz(move |kod| {
            let Some(app) = gyenge.upgrade() else { return };
            let g = app.global::<DuplikatumAllapot>();
            if !g.get_vegleges_torles_kerdes() {
                return;
            }
            g.set_vegleges_torles_kerdes(false);
            app.global::<AthelyezesAllapot>().set_torles_azonnali(false);
            if let Some(valasz) = valasz.borrow_mut().take() {
                let _ = valasz.send(kod == 1);
            }
        });
}

pub(super) fn kerdes_mutat(app: &AppWindow, valasz: &Rc<RefCell<Option<Sender<bool>>>>) {
    if valasz.borrow().is_none() {
        return;
    }
    let g = app.global::<DuplikatumAllapot>();
    if !g.get_nyitva() {
        megszakit(app, valasz);
        return;
    }
    let f = app.global::<AthelyezesAllapot>();
    if f.get_torles_azonnali()
        || f.get_lap() != AthelyezesLap::Nincs
        || f.get_export_nyitva()
        || !app.global::<TarsitasAllapot>().get_hiba().is_empty()
    {
        return;
    }
    crate::lemezen_megkeres_felulet::torles_windows::azonnali_kerdes_mutat(
        &app.global::<AthelyezesAllapot>(),
    );
    g.set_vegleges_torles_kerdes(true);
}

pub(super) fn megszakit(app: &AppWindow, valasz: &Rc<RefCell<Option<Sender<bool>>>>) {
    if let Some(valasz) = valasz.borrow_mut().take() {
        let _ = valasz.send(false);
    }
    app.global::<DuplikatumAllapot>()
        .set_vegleges_torles_kerdes(false);
    app.global::<AthelyezesAllapot>().set_torles_azonnali(false);
}
