//! Az index közös sora (#362). Az indexet a keresés szála és az albumfrissítés is írja, a
//! keresés pedig foglalt adatbázisnál nem próbálkozik újra, ezért a két szál itt várja meg
//! egymást. A felület szála nem áll sorba.

use std::sync::{Mutex, MutexGuard, PoisonError};

static SOR: Mutex<()> = Mutex::new(());

/// Megvárja a hívó sorát; az őr eldobásáig egyedül ő dolgozik az indexen.
pub(crate) fn sorra_var() -> MutexGuard<'static, ()> {
    // az őr mögött nincs adat, egy pánikolt szál után is használható
    SOR.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "index_sor_tesztek.rs"]
mod tesztek;
