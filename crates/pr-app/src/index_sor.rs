//! Az indexfájlonkénti közös sor: ugyanazt az adatbázist a kereső, az albumfrissítés és a többi
//! háttérmunka nem nyithatja meg egyszerre írásra.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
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
    let index_ut = normalizalt_index_ut(index_ut);
    let sor = {
        let sorok = SOROK.get_or_init(|| Mutex::new(HashMap::new()));
        let mut sorok = sorok.lock().unwrap_or_else(PoisonError::into_inner);
        sorok.retain(|_, sor| sor.strong_count() > 0);
        let gyenge = sorok.entry(index_ut).or_default();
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

/// A hiányzó adatbázisnál a létező szülő könyvtár kanonikus útját használja.
fn normalizalt_index_ut(index_ut: &Path) -> PathBuf {
    let teljes_ut = if index_ut.is_absolute() {
        index_ut.to_path_buf()
    } else if let Ok(aktualis) = std::env::current_dir() {
        aktualis.join(index_ut)
    } else {
        return index_ut.to_path_buf();
    };

    let mut kanonikus = PathBuf::new();
    let mut hianyzo_reszek = Vec::<OsString>::new();
    for komponens in teljes_ut.components() {
        match komponens {
            Component::Prefix(_) | Component::RootDir => {
                kanonikus.push(komponens.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if hianyzo_reszek.pop().is_none() {
                    let mut szulo = kanonikus.clone();
                    szulo.push("..");
                    kanonikus = szulo.canonicalize().unwrap_or_else(|_| {
                        let mut szulo = kanonikus.clone();
                        szulo.pop();
                        szulo
                    });
                }
            }
            Component::Normal(resz) => {
                let mut jelolt = kanonikus.clone();
                for hianyzo in &hianyzo_reszek {
                    jelolt.push(hianyzo);
                }
                jelolt.push(resz);
                if let Ok(letezo) = jelolt.canonicalize() {
                    kanonikus = letezo;
                    hianyzo_reszek.clear();
                } else {
                    hianyzo_reszek.push(resz.to_os_string());
                }
            }
        }
    }
    for hianyzo in hianyzo_reszek {
        kanonikus.push(hianyzo);
    }
    kanonikus
}

#[cfg(test)]
#[path = "index_sor_tesztek.rs"]
mod tesztek;
