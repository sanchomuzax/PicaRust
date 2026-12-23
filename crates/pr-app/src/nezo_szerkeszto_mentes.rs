//! A képnéző szerkesztési láncának renderelése és mentése.

use std::cell::RefCell;

use slint::ComponentHandle;

use super::param_elonezet;
use crate::munkasok::Foto;
use crate::racsmodell::Allapot;
use crate::szerkeszto::{Elonezet, Szerkeszto};
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, HibasavAllapot};

/// Az előnézet üzeneteinek előtagja a hibasávon.
const ELONEZET_ELOTAG: &str = "Szerkesztési előnézet: ";

/// Az előnézet üzenete a hibasávon: a képre nem került lépés vagy a leállt számolás. Üzenet
/// nélkül, vagyis sikeres új kép után a korábbi előnézeti üzenet lekerül a sávról; más hiba
/// (mentés, olvasás) szövege a helyén marad (#658).
pub(super) fn elonezet_uzenet(app: &AppWindow, uzenet: Option<String>) {
    let hibasav = app.global::<HibasavAllapot>();
    match uzenet {
        Some(szoveg) => hibasav.set_szoveg(format!("{ELONEZET_ELOTAG}{szoveg}").into()),
        None if hibasav.get_szoveg().starts_with(ELONEZET_ELOTAG) => {
            hibasav.set_szoveg("".into());
        }
        None => {}
    }
}

/// A húzás közbeni előnézetet rendereli a lánc mentése nélkül.
pub(super) fn elonezet_kuldese(
    app: &AppWindow,
    szerkeszto: &Szerkeszto,
    munkas: &SzerkesztoMunkas,
    id: usize,
    eredeti: Elonezet,
    lanc: String,
) {
    let verzio = szerkeszto.verzio();
    let crop = szerkeszto.crop().map(str::to_owned);
    app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
    if szerkeszto.effekt_piszkozat_aktiv() {
        munkas.render_kepernyomerettel(id, verzio, eredeti, lanc, crop, param_elonezet::meret(app));
    } else {
        munkas.render(id, verzio, eredeti, lanc, crop);
    }
}

/// A megváltozott láncot megjeleníti, majd .picasa.ini-be menti.
pub(super) fn mentes_kuldese(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: &SzerkesztoMunkas,
    id: usize,
    foto: &Foto,
    eredeti: Elonezet,
) {
    let (lanc, verzio, crop) = {
        let szerkeszto = szerkeszto.borrow();
        (
            szerkeszto.lanc().to_owned(),
            szerkeszto.verzio(),
            szerkeszto.crop().map(str::to_owned),
        )
    };
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    munkas.render(id, verzio, eredeti, lanc.clone(), crop.clone());
    let mentes_sorszam =
        allapot
            .borrow_mut()
            .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), crop.clone());
    munkas.mentes(id, foto, mentes_sorszam, lanc, crop);
}
