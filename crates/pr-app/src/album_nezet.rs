//! Az album-nézet rácsa és a közben félretett teljes képtár (#362). Tiszta adatkezelés a
//! felület szálán: lemezhez és adatbázishoz nem nyúl.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::munkasok::{Foto, Mappa};

/// A teljes képtár, amíg a rácsban album látszik.
#[derive(Default)]
pub(crate) struct FelretettKonyvtar {
    mappak: Vec<Mappa>,
    /// Képútvonal: a mappa és azon belül a kép sorszáma.
    helyek: HashMap<PathBuf, (usize, usize)>,
}

impl FelretettKonyvtar {
    pub(crate) fn uj(mappak: Vec<Mappa>) -> Self {
        let mut konyvtar = Self::default();
        for mappa in mappak {
            konyvtar.hozzafuz(mappa);
        }
        konyvtar
    }

    /// A szakaszos betöltés egy darabja; a darabolt mappa folytatása a mappához fűződik,
    /// ahogy a rácsban az `Allapot::hozzaad` is teszi.
    pub(crate) fn hozzafuz(&mut self, mappa: Mappa) {
        let Mappa { ut, nev, fotok } = mappa;
        if self.mappak.last().is_none_or(|utolso| utolso.ut != ut) {
            self.mappak.push(Mappa {
                ut,
                nev,
                fotok: Vec::new(),
            });
        }
        let sorszam = self.mappak.len().saturating_sub(1);
        let Some(cel) = self.mappak.last_mut() else {
            return;
        };
        for foto in fotok {
            self.helyek
                .insert(foto.ut.clone(), (sorszam, cel.fotok.len()));
            cel.fotok.push(foto);
        }
    }

    /// A tagok rácsképe a tagok sorrendjében. Az egymást követő, azonos mappájú képek egy
    /// szakaszba kerülnek, mint a PicasaPy `build_feed_groups` függvényében, ezért váltakozó
    /// sorrendnél egy mappa többször is szerepelhet. A még be nem töltött tag kimarad.
    pub(crate) fn nezet(&self, tagok: &[PathBuf]) -> Vec<Mappa> {
        let mut eredmeny: Vec<Mappa> = Vec::new();
        for &(m, f) in tagok.iter().filter_map(|ut| self.helyek.get(ut)) {
            let Some((mappa, foto)) = self
                .mappak
                .get(m)
                .and_then(|mappa| Some((mappa, mappa.fotok.get(f)?)))
            else {
                continue;
            };
            match eredmeny.last_mut().filter(|utolso| utolso.ut == mappa.ut) {
                Some(utolso) => utolso.fotok.push(foto.clone()),
                None => eredmeny.push(Mappa {
                    ut: mappa.ut.clone(),
                    nev: mappa.nev.clone(),
                    fotok: vec![foto.clone()],
                }),
            }
        }
        eredmeny
    }

    /// A félretett teljes képtár mappái másolatban: ebből számol az album-nézetben mentett
    /// kizárás utáni frissítés, mert a rács ilyenkor csak az album részhalmaza.
    pub(crate) fn mappak_masolata(&self) -> Vec<Mappa> {
        self.mappak.clone()
    }

    /// Az adott mappa fotói a félretett könyvtárból.
    pub(crate) fn mappa_fotok(&self, ut: &Path) -> Vec<Foto> {
        self.mappak
            .iter()
            .find(|m| m.ut == ut)
            .map(|m| m.fotok.clone())
            .unwrap_or_default()
    }

    /// Mappánként az első kép: ezekből lesz az oldalsáv borítója.
    pub(crate) fn elso_kepek(&self) -> impl Iterator<Item = &Foto> {
        self.mappak.iter().filter_map(|mappa| mappa.fotok.first())
    }

    /// A mappa útja, ha a kép a mappa első képe.
    pub(crate) fn borito_mappaja(&self, foto: &Foto) -> Option<&Path> {
        let &(m, f) = self.helyek.get(&foto.ut)?;
        let mappa = self.mappak.get(m).filter(|_| f == 0)?;
        (mappa.fotok.first() == Some(foto)).then_some(mappa.ut.as_path())
    }

    pub(crate) fn kivesz(self) -> Vec<Mappa> {
        self.mappak
    }
}
