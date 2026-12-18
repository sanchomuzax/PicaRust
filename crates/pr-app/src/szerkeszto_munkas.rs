//! A szerkesztő kép-renderelő és INI-író háttérszála (#546).

use crate::effekt_csempek::CsempeMunkas;
use crate::munkasok::{Eredmeny, Foto};
use crate::szerkeszto::Elonezet;
use image::RgbImage;
use pr_thumbs::belyegkep::Pixelek;
use std::path::PathBuf;
#[cfg(test)]
use std::sync::mpsc::Receiver;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone)]
struct RenderMunka {
    id: usize,
    verzio: u64,
    eredeti: Elonezet,
    lanc: String,
    crop: Option<String>,
    kepernyo_meret: Option<(u32, u32)>,
}

#[derive(PartialEq, Eq)]
struct RenderKepernyoKulcs {
    id: usize,
    verzio: u64,
    eredeti: usize,
    lanc: String,
    crop: Option<String>,
    meret: (u32, u32),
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
    mentes: Sender<MentesMunka>,
    minta: Sender<MintaKeres>,
    javaslat: Sender<JavaslatKeres>,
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
        let render_be = Arc::new(Mutex::new(render_be));
        for _ in 0..2 {
            let render_be = Arc::clone(&render_be);
            let render_eredmeny = render_eredmeny.clone();
            #[cfg(test)]
            let render_kapu_szalu = Arc::clone(&render_kapu);
            #[cfg(test)]
            let render_elkeszult_szalu = Arc::clone(&render_elkeszult);
            std::thread::spawn(move || {
                crate::prioritas::sajat_szal(crate::prioritas::HATTER);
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
                    let eredeti = kepernyo_meret.map_or(eredeti.clone(), |(szel, mag)| {
                        eredeti.kepernyo_mereture(szel, mag)
                    });
                    let kep = crate::szerkeszto::render_vagassal(
                        &eredeti.kep,
                        &lanc,
                        crop.as_deref(),
                        eredeti.arany,
                    )
                    .map(Pixelek::from);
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
            eredeti: Arc::as_ptr(&eredeti.kep) as usize,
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

    /// A vágási javaslatok számítása a háttérszálon; a választ `Eredmeny::VagasJavaslatok` hozza.
    pub(crate) fn javaslatok(&self, keres: JavaslatKeres) {
        let _ = self.javaslat.send(keres);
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

/// A három javaslat téglalapja a fotó mentett arcaival, a PicasaPy sorrendjében.
fn javaslatok_szamitasa(munka: &JavaslatKeres) -> Vec<crate::szerkeszto_vagas::VagasKeret> {
    let arcok = munka
        .foto
        .parent()
        .zip(munka.foto.file_name().and_then(|nev| nev.to_str()))
        .map(|(mappa, nev)| {
            crate::szerkeszto_vagas::ini_arcok_olvasasa(&mappa.join(".picasa.ini"), nev)
        })
        .unwrap_or_default();
    crate::vagas_javaslat::vagas_javaslatok(&munka.kep, &arcok, munka.arany)
        .into_iter()
        .map(|javaslat| javaslat.keret)
        .collect()
}
