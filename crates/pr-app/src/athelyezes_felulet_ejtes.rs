//! A mappasorra ejtés geometriája és a húzás visszahívásai (#548), a képtálcára ejtéssel (#967).

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Model};

use crate::{AppWindow, AthelyezesAllapot};

use super::super::racs_felulet::FeluletiEsemeny;

/// A mappasor magassága a hasábon (`oldalsav.slint`).
pub(super) const SOR_MAGAS: f32 = 22.0;
/// A hasáb legkisebb szélessége, és ennyi marad a rácsnak (`app.slint`).
const HASAB_MIN: f32 = 240.0;

/// A mappalista látható területe az ablak koordinátáiban.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hasab {
    pub(super) szelesseg: f32,
    pub(super) teteje: f32,
    pub(super) magassag: f32,
    /// A `ListView` `viewport-y` értéke: görgetve negatív.
    pub(super) gorgetes: f32,
}

/// A pont alatti mappasor sorszáma.
pub(super) fn sor_a_pontban(x: f32, y: f32, hasab: Hasab, sor_db: usize) -> Option<usize> {
    let belul =
        x >= 0.0 && x < hasab.szelesseg && y >= hasab.teteje && y < hasab.teteje + hasab.magassag;
    if !belul {
        return None;
    }
    let sor = ((y - hasab.teteje - hasab.gorgetes) / SOR_MAGAS).floor();
    // a `belul` és a nem pozitív görgetés miatt a hányados nem negatív
    let sor = sor.max(0.0) as usize;
    (sor < sor_db).then_some(sor)
}

/// A húzás célsora a pontban: csak valódi mappasor lehet.
pub(crate) fn cel_a_pontban(app: &AppWindow, x: f32, y: f32) -> Option<(usize, PathBuf)> {
    if app.get_mappak_csukva() {
        return None;
    }
    let ablak = app.window().size().to_logical(app.window().scale_factor());
    let hasab = Hasab {
        szelesseg: app
            .get_oldalsav_szelesseg()
            .max(HASAB_MIN)
            .min((ablak.width - HASAB_MIN).max(HASAB_MIN)),
        teteje: app.get_mappafejlec_y() + SOR_MAGAS,
        magassag: app.get_oldalsav_magassag(),
        gorgetes: app.get_oldalsav_gorgetes(),
    };
    let mappak = app.get_mappak();
    let sor = sor_a_pontban(x, y, hasab, mappak.row_count())?;
    let elem = mappak.row_data(sor)?;
    (elem.fajta == "folder").then(|| (sor, PathBuf::from(elem.ut.as_str())))
}

/// A húzás célsorának jelölése és a felengedés: a tálcára ejtett képek megtartódnak, a
/// mappasorra ejtettek áthelyezési kérést adnak.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let allapot = app.global::<AthelyezesAllapot>();
    let gyenge = app.as_weak();
    allapot.on_mozog(move |x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        let sor = cel_a_pontban(&app, x, y)
            .and_then(|(sor, _)| i32::try_from(sor).ok())
            .unwrap_or(-1);
        app.global::<AthelyezesAllapot>().set_cel_sor(sor);
    });
    let gyenge = app.as_weak();
    let ki = felulet_ki.clone();
    allapot.on_ejtes(move |id, x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<AthelyezesAllapot>().set_cel_sor(-1);
        let Ok(id) = usize::try_from(id) else { return };
        if crate::keptalca::felulet::talca_pontban(&app, x, y) {
            crate::keptalca::felulet::ejtes_talcara(&app, id);
        } else if let Some((_, cel)) = cel_a_pontban(&app, x, y) {
            let _ = ki.send(FeluletiEsemeny::AthelyezesKerelem(id, cel));
        }
    });
}
