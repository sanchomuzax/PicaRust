//! Az indexfájlonkénti közös sor: ugyanazt az adatbázist a kereső, az albumfrissítés és a többi
//! háttérmunka nem nyithatja meg egyszerre írásra.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError, Weak};

#[derive(Default)]
struct Sor {
    foglalt: Mutex<bool>,
    felszabadult: Condvar,
}

/// A megadott indexfájl sorát tartó őr.
pub(crate) struct IndexSor {
    sor: Arc<Sor>,
}

impl Drop for IndexSor {
    fn drop(&mut self) {
        let mut foglalt = self
            .sor
            .foglalt
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *foglalt = false;
        self.sor.felszabadult.notify_one();
    }
}

static SOROK: OnceLock<Mutex<HashMap<PathBuf, Weak<Sor>>>> = OnceLock::new();

/// Megvárja a megadott indexfájl sorát; eltérő adatbázisok nem tartják fel egymást.
pub(crate) fn sorra_var(index_ut: &Path) -> IndexSor {
    sorra_var_varakozas_jelzovel(index_ut, || {})
}

fn sorra_var_varakozas_jelzovel(index_ut: &Path, mut varakozas: impl FnMut()) -> IndexSor {
    let sor = {
        let sorok = SOROK.get_or_init(|| Mutex::new(HashMap::new()));
        let mut sorok = sorok.lock().unwrap_or_else(PoisonError::into_inner);
        sorok.retain(|_, sor| sor.strong_count() > 0);
        let gyenge = sorok.entry(index_ut.to_path_buf()).or_default();
        match gyenge.upgrade() {
            Some(sor) => sor,
            None => {
                let sor = Arc::new(Sor::default());
                *gyenge = Arc::downgrade(&sor);
                sor
            }
        }
    };

    let mut foglalt = sor.foglalt.lock().unwrap_or_else(PoisonError::into_inner);
    while *foglalt {
        varakozas();
        foglalt = sor
            .felszabadult
            .wait(foglalt)
            .unwrap_or_else(PoisonError::into_inner);
    }
    *foglalt = true;
    drop(foglalt);
    IndexSor { sor }
}

#[cfg(test)]
#[path = "index_sor_tesztek.rs"]
mod tesztek;
