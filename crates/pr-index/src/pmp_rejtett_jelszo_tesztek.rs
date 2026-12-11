use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::picasapy_meres_439 as meres;
use crate::pmp_rejtett_jelszo::read_hidden_password_hash;

static TESZT_SORSZAM: AtomicUsize = AtomicUsize::new(0);

struct IdeiglenesMappa(PathBuf);

impl IdeiglenesMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let sorszam = TESZT_SORSZAM.fetch_add(1, Ordering::SeqCst);
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "pr-439-jelszo-{nev}-{}-{sorszam}",
                std::process::id()
            ));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for IdeiglenesMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn hexbol(hex: &str) -> Result<Vec<u8>, String> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|hiba| hiba.to_string()))
        .collect()
}

#[test]
fn a_rejtett_jelszo_minden_picasapy_mintan_egyezik() -> Result<(), String> {
    for minta in meres::PICASAPY_JELSZO_MINTAK {
        let mappa = IdeiglenesMappa::uj(minta.nev)?;
        if let Some(hex) = minta.name_pmp_hex {
            fs::write(mappa.0.join("catdata_name.pmp"), hexbol(hex)?)
                .map_err(|hiba| hiba.to_string())?;
        }
        if let Some(hex) = minta.info_pmp_hex {
            fs::write(mappa.0.join("catdata_info.pmp"), hexbol(hex)?)
                .map_err(|hiba| hiba.to_string())?;
        }
        let kapott = read_hidden_password_hash(&mappa.0);
        assert_eq!(kapott.as_deref(), minta.vart, "minta: {}", minta.nev);
    }
    Ok(())
}
