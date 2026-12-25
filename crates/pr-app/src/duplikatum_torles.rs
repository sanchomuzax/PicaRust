//! A Másodpéldányok Lomtár nélküli meghajtón történő törlésének megerősítése (#722).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Sender};
use std::time::Instant;

use slint::ComponentHandle;

use super::hatter::kulon_fajlok;
use super::HatterUzenet;
use crate::felulet_generalt::DuplikatumAllapot;
use crate::lemezen_megkeres_felulet::torles_windows;
use crate::lomtar::kep_kukaba_kerdezzel;
use crate::{AppWindow, AthelyezesAllapot};

/// A háttérszál végleges törlésre váró kérdése és az előző válasz ideje.
#[derive(Default)]
pub(super) struct TorlesKerdes {
    valasz: Option<Sender<bool>>,
    /// A kérdés megnyílása: az előző ablakra szánt dupla kattintás ne törölhessen véglegesen.
    megnyilt: Option<Instant>,
    /// Az előző Mégse: az ugyanabból a dupla kattintásból jövő második Mégse nem számít.
    elozo_megse: Option<Instant>,
    /// A bezárt ablakban indult törlés még fut: a további képei a helyükön maradnak.
    elutasit: bool,
}

impl TorlesKerdes {
    pub(super) fn erkezett(&mut self, valasz: Sender<bool>) {
        if self.elutasit || self.valasz.is_some() {
            let _ = valasz.send(false);
        } else {
            self.valasz = Some(valasz);
        }
    }

    pub(super) fn muvelet_kesz(&mut self) {
        self.elutasit = false;
        self.elozo_megse = None;
    }
}

/// Egy kép a kukába kerül; ha ez nem lehetséges, a felület kérdezi meg a végleges törlést.
/// `None`: a felhasználó a Mégse gombot választotta, vagy a megtartandó fájl közben eltűnt; a kép a
/// helyén maradt.
pub(super) fn kukaba_kerdessel(
    megtartando: &Path,
    ut: &Path,
    teszt_kuka: Option<&Path>,
    kuldo: &Sender<HatterUzenet>,
    hibak: &mut Vec<String>,
) -> Option<Result<Option<PathBuf>, String>> {
    let mut eltunt = None;
    let eredmeny = kep_kukaba_kerdezzel(ut, teszt_kuka, |_| {
        vegleges_torles_jovahagyva(megtartando, ut, kuldo).unwrap_or_else(|hiba| {
            eltunt = Some(hiba);
            false
        })
    });
    hibak.extend(eltunt);
    match eredmeny {
        Ok(Some(kukazott)) => {
            hibak.extend(kukazott.utolagos_hiba);
            Some(Ok(None))
        }
        Ok(None) => None,
        Err(hiba) => Some(Err(hiba)),
    }
}

/// A felhasználó válasza a végleges törlésre. A kérdés bármeddig nyitva állhat, ezért a jóváhagyás
/// után újra kiderül, hogy a megtartandó példány még megvan-e; ha nincs, a kép nem törölhető.
pub(super) fn vegleges_torles_jovahagyva(
    megtartando: &Path,
    ut: &Path,
    kuldo: &Sender<HatterUzenet>,
) -> Result<bool, String> {
    let (valasz, valasz_be) = channel();
    let elkuldve = kuldo.send(HatterUzenet::VeglegesTorlesKerdes { valasz });
    if elkuldve.is_err() || !valasz_be.recv().unwrap_or(false) {
        return Ok(false);
    }
    kulon_fajlok(megtartando, ut).map(|()| true)
}

pub(super) fn bekot(app: &AppWindow, kerdes: &Rc<RefCell<TorlesKerdes>>) {
    let kerdes = Rc::clone(kerdes);
    let gyenge = app.as_weak();
    app.global::<DuplikatumAllapot>()
        .on_vegleges_torles_valasz(move |kod| {
            let Some(app) = gyenge.upgrade() else { return };
            let g = app.global::<DuplikatumAllapot>();
            let mut kerdes = kerdes.borrow_mut();
            let dupla = torles_windows::vegleges_torles_dupla_valasz(
                kod,
                kerdes.megnyilt,
                kerdes.elozo_megse,
            );
            if !g.get_vegleges_torles_kerdes() || dupla {
                return;
            }
            g.set_vegleges_torles_kerdes(false);
            app.global::<AthelyezesAllapot>().set_torles_azonnali(false);
            kerdes.elozo_megse = (kod == 0).then(Instant::now);
            if let Some(valasz) = kerdes.valasz.take() {
                let _ = valasz.send(kod == 1);
            }
        });
}

pub(super) fn kerdes_mutat(app: &AppWindow, kerdes: &Rc<RefCell<TorlesKerdes>>) {
    let g = app.global::<DuplikatumAllapot>();
    let f = app.global::<AthelyezesAllapot>();
    if !g.get_nyitva() {
        megszakit(app, kerdes, false);
        return;
    }
    if kerdes.borrow().valasz.is_none()
        || f.get_torles_azonnali()
        || torles_windows::azonnali_kerdes_takarva(app)
    {
        return;
    }
    torles_windows::azonnali_kerdes_mutat(&f);
    g.set_vegleges_torles_kerdes(true);
    kerdes.borrow_mut().megnyilt = Some(Instant::now());
}

/// Az ablak bezárása: a várakozó kérdés válasza Mégse, a futó törlés nem kérdez többet.
pub(super) fn megszakit(app: &AppWindow, kerdes: &Rc<RefCell<TorlesKerdes>>, muvelet_fut: bool) {
    let mut kerdes = kerdes.borrow_mut();
    if let Some(valasz) = kerdes.valasz.take() {
        let _ = valasz.send(false);
    }
    kerdes.elutasit = muvelet_fut;
    let g = app.global::<DuplikatumAllapot>();
    if g.get_vegleges_torles_kerdes() {
        g.set_vegleges_torles_kerdes(false);
        app.global::<AthelyezesAllapot>().set_torles_azonnali(false);
    }
}
