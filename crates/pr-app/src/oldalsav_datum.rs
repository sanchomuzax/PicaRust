//! A bejárásból épült oldalsáv-sorok mappadátuma (#912). A mappafigyelő a módosult képtárból
//! fájlidők alapján épít sorokat; az indexből már megismert mappánál az index dátuma (ini-dátum
//! vagy a legrégebbi felvételi idő) marad, különben egy átdátumozás visszaállna a fájlidőre.

use std::collections::HashMap;

use pr_index::mappa_rendezes::MappaRendezesiSor;

/// Az `elozo` sorokban is szereplő mappák dátumát átviszi a bejárásból épült `sorok`-ra.
pub(super) fn index_datumokkal(
    sorok: Vec<MappaRendezesiSor>,
    elozo: &[MappaRendezesiSor],
) -> Vec<MappaRendezesiSor> {
    let datumok: HashMap<&str, Option<&String>> = elozo
        .iter()
        .map(|sor| (sor.ut.as_str(), sor.datum.as_ref()))
        .collect();
    sorok
        .into_iter()
        .map(|sor| match datumok.get(sor.ut.as_str()) {
            Some(datum) => MappaRendezesiSor {
                datum: datum.cloned(),
                ..sor
            },
            None => sor,
        })
        .collect()
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn sor(ut: &str, datum: &str) -> MappaRendezesiSor {
        MappaRendezesiSor {
            nev: ut.to_string(),
            ut: ut.to_string(),
            kep_db: 1,
            datum: Some(datum.to_string()),
            osszmeret: 0,
            utolso_valtozas: 0,
            kategoria: None,
        }
    }

    #[test]
    fn az_ismert_mappa_az_index_datumat_tartja_az_uj_a_bejarasit() {
        let uj = index_datumokkal(
            vec![sor("a", "2023-11-14"), sor("b", "2023-11-14")],
            &[sor("a", "2025-01-19")],
        );
        let datumok: Vec<_> = uj.iter().map(|s| s.datum.as_deref()).collect();
        assert_eq!(datumok, [Some("2025-01-19"), Some("2023-11-14")]);
    }
}
