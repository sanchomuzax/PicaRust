//! A színbesorolás háttérmunkásának tesztjei (#455) valódi indexszel. A besorolás lassúságát és a
//! megállási pontokat a [`Kapu`] adja.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pr_index::Index;

use super::*;
use crate::index_sor;

const VARAKOZAS: Duration = Duration::from_secs(20);

/// Egy kép besorolásának a teszt által adott eredménye.
pub(crate) type Valasz = fn(&Path) -> Option<Vec<String>>;

/// Besoroló, amely a megadott sorszámú hívásoknál megáll, amíg a teszt tovább nem engedi.
pub(crate) struct Kapu {
    hivasok: Arc<AtomicUsize>,
    megallt: Receiver<usize>,
    tovabb: Sender<()>,
}

impl Kapu {
    pub(crate) fn uj(megallasok: &[usize], valasz: Valasz) -> (Self, Besorolo) {
        let (megallt_ki, megallt) = mpsc::channel();
        let (tovabb, tovabb_be) = mpsc::channel::<()>();
        let tovabb_be = Mutex::new(tovabb_be);
        let hivasok = Arc::new(AtomicUsize::new(0));
        let szamlalo = Arc::clone(&hivasok);
        let megallasok = megallasok.to_vec();
        let besorolo: Besorolo = Arc::new(move |ut: &Path| {
            let sorszam = szamlalo.fetch_add(1, Ordering::SeqCst) + 1;
            if megallasok.contains(&sorszam) {
                let _ = megallt_ki.send(sorszam);
                if let Ok(be) = tovabb_be.lock() {
                    let _ = be.recv_timeout(VARAKOZAS);
                }
            }
            valasz(ut)
        });
        let kapu = Self {
            hivasok,
            megallt,
            tovabb,
        };
        (kapu, besorolo)
    }

    /// Megvárja, hogy a besorolás a következő megállási pontnál álljon.
    pub(crate) fn megallasra_var(&self) -> Result<usize, String> {
        self.megallt
            .recv_timeout(VARAKOZAS)
            .map_err(|hiba| format!("a besorolás nem jutott el a megállásig: {hiba}"))
    }

    /// Várakozás nélkül: elérte-e a besorolás a következő megállási pontot.
    pub(crate) fn megallt_e(&self) -> bool {
        self.megallt.try_recv().is_ok()
    }

    pub(crate) fn tovabb(&self) -> Result<(), String> {
        self.tovabb.send(()).map_err(|hiba| hiba.to_string())
    }

    pub(crate) fn hivasok(&self) -> usize {
        self.hivasok.load(Ordering::SeqCst)
    }
}

pub(crate) fn piros(_: &Path) -> Option<Vec<String>> {
    Some(vec!["red".to_string()])
}

fn masodik_olvashatatlan(ut: &Path) -> Option<Vec<String>> {
    if ut.ends_with("kep-01.png") {
        None
    } else {
        piros(ut)
    }
}

struct Proba {
    gyoker: PathBuf,
    keptar: PathBuf,
    index_ut: PathBuf,
}

impl Drop for Proba {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.gyoker);
    }
}

impl Proba {
    fn uj(nev: &str, darab: usize) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("pr-455-{nev}-{}", std::process::id()));
        let keptar = gyoker.join("keptar");
        std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
        let index_ut = gyoker.join("index.sqlite");
        let proba = Self {
            gyoker,
            keptar,
            index_ut,
        };
        for sorszam in 0..darab {
            proba.ir(&format!("kep-{sorszam:02}.png"))?;
        }
        proba.indexel()?;
        Ok(proba)
    }

    fn ir(&self, nev: &str) -> Result<(), String> {
        std::fs::write(self.keptar.join(nev), b"teszt").map_err(|h| h.to_string())
    }

    fn indexel(&self) -> Result<(), String> {
        let _sor = index_sor::sorra_var(&self.index_ut);
        Index::megnyit(&self.index_ut)
            .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&self.keptar)))
            .map(|_| ())
            .map_err(|h| h.to_string())
    }

    fn haladas(&self) -> Result<(u64, u64), String> {
        Index::megnyit(&self.index_ut)
            .and_then(|mut index| index.szinindex_haladas())
            .map_err(|h| h.to_string())
    }

    fn indit(&self, besorolo: Besorolo) -> Result<(SzinindexMunkas, Receiver<Eredmeny>), String> {
        let (ki, be) = mpsc::channel();
        let munkas =
            indit_szinindex(self.index_ut.clone(), besorolo, ki).ok_or("a munkás nem indult el")?;
        Ok((munkas, be))
    }
}

/// A munkás haladásjelzései a végéig.
fn vegig(be: &Receiver<Eredmeny>) -> Result<Vec<(u64, u64)>, String> {
    let mut haladasok = Vec::new();
    loop {
        match be.recv_timeout(VARAKOZAS).map_err(|h| h.to_string())? {
            Eredmeny::Szinindex(SzinindexJel::Haladas { kesz, osszes }) => {
                haladasok.push((kesz, osszes));
            }
            Eredmeny::Szinindex(SzinindexJel::Vege) => return Ok(haladasok),
            _ => return Err("váratlan üzenet".to_string()),
        }
    }
}

#[test]
fn a_leallitas_koteghataron_all_meg_a_megkezdett_koteg_mentodik() -> Result<(), String> {
    let proba = Proba::uj("megallas", 60)?;
    let (kapu, besorolo) = Kapu::uj(&[1], piros);
    let (munkas, be) = proba.indit(besorolo)?;
    kapu.megallasra_var()?;

    munkas.megallit();
    kapu.tovabb()?;

    assert_eq!(vegig(&be)?, [(0, 60), (25, 60)]);
    assert_eq!(kapu.hivasok(), 25, "a megkezdett köteg végigfut");
    assert_eq!(proba.haladas()?, (25, 60));
    Ok(())
}

#[test]
fn leallitas_nelkul_kotegenkent_halad_a_vegeig() -> Result<(), String> {
    let proba = Proba::uj("vegig", 60)?;
    let (kapu, besorolo) = Kapu::uj(&[], piros);
    let (_munkas, be) = proba.indit(besorolo)?;

    assert_eq!(vegig(&be)?, [(0, 60), (25, 60), (50, 60), (60, 60)]);
    assert_eq!(kapu.hivasok(), 60);
    assert_eq!(proba.haladas()?, (60, 60));
    Ok(())
}

#[test]
fn a_dekodolas_alatt_a_kozos_indexsor_szabad() -> Result<(), String> {
    let proba = Proba::uj("indexsor", 3)?;
    let (kapu, besorolo) = Kapu::uj(&[1], piros);
    let (_munkas, be) = proba.indit(besorolo)?;
    kapu.megallasra_var()?;

    let (kesz_ki, kesz_be) = mpsc::channel();
    let index_ut = proba.index_ut.clone();
    std::thread::spawn(move || {
        let _sor = index_sor::sorra_var(&index_ut);
        let _ = kesz_ki.send(());
    });
    let szabad = kesz_be.recv_timeout(Duration::from_secs(5));
    kapu.tovabb()?;

    assert!(szabad.is_ok(), "a besorolás a közös indexsort fogva tartja");
    vegig(&be)?;
    Ok(())
}

#[test]
fn az_olvashatatlan_kep_nem_porgeti_a_munkast() -> Result<(), String> {
    let proba = Proba::uj("olvashatatlan", 3)?;
    let (kapu, besorolo) = Kapu::uj(&[], masodik_olvashatatlan);
    let (_munkas, be) = proba.indit(besorolo)?;

    assert_eq!(vegig(&be)?.last(), Some(&(2, 3)));
    assert_eq!(kapu.hivasok(), 3, "egy futásban minden kép egyszer");
    assert_eq!(proba.haladas()?, (2, 3), "a következő futás újra próbálja");
    Ok(())
}

#[test]
fn a_futas_kozben_erkezett_kepet_is_besorolja() -> Result<(), String> {
    let proba = Proba::uj("uj-kep", 2)?;
    let (kapu, besorolo) = Kapu::uj(&[1], piros);
    let (_munkas, be) = proba.indit(besorolo)?;
    kapu.megallasra_var()?;

    proba.ir("kep-uj.png")?;
    proba.indexel()?;
    kapu.tovabb()?;

    assert_eq!(vegig(&be)?.last(), Some(&(3, 3)));
    assert_eq!(proba.haladas()?, (3, 3));
    Ok(())
}
