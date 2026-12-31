//! Az oldalsáv sorainak előállítása: a lapos lista, a fa, a rejtett csoport, a saját
//! gyűjtemények és a kijelölés.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::elvalasztok::{self, lapos_mappa_sor, rejtett_csoport_sor};
use super::{gyujtemenyek, osszehasonlito_alak, Csoport, OldalsavModell, OldalsavSor};
use crate::mappafa::{self, SorFajta};
use crate::mappalista_nezet::{GyokerToken, MappalistaKimenet, ValasztasEredmeny};

impl OldalsavModell {
    /// A háttérszál által mért, most nem elérhető mappák átvétele; igaz, ha változott (#1021).
    pub fn elerhetetlen_betoltese(&mut self, mappak: &HashSet<PathBuf>) -> bool {
        let uj = mappak
            .iter()
            .map(|mappa| osszehasonlito_alak(&mappa.to_string_lossy()))
            .collect();
        let regi = std::mem::replace(&mut self.elerhetetlen_mappak, uj);
        regi != self.elerhetetlen_mappak
    }

    /// Igaz, ha a mappa most nem elérhető.
    pub fn elerhetetlen_e(&self, ut: &str) -> bool {
        self.elerhetetlen_mappak.contains(&osszehasonlito_alak(ut))
    }

    /// A fanézet helyi menüje (#1001, PicasaPy `expandAll` és `collapseAll`): a kibontott halmaz
    /// egyszerre áll be, egyetlen újraépítéssel, tárolt érték nélkül.
    pub(super) fn fa_menu(&mut self, azonosito: &str) -> Option<ValasztasEredmeny> {
        self.kibontott = match (azonosito, self.kimenet()) {
            ("hierMenuExpandAll", MappalistaKimenet::Fa { fa, .. }) => {
                mappafa::expandable_paths(&fa)
            }
            ("hierMenuExpandAll" | "hierMenuCollapseAll", _) => BTreeSet::new(),
            _ => return None,
        };
        self.volt_ag_muvelet = true;
        self.ujraepit();
        Some(ValasztasEredmeny {
            felfedendo_ut: None,
            tarolt_valtozasok: Vec::new(),
        })
    }

    /// A kijelölt mappa minden sora kijelölt: a gyűjtemény és a rejtett csoport másolatai is.
    /// A Mappák listáján a legfelső példány kap jelölést, ha nem onnan kattintották.
    pub(super) fn kijelolt_sorok(&self) -> HashSet<usize> {
        let Some(cel) = self.aktiv_ut.as_deref().map(osszehasonlito_alak) else {
            return HashSet::new();
        };
        let egyezok: Vec<(usize, &OldalsavSor)> = self
            .utolso_sorok
            .iter()
            .enumerate()
            .filter(|(_, sor)| sor.fajta == "folder" && osszehasonlito_alak(&sor.ut) == cel)
            .collect();
        let listabol = egyezok
            .iter()
            .any(|(index, sor)| Some(*index) == self.aktiv_sor && sor.csoport == Csoport::Lista);
        let elsodleges = egyezok
            .iter()
            .filter(|(_, sor)| !listabol && sor.csoport == Csoport::Lista)
            .min_by_key(|(_, sor)| sor.melyseg)
            .map(|(index, _)| *index);
        egyezok
            .iter()
            .filter(|(index, sor)| sor.csoport != Csoport::Lista || Some(*index) == elsodleges)
            .map(|(index, _)| *index)
            .collect()
    }

    pub(crate) fn ujraepit(&mut self) {
        let mappak = match self.kimenet() {
            MappalistaKimenet::Lapos { sorok, .. } => self.lapos_mappalista(sorok),
            MappalistaKimenet::Fa { fa, gyoker, .. } => {
                let mut kimenet = self.fa_sorai(&fa, gyoker);
                kimenet.extend(self.fa_rejtett_csoportja());
                kimenet
            }
        };
        // a fő fejléc csukása csak a Mappák listáját rejti, a saját gyűjteményeket nem
        let mut kimenet = if self.csukott { Vec::new() } else { mappak };
        kimenet.extend(gyujtemenyek::sorok(&self.gyujtemenyek, &self.lapos_sorok));
        self.utolso_sorok = kimenet;
    }

    /// A lapos lista: a Projektek és az Egyebek mappái nélkül, a végén a rejtett mappákkal.
    fn lapos_mappalista(&self, sorok: Vec<MappaRendezesiSor>) -> Vec<OldalsavSor> {
        let (lathato, rejtett): (Vec<_>, Vec<_>) = sorok
            .into_iter()
            .partition(|sor| !self.rejtett_lapos_utak.contains(&sor.ut));
        let lathato: Vec<_> = lathato
            .into_iter()
            .filter(|sor| !gyujtemenyek::kulon_szakaszban(sor.kategoria.as_deref()))
            .collect();
        let mut kimenet = self.lapos_sorok_elvalasztokkal(&lathato);
        if !rejtett.is_empty() {
            kimenet.push(rejtett_csoport_sor("Rejtett mappák".to_owned()));
            kimenet.extend(rejtett.iter().map(lapos_mappa_sor));
        }
        kimenet
    }

    fn fa_sorai(&self, fa: &mappafa::HierNode, gyoker: GyokerToken) -> Vec<OldalsavSor> {
        let gyoker_cimke = gyoker_felirat(gyoker);
        mappafa::flatten(fa, &self.kibontott)
            .into_iter()
            .map(|sor| {
                let nev = if sor.kind() == SorFajta::Gyoker {
                    gyoker_cimke.to_owned()
                } else {
                    sor.name().to_owned()
                };
                OldalsavSor {
                    fajta: sor.kind().as_str(),
                    nev,
                    ut: sor.path().to_owned(),
                    db: sor.count().min(i32::MAX as u128) as i32,
                    melyseg: sor.depth() as i32,
                    van_gyerek: sor.has_children(),
                    kibontva: sor.expanded(),
                    koztes: sor.kind() == SorFajta::Mappa && sor.own() == 0,
                    csoport: Csoport::Lista,
                }
            })
            .collect()
    }

    /// A rejtett mappák csoportja a fanézet alján is (#904); a mappák a fában is megmaradnak.
    fn fa_rejtett_csoportja(&self) -> Vec<OldalsavSor> {
        let rejtett: Vec<_> = self
            .lapos_sorok
            .iter()
            .filter(|sor| self.rejtett_lapos_utak.contains(&sor.ut))
            .map(|sor| OldalsavSor {
                csoport: Csoport::RejtettMasolat,
                ..lapos_mappa_sor(sor)
            })
            .collect();
        if rejtett.is_empty() {
            return rejtett;
        }
        std::iter::once(rejtett_csoport_sor("Rejtett mappák".to_owned()))
            .chain(rejtett)
            .collect()
    }

    fn lapos_sorok_elvalasztokkal(&self, sorok: &[MappaRendezesiSor]) -> Vec<OldalsavSor> {
        elvalasztok::lapos(self.nezet.aktiv_rendezes(), sorok)
    }
}

fn gyoker_felirat(_gyoker: GyokerToken) -> &'static str {
    "Sajátgép"
}
