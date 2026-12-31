//! A húzás célsora a mappapanelen (#548): a pont alatti mappasor kiválasztása.

use std::path::PathBuf;

use slint::{ComponentHandle, Model};

use crate::{AppWindow, MenuAllapot};

/// A mappasor magassága a hasábon (`oldalsav.slint`).
const SOR_MAGAS: f32 = 22.0;
/// A menüsor alatti eszköztár magassága (`app.slint`).
const ESZKOZTAR: f32 = 35.0;
/// A hasáb legkisebb szélessége, és ennyi marad a rácsnak (`app.slint`).
const HASAB_MIN: f32 = 240.0;

/// A mutató az üresalbum-súgón áll-e.
pub(crate) fn uj_album_a_pontban(app: &AppWindow, x: f32, y: f32) -> bool {
    if app.get_nezo_nyitva() {
        return false;
    }
    // nulla, ha a súgó nem látszik: csukott csoport, keresés vagy meglévő saját album
    let magassag = app.get_uj_album_magassag();
    let ablak = app.window().size().to_logical(app.window().scale_factor());
    let szelesseg = app
        .get_oldalsav_szelesseg()
        .max(HASAB_MIN)
        .min((ablak.width - HASAB_MIN).max(HASAB_MIN));
    let teteje = app.global::<MenuAllapot>().get_magassag() + ESZKOZTAR + SOR_MAGAS;
    x >= 16.0 && x < szelesseg - 8.0 && y >= teteje && y < teteje + magassag
}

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

/// A pont alatti saját album tokenje; a különleges album (Csillagozott) nem célpont.
pub(crate) fn album_a_pontban(app: &AppWindow, x: f32, y: f32) -> Option<String> {
    if app.get_nezo_nyitva() {
        return None;
    }
    let ablak = app.window().size().to_logical(app.window().scale_factor());
    // a sorok fölött az üres lista súgója, keresés közben a találati sor áll
    let kezdet = app.get_albumsorok_kezdete();
    let hasab = Hasab {
        szelesseg: app
            .get_oldalsav_szelesseg()
            .max(HASAB_MIN)
            .min((ablak.width - HASAB_MIN).max(HASAB_MIN)),
        // az eszköztár alatt az Albumok fejléce áll
        teteje: app.global::<MenuAllapot>().get_magassag() + ESZKOZTAR + SOR_MAGAS + kezdet,
        magassag: (app.get_albumlista_magassag() - kezdet).max(0.0),
        gorgetes: app.get_albumlista_gorgetes(),
    };
    // a hasábban látott lista: keresés közben a szűrt
    let albumok = app.get_hasab_albumok();
    let elem = albumok.row_data(sor_a_pontban(x, y, hasab, albumok.row_count())?)?;
    (!elem.kulonleges).then(|| elem.token.to_string())
}

/// A húzás célsora a pontban: csak valódi mappasor lehet.
pub(crate) fn cel_a_pontban(app: &AppWindow, x: f32, y: f32) -> Option<(usize, PathBuf)> {
    // a néző eltakarja a hasábot: a nem látható sor nem célpont
    if app.get_mappak_csukva() || app.get_nezo_nyitva() {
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
