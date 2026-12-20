//! A szerkesztő kép-renderelő és INI-író háttérszála (#546).

use crate::effekt_csempek::CsempeMunkas;
use crate::munkasok::{Eredmeny, Foto};
use crate::szerkeszto::Elonezet;
use image::RgbImage;
use pr_thumbs::belyegkep::Pixelek;
use std::path::PathBuf;
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(test)]
use std::sync::mpsc::Receiver;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[path = "szerkeszto_vorosszem_munkas.rs"]
mod vorosszem_munkas;
pub(crate) use vorosszem_munkas::*;

#[derive(Clone)]
struct RenderMunka {
    id: usize,
    verzio: u64,
    eredeti: Elonezet,
    lanc: String,
    crop: Option<String>,
    kepernyo_meret: Option<(u32, u32)>,
}

struct RenderKepernyoKulcs {
    id: usize,
    verzio: u64,
    eredeti: Arc<RgbImage>,
    lanc: String,
    crop: Option<String>,
    meret: (u32, u32),
}

impl PartialEq for RenderKepernyoKulcs {
    fn eq(&self, masik: &Self) -> bool {
        self.id == masik.id
            && self.verzio == masik.verzio
            && Arc::ptr_eq(&self.eredeti, &masik.eredeti)
            && self.lanc == masik.lanc
            && self.crop == masik.crop
            && self.meret == masik.meret
    }
}

impl Eq for RenderKepernyoKulcs {}

#[derive(Default)]
struct KepernyoMeretCache {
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
    fn kicsinyitett(&self, eredeti: &Elonezet, celmeret: (u32, u32)) -> Elonezet {
        self.kicsinyitett_muvelettel(eredeti, celmeret, || {
            eredeti.kepernyo_mereture(celmeret.0, celmeret.1)
        })
    }

    fn kicsinyitett_muvelettel(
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
    fn kicsinyitesek(&self) -> usize {
        self.kicsinyitesek.load(Ordering::Relaxed)
    }
}

struct MentesMunka {
    id: usize,
    foto: PathBuf,
    mentes_sorszam: u64,
    lanc: String,
    crop: Option<String>,
}

/// A pipetta mintavétele: a látogatás előtti lánc képén a normált pont területátlaga (#551).
pub(crate) struct MintaKeres {
    pub(crate) id: usize,
    pub(crate) foto: PathBuf,
    pub(crate) alap: String,
    /// A szerkesztő mintagenerációja a kéréskor; a válasz csak ezzel együtt érvényes.
    pub(crate) generacio: u64,
    pub(crate) eredeti: Elonezet,
    pub(crate) crop: Option<String>,
    pub(crate) nx: f64,
    pub(crate) ny: f64,
    pub(crate) param_index: Option<usize>,
}

/// A vágási javaslatok háttérkérése: a nyers forráskép és a fotó útvonala; az arcokat a háttérszál
/// olvassa a `.picasa.ini`-ből, hogy a felület szála ne végezzen lemezműveletet.
pub(crate) struct JavaslatKeres {
    pub(crate) id: usize,
    pub(crate) foto: PathBuf,
    /// A szerkesztő javaslat-sorszáma a kéréskor; a válasz csak ezzel együtt érvényes.
    pub(crate) sorszam: u64,
    pub(crate) kep: Arc<RgbImage>,
    /// A kért képarány; 0 vagy kisebb esetén a forráskép aránya.
    pub(crate) arany: f64,
}

#[cfg(test)]
type MentesTesztKapu = Arc<Mutex<Option<(Receiver<()>, Sender<()>)>>>;
#[cfg(test)]
type RenderTesztKapu = Arc<Mutex<Option<(Receiver<()>, Sender<()>)>>>;
#[cfg(test)]
pub(crate) type RenderMeret = (u32, u32);
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct RenderBefejezve {
    pub(crate) verzio: u64,
    pub(crate) meret: Option<RenderMeret>,
}
#[cfg(test)]
type RenderElkeszult = Arc<Mutex<Vec<RenderBefejezve>>>;

/// A mozgó csúszka renderelési kérései egy háttérszálon, mentések külön sorban futnak.
#[derive(Clone)]
pub(crate) struct SzerkesztoMunkas {
    render: Sender<RenderMunka>,
    render_kepernyo_kulcs: Arc<Mutex<Option<RenderKepernyoKulcs>>>,
    #[cfg(test)]
    kepernyo_meret_cache: Arc<KepernyoMeretCache>,
    mentes: Sender<MentesMunka>,
    minta: Sender<MintaKeres>,
    javaslat: Sender<JavaslatKeres>,
    vorosszem: Sender<VorosszemMunka>,
    modell: Arc<Mutex<PathBuf>>,
    #[cfg(test)]
    vorosszem_kapu: RenderTesztKapu,
    pub(crate) csempek: CsempeMunkas,
    mentes_fuggoben: Arc<MentesSzamlalo>,
    #[cfg(test)]
    mentes_kapu: MentesTesztKapu,
    #[cfg(test)]
    render_kapu: RenderTesztKapu,
    #[cfg(test)]
    render_meretek: Arc<Mutex<Vec<(u32, u32)>>>,
    #[cfg(test)]
    render_elkeszult: RenderElkeszult,
}

#[derive(Default)]
struct MentesSzamlalo {
    darab: Mutex<usize>,
    valtozas: Condvar,
}

impl MentesSzamlalo {
    fn befejez(&self) {
        if let Ok(mut darab) = self.darab.lock() {
            *darab = darab.saturating_sub(1);
            self.valtozas.notify_all();
        }
    }
}

impl SzerkesztoMunkas {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (render_ki, render_be) = mpsc::channel::<RenderMunka>();
        let (mentes_ki, mentes_be) = mpsc::channel::<MentesMunka>();
        #[cfg(test)]
        let mentes_kapu: MentesTesztKapu = Arc::new(Mutex::new(None));
        #[cfg(test)]
        let mentes_kapu_szalu = Arc::clone(&mentes_kapu);
        #[cfg(test)]
        let render_kapu: RenderTesztKapu = Arc::new(Mutex::new(None));
        #[cfg(test)]
        let render_meretek = Arc::new(Mutex::new(Vec::new()));
        #[cfg(test)]
        let render_elkeszult = Arc::new(Mutex::new(Vec::new()));
        let render_kepernyo_kulcs = Arc::new(Mutex::new(None));
        let kepernyo_meret_cache = Arc::new(KepernyoMeretCache::default());
        let mentes_fuggoben = Arc::new(MentesSzamlalo::default());
        let mentes_fuggoben_szalu = Arc::clone(&mentes_fuggoben);
        let render_eredmeny = eredmeny_ki.clone();
        let (minta_ki, minta_be) = mpsc::channel::<MintaKeres>();
        let minta_eredmeny = eredmeny_ki.clone();
        let csempek = CsempeMunkas::indit(eredmeny_ki.clone());
        let (javaslat_ki, javaslat_be) = mpsc::channel::<JavaslatKeres>();
        let javaslat_eredmeny = eredmeny_ki.clone();
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            while let Ok(mut munka) = javaslat_be.recv() {
                // csak a legutóbbi kérés számít: a korábbiak válasza úgyis érvénytelen lenne
                while let Ok(uj) = javaslat_be.try_recv() {
                    munka = uj;
                }
                let javaslatok = javaslatok_szamitasa(&munka);
                let kuldve = javaslat_eredmeny.send(Eredmeny::VagasJavaslatok {
                    id: munka.id,
                    foto: munka.foto,
                    sorszam: munka.sorszam,
                    javaslatok,
                });
                if kuldve.is_err() {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            while let Ok(munka) = minta_be.recv() {
                let minta = crate::finomhangolas_minta::minta_szin(
                    &munka.eredeti,
                    &munka.alap,
                    munka.crop.as_deref(),
                    munka.nx,
                    munka.ny,
                );
                let kuldve = minta_eredmeny.send(Eredmeny::SzerkesztoMinta {
                    id: munka.id,
                    foto: munka.foto,
                    alap: munka.alap,
                    generacio: munka.generacio,
                    minta,
                    param_index: munka.param_index,
                });
                if kuldve.is_err() {
                    break;
                }
            }
        });
        let (vorosszem_ki, vorosszem_be) = mpsc::channel::<VorosszemMunka>();
        let vorosszem_eredmeny = eredmeny_ki.clone();
        let modell = Arc::new(Mutex::new(alapertelmezett_modell()));
        let modell_szalu = Arc::clone(&modell);
        #[cfg(test)]
        let vorosszem_kapu: RenderTesztKapu = Arc::new(Mutex::new(None));
        #[cfg(test)]
        let vorosszem_kapu_szalu = Arc::clone(&vorosszem_kapu);
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            // A detektor a szálon töltődik be és marad meg: a felület szála
            // nem végez lemezműveletet, a modellút változása újratölt.
            let mut detektor: Option<(PathBuf, Option<pr_faces::arc::Detektor>)> = None;
            while let Ok(mut munka) = vorosszem_be.recv() {
                // csak a legutóbbi kérés számít: a korábbiak válasza úgyis érvénytelen lenne
                while let Ok(uj) = vorosszem_be.try_recv() {
                    munka = uj;
                }
                #[cfg(test)]
                if let Some((feloldas, elert)) = vorosszem_kapu_szalu
                    .lock()
                    .ok()
                    .and_then(|mut kapu| kapu.take())
                {
                    let _ = elert.send(());
                    let _ = feloldas.recv();
                }
                let modell_ut = modell_szalu
                    .lock()
                    .map_or_else(|_| alapertelmezett_modell(), |modell| modell.clone());
                if detektor
                    .as_ref()
                    .is_none_or(|(betoltott, _)| *betoltott != modell_ut)
                {
                    detektor = Some((
                        modell_ut.clone(),
                        pr_faces::arc::Detektor::betolt(&modell_ut).ok(),
                    ));
                }
                let eredmeny = vorosszem_szamitas(
                    &munka,
                    detektor
                        .as_mut()
                        .and_then(|(_, detektor)| detektor.as_mut()),
                );
                let kuldve = vorosszem_eredmeny.send(Eredmeny::VorosszemAuto {
                    id: munka.id,
                    foto: munka.foto,
                    sorszam: munka.keres.sorszam,
                    eredmeny,
                });
                if kuldve.is_err() {
                    break;
                }
            }
        });
        let render_be = Arc::new(Mutex::new(render_be));
        for _ in 0..2 {
            let render_be = Arc::clone(&render_be);
            let render_eredmeny = render_eredmeny.clone();
            #[cfg(test)]
            let render_kapu_szalu = Arc::clone(&render_kapu);
            #[cfg(test)]
            let render_elkeszult_szalu = Arc::clone(&render_elkeszult);
            let kepernyo_meret_cache = Arc::clone(&kepernyo_meret_cache);
            std::thread::spawn(move || {
                crate::prioritas::sajat_szal(crate::prioritas::ELONEZET);
                loop {
                    let fogadott = render_be.lock().ok().and_then(|be| be.recv().ok());
                    let Some(mut munka) = fogadott else { break };
                    // A másik renderelő a recv() alatt a zárat tartja; ne várjunk rá, mert
                    // akkor egyetlen függő kérésnél egyik szál sem jut el a renderelésig.
                    if let Ok(be) = render_be.try_lock() {
                        while let Ok(uj) = be.try_recv() {
                            munka = uj;
                        }
                    }
                    #[cfg(test)]
                    if let Some((feloldas, elert)) = render_kapu_szalu
                        .lock()
                        .ok()
                        .and_then(|mut kapu| kapu.take())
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
                    let eredeti = kepernyo_meret.map_or_else(
                        || eredeti.clone(),
                        |meret| kepernyo_meret_cache.kicsinyitett(&eredeti, meret),
                    );
                    let kep = crate::szerkeszto::render_vagassal(
                        &eredeti.kep,
                        &lanc,
                        crop.as_deref(),
                        eredeti.arany,
                    )
                    .map(Pixelek::from);
                    let hisztogram = kep
                        .as_ref()
                        .ok()
                        .map(crate::hisztogram::Hisztogram::szamol)
                        .map(|hisztogram| hisztogram.kep());
                    #[cfg(test)]
                    if let Ok(mut elkeszult) = render_elkeszult_szalu.lock() {
                        elkeszult.push(RenderBefejezve {
                            verzio,
                            meret: kep.as_ref().ok().map(|kep| (kep.szel, kep.mag)),
                        });
                    }
                    if render_eredmeny
                        .send(Eredmeny::SzerkesztoKep { id, verzio, kep })
                        .is_err()
                    {
                        break;
                    }
                    if let Some(kep) = hisztogram {
                        if render_eredmeny
                            .send(Eredmeny::SzerkesztoHisztogram { id, verzio, kep })
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            });
        }
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            while let Ok(munka) = mentes_be.recv() {
                #[cfg(test)]
                if let Some((feloldas, elert)) = mentes_kapu_szalu
                    .lock()
                    .ok()
                    .and_then(|mut kapu| kapu.take())
                {
                    let _ = elert.send(());
                    let _ = feloldas.recv();
                }
                let ini = munka.foto.parent().map(|mappa| mappa.join(".picasa.ini"));
                let szakasz = munka
                    .foto
                    .file_name()
                    .map(|nev| nev.to_string_lossy().into_owned());
                let eredmeny = match (ini, szakasz) {
                    (Some(ini), Some(szakasz)) => crate::szerkeszto::filters_mentese(
                        &ini,
                        &szakasz,
                        &munka.lanc,
                        munka.crop.as_deref(),
                    )
                    .map_err(|hiba| hiba.to_string()),
                    _ => Err("a kép elérési útjából nem állítható elő az ini-szakasz".to_owned()),
                };
                let ini = munka.foto.parent().map_or_else(
                    || PathBuf::from(".picasa.ini"),
                    |mappa| mappa.join(".picasa.ini"),
                );
                let elkuldve = eredmeny_ki
                    .send(Eredmeny::SzerkesztoMentes {
                        id: munka.id,
                        foto: munka.foto.clone(),
                        mentes_sorszam: munka.mentes_sorszam,
                        ini,
                        eredmeny,
                    })
                    .is_ok();
                mentes_fuggoben_szalu.befejez();
                if !elkuldve {
                    break;
                }
            }
        });
        Self {
            render: render_ki,
            mentes: mentes_ki,
            minta: minta_ki,
            javaslat: javaslat_ki,
            vorosszem: vorosszem_ki,
            modell,
            #[cfg(test)]
            vorosszem_kapu,
            csempek,
            mentes_fuggoben,
            #[cfg(test)]
            mentes_kapu,
            #[cfg(test)]
            render_kapu,
            #[cfg(test)]
            render_meretek,
            #[cfg(test)]
            render_elkeszult,
            render_kepernyo_kulcs,
            #[cfg(test)]
            kepernyo_meret_cache,
        }
    }

    pub(crate) fn render(
        &self,
        id: usize,
        verzio: u64,
        eredeti: Elonezet,
        lanc: String,
        crop: Option<String>,
    ) {
        self.render_belso(id, verzio, eredeti, lanc, crop, None);
    }

    pub(crate) fn render_kepernyomerettel(
        &self,
        id: usize,
        verzio: u64,
        eredeti: Elonezet,
        lanc: String,
        crop: Option<String>,
        meret: (u32, u32),
    ) {
        let kulcs = RenderKepernyoKulcs {
            id,
            verzio,
            eredeti: Arc::clone(&eredeti.kep),
            lanc: lanc.clone(),
            crop: crop.clone(),
            meret,
        };
        if let Ok(mut utolso) = self.render_kepernyo_kulcs.lock() {
            if utolso.as_ref() == Some(&kulcs) {
                return;
            }
            *utolso = Some(kulcs);
        }
        self.render_belso(id, verzio, eredeti, lanc, crop, Some(meret));
    }

    fn render_belso(
        &self,
        id: usize,
        verzio: u64,
        eredeti: Elonezet,
        lanc: String,
        crop: Option<String>,
        kepernyo_meret: Option<(u32, u32)>,
    ) {
        #[cfg(test)]
        if let Ok(mut meretek) = self.render_meretek.lock() {
            meretek.push(kepernyo_meret.map_or_else(
                || eredeti.kep.dimensions(),
                |(szel, mag)| eredeti.kepernyo_meret(szel, mag),
            ));
        }
        let _ = self.render.send(RenderMunka {
            id,
            verzio,
            eredeti,
            lanc,
            crop,
            kepernyo_meret,
        });
    }

    #[cfg(test)]
    pub(crate) fn render_meretek(&self) -> Vec<(u32, u32)> {
        self.render_meretek
            .lock()
            .map_or_else(|_| Vec::new(), |meretek| meretek.clone())
    }

    #[cfg(test)]
    pub(crate) fn render_elkeszult(&self) -> Vec<RenderBefejezve> {
        self.render_elkeszult
            .lock()
            .map_or_else(|_| Vec::new(), |elkeszult| elkeszult.clone())
    }

    #[cfg(test)]
    pub(crate) fn render_kicsinyitesek(&self) -> usize {
        self.kepernyo_meret_cache.kicsinyitesek()
    }

    /// A vágási javaslatok számítása a háttérszálon; a választ `Eredmeny::VagasJavaslatok` hozza.
    pub(crate) fn javaslatok(&self, keres: JavaslatKeres) {
        let _ = self.javaslat.send(keres);
    }

    /// A YuNet-modell útvonala a vörösszem-kereséshez; a háttérszál tölti be.
    pub(crate) fn modell_beallitasa(&self, modell: PathBuf) {
        if let Ok(mut tarolt) = self.modell.lock() {
            *tarolt = modell;
        }
    }

    /// A vörösszem-automatika háttérszálon; a választ `Eredmeny::VorosszemAuto` hozza.
    pub(crate) fn vorosszem(
        &self,
        id: usize,
        foto: PathBuf,
        keres: VorosszemKeres,
        eredeti: Elonezet,
    ) {
        let _ = self.vorosszem.send(VorosszemMunka {
            id,
            foto,
            keres,
            eredeti,
        });
    }

    /// A pipetta mintavétele a háttérszálon; a választ `Eredmeny::SzerkesztoMinta` hozza vissza.
    pub(crate) fn minta(&self, keres: MintaKeres) {
        let _ = self.minta.send(keres);
    }

    pub(crate) fn mentes(
        &self,
        id: usize,
        foto: &Foto,
        mentes_sorszam: u64,
        lanc: String,
        crop: Option<String>,
    ) {
        if let Ok(mut darab) = self.mentes_fuggoben.darab.lock() {
            *darab += 1;
        } else {
            return;
        }
        if self
            .mentes
            .send(MentesMunka {
                id,
                foto: foto.ut.clone(),
                mentes_sorszam,
                lanc,
                crop,
            })
            .is_err()
        {
            self.mentes_fuggoben.befejez();
        }
    }

    /// Kilépéskor megvárja a szerkesztési mentéseket a közös határidő végéig.
    pub(crate) fn varj_kilepeskor(&self, hatarido: Duration) -> Option<bool> {
        let Ok(mut darab) = self.mentes_fuggoben.darab.lock() else {
            return Some(false);
        };
        if *darab == 0 {
            return None;
        }
        let hatar = Instant::now() + hatarido;
        while *darab > 0 {
            let marad = hatar.saturating_duration_since(Instant::now());
            if marad.is_zero() {
                return Some(false);
            }
            let Ok((kovetkezo, eredmeny)) =
                self.mentes_fuggoben.valtozas.wait_timeout(darab, marad)
            else {
                return Some(false);
            };
            darab = kovetkezo;
            if eredmeny.timed_out() && *darab > 0 {
                return Some(false);
            }
        }
        Some(true)
    }

    #[cfg(test)]
    pub(crate) fn teszt_mentes_kaput_beallit(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        if let Ok(mut kapu) = self.mentes_kapu.lock() {
            *kapu = Some((feloldas, elert));
        }
    }

    #[cfg(test)]
    pub(crate) fn teszt_render_kaput_beallit(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        if let Ok(mut kapu) = self.render_kapu.lock() {
            *kapu = Some((feloldas, elert));
        }
    }

    #[cfg(test)]
    pub(crate) fn teszt_vorosszem_kaput_beallit(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        if let Ok(mut kapu) = self.vorosszem_kapu.lock() {
            *kapu = Some((feloldas, elert));
        }
    }
}

#[test]
fn tdd550_az_uj_renderkeres_nem_var_a_mar_futo_renderre() -> Result<(), String> {
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();
    let munkas = SzerkesztoMunkas::indit(eredmeny_ki);
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.teszt_render_kaput_beallit(feloldas_be, elert_ki);
    munkas.render(
        0,
        1,
        Elonezet::from(Arc::new(image::RgbImage::from_pixel(
            8,
            8,
            image::Rgb([20, 40, 60]),
        ))),
        String::new(),
        None,
    );
    elert_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| format!("az első render nem ért a tesztkapuhoz: {hiba}"))?;
    munkas.render(
        0,
        2,
        Elonezet::from(Arc::new(image::RgbImage::from_pixel(
            8,
            8,
            image::Rgb([60, 40, 20]),
        ))),
        String::new(),
        None,
    );
    let legfrissebb = eredmeny_be.recv_timeout(Duration::from_millis(750));
    let _ = feloldas_ki.send(());
    match legfrissebb {
        Ok(Eredmeny::SzerkesztoKep { verzio: 2, .. }) => Ok(()),
        Ok(Eredmeny::SzerkesztoKep { verzio, .. }) => Err(format!(
            "a futó render megelőzte a frissebb {verzio} verziót"
        )),
        Ok(_) => Err("nem a szerkesztő renderének eredménye érkezett".to_owned()),
        Err(hiba) => Err(format!(
            "a friss render megvárta a futó render végét: {hiba}"
        )),
    }
}

#[test]
fn tdd550_a_kepernyomeret_cache_azonos_kepre_es_meretre_egyszer_kicsinyit() {
    let cache = KepernyoMeretCache::default();
    let elso = Elonezet::from(Arc::new(RgbImage::from_pixel(
        32,
        24,
        image::Rgb([1, 2, 3]),
    )));
    let masodik = Elonezet::from(Arc::new(RgbImage::from_pixel(
        32,
        24,
        image::Rgb([4, 5, 6]),
    )));

    let kicsi = cache.kicsinyitett(&elso, (16, 12));
    let ujra = cache.kicsinyitett(&elso, (16, 12));
    assert!(Arc::ptr_eq(&kicsi.kep, &ujra.kep));
    assert_eq!(cache.kicsinyitesek(), 1);

    let mas_meret = cache.kicsinyitett(&elso, (12, 9));
    assert_eq!(mas_meret.kep.dimensions(), (12, 9));
    assert_eq!(cache.kicsinyitesek(), 2);

    let mas_kep = cache.kicsinyitett(&masodik, (12, 9));
    assert_eq!(mas_kep.kep.dimensions(), (12, 9));
    assert_eq!(cache.kicsinyitesek(), 3);
}

#[test]
fn tdd550_a_fuggo_kicsinyites_nem_tartja_fogva_a_cache_zarat() -> Result<(), String> {
    let cache = Arc::new(KepernyoMeretCache::default());
    let elso = Elonezet::from(Arc::new(RgbImage::from_pixel(
        32,
        24,
        image::Rgb([1, 2, 3]),
    )));
    let masodik = Elonezet::from(Arc::new(RgbImage::from_pixel(
        32,
        24,
        image::Rgb([4, 5, 6]),
    )));
    let (indult_ki, indult_be) = mpsc::channel();
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let elso_cache = Arc::clone(&cache);
    let elso_szal = std::thread::spawn(move || {
        elso_cache.kicsinyitett_muvelettel(&elso, (16, 12), || {
            let _ = indult_ki.send(());
            let _ = feloldas_be.recv();
            elso.kepernyo_mereture(16, 12)
        })
    });
    indult_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| format!("az első kicsinyítés nem indult el: {hiba}"))?;

    let masik_cache = Arc::clone(&cache);
    let (kesz_ki, kesz_be) = mpsc::channel();
    let masik_szal = std::thread::spawn(move || {
        let kep = masik_cache
            .kicsinyitett_muvelettel(&masodik, (12, 9), || masodik.kepernyo_mereture(12, 9));
        let _ = kesz_ki.send(kep.kep.dimensions());
    });
    let eredmeny = kesz_be.recv_timeout(Duration::from_millis(500));
    let _ = feloldas_ki.send(());
    elso_szal
        .join()
        .map_err(|_| "az első kicsinyítés szála pánikolt".to_owned())?;
    masik_szal
        .join()
        .map_err(|_| "a frissebb kicsinyítés szála pánikolt".to_owned())?;
    assert_eq!(
        eredmeny
            .map_err(|hiba| format!("a frissebb képkérés a régi kicsinyítésre várt: {hiba}"))?,
        (12, 9)
    );
    Ok(())
}

/// A három javaslat téglalapja a fotó mentett arcaival, a PicasaPy sorrendjében.
fn javaslatok_szamitasa(munka: &JavaslatKeres) -> Vec<crate::szerkeszto_vagas::VagasKeret> {
    let arcok = munka
        .foto
        .parent()
        .zip(munka.foto.file_name().and_then(|nev| nev.to_str()))
        .map(|(mappa, nev)| {
            let rejtett_ini = mappa.join(".picasa.ini");
            if rejtett_ini.exists() {
                crate::szerkeszto_vagas::ini_arcok_olvasasa(&rejtett_ini, nev)
            } else {
                crate::szerkeszto_vagas::ini_arcok_olvasasa(&mappa.join("Picasa.ini"), nev)
            }
        })
        .unwrap_or_default();
    crate::vagas_javaslat::vagas_javaslatok(&munka.kep, &arcok, munka.arany)
        .into_iter()
        .map(|javaslat| javaslat.keret)
        .collect()
}
