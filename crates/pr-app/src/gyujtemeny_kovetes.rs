//! A gyűjtemény-besorolások követése futás közben (#904): az átnevezett, az új és a más
//! programmal módosított mappa is a mostani gyűjteménye alatt áll. A figyelő és a saját írásunk
//! külön szálon fut, ezért az írás előtti olvasás nem hozhatja vissza a régi besorolást.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::iro::Besorolva;
use super::OldalsavKezelo;
use crate::albumlista::AlbumLista;
use crate::gyujtemeny_lista::rejtett_besorolas;
use crate::AppWindow;

/// A figyelő egy olvasása. A be nem olvasható mappának nincs bejegyzése.
pub(crate) struct MappaKategoriak {
    /// Az olvasás kezdete.
    pub(crate) olvasva: Instant,
    pub(crate) ertekek: HashMap<PathBuf, Option<String>>,
}

#[derive(Default)]
pub(super) struct Kovetes {
    /// A háttérszálon még futó írások száma.
    fuggoben: usize,
    /// A mi legutóbbi írásunk ideje, mappánként.
    irva: HashMap<PathBuf, Instant>,
    /// A most íródó elrejtések: az írásuk hibája mellett is rejtve maradnak (#1105).
    rejtes_alatt: HashSet<PathBuf>,
    /// Az írás alatt érkezett olvasás: az írás feldolgozása után érvényes.
    varakozo: Option<MappaKategoriak>,
}

impl Kovetes {
    pub(super) fn iras_indul(&mut self, mappak: &[String], kategoria: Option<&str>) {
        self.fuggoben += 1;
        if kategoria.is_some_and(rejtett_besorolas) {
            self.rejtes_alatt.extend(mappak.iter().map(PathBuf::from));
        }
    }

    /// Egy írás feldolgozása; az utolsó után visszaadja a közben érkezett olvasást.
    pub(super) fn iras_kesz(&mut self, eredmeny: &Besorolva) -> Option<MappaKategoriak> {
        self.fuggoben = self.fuggoben.saturating_sub(1);
        // az írási hibás rejtés is a mi besorolásunk: korábbi olvasás nem írhatja felül (#942)
        let rejtes = (eredmeny.kategoria.as_deref()).is_some_and(rejtett_besorolas);
        // más besorolás vége a közben kért elrejtés jelét nem veheti le
        let kesz = eredmeny.sikeres.iter().chain(&eredmeny.rejtve_maradt);
        for ut in kesz.chain(&eredmeny.sikertelen).filter(|_| rejtes) {
            self.rejtes_alatt.remove(Path::new(ut));
        }
        let sikertelen_rejtes = eredmeny.sikertelen.iter().filter(|_| rejtes);
        for ut in eredmeny
            .sikeres
            .iter()
            .chain(&eredmeny.rejtve_maradt)
            .chain(sikertelen_rejtes)
        {
            self.irva.insert(PathBuf::from(ut), eredmeny.kesz);
        }
        match self.fuggoben {
            0 => self.varakozo.take(),
            _ => None,
        }
    }

    /// A kívülről érkező sorok, az általunk írt mappák besorolását megtartva: a sorok az írás
    /// előtt is beolvashatók voltak. A más programbeli változást a figyelő hozza.
    fn sajat_megtartasa(
        &self,
        regi: &[MappaRendezesiSor],
        uj: Vec<MappaRendezesiSor>,
    ) -> Vec<MappaRendezesiSor> {
        let ismert: HashMap<&str, &Option<String>> = regi
            .iter()
            .filter(|sor| self.irva.contains_key(Path::new(&sor.ut)))
            .map(|sor| (sor.ut.as_str(), &sor.kategoria))
            .collect();
        uj.into_iter()
            .map(|sor| match ismert.get(sor.ut.as_str()) {
                Some(&kategoria) => MappaRendezesiSor {
                    kategoria: kategoria.clone(),
                    ..sor
                },
                None => sor,
            })
            .collect()
    }

    /// A rejtett mappák köre a saját írásaink szerint kiigazítva: az albumlista olvasása az
    /// elrejtés vagy a megjelenítés előtt is kezdődhetett (#1105).
    fn rejtettek(
        &self,
        sorok: &[MappaRendezesiSor],
        mut mappak: HashSet<PathBuf>,
    ) -> HashSet<PathBuf> {
        for sor in sorok {
            let ut = Path::new(&sor.ut);
            if !self.irva.contains_key(ut) {
                continue;
            }
            if sor.kategoria.as_deref().is_some_and(rejtett_besorolas) {
                mappak.insert(ut.to_path_buf());
            } else {
                mappak.remove(ut);
            }
        }
        mappak.extend(self.rejtes_alatt.iter().cloned());
        mappak
    }

    /// Az olvasás szerinti sorok; a saját írásunk előtt olvasott mappáé nem változik, azt a
    /// figyelő a megváltozott fájl miatt újra elolvassa.
    fn alkalmaz(
        &self,
        sorok: &[MappaRendezesiSor],
        kategoriak: &MappaKategoriak,
    ) -> Vec<MappaRendezesiSor> {
        sorok
            .iter()
            .map(|sor| {
                let ut = Path::new(&sor.ut);
                let friss = self
                    .irva
                    .get(ut)
                    .is_none_or(|irva| *irva < kategoriak.olvasva);
                let olvasott = kategoriak.ertekek.get(ut).filter(|_| friss);
                MappaRendezesiSor {
                    kategoria: olvasott.unwrap_or(&sor.kategoria).clone(),
                    ..sor.clone()
                }
            })
            .collect()
    }
}

impl OldalsavKezelo {
    /// A kívülről érkező sorok a saját írásaink besorolásának megtartásával.
    pub(crate) fn sajat_megtartasaval(&self, uj: Vec<MappaRendezesiSor>) -> Vec<MappaRendezesiSor> {
        self.gyujtemeny
            .kovetes
            .sajat_megtartasa(&self.nezet_sorok, uj)
    }

    /// A figyelő által újraolvasott besorolások. Induláskor az index sorai adják.
    pub(crate) fn kategoriakat_frissit(&mut self, app: &AppWindow, kategoriak: MappaKategoriak) {
        if !self.volt_nezet_adat {
            return;
        }
        if self.gyujtemeny.kovetes.fuggoben > 0 {
            self.gyujtemeny.kovetes.varakozo = Some(kategoriak);
            return;
        }
        let uj = self
            .gyujtemeny
            .kovetes
            .alkalmaz(&self.nezet_sorok, &kategoriak);
        if uj == self.nezet_sorok {
            return;
        }
        self.nezet_sorok = uj;
        // a más programmal megváltoztatott rejtés a mi korábbi írásunkat is felülírja
        let kovetes = &self.gyujtemeny.kovetes;
        let rejtettek = kovetes.rejtettek(&self.nezet_sorok, self.rejtett_mappak.clone());
        if rejtettek != self.rejtett_mappak {
            self.aktiv_elrejtesnel(&rejtettek);
            self.rejtett_mappak = rejtettek;
            self.rejtetteket_kuld();
        }
        self.frissit_adatok();
        self.szinkronizal(app);
    }
}

impl super::super::super::Kezelo {
    /// A háttérben olvasott albumlista a saját elrejtéseinkkel és megjelenítéseinkkel (#1105).
    pub(crate) fn sajat_rejtesek_listaja(&self, lista: AlbumLista) -> AlbumLista {
        let sajat = lista.sajat_rejtettek().clone();
        let (mappak, kepek) = self.sajat_rejtesek_szerint(
            lista.rejtett_mappak().clone(),
            lista.rejtettek().clone(),
            &sajat,
        );
        lista.rejtett_adatokkal(mappak, kepek, sajat)
    }

    /// A háttérben olvasott rejtett mappák és képek kiigazítva: a mi közben kért elrejtésünk
    /// mappája a teljes képtár szerinti képeivel bekerül, a megjelenítetté kikerül. A saját
    /// jelzőjükkel (`sajat`) rejtett képek maradnak.
    pub(crate) fn sajat_rejtesek_szerint(
        &self,
        mappak: HashSet<PathBuf>,
        mut kepek: HashSet<PathBuf>,
        sajat: &HashSet<PathBuf>,
    ) -> (HashSet<PathBuf>, HashSet<PathBuf>) {
        let uj = {
            let oldalsav = self.oldalsav_kezelo.borrow();
            let kovetes = &oldalsav.gyujtemeny.kovetes;
            kovetes.rejtettek(&oldalsav.nezet_sorok, mappak.clone())
        };
        if uj == mappak {
            return (mappak, kepek);
        }
        kepek.retain(|ut| {
            let mappa = ut.parent().unwrap_or(ut);
            sajat.contains(ut) || uj.contains(mappa) || !mappak.contains(mappa)
        });
        let elrejtett = self.teljes_konyvtar().into_iter();
        let elrejtett = elrejtett.filter(|m| uj.contains(&m.ut) && !mappak.contains(&m.ut));
        kepek.extend(elrejtett.flat_map(|mappa| mappa.fotok.into_iter().map(|foto| foto.ut)));
        (uj, kepek)
    }

    /// A mappák frissen olvasott leírásai és besorolásai; a megváltozott rácssorokat adja.
    pub(crate) fn mappa_inik_erkeztek(
        &mut self,
        app: &AppWindow,
        leirasok: HashMap<PathBuf, String>,
        kategoriak: MappaKategoriak,
    ) -> Vec<usize> {
        self.oldalsav_kezelo
            .borrow_mut()
            .kategoriakat_frissit(app, kategoriak);
        self.allapot.borrow_mut().leirasok_beallit(leirasok)
    }
}

/// A háttérben újraolvasott sorok nem hordoznak besorolást: a már ismert megmarad.
pub(crate) fn besorolasokkal(
    regi: &[MappaRendezesiSor],
    uj: Vec<MappaRendezesiSor>,
) -> Vec<MappaRendezesiSor> {
    let ismert: HashMap<&str, &str> = regi
        .iter()
        .filter_map(|sor| Some((sor.ut.as_str(), sor.kategoria.as_deref()?)))
        .collect();
    uj.into_iter()
        .map(|sor| MappaRendezesiSor {
            kategoria: sor
                .kategoria
                .clone()
                .or_else(|| ismert.get(sor.ut.as_str()).map(|&k| k.to_owned())),
            ..sor
        })
        .collect()
}

#[cfg(test)]
mod tesztek {
    use pr_ini::folder_category::HIDDEN_FOLDERS_CATEGORY;

    use super::*;

    fn sor(ut: &str, kategoria: Option<&str>) -> MappaRendezesiSor {
        MappaRendezesiSor {
            ut: ut.to_owned(),
            kategoria: kategoria.map(str::to_owned),
            nev: String::new(),
            kep_db: 1,
            datum: None,
            osszmeret: 0,
            utolso_valtozas: 0,
        }
    }

    /// Csak a mi műveleteink mappáinál dönt a sor; a többinél az olvasás érvényes.
    #[test]
    fn a_rejtettek_kore_a_sajat_irasokat_koveti_1105() {
        let most = Instant::now();
        let kovetes = Kovetes {
            irva: ["/elrejtett", "/megjelenitett"]
                .map(|ut| (PathBuf::from(ut), most))
                .into(),
            rejtes_alatt: HashSet::from([PathBuf::from("/irodo")]),
            ..Kovetes::default()
        };
        let sorok = [
            sor("/elrejtett", Some(HIDDEN_FOLDERS_CATEGORY)),
            sor("/megjelenitett", None),
            sor("/irodo", None),
            sor("/mas-program", None),
        ];
        let olvasott = ["/megjelenitett", "/mas-program"].map(PathBuf::from);
        let vart = ["/elrejtett", "/irodo", "/mas-program"].map(PathBuf::from);
        assert_eq!(
            kovetes.rejtettek(&sorok, olvasott.into()),
            HashSet::from(vart)
        );
    }
}
