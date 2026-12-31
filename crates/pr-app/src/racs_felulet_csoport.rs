//! A rács csoportjainak kép- és sorszámfeloldása, és az ugrás közöttük.

use std::cell::RefCell;

use crate::elrendezes;
use crate::kijeloles::CsoportTartomany;
use crate::racsmodell::Allapot;
use crate::AppWindow;

/// A görgetősáv album-ugró gombja: a rácsot a szomszédos mappa fejlécéhez viszi.
pub(super) fn album_ugras(app: &AppWindow, allapot: &RefCell<Allapot>, lefele: bool) {
    let (gorgetes, magassag) = (app.get_gorgetes(), app.get_racs_magassag());
    let cel = {
        let a = allapot.borrow();
        let (kepsor, fejlec) = (a.sor_magassag(), a.fejlec_magassag());
        elrendezes::album_ugras_sora_fejleccel(&a.sorok, gorgetes, kepsor, fejlec, lefele).map(
            |sor| elrendezes::gorgetes_sorhoz_fejleccel(&a.sorok, sor, magassag, kepsor, fejlec),
        )
    };
    if let Some(y) = cel {
        app.set_gorgetes(y);
    }
}

/// A mappasor kiválasztása a hozzá tartozó rácssorhoz görget.
pub(crate) fn mappa_valasztasa(app: &AppWindow, allapot: &RefCell<Allapot>, mappa: usize) {
    let magassag = app.get_racs_magassag();
    let cel = {
        let a = allapot.borrow();
        elrendezes::mappa_sora(&a.sorok, mappa).map(|sor| {
            elrendezes::gorgetes_sorhoz_fejleccel(
                &a.sorok,
                sor,
                magassag,
                a.sor_magassag(),
                a.fejlec_magassag(),
            )
        })
    };
    if let Some(y) = cel {
        app.set_gorgetes(y);
    }
}

/// A rács azon mappaszakasza, amelyben az adott sorszámú kép áll.
pub(super) fn mappa_a_kepnel(allapot: &Allapot, id: usize) -> Option<usize> {
    allapot
        .mappak
        .iter()
        .position(|adat| id >= adat.tartomany.elso && id < adat.tartomany.elso + adat.tartomany.db)
}

pub(super) fn csoport_sorbol(allapot: &Allapot, sor: usize) -> Option<CsoportTartomany> {
    allapot.mappak.iter().find_map(|adat| {
        (sor >= adat.tartomany.elso && sor < adat.tartomany.elso + adat.tartomany.db)
            .then(|| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
    })
}

pub(super) fn csoport_tartomany(elso: usize, db: usize) -> CsoportTartomany {
    if db == 0 {
        return CsoportTartomany::ures();
    }
    CsoportTartomany::uj(elso, elso + db - 1).unwrap_or_else(CsoportTartomany::ures)
}
