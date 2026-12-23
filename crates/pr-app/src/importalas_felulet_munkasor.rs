//! Az importálás panel képdekódolásainak sora (#629): egyszerre legfeljebb a megadott számú szál
//! dolgozik, így egy több ezer képes kártya sem indít képenként egy szálat.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

type Munka = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Sor {
    varakozok: VecDeque<Munka>,
    szalak: usize,
}

/// Korlátos szálszámú sor; a szálak a sor kiürülésekor leállnak.
pub(super) struct Munkasor {
    sor: Arc<Mutex<Sor>>,
    legtobb_szal: usize,
}

fn zarol(sor: &Mutex<Sor>) -> MutexGuard<'_, Sor> {
    sor.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Munkasor {
    pub(super) fn uj(legtobb_szal: usize) -> Self {
        Self {
            sor: Arc::default(),
            legtobb_szal: legtobb_szal.max(1),
        }
    }

    /// A munka a sor végére kerül, és ha van szabad hely, új szál indul rá.
    pub(super) fn hozzaad(&self, munka: impl FnOnce() + Send + 'static) {
        let mut sor = zarol(&self.sor);
        sor.varakozok.push_back(Box::new(munka));
        if sor.szalak >= self.legtobb_szal {
            return;
        }
        let kozos = Arc::clone(&self.sor);
        let inditas = std::thread::Builder::new()
            .name("picarust-import-kep".to_owned())
            .spawn(move || dolgozik(&kozos));
        match inditas {
            Ok(_) => sor.szalak += 1,
            // a munka a sorban marad: a futó szálak vagy a következő kérés viszi el
            Err(hiba) => crate::naplo(&format!("import: a képszál nem indult: {hiba}")),
        }
    }

    /// A még el nem kezdett munkákat eldobja (új forrás vagy új kép jött).
    pub(super) fn urit(&self) {
        zarol(&self.sor).varakozok.clear();
    }
}

fn dolgozik(sor: &Mutex<Sor>) {
    loop {
        let munka = {
            let mut sor = zarol(sor);
            let Some(munka) = sor.varakozok.pop_front() else {
                sor.szalak = sor.szalak.saturating_sub(1);
                return;
            };
            munka
        };
        // egy hibás képfájl összeomlása nem viheti el a sor szálát
        if catch_unwind(AssertUnwindSafe(munka)).is_err() {
            crate::naplo("import: egy kép dekódolása összeomlott");
        }
    }
}

#[cfg(test)]
mod tesztek {
    use super::Munkasor;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    const VARAKOZAS: Duration = Duration::from_secs(20);

    #[test]
    fn egyszerre_legfeljebb_a_megadott_szamu_munka_fut_es_mind_elkeszul() -> Result<(), String> {
        let sor = Munkasor::uj(2);
        let (fut, csucs) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (ki, be) = mpsc::channel();
        for sorszam in 0..40_usize {
            let (fut, csucs, ki) = (Arc::clone(&fut), Arc::clone(&csucs), ki.clone());
            sor.hozzaad(move || {
                csucs.fetch_max(fut.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(3));
                fut.fetch_sub(1, Ordering::SeqCst);
                let _ = ki.send(sorszam);
            });
        }
        let mut keszek = (0..40)
            .map(|_| be.recv_timeout(VARAKOZAS).map_err(|hiba| hiba.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        keszek.sort_unstable();
        assert_eq!(keszek, (0..40).collect::<Vec<_>>());
        assert_eq!(csucs.load(Ordering::SeqCst), 2);
        Ok(())
    }

    #[test]
    fn az_osszeomlo_munka_utan_is_halad_a_sor_es_az_urites_eldobja_a_varakozokat(
    ) -> Result<(), String> {
        let sor = Munkasor::uj(1);
        let (ki, be) = mpsc::channel();
        sor.hozzaad(|| std::panic::resume_unwind(Box::new("tesztpanik")));
        let elso = ki.clone();
        let (enged, var) = mpsc::channel::<()>();
        sor.hozzaad(move || {
            let _ = elso.send("elkezdett");
            let _ = var.recv_timeout(VARAKOZAS);
        });
        assert_eq!(be.recv_timeout(VARAKOZAS), Ok("elkezdett"));

        let eldobott = ki.clone();
        sor.hozzaad(move || {
            let _ = eldobott.send("eldobott");
        });
        sor.urit();
        sor.hozzaad(move || {
            let _ = ki.send("utolso");
        });
        enged.send(()).map_err(|hiba| hiba.to_string())?;
        assert_eq!(be.recv_timeout(VARAKOZAS), Ok("utolso"));
        Ok(())
    }
}
