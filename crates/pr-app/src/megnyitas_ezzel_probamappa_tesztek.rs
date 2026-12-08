//! Próbamappa a munkafa `.tmp/` alatt a Társítás (#332) tesztjeinek; eldobáskor törlődik.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static SORSZAM: AtomicUsize = AtomicUsize::new(0);

pub(crate) struct Probamappa(PathBuf);

impl Probamappa {
    pub(crate) fn uj(nev: &str) -> Result<Self, String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "pr-332-{nev}-{}-{}",
                std::process::id(),
                SORSZAM.fetch_add(1, Ordering::SeqCst)
            ));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }

    pub(crate) fn ut(&self) -> &Path {
        &self.0
    }
}

impl Drop for Probamappa {
    fn drop(&mut self) {
        // a takarítás hibája a tesztet nem buktatja
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
