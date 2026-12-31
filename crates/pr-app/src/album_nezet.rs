//! Az album-nézet rácsa és a közben félretett teljes képtár (#362). Tiszta adatkezelés a
//! felület szálán: lemezhez és adatbázishoz nem nyúl.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::munkasok::{Foto, Mappa};
use crate::racsmodell::Allapot;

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

    /// Egy mappa borító-jelöltjei (`Allapot::borito_valogatas`).
    pub(crate) fn borito_jeloltek(&self, mappa_ut: &Path) -> Vec<Foto> {
        self.mappak
            .iter()
            .find(|mappa| mappa.ut == mappa_ut)
            .map(|mappa| Allapot::borito_valogatas(&mappa.fotok))
            .unwrap_or_default()
    }

    /// Minden képes mappa borító-jelöltjei.
    pub(crate) fn osszes_borito_jelolt(&self) -> Vec<(&Path, Vec<Foto>)> {
        self.mappak
            .iter()
            .filter(|mappa| !mappa.fotok.is_empty())
            .map(|mappa| (mappa.ut.as_path(), Allapot::borito_valogatas(&mappa.fotok)))
            .collect()
    }

    /// A vágólapról beilleszteni kívánt utak közül a képtárban létező képek, a lista
    /// sorrendjében és ismétlődés nélkül (PicasaPy `_photos_for_paths`).
    pub(crate) fn konyvtari_kepek(&self, utak: &[PathBuf]) -> Vec<PathBuf> {
        let szabaly = crate::fajlmuveletek::UtSzabaly::futo();
        let mut kulcs_hely: HashMap<String, PathBuf> = HashMap::with_capacity(self.helyek.len());
        for (ut, &(m, f)) in &self.helyek {
            if let Some(foto) = self.mappak.get(m).and_then(|mappa| mappa.fotok.get(f)) {
                kulcs_hely.insert(crate::fajlmuveletek::utkulcs(ut, szabaly), foto.ut.clone());
            }
        }
        let mut latott = std::collections::HashSet::new();
        let mut eredmeny = Vec::new();
        for ut in utak {
            let talalt = self
                .helyek
                .get(ut)
                .and_then(|&(m, f)| self.mappak.get(m)?.fotok.get(f).map(|foto| foto.ut.clone()))
                .or_else(|| {
                    let kulcs = crate::fajlmuveletek::utkulcs(ut, szabaly);
                    kulcs_hely.get(&kulcs).cloned()
                });
            if let Some(foto_ut) = talalt {
                if latott.insert(foto_ut.clone()) {
                    eredmeny.push(foto_ut);
                }
            }
        }
        eredmeny
    }

    pub(crate) fn kivesz(self) -> Vec<Mappa> {
        self.mappak
    }
}
