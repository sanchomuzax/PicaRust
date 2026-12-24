//! A szerkesztő előnézetének render szálai (#546, #658).
//!
//! Egyszerre egy várakozó kérés van: az újabb felülírja a régebbit. A szálak száma rugalmas: ha
//! minden szál foglalt (egy megkezdett lépés nem szakítható meg), az új kérés új szálat kap a
//! felső határig, így a legutóbbi kérés nem ragad a régiek mögé. Az elavult számolás a
//! megkezdett lépése után leáll; amit addig kiszámolt, a részeredmény-tárban marad.

use crate::munkasok::Eredmeny;
use crate::szerkeszto::Elonezet;
use crate::szerkeszto_tar::{self, Szamolt};
use image::RgbImage;
use pr_render::reszeredmeny::Reszeredmenyek;
use pr_thumbs::belyegkep::Pixelek;
#[cfg(test)]
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(test)]
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

/// Ennyi szál marad meg tétlenül is.
const ALAP_SZALAK: usize = 2;
/// Ennél több szál akkor sem indul, ha mind foglalt.
const LEGTOBB_SZAL: usize = 4;
/// A többletszál ennyi tétlenség után kilép.
const TOBBLET_TURELEM: Duration = Duration::from_secs(5);

pub(super) struct RenderMunka {
    pub(super) id: usize,
    pub(super) verzio: u64,
    pub(super) eredeti: Elonezet,
    pub(super) lanc: String,
    pub(super) crop: Option<String>,
    pub(super) kepernyo_meret: Option<(u32, u32)>,
}

#[derive(Default)]
pub(super) struct KepernyoMeretCache {
    bejegyzes: Mutex<Option<Arc<KepernyoCacheElem>>>,
    #[cfg(test)]
    kicsinyitesek: AtomicUsize,
}

struct KepernyoCacheElem {
    forras: Arc<RgbImage>,
    celmeret: (u32, u32),
    kicsinyitett: OnceLock<Elonezet>,
}

impl KepernyoMeretCache {
    pub(super) fn kicsinyitett(&self, eredeti: &Elonezet, celmeret: (u32, u32)) -> Elonezet {
        self.kicsinyitett_muvelettel(eredeti, celmeret, || {
            eredeti.kepernyo_mereture(celmeret.0, celmeret.1)
        })
    }

    pub(super) fn kicsinyitett_muvelettel(
        &self,
        eredeti: &Elonezet,
        celmeret: (u32, u32),
        kicsinyit: impl FnOnce() -> Elonezet,
    ) -> Elonezet {
        if celmeret == eredeti.kep.dimensions() {
            return eredeti.clone();
        }
        let elem = if let Ok(mut cache) = self.bejegyzes.lock() {
            if let Some(elem) = cache
                .as_ref()
                .filter(|elem| elem.celmeret == celmeret && Arc::ptr_eq(&elem.forras, &eredeti.kep))
            {
                Arc::clone(elem)
            } else {
                let elem = Arc::new(KepernyoCacheElem {
                    forras: Arc::clone(&eredeti.kep),
                    celmeret,
                    kicsinyitett: OnceLock::new(),
                });
                *cache = Some(Arc::clone(&elem));
                elem
            }
        } else {
            return eredeti.kepernyo_mereture(celmeret.0, celmeret.1);
        };

        elem.kicsinyitett
            .get_or_init(|| {
                #[cfg(test)]
                self.kicsinyitesek.fetch_add(1, Ordering::Relaxed);
                kicsinyit()
            })
            .clone()
    }

    #[cfg(test)]
    pub(super) fn kicsinyitesek(&self) -> usize {
        self.kicsinyitesek.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
pub(crate) type RenderMeret = (u32, u32);
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct RenderBefejezve {
    pub(crate) verzio: u64,
    pub(crate) meret: Option<RenderMeret>,
}

#[derive(Default)]
struct SorAllapot {
    varakozo: Option<(u64, RenderMunka)>,
    tetlen: usize,
    szalak: usize,
    zarva: bool,
}

/// A render szálak közös sora.
pub(super) struct RenderSor {
    allapot: Mutex<SorAllapot>,
    jel: Condvar,
    /// A legutóbb beadott kérés sorszáma: akinek a sajátja kisebb, az elavult.
    legfrissebb: AtomicU64,
    eredmeny_ki: Sender<Eredmeny>,
    tar_teljes: Arc<Reszeredmenyek>,
    tar_kepernyo: Arc<Reszeredmenyek>,
    /// A görbe saját tára (#716): a két előnézeti tárat nem üríti.
    tar_gorbe: Arc<Reszeredmenyek>,
    pub(super) kepernyo_meret_cache: KepernyoMeretCache,
    /// A görbe forrásának kicsinyítése külön gyorstárban áll, hogy ne szorítsa ki a
    /// képernyőméretű előnézet forrását (#716).
    gorbe_meret_cache: KepernyoMeretCache,
    /// A fotó fájlból dekódolt, legfeljebb 2560 képpontos görbe forrása gyorstára (#716).
    gorbe_forras: Mutex<Option<(std::path::PathBuf, Elonezet)>>,
    #[cfg(test)]
    kapuk: Mutex<VecDeque<(Receiver<()>, Sender<()>)>>,
    #[cfg(test)]
    elkeszult: Mutex<Vec<RenderBefejezve>>,
}

/// A sor felületi oldala: az utolsó példány eldobásakor a szálak kilépnek.
pub(super) struct RenderFogantyu(pub(super) Arc<RenderSor>);

impl Drop for RenderFogantyu {
    fn drop(&mut self) {
        self.0.zar().zarva = true;
        self.0.jel.notify_all();
    }
}

impl RenderSor {
    pub(super) fn uj(
        eredmeny_ki: Sender<Eredmeny>,
        tar_teljes: Arc<Reszeredmenyek>,
        tar_kepernyo: Arc<Reszeredmenyek>,
    ) -> Arc<Self> {
        Arc::new(Self {
            allapot: Mutex::new(SorAllapot::default()),
            jel: Condvar::new(),
            legfrissebb: AtomicU64::new(0),
            eredmeny_ki,
            tar_teljes,
            tar_kepernyo,
            tar_gorbe: Arc::new(Reszeredmenyek::uj(128 * 1024 * 1024)),
            kepernyo_meret_cache: KepernyoMeretCache::default(),
            gorbe_meret_cache: KepernyoMeretCache::default(),
            gorbe_forras: Mutex::new(None),
            #[cfg(test)]
            kapuk: Mutex::new(VecDeque::new()),
            #[cfg(test)]
            elkeszult: Mutex::new(Vec::new()),
        })
    }

    fn zar(&self) -> MutexGuard<'_, SorAllapot> {
        self.allapot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Új kérés: a még el nem kezdett régebbit felülírja, a futókat elavulttá teszi.
    pub(super) fn kuld(self: &Arc<Self>, munka: RenderMunka) {
        let mut allapot = self.zar();
        let sorszam = self.legfrissebb.load(Ordering::SeqCst) + 1;
        self.legfrissebb.store(sorszam, Ordering::SeqCst);
        allapot.varakozo = Some((sorszam, munka));
        if allapot.tetlen == 0 && allapot.szalak < LEGTOBB_SZAL {
            allapot.szalak += 1;
            let sor = Arc::clone(self);
            std::thread::spawn(move || sor.szal());
        }
        drop(allapot);
        self.jel.notify_one();
    }

    fn szal(self: Arc<Self>) {
        crate::prioritas::sajat_szal(crate::prioritas::ELONEZET);
        while let Some((sorszam, munka)) = self.kovetkezo() {
            if !self.feldolgoz(sorszam, munka) {
                let mut allapot = self.zar();
                allapot.szalak = allapot.szalak.saturating_sub(1);
                return;
            }
        }
    }

    /// A következő kérés; `None`, ha a sor bezárult vagy a többletszálra nincs szükség. A kilépő
    /// szál itt, a zár alatt veszi ki magát a számlálóból.
    fn kovetkezo(&self) -> Option<(u64, RenderMunka)> {
        let mut allapot = self.zar();
        loop {
            if let Some(munka) = allapot.varakozo.take() {
                return Some(munka);
            }
            if allapot.zarva {
                allapot.szalak = allapot.szalak.saturating_sub(1);
                return None;
            }
            allapot.tetlen += 1;
            let (uj, lejart) = if allapot.szalak > ALAP_SZALAK {
                self.jel
                    .wait_timeout(allapot, TOBBLET_TURELEM)
                    .map(|(uj, ido)| (uj, ido.timed_out()))
                    .unwrap_or_else(|hiba| (hiba.into_inner().0, false))
            } else {
                let uj = self.jel.wait(allapot);
                (uj.unwrap_or_else(PoisonError::into_inner), false)
            };
            allapot = uj;
            allapot.tetlen = allapot.tetlen.saturating_sub(1);
            if lejart && allapot.varakozo.is_none() && allapot.szalak > ALAP_SZALAK {
                allapot.szalak -= 1;
                return None;
            }
        }
    }

    /// Kiszámolja és elküldi a kérés képét; hamis, ha már nincs kinek küldeni.
    fn feldolgoz(&self, sorszam: u64, munka: RenderMunka) -> bool {
        #[cfg(test)]
        if let Some((feloldas, elert)) = self
            .kapuk
            .lock()
            .ok()
            .and_then(|mut kapuk| kapuk.pop_front())
        {
            let _ = elert.send(());
            let _ = feloldas.recv();
        }
        let RenderMunka {
            id,
            verzio,
            eredeti,
            lanc,
            crop,
            kepernyo_meret,
        } = munka;
        let megszakit = || self.legfrissebb.load(Ordering::SeqCst) != sorszam;
        let szamolas = catch_unwind(AssertUnwindSafe(|| {
            let forras = kepernyo_meret.map_or_else(
                || eredeti.clone(),
                |meret| self.kepernyo_meret_cache.kicsinyitett(&eredeti, meret),
            );
            // a kicsinyítés nélküli képernyőméret ugyanaz a kép: a teljes tárból megy
            let tar = if Arc::ptr_eq(&forras.kep, &eredeti.kep) {
                &self.tar_teljes
            } else {
                &self.tar_kepernyo
            };
            szerkeszto_tar::szamol(
                tar,
                &forras.kep,
                &lanc,
                crop.as_deref(),
                forras.arany,
                &megszakit,
            )
        }));
        // a kép a kész görbéjével egy üzenetben megy ki, ahogy a PicasaPy is
        // egy munkában adja a kettőt (`edit_preview.py`)
        let kuld = |kep, figyelmeztetes, hisztogram| {
            self.eredmeny_ki
                .send(Eredmeny::SzerkesztoKep {
                    id,
                    verzio,
                    kep,
                    figyelmeztetes,
                    hisztogram,
                })
                .is_ok()
        };
        match szamolas {
            // elavult: az újabb kérés képe jön helyette
            Ok(None) => true,
            Ok(Some(Szamolt {
                kep,
                figyelmeztetes,
                ..
            })) => {
                let kep = Pixelek::from((*kep).clone());
                #[cfg(test)]
                if let Ok(mut elkeszult) = self.elkeszult.lock() {
                    elkeszult.push(RenderBefejezve {
                        verzio,
                        meret: Some((kep.szel, kep.mag)),
                    });
                }
                let gorbe = self.gorbe(&eredeti, &lanc, crop.as_deref(), &megszakit);
                // a kép és a rá vonatkozó üzenet együtt megy: az üzenet nélküli, sikeres kép
                // után a felület leveszi a korábbi előnézeti üzenetet a hibasávról
                kuld(Ok(kep), figyelmeztetes, gorbe)
            }
            Err(_) => crate::hisztogram::elonezet_kuldese(
                &self.eredmeny_ki,
                id,
                verzio,
                Err(szerkeszto_tar::OSSZEOMLOTT.to_owned()),
                None,
            ),
        }
    }

    /// A hisztogram görbéje minden előnézeti kérésnél újraszámolódik, ahogy a
    /// PicasaPy élő előnézete minden `register` hívásnál (`edit_preview.py`):
    /// panel nyitásakor, a korong és a csúszka húzásakor és elengedés után is.
    /// A forrása a fotó fájlból dekódolt, legfeljebb 2560 képpontos kép, ahogy a
    /// nyitási görbéje, nem a képterülethez kicsinyített eredeti, így a görbe
    /// az ablak méretétől független (#716). A forrás dekódolása gyorstárban
    /// áll, a lánc a görbe saját tárából fut, így a két előnézeti tár
    /// állapotait nem szorítja ki. Fájl nélküli képnél az eredeti a forrás,
    /// legfeljebb 2560 képpontos méretre kicsinyítve.
    fn gorbe(
        &self,
        eredeti: &Elonezet,
        lanc: &str,
        crop: Option<&str>,
        megszakit: &dyn Fn() -> bool,
    ) -> Option<Pixelek> {
        let forras = self.gorbe_forrasa(eredeti);
        let szamolt = catch_unwind(AssertUnwindSafe(|| {
            szerkeszto_tar::szamol(
                &self.tar_gorbe,
                &forras.kep,
                lanc,
                crop,
                forras.arany,
                megszakit,
            )
        }));
        szamolt.ok().flatten().map(|szamolt| {
            crate::hisztogram::Hisztogram::szamol(&Pixelek::from((*szamolt.kep).clone())).kep()
        })
    }

    fn gorbe_forrasa(&self, eredeti: &Elonezet) -> Elonezet {
        if let Some(foto) = &eredeti.foto {
            if let Ok(mut tarolt) = self.gorbe_forras.lock() {
                if let Some((ut, forras)) = tarolt.as_ref().filter(|(ut, _)| ut == foto) {
                    let _ = ut;
                    return forras.clone();
                }
                if let Ok(forras) = crate::munkasok::dekodolt_forras(foto, (2560, 2560)) {
                    *tarolt = Some((foto.clone(), forras.clone()));
                    return forras;
                }
            }
        }
        self.gorbe_meret_cache.kicsinyitett(eredeti, (2560, 2560))
    }

    #[cfg(test)]
    pub(super) fn teszt_kaput_beallit(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        if let Ok(mut kapuk) = self.kapuk.lock() {
            kapuk.push_back((feloldas, elert));
        }
    }

    #[cfg(test)]
    pub(super) fn elkeszult(&self) -> Vec<RenderBefejezve> {
        self.elkeszult
            .lock()
            .map_or_else(|_| Vec::new(), |elkeszult| elkeszult.clone())
    }

    #[cfg(test)]
    pub(super) fn szalak(&self) -> usize {
        self.zar().szalak
    }

    /// Igaz, ha nincs várakozó kérés, és minden szál tétlen: ebből tudja az állapotsor, hogy
    /// tart-e még az előnézet számolása.
    pub(super) fn tetlen(&self) -> bool {
        let allapot = self.zar();
        allapot.varakozo.is_none() && allapot.tetlen == allapot.szalak
    }
}
