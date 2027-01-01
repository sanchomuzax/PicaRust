//! A húzás visszahívásai (#548), a képtálcára ejtéssel (#967).

use std::sync::mpsc::Sender;

use slint::ComponentHandle;

use crate::{AppWindow, AthelyezesAllapot};

use super::super::racs_felulet::FeluletiEsemeny;
use super::cel_sor::{album_a_pontban, cel_a_pontban};

/// A húzás célsorának jelölése és a felengedés: a tálcára ejtett képek megtartódnak, az
/// albumsorra ejtettek az albumba kerülnek, a mappasorra ejtettek áthelyezési kérést adnak.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let allapot = app.global::<AthelyezesAllapot>();
    let gyenge = app.as_weak();
    allapot.on_mozog(move |x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        let sor = cel_a_pontban(&app, x, y)
            .and_then(|(sor, _)| i32::try_from(sor).ok())
            .unwrap_or(-1);
        let allapot = app.global::<AthelyezesAllapot>();
        allapot.set_cel_sor(sor);
        // a meglévő album sora a PicasaPy-ban sem kap célszínt, csak az üres lista súgója
        allapot.set_uj_album_cel(crate::felulet::athelyezes_felulet::uj_album_a_pontban(
            &app, x, y,
        ));
    });
    let gyenge = app.as_weak();
    allapot.on_huzas_megszakitasa(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let allapot = app.global::<AthelyezesAllapot>();
        allapot.set_huzas(false);
        allapot.set_cel_sor(-1);
        allapot.set_uj_album_cel(false);
        allapot.set_huzas_megszakitva(true);
    });
    let gyenge = app.as_weak();
    let ki = felulet_ki.clone();
    allapot.on_ejtes(move |id, x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<AthelyezesAllapot>().set_cel_sor(-1);
        app.global::<AthelyezesAllapot>().set_uj_album_cel(false);
        let Ok(id) = usize::try_from(id) else { return };
        if crate::keptalca::felulet::talca_pontban(&app, x, y) {
            crate::keptalca::felulet::ejtes_talcara(&app, id);
        } else if let Some(token) = album_a_pontban(&app, x, y) {
            crate::keptalca::felulet::ejtes_albumra(id, token);
        } else if crate::felulet::athelyezes_felulet::uj_album_a_pontban(&app, x, y) {
            let utak = crate::keptalca::felulet::racsbol_huzas_utak(id);
            if !utak.is_empty() {
                let _ = ki.send(FeluletiEsemeny::Talca(
                    crate::keptalca::felulet::TalcaEsemeny::UjAlbumKepekkel(utak),
                ));
            }
        } else if let Some((_, cel)) = cel_a_pontban(&app, x, y) {
            let _ = ki.send(FeluletiEsemeny::AthelyezesKerelem(id, cel));
        } else {
            // a rács célját a kezelő számolja geometriából, jelölés nélkül (#970)
            let _ = ki.send(FeluletiEsemeny::KeziSorrendKerelem(id, x, y));
        }
    });
}
