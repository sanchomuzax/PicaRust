//! A rács csoportjainak kép- és sorszámfeloldása.

use crate::kijeloles::CsoportTartomany;
use crate::racsmodell::Allapot;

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
