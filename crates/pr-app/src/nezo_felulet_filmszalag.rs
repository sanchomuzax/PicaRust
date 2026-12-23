//! A képnéző hétcellás filmszalagjának modellje és azonosítóellenőrzése.

use std::cell::RefCell;

use slint::{Image, Model, ModelRc, VecModel};

use crate::racsmodell::Allapot;
use crate::{AppWindow, NezoFilmszalagCella};

/// A hét látható szomszédos bélyegképet kéri le a meglévő háttérmunkasorból.
pub(crate) fn filmszalag_frissites(app: &AppWindow, allapot: &RefCell<Allapot>) {
    if !app.get_nezo_nyitva() {
        return;
    }
    let cellak = {
        let mut allapot = allapot.borrow_mut();
        let aktualis = allapot.nezett;
        let hely = aktualis.and_then(|id| allapot.foto_helye(id));
        let mappa = aktualis.and_then(|id| mappa_index(&allapot, id));
        let elozo = allapot.nezo_szomszed(-1);
        let kovetkezo = allapot.nezo_szomszed(1);
        (-3_i32..=3)
            .map(|eltolas| {
                let id = match (hely, mappa) {
                    (Some(hely), Some(mappa)) => {
                        if eltolas == -1 {
                            elozo
                        } else if eltolas == 1 {
                            kovetkezo
                        } else {
                            let cel_hely = if eltolas < 0 {
                                hely.checked_sub((-eltolas) as usize)
                            } else {
                                hely.checked_add(eltolas as usize)
                            };
                            cel_hely
                                .and_then(|cel_hely| allapot.foto_a_helyen(cel_hely))
                                .filter(|&id| mappa_index(&allapot, id) == Some(mappa))
                        }
                    }
                    _ => None,
                };
                if let Some(id) = id {
                    let cella = allapot.cella(id);
                    NezoFilmszalagCella {
                        id: id as i32,
                        kep: cella.kep,
                        van: cella.van,
                        aktualis: Some(id) == aktualis,
                    }
                } else {
                    NezoFilmszalagCella {
                        id: -1,
                        kep: Image::default(),
                        van: false,
                        aktualis: false,
                    }
                }
            })
            .collect::<Vec<_>>()
    };
    app.set_nezo_filmszalag(ModelRc::new(VecModel::from(cellak)));
}

fn mappa_index(allapot: &Allapot, id: usize) -> Option<usize> {
    allapot.mappak.iter().position(|mappa| {
        id >= mappa.tartomany.elso && id.saturating_sub(mappa.tartomany.elso) < mappa.tartomany.db
    })
}

pub(super) fn azonos_mappaban(allapot: &Allapot, elso: usize, masodik: usize) -> bool {
    mappa_index(allapot, elso).is_some()
        && mappa_index(allapot, elso) == mappa_index(allapot, masodik)
}

pub(crate) fn filmszalag_tartalmazza(app: &AppWindow, id: usize) -> bool {
    let filmszalag = app.get_nezo_filmszalag();
    (0..filmszalag.row_count()).any(|sor| {
        filmszalag
            .row_data(sor)
            .is_some_and(|cella| usize::try_from(cella.id).ok() == Some(id))
    })
}
