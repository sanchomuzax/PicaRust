//! A mappafejléc leírása és csillagozott képeinek száma a rács állapotában (#414).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::Allapot;
use crate::elrendezes::SorTipus;

impl Allapot {
    /// A mappák ismert leírásai.
    pub(crate) fn leirasok(&self) -> &HashMap<PathBuf, String> {
        &self.leirasok
    }

    /// Új fejlécleírások; visszaadja azokat a fejlécsorokat, amelyek leírása változott.
    pub(crate) fn leirasok_beallit(&mut self, leirasok: HashMap<PathBuf, String>) -> Vec<usize> {
        let valtozott = self
            .sorok
            .iter()
            .enumerate()
            .filter_map(|(sor, tipus)| {
                let SorTipus::Fejlec { mappa } = tipus else {
                    return None;
                };
                let ut = &self.mappak.get(*mappa)?.ut;
                (self.leirasok.get(ut) != leirasok.get(ut)).then_some(sor)
            })
            .collect::<Vec<_>>();
        if !valtozott.is_empty() {
            self.leiras_valtozat = self.leiras_valtozat.wrapping_add(1);
        }
        self.leirasok = leirasok;
        valtozott
    }

    /// Egy mappa mentett leírását frissíti; `None` (sikertelen mentés) esetén a régi leírás marad,
    /// és a változáslépcső a leírásmezőt is visszaállítja. Visszaadja a mappa fejlécsorait.
    pub(crate) fn mappa_leiras_frissit(
        &mut self,
        mappa_ut: &Path,
        szoveg: Option<String>,
    ) -> Vec<usize> {
        if let Some(szoveg) = szoveg {
            if szoveg.is_empty() {
                self.leirasok.remove(mappa_ut);
            } else {
                self.leirasok.insert(mappa_ut.to_path_buf(), szoveg);
            }
        }
        self.leiras_valtozat = self.leiras_valtozat.wrapping_add(1);
        self.sorok
            .iter()
            .enumerate()
            .filter_map(|(sor, tipus)| {
                let SorTipus::Fejlec { mappa } = tipus else {
                    return None;
                };
                (self.mappak.get(*mappa)?.ut == mappa_ut).then_some(sor)
            })
            .collect()
    }

    /// Egy csoport csillagozott képeinek azonosítói a rács jelenlegi szűrésében.
    pub(crate) fn csillagos_idk_csoportban(&self, mappa: usize) -> Vec<usize> {
        self.csoport_csillagosai(mappa).collect()
    }

    /// Egy csoport csillagozott képeinek száma a rács jelenlegi szűrésében.
    pub(super) fn csillagos_db_csoportban(&self, mappa: usize) -> usize {
        self.csoport_csillagosai(mappa).count()
    }

    /// Egy csoport látható képei: szűrt rácsban csak a találatok (#872: a fejléc Mentés gombja).
    pub(crate) fn csoport_utjai(&self, mappa: usize) -> Vec<std::path::PathBuf> {
        if self.racs_szurt() {
            let idk = self.szurt_csoport_idk(mappa).iter();
            return idk
                .filter_map(|&id| Some(self.fotok.get(id)?.ut.clone()))
                .collect();
        }
        let Some(adat) = self.mappak.get(mappa) else {
            return Vec::new();
        };
        let vege = (adat.tartomany.elso + adat.tartomany.db).min(self.fotok.len());
        let eleje = adat.tartomany.elso.min(vege);
        self.fotok[eleje..vege]
            .iter()
            .map(|foto| foto.ut.clone())
            .collect()
    }

    /// Ami a mentendő képek körét változtathatja (mappatartalom, szerkesztői írás): a Mentés
    /// csak ennek változásakor olvas újra a lemezről (#872).
    pub(crate) fn szerkesztes_jele(&self) -> (u64, u64, usize) {
        (
            self.valtozat,
            self.szerkesztes_mentes_sorszam,
            self.fuggoben_szerkesztesek.len(),
        )
    }

    /// A lemezre mentett kép függő szerkesztése elavult: az ini és a kép már az új (#872).
    pub(crate) fn fuggoben_szerkesztes_elvetese(&mut self, ut: &Path) {
        self.fuggoben_szerkesztesek.remove(ut);
    }

    /// Sikeres Mentés után frissíti a lemezen lecserélt kép adatait, eldobja a gyorstárazott
    /// bélyegképét és sürgős újragyártást indít, hogy a rács azonnal az új képet mutassa (#872).
    pub(crate) fn kep_mentes_utan_frissit(
        &mut self,
        ut: &Path,
        uj_adat: Option<(u64, i128)>,
    ) -> Option<usize> {
        let id = self.fotok.iter().position(|foto| foto.ut == ut)?;
        if let Some((meret, mtime_ns)) = uj_adat {
            self.fotok[id].meret = meret;
            self.fotok[id].mtime_ns = mtime_ns;
        }
        self.kepek.remove(&id);
        self.kep_sorrend.retain(|&eredeti| eredeti != id);
        self.szerkesztett_kepek.remove(ut);
        self.kert.insert(id);
        self.munkak.surgos(crate::munkasok::Munka {
            id,
            foto: self.fotok[id].clone(),
            mutat: true,
        });
        let hely = self.foto_helye(id)?;
        crate::elrendezes::foto_sora(&self.sorok, hely)
    }

    /// A kép gyorsítótárazott bélyegképét eldobja és sürgős újragyártást
    /// kér, hogy a rács azonnal az új szerkesztést mutassa (#943).
    pub(crate) fn belyeg_ujrakerese(&mut self, ut: &Path) -> Option<usize> {
        let id = self.fotok.iter().position(|foto| foto.ut == ut)?;
        self.kepek.remove(&id);
        self.kep_sorrend.retain(|&eredeti| eredeti != id);
        self.kert.insert(id);
        self.munkak.surgos(crate::munkasok::Munka {
            id,
            foto: self.fotok[id].clone(),
            mutat: true,
        });
        let hely = self.foto_helye(id)?;
        crate::elrendezes::foto_sora(&self.sorok, hely)
    }

    /// Van-e a csoportban szerkesztett jelű kép; a jelet a megérkezett bélyegképek hozzák.
    #[cfg(test)]
    pub(crate) fn csoportban_van_szerkesztett(&self, mappa: usize) -> bool {
        self.mappak.get(mappa).is_some_and(|adat| {
            let vege = (adat.tartomany.elso + adat.tartomany.db).min(self.fotok.len());
            (adat.tartomany.elso..vege)
                .any(|id| self.szerkesztett_kepek.contains(&self.fotok[id].ut))
        })
    }

    fn csoport_csillagosai(&self, mappa: usize) -> impl Iterator<Item = usize> + '_ {
        let idk: Box<dyn Iterator<Item = usize> + '_> = if self.racs_szurt() {
            Box::new(self.szurt_csoport_idk(mappa).iter().copied())
        } else {
            match self.mappak.get(mappa) {
                Some(adat) => {
                    let vege = (adat.tartomany.elso + adat.tartomany.db).min(self.fotok.len());
                    Box::new(adat.tartomany.elso..vege)
                }
                None => Box::new(std::iter::empty()),
            }
        };
        idk.filter(|id| {
            self.fotok
                .get(*id)
                .is_some_and(|foto| self.csillagos_kepek.contains(&foto.ut))
        })
    }
}
