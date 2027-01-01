//! A gyorsnéző megadott képeinek sorrendje (#932). Útvonalakat tárol, ezért a képlista
//! újraépítése (törlés, átnevezés) után is ugyanazokra a képekre mutat.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::Allapot;

impl Allapot {
    /// Több explicit fájlnál a gyorsnéző csak a megadottak között léptet.
    pub(crate) fn gyorsnezo_sorrend_beallit(&mut self, utak: &[PathBuf]) {
        self.gyorsnezo_sorrend = (utak.len() > 1).then(|| utak.to_vec());
    }

    /// A sorrend mai sorszámai, a már nem létező képek nélkül; `None`, ha a gyorsnéző nem
    /// több megadott fájlból áll.
    pub(crate) fn gyorsnezo_sorrend_idk(&self) -> Option<Vec<usize>> {
        let sorrend = self.gyorsnezo_sorrend.as_ref()?;
        let sorok: HashMap<&Path, usize> = self
            .fotok
            .iter()
            .enumerate()
            .map(|(id, foto)| (foto.ut.as_path(), id))
            .collect();
        Some(
            sorrend
                .iter()
                .filter_map(|ut| sorok.get(ut.as_path()).copied())
                .collect(),
        )
    }

    /// A diavetítés képei sorban: a gyorsnéző sorrendje, különben a (szűrt) rács.
    pub(crate) fn vetitendo_azonositok(&self) -> Vec<usize> {
        if let Some(sorrend) = self.gyorsnezo_sorrend_idk() {
            return sorrend;
        }
        if self.racs_szurt() {
            return (0..self.lathato_db())
                .filter_map(|hely| self.foto_a_helyen(hely))
                .collect();
        }
        (0..self.fotok.len()).collect()
    }

    /// Az eltűnt nézett kép utódja az új listában: a sorrend következő megmaradt képe,
    /// a végén az előző.
    pub(super) fn gyorsnezo_utod(
        &self,
        eltunt: &Path,
        uj_sorok: &HashMap<PathBuf, usize>,
    ) -> Option<usize> {
        let sorrend = self.gyorsnezo_sorrend.as_ref()?;
        let hely = sorrend.iter().position(|ut| ut == eltunt)?;
        let megmaradt = |ut: &PathBuf| uj_sorok.get(ut).copied();
        sorrend[hely + 1..]
            .iter()
            .find_map(megmaradt)
            .or_else(|| sorrend[..hely].iter().rev().find_map(megmaradt))
    }

    /// Igaz, ha a gyorsnéző több megadott fájlból állt, és az új listában egy sincs közülük.
    pub(super) fn gyorsnezo_kifogyott(&self, uj_sorok: &HashMap<PathBuf, usize>) -> bool {
        self.gyorsnezo_sorrend
            .as_ref()
            .is_some_and(|sorrend| !sorrend.iter().any(|ut| uj_sorok.contains_key(ut)))
    }

    /// A törlés után marad-e megadott kép; `None`, ha a gyorsnéző nem több megadott
    /// fájlból áll.
    pub(crate) fn gyorsnezo_marad_kep(&self, torolt: &HashSet<&Path>) -> Option<bool> {
        let idk = self.gyorsnezo_sorrend_idk()?;
        Some(
            idk.iter()
                .filter_map(|&id| self.fotok.get(id))
                .any(|foto| !torolt.contains(foto.ut.as_path())),
        )
    }

    /// Az átnevezett vagy áthelyezett kép a helyén marad a sorrendben.
    pub(super) fn gyorsnezo_utat_atir(&mut self, regi: &Path, uj: &Path) {
        let Some(sorrend) = self.gyorsnezo_sorrend.as_mut() else {
            return;
        };
        for ut in sorrend.iter_mut().filter(|ut| ut.as_path() == regi) {
            *ut = uj.to_path_buf();
        }
    }
}

#[cfg(test)]
mod tesztek {
    use std::sync::Arc;

    use super::*;
    use crate::munkasok::{Foto, Mappa};

    #[test]
    fn a_mappa_athelyezese_utan_a_megadott_sorrend_megmarad() {
        let mut allapot = Allapot::uj(4, Arc::new(crate::feladat::Sorban::uj()));
        let (regi, uj) = (PathBuf::from("a"), PathBuf::from("b"));
        let fotok = ["egy.jpg", "ket.jpg"]
            .map(|nev| Foto {
                ut: regi.join(nev),
                meret: 1,
                mtime_ns: 0,
            })
            .to_vec();
        allapot.hozzaad(
            Mappa {
                ut: regi.clone(),
                nev: "a".into(),
                fotok,
            },
            2,
        );
        allapot.gyorsnezo_sorrend_beallit(&[regi.join("ket.jpg"), regi.join("egy.jpg")]);

        allapot.mappat_atir(&regi, &uj);

        assert_eq!(allapot.gyorsnezo_sorrend_idk(), Some(vec![1, 0]));
    }
}
