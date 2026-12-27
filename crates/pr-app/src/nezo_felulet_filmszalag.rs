//! A képnéző hétcellás filmszalagjának modellje és azonosítóellenőrzése.

use std::cell::RefCell;

use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};

use crate::racsmodell::Allapot;
use crate::{AppWindow, NezoFilmszalagCella};

/// A hét látható szomszédos bélyegképet kéri le a meglévő háttérmunkasorból.
pub(crate) fn filmszalag_frissites(app: &AppWindow, allapot: &RefCell<Allapot>) {
    if !app.get_nezo_nyitva() {
        return;
    }
    let cellak = {
        let mut allapot = allapot.borrow_mut();
        allapot.nezo_helyet_jegyez();
        // kétképes A/B nézetben a sáv a bal kép köré áll, a jobbét külön jelöli (#955)
        let par = super::ketkep_felulet::filmszalag_par(app, &allapot);
        // kiszűrt nézett képnél a sáv a sorszámára lépő képet mutatja középen (#718)
        let (hely, aktualis) = match par {
            Some((bal, _)) => (allapot.foto_helye(bal), Some(bal)),
            None => (allapot.nezo_helye(), allapot.nezo_horgony()),
        };
        if par.is_some() {
            // a lapozó nyilak a kijelölt oldal képéből számolnak, nem a bal köré álló sávból
            let ketkep = app.global::<crate::felulet_generalt::KetkepAllapot>();
            ketkep.set_elozo_van(allapot.nezo_szomszed(-1).is_some());
            ketkep.set_kovetkezo_van(allapot.nezo_szomszed(1).is_some());
        }
        let mappa = aktualis.and_then(|id| mappa_index(&allapot, id));
        let szomszed = |irany: i32| match par {
            Some(_) => None,
            None => allapot.nezo_szomszed(irany),
        };
        let (elozo, kovetkezo) = (szomszed(-1), szomszed(1));
        (-3_i32..=3)
            .map(|eltolas| {
                let id = match (hely, mappa) {
                    (Some(hely), Some(mappa)) => {
                        if eltolas == -1 && par.is_none() {
                            elozo
                        } else if eltolas == 1 && par.is_none() {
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
                    // a Debug alak a nem UTF-8 neveket is megkülönbözteti
                    let ut = allapot
                        .fotok
                        .get(id)
                        .map(|foto| format!("{:?}", foto.ut))
                        .unwrap_or_default();
                    let cella = allapot.cella(id);
                    NezoFilmszalagCella {
                        id: id as i32,
                        ut: ut.into(),
                        kep: cella.kep,
                        van: cella.van,
                        aktualis: Some(id) == aktualis,
                        masik: par.is_some_and(|(_, jobb)| id == jobb),
                    }
                } else {
                    NezoFilmszalagCella {
                        id: -1,
                        ut: Default::default(),
                        kep: Image::default(),
                        van: false,
                        aktualis: false,
                        masik: false,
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
    // a képaláírás a sáv közepén álló képé (#718); a félbehagyott szöveg megmarad
    app.global::<crate::KepalairasAllapot>().invoke_frissites(0);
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
