use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::*;

struct TesztKonyvtar(PathBuf);

impl TesztKonyvtar {
    fn uj() -> Result<Self, String> {
        static SORSZAM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let Some(gyoker) = manifest.ancestors().nth(2) else {
            return Err("a repó gyökere elérhető".to_owned());
        };
        let gyoker = gyoker.join(".tmp").join(format!(
            "pr-538-fuggoben-538-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for TesztKonyvtar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn az_indexmunkaba_vitt_mappa_kilepeskor_is_tsvbe_kerul_538() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("megnyitott mappa");
    let kep = mappa.join("kep.jpg");
    let (ki, _be) = std::sync::mpsc::channel();
    let mut torlo = OlvasatlanTorlo::uj(index_ut.clone(), ki);
    torlo.ujratorlendo_felvesz("mappa".to_owned(), mappa.clone(), vec![kep.clone()]);

    let sor = crate::index_sor::sorra_var(&index_ut);
    torlo.ujratorlendo_indit();
    let varakozas = torlo.varakozas();
    let kezdet = Instant::now();
    let eredmeny = varakozas.varj_kilepeskor(Duration::ZERO);
    let eltelt = kezdet.elapsed();
    assert_eq!(eredmeny, Some(false));
    assert!(
        eltelt < Duration::from_secs(2),
        "a kilépés elakadt: {eltelt:?}"
    );

    let fajl = fuggoben_olvasott_ut(&index_ut);
    let hatar = Instant::now() + Duration::from_secs(2);
    while !fajl.exists() && Instant::now() < hatar {
        std::thread::sleep(Duration::from_millis(5));
    }
    let mentett = fuggoben_olvasott_beolvas(&index_ut);
    drop(sor);
    varakozas.kivar();

    assert_eq!(
        mentett,
        vec![FuggobenOlvasott {
            mappa,
            kepek: vec![kep],
            ujabb_kep: false,
        }],
        "a már elindított indexmunka befejezése előtt is meg kell őrizni a törlést"
    );
    Ok(())
}
