//! A fájlból indított gyorsnéző állapota és háttérben mentett vezérlői (#932).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Sender};

use slint::ComponentHandle;

use crate::felulet::Kezelo;
use crate::racsmodell::{Allapot, RacsModell};
use crate::{AppWindow, GyorsNezoAllapot};

enum Mentendo {
    Csillag { kep: PathBuf, csillagos: bool },
    Forgatas { kep: PathBuf, negyedes: u8 },
}

pub(crate) struct Orzo {
    _ki: Sender<Mentendo>,
}

/// A parancssori célképet megnyitja, amikor a háttérből bekerül az induló mappába.
pub(crate) fn nyitas_keres(kezelo: &mut Kezelo, app: &AppWindow) {
    let Some(cel) = kezelo.gyorsnezo_kep.as_ref() else {
        return;
    };
    let id = {
        kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .position(|foto| foto.ut == *cel)
    };
    if let Some(id) = id {
        kezelo.gyorsnezo_kep = None;
        kezelo.nyiss_nezot(app, id);
    } else if kezelo.kesz_az_indulas() {
        kezelo.gyorsnezo_kep = None;
        app.global::<GyorsNezoAllapot>().set_aktiv(false);
        app.window().set_fullscreen(false);
    }
}

/// A képcserénél frissíti a gyorsnéző gombjait is, a PicasaPy mappahatáros lapozása szerint.
pub(crate) fn kep_megnyitva(app: &AppWindow, allapot: &RefCell<Allapot>) {
    let allapot = allapot.borrow();
    let Some(id) = allapot.nezo_horgony() else {
        return;
    };
    let Some(foto) = allapot.fotok.get(id) else {
        return;
    };
    let gyorskep = app.global::<GyorsNezoAllapot>();
    gyorskep.set_elozo_van(allapot.nezo_szomszed(-1).is_some());
    gyorskep.set_kovetkezo_van(allapot.nezo_szomszed(1).is_some());
    gyorskep.set_csillagos(allapot.csillag_e(&foto.ut));
    gyorskep.set_nagyitas(1.0);
}

/// Beköti a csillagot és a forgatást; a `.picasa.ini`-t egyetlen háttéríró kezeli.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    modell: &Rc<RacsModell>,
) -> Orzo {
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        for muvelet in be {
            if let Err(hiba) = mentes(&muvelet) {
                crate::naplo(&format!("gyorsnéző mentési hiba: {hiba}"));
            }
        }
    });

    let csillag_allapot = Rc::clone(allapot);
    let modell = Rc::clone(modell);
    let (csillag_ki, gyenge) = (ki.clone(), app.as_weak());
    app.global::<GyorsNezoAllapot>()
        .on_csillag_kattintas(move || {
            let Some((kep, csillagos)) = csillagot_valt(&csillag_allapot) else {
                return;
            };
            modell.ujraepit();
            if let Some(app) = gyenge.upgrade() {
                app.global::<GyorsNezoAllapot>().set_csillagos(csillagos);
            }
            let _ = csillag_ki.send(Mentendo::Csillag { kep, csillagos });
        });

    let forgatas_allapot = Rc::clone(allapot);
    let (forgatas_ki, gyenge) = (ki.clone(), app.as_weak());
    app.global::<GyorsNezoAllapot>().on_forgatas(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(kep) = nezo_ut(&forgatas_allapot) else {
            return;
        };
        let negyedes = ((app.get_nezo_forgatas() + irany).rem_euclid(4)) as u8;
        app.set_nezo_forgatas(negyedes.into());
        let _ = forgatas_ki.send(Mentendo::Forgatas { kep, negyedes });
    });
    Orzo { _ki: ki }
}

fn csillagot_valt(allapot: &RefCell<Allapot>) -> Option<(PathBuf, bool)> {
    let mut allapot = allapot.borrow_mut();
    let id = allapot.nezo_horgony()?;
    let kep = allapot.fotok.get(id)?.ut.clone();
    let csillagos = !allapot.csillag_e(&kep);
    allapot.csillag_kapcsol(&kep);
    Some((kep, csillagos))
}

fn nezo_ut(allapot: &RefCell<Allapot>) -> Option<PathBuf> {
    let allapot = allapot.borrow();
    let id = allapot.nezo_horgony()?;
    allapot.fotok.get(id).map(|foto| foto.ut.clone())
}

fn mentes(muvelet: &Mentendo) -> Result<(), String> {
    let (kep, kulcs, ertek) = match muvelet {
        Mentendo::Csillag { kep, csillagos } => {
            let ertek = csillagos.then(|| "yes".to_owned());
            (kep, "star", ertek)
        }
        Mentendo::Forgatas { kep, negyedes } => {
            (kep, "rotate", Some(format!("rotate({negyedes})")))
        }
    };
    let mappa = kep
        .parent()
        .ok_or_else(|| "a képnek nincs szülőmappája".to_string())?;
    let nev = kep
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .ok_or_else(|| "a képnek nincs fájlneve".to_string())?;
    pr_ini::iras::dokumentum_frissit(&mappa.join(".picasa.ini"), true, |dokumentum| {
        match ertek.as_deref() {
            Some(ertek) => dokumentum.ertek_beallitva(&nev, kulcs, ertek),
            None => dokumentum.kulcs_torolve(&nev, kulcs),
        }
    })
    .map(|_| ())
    .map_err(|hiba| hiba.to_string())
}
