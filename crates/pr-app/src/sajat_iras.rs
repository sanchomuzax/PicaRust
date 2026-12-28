//! A program saját láncírásainak jelzése (#931): az ini kiírása és a naplózása két külön lépés,
//! a kettő között a saját művelet külső felülírásnak látszana.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Mappánként a folyamatban lévő írások száma és az eddig befejezetteké.
type Irasok = HashMap<PathBuf, (usize, u64)>;

static IRASOK: LazyLock<Mutex<Irasok>> = LazyLock::new(Mutex::default);

fn modosit(mappa: &Path, valtozas: impl Fn((usize, u64)) -> (usize, u64)) {
    let mut irasok = IRASOK.lock().unwrap_or_else(PoisonError::into_inner);
    let regi = irasok.get(mappa).copied().unwrap_or_default();
    irasok.insert(mappa.to_path_buf(), valtozas(regi));
}

/// Amíg él, a kép mappájában saját írás van folyamatban.
pub(crate) struct SajatIras(PathBuf);

impl SajatIras {
    pub(crate) fn kezd(foto: &Path) -> Self {
        let mappa = foto.parent().unwrap_or(foto).to_path_buf();
        modosit(&mappa, |(fut, kesz)| (fut + 1, kesz));
        Self(mappa)
    }
}

impl Drop for SajatIras {
    fn drop(&mut self) {
        modosit(&self.0, |(fut, kesz)| (fut.saturating_sub(1), kesz + 1));
    }
}

/// A mappákban futó írások száma és a befejezettek összege.
pub(crate) fn allas(mappak: &HashSet<PathBuf>) -> (usize, u64) {
    let irasok = IRASOK.lock().unwrap_or_else(PoisonError::into_inner);
    mappak
        .iter()
        .filter_map(|mappa| irasok.get(mappa))
        .fold((0, 0), |(fut, kesz), (f, k)| (fut + f, kesz + k))
}

/// Olyan pillanatban futtatja az `olvas` lépést, amikor a mappákba a program maga nem ír; ha
/// közben mégis elkezdett, újra olvas. Ha a `korlat` lejártáig nem volt ilyen pillanat, `None`:
/// írás közben olvasott eredményt nem ad vissza (#931). Háttérszálról hívandó.
pub(crate) fn nyugalomban<T>(
    mappak: &HashSet<PathBuf>,
    korlat: Duration,
    olvas: impl Fn() -> T,
) -> Option<T> {
    let vege = Instant::now() + korlat;
    loop {
        let elotte = allas(mappak);
        if elotte.0 == 0 {
            let eredmeny = olvas();
            if allas(mappak) == elotte {
                return Some(eredmeny);
            }
        }
        if Instant::now() >= vege {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
