//! A bejárásból épült oldalsáv-sorok mappadátuma (#912). A mappafigyelő a módosult képtárból
//! fájlidők alapján épít sorokat; az indexből már megismert mappánál az index dátuma (ini-dátum
//! vagy a legrégebbi felvételi idő) marad, különben egy átdátumozás visszaállna a fájlidőre.

use std::collections::HashMap;
use std::path::Path;

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::OldalsavKezelo;
use crate::athelyezes::mappa::atirt_ut;
use crate::munkasok::Mappa;
use crate::AppWindow;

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

impl OldalsavKezelo {
    /// A rács mappasorrendjének sorai (#1066): ugyanazzal a dátummal, amivel a hasáb rendez.
    pub(crate) fn racs_sorok(&self, mappak: &[Mappa]) -> Vec<MappaRendezesiSor> {
        let sorok = crate::oldalsav::rendezesi_sorok_mappakbol(mappak);
        if self.volt_nezet_adat {
            index_datumokkal(sorok, &self.nezet_sorok)
        } else {
            sorok
        }
    }

    /// A friss index dátumait veszi át a már látott mappákra (#1112); a többi adat a
    /// bejárásé. Igaz, ha egy dátum változott.
    pub(crate) fn datumokat_atvesz(&mut self, app: &AppWindow, uj: &[MappaRendezesiSor]) -> bool {
        if !self.volt_nezet_adat {
            return false;
        }
        let sorok = index_datumokkal(self.nezet_sorok.clone(), uj);
        if sorok == self.nezet_sorok {
            return false;
        }
        self.nezet_sorok = sorok;
        self.frissit_adatok();
        self.szinkronizal(app);
        true
    }

    /// Az áthelyezett mappa (#937) sorai az új útra állnak, így a dátumuk, a besorolásuk és a
    /// kijelölésük is velük megy.
    pub(crate) fn mappat_atir(&mut self, regi: &Path, uj: &Path) {
        for sor in &mut self.nezet_sorok {
            if let Some(cel) = atirt_ut(Path::new(&sor.ut), regi, uj) {
                // az átnevezett mappa (#968) sora az új nevét mutatja
                if Path::new(&sor.ut) == regi {
                    if let Some(nev) = cel.file_name() {
                        sor.nev = nev.to_string_lossy().into_owned();
                    }
                }
                sor.ut = cel.to_string_lossy().into_owned();
            }
        }
        self.modell.mappat_atir(regi, uj);
        self.albumok.albumlista.mappat_atir(regi, uj);
        // az átnevezett figyelt mappa a listákon is az új útján áll (#1021)
        let atir = |lista: &[String]| -> Vec<String> {
            lista
                .iter()
                .map(|ut| match atirt_ut(Path::new(ut), regi, uj) {
                    Some(cel) => cel.to_string_lossy().into_owned(),
                    None => ut.clone(),
                })
                .collect()
        };
        self.utolso.figyelt_gyokerek = atir(&self.utolso.figyelt_gyokerek);
        self.modell
            .frissit_figyelt_gyokerek(self.utolso.figyelt_gyokerek.clone());
        self.befoglalo_gyokerek = atir(&self.befoglalo_gyokerek);
        self.kizart_gyokerek = atir(&self.kizart_gyokerek);
    }

    /// A már figyelt új név mellől a régi figyelt mappa kikerül a listákról (#1021), ahogy a
    /// Mappakezelőből kivett mappa.
    pub(crate) fn figyelt_kivetve(&mut self, app: &AppWindow, regi: &Path) {
        let szur = |lista: &[String]| -> Vec<String> {
            lista
                .iter()
                .filter(|ut| !Path::new(ut).starts_with(regi))
                .cloned()
                .collect()
        };
        let figyelt = szur(&self.utolso.figyelt_gyokerek);
        let befoglalo = szur(&self.befoglalo_gyokerek);
        let kizart = self.kizart_gyokerek.clone();
        self.mappakezelo_betoltes_atvetele(app, figyelt, kizart, befoglalo);
    }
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
