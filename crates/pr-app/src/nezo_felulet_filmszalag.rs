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
    // A futó PicasaPy mérése (#718): a nézett kép elrejtése után a régi
    // helyen álló látható kép kerül a nézőbe. Ha ilyen nincs, mert az
    // utolsó kép tűnt el, a nézett kép marad, a sáv viszont üres.
    let helyettes = {
        let allapot = allapot.borrow();
        allapot.nezett.and_then(|id| {
            if allapot.foto_helye(id).is_some() {
                return None;
            }
            let hely = allapot.beszurasi_hely(id);
            allapot
                .foto_a_helyen(hely)
                .filter(|&uj| azonos_mappaban(&allapot, id, uj))
        })
    };
    if let Some(id) = helyettes {
        app.invoke_kep_megnyitva(id as i32);
        return;
    }
    let cellak = {
        let mut allapot = allapot.borrow_mut();
        let aktualis = allapot.nezett;
        let hely = aktualis.map(|id| allapot.beszurasi_hely(id));
        let lathato = aktualis.is_some_and(|id| allapot.foto_helye(id).is_some());
        let mappa = aktualis.and_then(|id| mappa_index(&allapot, id));
        let elozo = allapot.nezo_szomszed(-1);
        let kovetkezo = allapot.nezo_szomszed(1);
        (-3_i32..=3)
            .map(|eltolas| {
                let id = match (hely, mappa) {
                    // Helyettes nélkül, az utolsó kép elrejtése után a
                    // PicasaPy sávja üres, a nagy kép marad.
                    (Some(_), Some(_)) if !lathato => None,
                    (Some(hely), Some(mappa)) => {
                        if eltolas == -1 {
                            elozo
                        } else if eltolas == 1 {
                            kovetkezo
                        } else if eltolas == 0 {
                            aktualis
                        } else {
                            // Rejtett nézett képnél a középső cella a nézett
                            // kép, körülötte a látható szomszédok állnak.
                            let lepes = if lathato || eltolas < 0 {
                                eltolas
                            } else {
                                eltolas - 1
                            };
                            let cel_hely = if lepes < 0 {
                                hely.checked_sub((-lepes) as usize)
                            } else {
                                hely.checked_add(lepes as usize)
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
    // A meglévő sort írjuk át, nem cseréljük le: ha a bélyegkép a
    // lenyomás és a felengedés között érkezik meg, a cella érintő
    // területe megmarad, és a kattintás nem vész el. A változatlan
    // cella sora marad.
    let meglevo = app.get_nezo_filmszalag();
    let helyben = meglevo
        .as_any()
        .downcast_ref::<VecModel<NezoFilmszalagCella>>()
        .filter(|modell| modell.row_count() == cellak.len());
    match helyben {
        Some(modell) => {
            for (sor, cella) in cellak.into_iter().enumerate() {
                if modell.row_data(sor).as_ref() != Some(&cella) {
                    modell.set_row_data(sor, cella);
                }
            }
        }
        None => app.set_nezo_filmszalag(ModelRc::new(VecModel::from(cellak))),
    }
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
