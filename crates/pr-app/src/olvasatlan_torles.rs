//! Az olvasatlan mappajelölés törlése az indexben, háttérszálon (#502).
//!
//! A felület szála nem végez adatbázis-műveletet, és a megnyitás nem várhat az indexre: a
//! mappa megnyitásakor a memóriabeli jelölés azonnal törlődik, az indexbeli törlés ezen a
//! szálon fut, az eredményét pedig esemény hozza vissza. A hiba csak naplóba kerül. Ugyanígy
//! tesz a PicasaPy (`_clear_unread`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pr_index::Index;

use crate::munkasok::Eredmeny;
use crate::{index_sor, naplo, prioritas};

/// A már elindított olvasatlan-törlések befejezési jelzője.
#[derive(Clone)]
pub(crate) struct OlvasatlanTorlesVarakozas {
    aktiv: Arc<(Mutex<usize>, Condvar)>,
    varando: Arc<AtomicBool>,
}

impl OlvasatlanTorlesVarakozas {
    fn uj() -> Self {
        Self {
            aktiv: Arc::new((Mutex::new(0), Condvar::new())),
            varando: Arc::new(AtomicBool::new(false)),
        }
    }

    fn munka_indul(&self) {
        let (aktiv, _) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        *aktiv += 1;
        self.varando.store(true, Ordering::Release);
    }

    fn munka_kesz(&self) {
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        *aktiv = aktiv.saturating_sub(1);
        if *aktiv == 0 {
            kesz.notify_all();
        }
    }

    /// Kilépéskor megvárja a futó törléseket, legfeljebb a megadott időtartamig.
    pub(crate) fn varj_kilepeskor(&self, hatarido: Duration) -> Option<bool> {
        if !self.varando.swap(false, Ordering::AcqRel) {
            return None;
        }
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        let hatar = Instant::now() + hatarido;
        while *aktiv > 0 {
            let hatralevo = hatar.saturating_duration_since(Instant::now());
            if hatralevo.is_zero() {
                naplo("az olvasatlan jelölés törlése bezáráskor túllépte a határidőt");
                return Some(false);
            }
            let eredmeny = kesz.wait_timeout(aktiv, hatralevo);
            let (kovetkezo, varakozas) = eredmeny.unwrap_or_else(PoisonError::into_inner);
            aktiv = kovetkezo;
            if varakozas.timed_out() && *aktiv > 0 {
                naplo("az olvasatlan jelölés törlése bezáráskor túllépte a határidőt");
                return Some(false);
            }
        }
        Some(true)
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
            index_ut,
            ki,
            fuggoben: 0,
            varakozas: OlvasatlanTorlesVarakozas::uj(),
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
