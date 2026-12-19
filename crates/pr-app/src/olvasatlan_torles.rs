//! Az olvasatlan mappajelölés törlése az indexben, háttérszálon (#502).
//!
//! A felület szála nem végez adatbázis-műveletet, és a megnyitás nem várhat az indexre: a
//! mappa megnyitásakor a memóriabeli jelölés azonnal törlődik, az indexbeli törlés ezen a
//! szálon fut, az eredményét pedig esemény hozza vissza. A hiba csak naplóba kerül. Ugyanígy
//! tesz a PicasaPy (`_clear_unread`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pr_index::Index;

use crate::munkasok::Eredmeny;
use crate::{index_sor, naplo, prioritas};

const FUGGOBEN_OLVASOTT_FAJL: &str = "fuggoben_olvasott.tsv";

type UjratorlendoLista = HashMap<String, (PathBuf, Vec<PathBuf>)>;

/// A már elindított és az indexfrissítésre váró olvasatlan-törlések befejezési jelzője.
#[derive(Clone)]
pub(crate) struct OlvasatlanTorlesVarakozas {
    index_ut: PathBuf,
    aktiv: Arc<(Mutex<usize>, Condvar)>,
    varando: Arc<AtomicBool>,
    ujratorlendo: Arc<Mutex<UjratorlendoLista>>,
    mentve: Arc<Mutex<bool>>,
}

impl OlvasatlanTorlesVarakozas {
    fn uj(index_ut: PathBuf) -> Self {
        Self {
            index_ut,
            aktiv: Arc::new((Mutex::new(0), Condvar::new())),
            varando: Arc::new(AtomicBool::new(false)),
            ujratorlendo: Arc::new(Mutex::new(HashMap::new())),
            mentve: Arc::new(Mutex::new(false)),
        }
    }

    fn munka_indul(&self) {
        self.aktiv_novel();
        self.varando.store(true, Ordering::Release);
    }

    fn aktiv_novel(&self) {
        let (aktiv, _) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        *aktiv += 1;
    }

    fn munka_kesz(&self) {
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        *aktiv = aktiv.saturating_sub(1);
        if *aktiv == 0 {
            kesz.notify_all();
        }
    }

    /// Kilépéskor megvárja a futó és a függő újratörléseket, legfeljebb a megadott időtartamig.
    pub(crate) fn varj_kilepeskor(&self, hatarido: Duration) -> Option<bool> {
        if !self.varando.swap(false, Ordering::AcqRel) {
            return None;
        }
        let hatralevo_torlesek: Vec<(PathBuf, Vec<PathBuf>)> = self
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
            .map(|(_, adat)| adat)
            .collect();
        if !hatralevo_torlesek.is_empty() {
            self.inditsd_kilepo_torlest(&hatralevo_torlesek);
        }
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        let hatar = Instant::now() + hatarido;
        while *aktiv > 0 {
            let hatralevo = hatar.saturating_duration_since(Instant::now());
            if hatralevo.is_zero() {
                self.mentsd_idolejaratkor(&hatralevo_torlesek);
                naplo("az olvasatlan jelölés törlése bezáráskor túllépte a határidőt");
                return Some(false);
            }
            let eredmeny = kesz.wait_timeout(aktiv, hatralevo);
            let (kovetkezo, varakozas) = eredmeny.unwrap_or_else(PoisonError::into_inner);
            aktiv = kovetkezo;
            if varakozas.timed_out() && *aktiv > 0 {
                self.mentsd_idolejaratkor(&hatralevo_torlesek);
                naplo("az olvasatlan jelölés törlése bezáráskor túllépte a határidőt");
                return Some(false);
            }
        }
        Some(true)
    }

    fn inditsd_kilepo_torlest(&self, hatralevo: &[(PathBuf, Vec<PathBuf>)]) {
        {
            let mut mentve = self.mentve.lock().unwrap_or_else(PoisonError::into_inner);
            *mentve = false;
        }
        self.aktiv_novel();
        let varakozas = self.clone();
        let szal_hatralevo = hatralevo.to_vec();
        let inditas = std::thread::Builder::new()
            .name("picarust-olvasottra-kilepes".to_owned())
            .spawn(move || {
                let _befejezo = OlvasatlanTorlesBefejezo(varakozas.clone());
                prioritas::sajat_szal(prioritas::HATTER);
                kilepo_torles_vegrehajt(&varakozas, &szal_hatralevo);
            });
        if let Err(hiba) = inditas {
            self.munka_kesz();
            self.mentsd_idolejaratkor(hatralevo);
            naplo(&format!(
                "a kilépéskori olvasatlan-törlés nem indult el: {hiba}"
            ));
        }
    }

    fn mentsd_idolejaratkor(&self, hatralevo: &[(PathBuf, Vec<PathBuf>)]) {
        if hatralevo.is_empty() {
            return;
        }
        let mut mentve = self.mentve.lock().unwrap_or_else(PoisonError::into_inner);
        if !*mentve {
            *mentve = true;
            fuggoben_olvasott_ir(&self.index_ut, hatralevo);
        }
    }
}

/// A háttérben futó törlések indítója és nyilvántartója.
pub(crate) struct OlvasatlanTorlo {
    index_ut: PathBuf,
    ki: Sender<Eredmeny>,
    fuggoben: usize,
    varakozas: OlvasatlanTorlesVarakozas,
}

impl OlvasatlanTorlo {
    pub(crate) fn uj(index_ut: PathBuf, ki: Sender<Eredmeny>) -> Self {
        Self {
            varakozas: OlvasatlanTorlesVarakozas::uj(index_ut.clone()),
            index_ut,
            ki,
            fuggoben: 0,
        }
    }

    pub(crate) fn ujratorlendo_felvesz(
        &self,
        kulcs: String,
        mappa: PathBuf,
        uj_kepek: Vec<PathBuf>,
    ) {
        self.varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(kulcs, (mappa, uj_kepek));
        self.varakozas.varando.store(true, Ordering::Release);
    }

    pub(crate) fn ujratorlendo_torol(&self, kulcs: &str) {
        self.varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(kulcs);
    }

    pub(crate) fn ujratorlendo_indit(&mut self) {
        let mappak: Vec<PathBuf> = self
            .varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
            .map(|(_, (mappa, _))| mappa)
            .collect();
        for mappa in mappak {
            self.torol(mappa);
        }
    }

    /// Háttérszálon törli a mappa jelölését az indexben; az eredmény `OlvasottraAllitva`
    /// eseményként érkezik vissza.
    pub(crate) fn torol(&mut self, mappa: PathBuf) {
        let index_ut = self.index_ut.clone();
        let ki = self.ki.clone();
        self.varakozas.munka_indul();
        let varakozas = self.varakozas.clone();
        let inditas = std::thread::Builder::new()
            .name("picarust-olvasottra-allitas".to_owned())
            .spawn(move || {
                let _befejezo = OlvasatlanTorlesBefejezo(varakozas);
                prioritas::sajat_szal(prioritas::HATTER);
                let eredmeny = olvasottra_allit(&index_ut, &mappa);
                let _ = ki.send(Eredmeny::OlvasottraAllitva(eredmeny));
            });
        match inditas {
            Ok(_) => self.fuggoben += 1,
            Err(hiba) => {
                self.varakozas.munka_kesz();
                naplo(&format!(
                    "az olvasatlan jelölés törlése nem indult el: {hiba}"
                ));
            }
        }
    }

    pub(crate) fn varakozas(&self) -> OlvasatlanTorlesVarakozas {
        self.varakozas.clone()
    }

    /// A háttérszál eredménye: a hiba naplóba kerül, a megnyitás már megtörtént.
    pub(crate) fn kesz(&mut self, eredmeny: &Result<bool, String>) {
        self.fuggoben = self.fuggoben.saturating_sub(1);
        if let Err(hiba) = eredmeny {
            naplo(&format!(
                "az olvasatlan jelölés törlése nem sikerült: {hiba}"
            ));
        }
    }

    /// Hány törlés fut még; a tesztek ezt várják ki.
    #[cfg(test)]
    pub(crate) fn fuggoben(&self) -> usize {
        self.fuggoben
    }
}

impl OlvasatlanTorlesVarakozas {
    /// Megvárja az összes elindított törlőszál befejezését a tesztek takarítása előtt.
    #[cfg(test)]
    pub(crate) fn kivar(&self) {
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        while *aktiv > 0 {
            aktiv = kesz.wait(aktiv).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

struct OlvasatlanTorlesBefejezo(OlvasatlanTorlesVarakozas);

impl Drop for OlvasatlanTorlesBefejezo {
    fn drop(&mut self) {
        self.0.munka_kesz();
    }
}

/// Az index az albumfrissítéssel és a kereséssel közös sorban dolgozik (`index_sor`).
fn olvasottra_allit(index_ut: &Path, mappa: &Path) -> Result<bool, String> {
    let _sor = index_sor::sorra_var(index_ut);
    let mut index = Index::megnyit(index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(mappa)
        .map_err(|hiba| hiba.to_string())
}

fn kilepo_torles_vegrehajt(
    varakozas: &OlvasatlanTorlesVarakozas,
    hatralevo: &[(PathBuf, Vec<PathBuf>)],
) {
    let _sor = index_sor::sorra_var(&varakozas.index_ut);
    let mut meg_nem_indexelt = Vec::new();
    match Index::megnyit(&varakozas.index_ut) {
        Ok(mut index) => {
            for (mappa, uj_kepek) in hatralevo {
                if let Err(hiba) = index.olvasottra_allit(mappa) {
                    naplo(&format!(
                        "az olvasatlan jelölés kilépéskori törlése nem sikerült: {hiba}"
                    ));
                }
                let mind_indexelt = index.kepek(mappa).is_ok_and(|kepek| {
                    let ismert: std::collections::HashSet<PathBuf> =
                        kepek.into_iter().map(|kep| kep.ut).collect();
                    uj_kepek.iter().all(|kep| ismert.contains(kep))
                });
                if !mind_indexelt {
                    meg_nem_indexelt.push((mappa.clone(), uj_kepek.clone()));
                }
            }
        }
        Err(hiba) => {
            naplo(&format!(
                "az index megnyitása kilépéskor nem sikerült: {hiba}"
            ));
            meg_nem_indexelt.extend(hatralevo.iter().cloned());
        }
    }
    let mut mentve = varakozas
        .mentve
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if !*mentve {
        *mentve = true;
        if !meg_nem_indexelt.is_empty() {
            fuggoben_olvasott_ir(&varakozas.index_ut, &meg_nem_indexelt);
        }
    }
}

fn fuggoben_olvasott_ut(index_ut: &Path) -> PathBuf {
    index_ut.with_file_name(FUGGOBEN_OLVASOTT_FAJL)
}

fn hexbe(szoveg: &str) -> String {
    let mut ki = String::with_capacity(szoveg.len() * 2);
    for bajt in szoveg.as_bytes() {
        ki.push_str(&format!("{bajt:02x}"));
    }
    ki
}

fn hexbol(hexa: &str) -> Option<String> {
    let (parok, maradek) = hexa.as_bytes().as_chunks::<2>();
    if !maradek.is_empty() {
        return None;
    }
    let mut bajtok = Vec::with_capacity(parok.len());
    for darab in parok {
        let resz = std::str::from_utf8(darab).ok()?;
        bajtok.push(u8::from_str_radix(resz, 16).ok()?);
    }
    String::from_utf8(bajtok).ok()
}

fn fuggoben_olvasott_ir(index_ut: &Path, tetelek: &[(PathBuf, Vec<PathBuf>)]) {
    let mut tartalom = String::new();
    for (mappa, kepek) in tetelek {
        tartalom.push_str("M\t");
        tartalom.push_str(&hexbe(&mappa.to_string_lossy()));
        tartalom.push('\n');
        for kep in kepek {
            tartalom.push_str("K\t");
            tartalom.push_str(&hexbe(&kep.to_string_lossy()));
            tartalom.push('\n');
        }
    }
    let cel = fuggoben_olvasott_ut(index_ut);
    if let Err(hiba) = std::fs::write(&cel, tartalom) {
        naplo(&format!(
            "a függőben lévő olvasott mappák mentése nem sikerült: {hiba}"
        ));
    }
}

pub(crate) fn fuggoben_olvasott_beolvas(index_ut: &Path) -> Vec<(PathBuf, Vec<PathBuf>)> {
    let Ok(tartalom) = std::fs::read_to_string(fuggoben_olvasott_ut(index_ut)) else {
        return Vec::new();
    };
    let mut eredmeny: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for sor in tartalom.lines() {
        if let Some(hexa) = sor.strip_prefix("M\t") {
            if let Some(ut) = hexbol(hexa) {
                eredmeny.push((PathBuf::from(ut), Vec::new()));
            }
        } else if let Some(hexa) = sor.strip_prefix("K\t") {
            if let (Some(ut), Some((_, kepek))) = (hexbol(hexa), eredmeny.last_mut()) {
                kepek.push(PathBuf::from(ut));
            }
        }
    }
    eredmeny
}

pub(crate) fn fuggoben_olvasott_torol(index_ut: &Path) {
    let ut = fuggoben_olvasott_ut(index_ut);
    if ut.exists() {
        let _ = std::fs::remove_file(ut);
    }
}
