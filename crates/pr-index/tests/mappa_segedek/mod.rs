//! A mappalista próbáinak közös segédei.

use std::fs::{self, File, FileTimes};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

/// A munkafa `.tmp` mappájában élő, eldobáskor törlődő könyvtár.
pub struct TesztMappa(PathBuf);

impl TesztMappa {
    pub fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|hiba| hiba.to_string())?
            .as_nanos();
        let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
        let ut = munkafa.join(".tmp").join(format!(
            "pr-index-mappa-{nev}-{}-{ido}-{sorszam}",
            std::process::id()
        ));
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fájl módosítási idejét a Unix-korszakhoz mért, előjeles nanoszekundumra állítja.
pub fn ido_beallit(fajl: &Path, ns: i128) -> Result<(), String> {
    let tavolsag =
        Duration::from_nanos(u64::try_from(ns.unsigned_abs()).map_err(|hiba| hiba.to_string())?);
    let ido = if ns < 0 {
        UNIX_EPOCH - tavolsag
    } else {
        UNIX_EPOCH + tavolsag
    };
    File::options()
        .write(true)
        .open(fajl)
        .and_then(|fajl| fajl.set_times(FileTimes::new().set_modified(ido)))
        .map_err(|hiba| hiba.to_string())
}
