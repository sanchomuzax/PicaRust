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
use std::sync::atomic::{AtomicBool, AtomicUsize};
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

/// A görbe forrása gyorstár kulcsa: út, módosítás ideje, méret, teljes felbontás (#716).
type GorbeForrasKulcs = (std::path::PathBuf, Option<std::time::SystemTime>, u64, bool);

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

/// Egy görbe kérése: a kirajzolt kép fotója, verziója és lánca.
struct GorbeKeres {
    id: usize,
    verzio: u64,
    eredeti: Elonezet,
    lanc: String,
    crop: Option<String>,
}

/// Egyszerre egy görbe számolódik; mögötte csak a legfrissebb kérés vár (#716).
#[derive(Default)]
struct GorbeSor {
    fut: bool,
    /// A legnagyobb verzió, amelyre már kértek görbét: a késve befejeződő régebbi kép
    /// görbéje nem írhatja felül az újabbét.
    legutobb: u64,
    varakozo: Option<GorbeKeres>,
}

/// Az üres görbe képe: olvashatatlan forrásnál és összeomlás esetén a PicasaPy is ezt adja (#716).
fn ures_gorbe() -> Pixelek {
    crate::hisztogram::Hisztogram::szamol(&Pixelek {
        szel: 0,
        mag: 0,
        rgb: Vec::new(),
    })
    .kep()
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
    /// A görbe saját tára (#716): a két előnézeti tárat nem üríti, bezáráskor üresre cserélődik.
    tar_gorbe: Mutex<Arc<Reszeredmenyek>>,
    pub(super) kepernyo_meret_cache: KepernyoMeretCache,
    /// A görbe fájlból dekódolt forrásának gyorstára (#716).
    gorbe_forras: Mutex<Option<(GorbeForrasKulcs, Elonezet)>>,
    /// Az ürítések sorszáma: a bezárás előtt indult dekódolás nem írhatja vissza a forrást (#716).
    gorbe_uritesek: AtomicU64,
    gorbe_sor: Mutex<GorbeSor>,
    #[cfg(test)]
    kapuk: Mutex<VecDeque<(Receiver<()>, Sender<()>)>>,
    /// A görbe számolása előtti tesztkapu (#716).
    #[cfg(test)]
    gorbe_kapuk: Mutex<VecDeque<(Receiver<()>, Sender<()>)>>,
    /// Próbához: a következő görbeszámolás összeomlik (#716).
    #[cfg(test)]
    gorbe_osszeomlas: AtomicBool,
    /// Próbához: a következő előnézet számolása összeomlik (#951).
    #[cfg(test)]
    render_osszeomlas: AtomicBool,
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
            tar_gorbe: Mutex::new(Arc::new(Reszeredmenyek::uj(128 * 1024 * 1024))),
            kepernyo_meret_cache: KepernyoMeretCache::default(),
            gorbe_forras: Mutex::new(None),
            gorbe_uritesek: AtomicU64::new(0),
            gorbe_sor: Mutex::new(GorbeSor::default()),
            #[cfg(test)]
            kapuk: Mutex::new(VecDeque::new()),
            #[cfg(test)]
            gorbe_kapuk: Mutex::new(VecDeque::new()),
            #[cfg(test)]
            gorbe_osszeomlas: AtomicBool::new(false),
            #[cfg(test)]
            render_osszeomlas: AtomicBool::new(false),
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
            #[cfg(test)]
            assert!(
                !self.render_osszeomlas.swap(false, Ordering::SeqCst),
                "próbához kért összeomlás"
            );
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
        // a görbe nem jár a képpel: külön eredményben megy utána (#716)
        let kuld = |kep, figyelmeztetes| {
            self.eredmeny_ki
                .send(Eredmeny::SzerkesztoKep {
                    id,
                    verzio,
                    kep,
                    figyelmeztetes,
                    hisztogram: None,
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
                // a kész kép azonnal kimegy, hogy csúszka és korong húzásakor ne várjon a
                // görbe forrásán futó láncra (#716)
                if !kuld(Ok(kep), figyelmeztetes) {
                    return false;
                }
                self.gorbe_kerese(GorbeKeres {
                    id,
                    verzio,
                    eredeti,
                    lanc,
                    crop,
                })
            }
            Err(_) => kuld(Err(szerkeszto_tar::OSSZEOMLOTT.to_owned()), None),
        }
    }

    fn gorbe_zar(&self) -> MutexGuard<'_, GorbeSor> {
        self.gorbe_sor
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// A kirajzolt kép görbéje. Az elkezdett görbét az újabb húzási lépés nem szakítja meg, így a
    /// doboz folyamatos húzásnál is követi a képet; utána a legfrissebb kérés következik, ezért a
    /// végén mindig az utolsó kép görbéje marad. Hamis, ha már nincs kinek küldeni.
    fn gorbe_kerese(&self, keres: GorbeKeres) -> bool {
        {
            let mut sor = self.gorbe_zar();
            if keres.verzio <= sor.legutobb {
                return true;
            }
            sor.legutobb = keres.verzio;
            sor.varakozo = Some(keres);
            if sor.fut {
                return true;
            }
            sor.fut = true;
        }
        loop {
            let keres = {
                let mut sor = self.gorbe_zar();
                let Some(keres) = sor.varakozo.take() else {
                    sor.fut = false;
                    return true;
                };
                keres
            };
            #[cfg(test)]
            if let Some((feloldas, elert)) = self
                .gorbe_kapuk
                .lock()
                .ok()
                .and_then(|mut kapuk| kapuk.pop_front())
            {
                let _ = elert.send(());
                let _ = feloldas.recv();
            }
            let GorbeKeres { id, verzio, .. } = keres;
            // csak másik kép kérése teszi feleslegessé
            let megszakit = || {
                let sor = self.gorbe_zar();
                sor.varakozo.as_ref().is_some_and(|uj| uj.id != id)
            };
            let gorbe = self.gorbe(
                &keres.eredeti,
                &keres.lanc,
                keres.crop.as_deref(),
                &megszakit,
            );
            let Some(gorbe) = gorbe else { continue };
            let eredmeny = Eredmeny::SzerkesztettGorbe { id, verzio, gorbe };
            if self.eredmeny_ki.send(eredmeny).is_err() {
                self.gorbe_zar().fut = false;
                return false;
            }
        }
    }

    /// A hisztogram görbéje minden előnézeti kérésnél újraszámolódik, ahogy a PicasaPy élő
    /// előnézete minden `register` hívásnál (`edit_preview.py`). A forrása a fotó fájlból
    /// dekódolt, legfeljebb 2560 képpontos (`fullres` láncnál teljes) kép, nem a képterülethez
    /// kicsinyített eredeti, így az ablak méretétől független (#716). `None`, ha közben
    /// másik kép jött; összeomlás esetén üres görbe jár, naplóba írt sorral, hogy a dobozban ne a régi
    /// görbe maradjon, és a szál ekkor is él tovább.
    fn gorbe(
        &self,
        eredeti: &Elonezet,
        lanc: &str,
        crop: Option<&str>,
        megszakit: &dyn Fn() -> bool,
    ) -> Option<Pixelek> {
        match catch_unwind(AssertUnwindSafe(|| {
            self.gorbe_szamolasa(eredeti, lanc, crop, megszakit)
        })) {
            Ok(gorbe) => gorbe,
            Err(_) => {
                crate::naplo("a görbe számolása váratlanul leállt");
                Some(ures_gorbe())
            }
        }
    }

    /// A néző bezárásakor a görbe forrása és saját tára is ürül (#716): a teljes
    /// felbontású forrás nem marad a memóriában. A futó számolás a saját példányát tartja.
    pub(super) fn gorbe_tar_uritese(&self) {
        self.gorbe_uritesek.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut tarolt) = self.gorbe_forras.lock() {
            *tarolt = None;
        }
        if let Ok(mut tar) = self.tar_gorbe.lock() {
            *tar = Arc::new(Reszeredmenyek::uj(128 * 1024 * 1024));
        }
    }

    /// Próbához: a görbe forrásának mérete, ha a gyorstárban áll (#716).
    #[cfg(test)]
    pub(super) fn gorbe_forras_merete(&self) -> Option<(u32, u32)> {
        self.gorbe_forras
            .lock()
            .ok()
            .and_then(|tarolt| tarolt.as_ref().map(|(_, forras)| forras.kep.dimensions()))
    }

    /// A lánc a görbe saját tárából fut, így a két előnézeti tár állapotait nem szorítja ki.
    fn gorbe_szamolasa(
        &self,
        eredeti: &Elonezet,
        lanc: &str,
        crop: Option<&str>,
        megszakit: &dyn Fn() -> bool,
    ) -> Option<Pixelek> {
        #[cfg(test)]
        assert!(
            !self.gorbe_osszeomlas.swap(false, Ordering::SeqCst),
            "próbához kért összeomlás"
        );
        let kep = match self.gorbe_forrasa(eredeti, lanc, crop) {
            Some(forras) => {
                let tar = self
                    .tar_gorbe
                    .lock()
                    .map(|tar| Arc::clone(&tar))
                    .unwrap_or_else(|hiba| Arc::clone(&hiba.into_inner()));
                let szamolt =
                    szerkeszto_tar::szamol(&tar, &forras.kep, lanc, crop, forras.arany, megszakit)?;
                Pixelek::from((*szamolt.kep).clone())
            }
            // olvashatatlan forrásnál a PicasaPy üres görbét ad (`EMPTY_HISTOGRAM`)
            None => return Some(ures_gorbe()),
        };
        Some(crate::hisztogram::Hisztogram::szamol(&kep).kep())
    }

    /// A görbe forrása; `None`, ha a fotó fájlja nem dekódolható. Fájl nélküli képnél az
    /// eredeti a forrás.
    fn gorbe_forrasa(
        &self,
        eredeti: &Elonezet,
        lanc: &str,
        crop: Option<&str>,
    ) -> Option<Elonezet> {
        let doboz = crate::munkasok::gorbe_doboz(lanc, crop);
        let Some(foto) = &eredeti.foto else {
            return Some(eredeti.kepernyo_mereture(doboz.0, doboz.1));
        };
        // a módosítás ideje és a méret is a kulcsban: ugyanarra az útra írt új kép nem kapja a
        // régi forrás görbéjét; metaadat nélkül nincs gyorstár, csak dekódolás
        let kulcs = std::fs::metadata(foto).ok().map(|adat| {
            let teljes = doboz.0 == u32::MAX;
            (foto.clone(), adat.modified().ok(), adat.len(), teljes)
        });
        if let (Some(kulcs), Ok(tarolt)) = (&kulcs, self.gorbe_forras.lock()) {
            if let Some((_, forras)) = tarolt.as_ref().filter(|(regi, _)| regi == kulcs) {
                return Some(forras.clone());
            }
        }
        // a dekódolás nem a zár alatt fut; ha közben bezárás ürített, a forrás nem kerül vissza
        let uritesek = self.gorbe_uritesek.load(Ordering::SeqCst);
        let forras = crate::munkasok::dekodolt_forras(foto, doboz).ok()?;
        if self.gorbe_uritesek.load(Ordering::SeqCst) == uritesek {
            if let (Some(kulcs), Ok(mut tarolt)) = (kulcs, self.gorbe_forras.lock()) {
                *tarolt = Some((kulcs, forras.clone()));
            }
        }
        Some(forras)
    }

    #[cfg(test)]
    pub(super) fn teszt_kaput_beallit(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        if let Ok(mut kapuk) = self.kapuk.lock() {
            kapuk.push_back((feloldas, elert));
        }
    }

    #[cfg(test)]
    pub(super) fn teszt_gorbe_kaput_beallit(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        if let Ok(mut kapuk) = self.gorbe_kapuk.lock() {
            kapuk.push_back((feloldas, elert));
        }
    }

    #[cfg(test)]
    pub(super) fn teszt_render_osszeomlast_ker(&self) {
        self.render_osszeomlas.store(true, Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(super) fn teszt_gorbe_osszeomlast_ker(&self) {
        self.gorbe_osszeomlas.store(true, Ordering::SeqCst);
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
