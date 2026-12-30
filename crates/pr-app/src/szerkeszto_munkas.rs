//! A szerkesztő kép-renderelő és INI-író háttérszála (#546).

use crate::effekt_csempek::CsempeMunkas;
use crate::mentesi_ellenorzes::{self, MentesHiba, MentesHibaFaja};
use crate::munkasok::{Eredmeny, Foto};
use crate::szerkeszto::Elonezet;
use crate::szerkeszto_tar;
use image::RgbImage;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::mpsc::Receiver;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[path = "szerkeszto_munkas_kapu.rs"]
mod kapu;
pub(crate) use kapu::MentesKapu;
#[path = "szerkeszto_munkas_keresek.rs"]
mod keresek;
pub(crate) use keresek::{JavaslatKeres, MintaKeres, UtolsoElonezet};
#[path = "szerkeszto_vorosszem_munkas.rs"]
mod vorosszem_munkas;
pub(crate) use vorosszem_munkas::*;

#[path = "szerkeszto_render.rs"]
mod render_szalak;
#[cfg(test)]
pub(crate) use render_szalak::RenderBefejezve;
use render_szalak::{RenderFogantyu, RenderMunka, RenderSor};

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

type SzovegMunka = Box<dyn FnOnce(&Path, &str) -> std::io::Result<()> + Send>;

struct MentesMunka {
    id: usize,
    foto: PathBuf,
    mentes_sorszam: u64,
    lanc: String,
    crop: Option<String>,
    szoveg: Option<SzovegMunka>,
    /// A kérés idején a kép lemezre mentése folyt: a régi kép láncát nem írjuk ki.
    zarolt: bool,
    /// A kérés útja ennyi mappamozgatás utáni (#1135).
    ettol: usize,
}

/// A mentő szál sora: a szerkesztések és a velük egy sorrendben futó más ini-írások (#943).
enum MentesTetel {
    Mentes(MentesMunka),
    Iras(Box<dyn FnOnce() + Send>),
}

/// A szerkesztés hibája, ha a kép lemezre mentése közben jön (#872).
const MENTES_ALATT: &str = "a kép lemezre mentése folyamatban van, a módosítás nem került mentésre";

/// Próbához: az ilyen nevű fotó vágási javaslatainak számolása összeomlik.
#[cfg(test)]
pub(crate) const TESZT_OSSZEOMLO_FOTO: &str = "teszt-osszeomlas.png";

#[cfg(test)]
type MentesTesztKapu = Arc<Mutex<Option<(Receiver<()>, Sender<()>)>>>;
#[cfg(test)]
type RenderTesztKapu = Arc<Mutex<Option<(Receiver<()>, Sender<()>)>>>;

/// A mozgó csúszka renderelési kérései egy háttérszálon, mentések külön sorban futnak.
#[derive(Clone)]
pub(crate) struct SzerkesztoMunkas {
    render: Arc<RenderFogantyu>,
    pub(crate) utolso_elonezet: UtolsoElonezet,
    render_kepernyo_kulcs: Arc<Mutex<Option<RenderKepernyoKulcs>>>,
    mentes: Sender<MentesTetel>,
    minta: Sender<MintaKeres>,
    javaslat: Sender<JavaslatKeres>,
    vorosszem: Sender<VorosszemMunka>,
    modell: Arc<Mutex<PathBuf>>,
    /// A gyorstár, ahol a szerkesztés-napló van; a program állítja be (#931).
    naplo: Arc<Mutex<Option<PathBuf>>>,
    #[cfg(test)]
    vorosszem_kapu: RenderTesztKapu,
    pub(crate) csempek: CsempeMunkas,
    mentes_fuggoben: Arc<MentesSzamlalo>,
    /// Mappaáthelyezés és -átnevezés alatt a mentő szál itt vár (#1135).
    kapu: MentesKapu,
    /// A lemezre mentés alatt álló képek: a szerkesztő addig nem írja őket (#872).
    zarolt: Arc<Mutex<std::collections::HashSet<PathBuf>>>,
    #[cfg(test)]
    mentes_kapu: MentesTesztKapu,
    #[cfg(test)]
    render_meretek: Arc<Mutex<Vec<(u32, u32)>>>,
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
        Self::indit_tarakkal(
            eredmeny_ki,
            szerkeszto_tar::teljes(),
            szerkeszto_tar::kepernyo(),
        )
    }

    /// Saját részeredmény-tárakkal indul; a program a közös tárakat adja át.
    pub(crate) fn indit_tarakkal(
        eredmeny_ki: Sender<Eredmeny>,
        tar_teljes: Arc<pr_render::reszeredmeny::Reszeredmenyek>,
        tar_kepernyo: Arc<pr_render::reszeredmeny::Reszeredmenyek>,
    ) -> Self {
        let (mentes_ki, mentes_be) = mpsc::channel::<MentesTetel>();
        #[cfg(test)]
        let mentes_kapu: MentesTesztKapu = Arc::new(Mutex::new(None));
        #[cfg(test)]
        let mentes_kapu_szalu = Arc::clone(&mentes_kapu);
        #[cfg(test)]
        let render_meretek = Arc::new(Mutex::new(Vec::new()));
        let render_kepernyo_kulcs = Arc::new(Mutex::new(None));
        let minta_tar = Arc::clone(&tar_teljes);
        let render = Arc::new(RenderFogantyu(RenderSor::uj(
            eredmeny_ki.clone(),
            tar_teljes,
            tar_kepernyo,
        )));
        let mentes_fuggoben = Arc::new(MentesSzamlalo::default());
        let mentes_fuggoben_szalu = Arc::clone(&mentes_fuggoben);
        let kapu = MentesKapu::default();
        let kapu_szalu = kapu.clone();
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
                // az összeomló számolás üres javaslatlistát ad, a szál tovább él (#658)
                let javaslatok = catch_unwind(AssertUnwindSafe(|| javaslatok_szamitasa(&munka)))
                    .unwrap_or_else(|_| {
                        crate::naplo("a vágási javaslatok számolása váratlanul leállt");
                        Vec::new()
                    });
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
                // az összeomló számolás mintát nem ad, de a szál tovább él (#658)
                let minta = catch_unwind(AssertUnwindSafe(|| {
                    crate::finomhangolas_minta::minta_szin_tarbol(
                        &minta_tar,
                        &munka.eredeti,
                        &munka.alap,
                        munka.crop.as_deref(),
                        munka.nx,
                        munka.ny,
                    )
                }))
                .unwrap_or_else(|_| {
                    crate::naplo("a pipetta mintavétele váratlanul leállt");
                    None
                });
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
                // a modell betöltése és a keresés együtt védett: az összeomlás találat nélküli
                // eredményt ad, a szál tovább él, a detektor pedig újratöltődik (#658)
                let szamitas = catch_unwind(AssertUnwindSafe(|| {
                    if detektor
                        .as_ref()
                        .is_none_or(|(betoltott, _)| *betoltott != modell_ut)
                    {
                        detektor = Some((
                            modell_ut.clone(),
                            pr_faces::arc::Detektor::betolt(&modell_ut).ok(),
                        ));
                    }
                    vorosszem_szamitas(
                        &munka,
                        detektor
                            .as_mut()
                            .and_then(|(_, detektor)| detektor.as_mut()),
                    )
                }));
                let eredmeny = szamitas.unwrap_or_else(|_| {
                    crate::naplo("a vörösszem-keresés váratlanul leállt");
                    detektor = None;
                    talalat_nelkul(&munka)
                });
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
        let naplo = Arc::new(Mutex::new(None::<PathBuf>));
        let naplo_szalu = Arc::clone(&naplo);
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            while let Ok(tetel) = mentes_be.recv() {
                let mut munka = match tetel {
                    MentesTetel::Mentes(munka) => munka,
                    MentesTetel::Iras(iras) => {
                        // az összeomló írás eredményét a kérője pótolja, a szál tovább él
                        let _ = catch_unwind(AssertUnwindSafe(iras));
                        mentes_fuggoben_szalu.befejez();
                        continue;
                    }
                };
                let szoveg = munka.szoveg.take();
                // a Szöveg a `filters=` lánchoz nem nyúl, ezért nem is naplózzuk
                let lancot_ir = szoveg.is_none();
                // a kép feletti mappa mozgatását itt várja ki, és az új útra ír (#1135)
                let irasjog = kapu_szalu.iras_kezd(&munka.foto, munka.ettol);
                munka.foto = irasjog.ut().to_path_buf();
                #[cfg(test)]
                if let Some((feloldas, elert)) = mentes_kapu_szalu
                    .lock()
                    .ok()
                    .and_then(|mut kapu| kapu.take())
                {
                    let _ = elert.send(());
                    let _ = feloldas.recv();
                }
                let iras = crate::sajat_iras::SajatIras::kezd(&munka.foto);
                // az összeomló mentés hibaként jelenik meg, a szál tovább él (#658)
                let eredmeny = if munka.zarolt {
                    Err(MentesHiba::uj(MentesHibaFaja::Egyeb, MENTES_ALATT))
                } else {
                    catch_unwind(AssertUnwindSafe(|| mentes_vegrehajtasa(&munka, szoveg)))
                        .unwrap_or_else(|_| {
                            let szoveg = szerkeszto_tar::OSSZEOMLOTT;
                            Err(MentesHiba::uj(MentesHibaFaja::Egyeb, szoveg))
                        })
                };
                if eredmeny.is_ok() && lancot_ir {
                    let gyorstar = naplo_szalu.lock().ok().and_then(|hely| hely.clone());
                    if let Some(gyorstar) = gyorstar {
                        crate::figyelmezteto_felulet::naplozas(
                            &gyorstar,
                            &munka.foto,
                            Some(&munka.lanc),
                        );
                    }
                }
                drop(iras);
                drop(irasjog);
                let (eredmeny, faja) = match eredmeny {
                    Ok(()) => (Ok(()), MentesHibaFaja::Egyeb),
                    Err(hiba) => (Err(hiba.szoveg), hiba.faja),
                };
                let ini = munka.foto.parent().map_or_else(
                    || PathBuf::from(".picasa.ini"),
                    |mappa| mappa.join(".picasa.ini"),
                );
                // a felület bezárása után is végigmegy a sor: a mögötte álló írás sem veszhet el (#943)
                let _ = eredmeny_ki.send(Eredmeny::SzerkesztoMentes {
                    id: munka.id,
                    foto: munka.foto.clone(),
                    mentes_sorszam: munka.mentes_sorszam,
                    ini,
                    eredmeny,
                    faja,
                });
                mentes_fuggoben_szalu.befejez();
            }
        });
        Self {
            render,
            utolso_elonezet: UtolsoElonezet::default(),
            mentes: mentes_ki,
            minta: minta_ki,
            javaslat: javaslat_ki,
            vorosszem: vorosszem_ki,
            modell,
            naplo,
            #[cfg(test)]
            vorosszem_kapu,
            csempek,
            mentes_fuggoben,
            kapu,
            zarolt: Arc::default(),
            #[cfg(test)]
            mentes_kapu,
            #[cfg(test)]
            render_meretek,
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
        // a kicsinyítés a vágás előtt fut, ezért a vágás arányában nagyobb kép kell (#627)
        let meret = crate::munkasok::kepterulet::vagott_doboz(meret, &lanc, crop.as_deref());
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
        self.utolso_elonezet
            .feljegyez(&eredeti, &lanc, crop.as_deref(), kepernyo_meret.is_some());
        crate::nezo_megjelenitett::feljegyez(crate::nezo_megjelenitett::Megjelenitett {
            id,
            ut: eredeti.foto.clone(),
            lanc: lanc.clone(),
            crop: crop.clone(),
            forras_meret: eredeti.forras_meret,
        });
        self.render.0.kuld(RenderMunka {
            id,
            verzio,
            eredeti,
            lanc,
            crop,
            kepernyo_meret,
        });
    }

    /// Igaz, amíg egy előnézet számolása vár vagy fut; az elavult, még le nem állt számolás is
    /// számít. Az állapotsor ebből jelzi a munkát, ahogy a PicasaPy (#658).
    pub(crate) fn render_fut(&self) -> bool {
        !self.render.0.tetlen()
    }

    /// A néző bezárásakor a görbe forrása és saját tára ürül (#716).
    pub(crate) fn gorbe_tar_uritese(&self) {
        self.render.0.gorbe_tar_uritese();
    }

    #[cfg(test)]
    pub(crate) fn render_meretek(&self) -> Vec<(u32, u32)> {
        self.render_meretek
            .lock()
            .map_or_else(|_| Vec::new(), |meretek| meretek.clone())
    }

    #[cfg(test)]
    pub(crate) fn render_elkeszult(&self) -> Vec<RenderBefejezve> {
        self.render.0.elkeszult()
    }

    #[cfg(test)]
    pub(crate) fn render_kicsinyitesek(&self) -> usize {
        self.render.0.kepernyo_meret_cache.kicsinyitesek()
    }

    /// A vágási javaslatok számítása a háttérszálon; a választ `Eredmeny::VagasJavaslatok` hozza.
    pub(crate) fn javaslatok(&self, keres: JavaslatKeres) {
        let _ = self.javaslat.send(keres);
    }

    /// A program indulásakor: a vörösszem-modell és a szerkesztés-napló helye.
    pub(crate) fn program_beallitasa(&self, modell: PathBuf, gyorstar: &Path) {
        self.modell_beallitasa(modell);
        self.naplo_beallitasa(gyorstar);
    }

    /// A szerkesztés-napló gyorstára: innentől minden kiírt lánc naplóba kerül.
    pub(crate) fn naplo_beallitasa(&self, gyorstar: &Path) {
        if let Ok(mut hely) = self.naplo.lock() {
            *hely = Some(gyorstar.to_path_buf());
        }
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
    ) -> bool {
        self.mentes_szoveggel(id, foto, mentes_sorszam, lanc, crop, None)
    }

    pub(crate) fn mentes_szoveggel(
        &self,
        id: usize,
        foto: &Foto,
        mentes_sorszam: u64,
        lanc: String,
        crop: Option<String>,
        szoveg: Option<SzovegMunka>,
    ) -> bool {
        if let Ok(mut darab) = self.mentes_fuggoben.darab.lock() {
            *darab += 1;
        } else {
            return false;
        }
        let elkuldve = self
            .mentes
            .send(MentesTetel::Mentes(MentesMunka {
                id,
                foto: foto.ut.clone(),
                mentes_sorszam,
                lanc,
                crop,
                szoveg,
                zarolt: self
                    .zarolt
                    .lock()
                    .is_ok_and(|zarolt| zarolt.contains(&foto.ut)),
                ettol: self.kapu.atvett(),
            }))
            .is_ok();
        if !elkuldve {
            self.mentes_fuggoben.befejez();
        }
        elkuldve
    }

    /// A mentő szál kapuja: a mappát mozgató szál zárja, a felület az átvételt jelzi rajta.
    pub(crate) fn kapu(&self) -> MentesKapu {
        self.kapu.clone()
    }

    /// A lemezre mentés idejére a képek írása tilos.
    pub(crate) fn zarol(&self, utak: &[PathBuf]) {
        if let Ok(mut zarolt) = self.zarolt.lock() {
            zarolt.extend(utak.iter().cloned());
        }
    }

    pub(crate) fn felold(&self, ut: &Path) {
        if let Ok(mut zarolt) = self.zarolt.lock() {
            zarolt.remove(ut);
        }
    }

    pub(crate) fn mindet_feloldja(&self) {
        if let Ok(mut zarolt) = self.zarolt.lock() {
            zarolt.clear();
        }
    }

    /// Más ini-írás a mentések sorában: a korábban kért szerkesztések után, a később kértek előtt
    /// fut, ahogy a kiírásokat azonnal végző PicasaPy-ban (#943).
    pub(crate) fn iras_a_sorban(&self, iras: Box<dyn FnOnce() + Send>) -> bool {
        if let Ok(mut darab) = self.mentes_fuggoben.darab.lock() {
            *darab += 1;
        } else {
            return false;
        }
        let elkuldve = self.mentes.send(MentesTetel::Iras(iras)).is_ok();
        if !elkuldve {
            self.mentes_fuggoben.befejez();
        }
        elkuldve
    }

    /// Kilépéskor megvárja a szerkesztési mentéseket a közös határidő végéig.
    pub(crate) fn varj_kilepeskor(&self, hatarido: Duration) -> Option<bool> {
        let Ok(mut darab) = self.mentes_fuggoben.darab.lock() else {
            return Some(false);
        };
        if *darab == 0 {
            return None;
        }
        let mut hatar = Instant::now() + hatarido;
        while *darab > 0 {
            let marad = hatar.saturating_duration_since(Instant::now());
            if marad.is_zero() {
                drop(darab);
                // a mappamozgatás mögött várakozó mentés nem veszhet el: az az idő nem számít
                if !self.kapu.varj_amig_var() {
                    return Some(false);
                }
                hatar = Instant::now() + hatarido;
                let Ok(ujra) = self.mentes_fuggoben.darab.lock() else {
                    return Some(false);
                };
                darab = ujra;
                continue;
            }
            let Ok((kovetkezo, _)) = self.mentes_fuggoben.valtozas.wait_timeout(darab, marad)
            else {
                return Some(false);
            };
            darab = kovetkezo;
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
        self.render.0.teszt_kaput_beallit(feloldas, elert);
    }

    #[cfg(test)]
    pub(crate) fn teszt_render_osszeomlast_ker(&self) {
        self.render.0.teszt_render_osszeomlast_ker();
    }

    #[cfg(test)]
    pub(crate) fn teszt_gorbe_kaput_beallit(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        self.render.0.teszt_gorbe_kaput_beallit(feloldas, elert);
    }

    #[cfg(test)]
    pub(crate) fn teszt_vorosszem_kaput_beallit(&self, feloldas: Receiver<()>, elert: Sender<()>) {
        if let Ok(mut kapu) = self.vorosszem_kapu.lock() {
            *kapu = Some((feloldas, elert));
        }
    }
}

/// A három javaslat téglalapja a fotó mentett arcaival, a PicasaPy sorrendjében.
fn javaslatok_szamitasa(munka: &JavaslatKeres) -> Vec<crate::szerkeszto_vagas::VagasKeret> {
    #[cfg(test)]
    assert!(
        munka.foto.file_name().and_then(|nev| nev.to_str()) != Some(TESZT_OSSZEOMLO_FOTO),
        "próbához kért összeomlás"
    );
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

/// A lánc és a vágás kiírása a kép `.picasa.ini` szakaszába; előtte az írható mappa és a láncőr
/// (#931).
fn mentes_vegrehajtasa(munka: &MentesMunka, szoveg: Option<SzovegMunka>) -> Result<(), MentesHiba> {
    #[cfg(test)]
    assert!(
        !munka.lanc.contains(szerkeszto_tar::TESZT_OSSZEOMLAS),
        "próbához kért összeomlás"
    );
    let szakasz = munka
        .foto
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned());
    let (Some(mappa), Some(szakasz)) = (munka.foto.parent(), szakasz) else {
        return Err(MentesHiba::uj(
            MentesHibaFaja::Egyeb,
            "a kép elérési útjából nem állítható elő az ini-szakasz",
        ));
    };
    let ini = mappa.join(".picasa.ini");
    // csak a mappa számít: írható mappában a csak olvasható kép szerkesztése is menthető (#931)
    mentesi_ellenorzes::mappa_ellenorzese(mappa)?;
    // A Szöveg Alkalmaz csak a text és textactive kulcshoz nyúl.
    match szoveg {
        Some(f) => f(&ini, &szakasz),
        None => {
            mentesi_ellenorzes::lanc_ellenorzese(&ini, &szakasz, &munka.lanc)?;
            crate::szerkeszto::filters_mentese(&ini, &szakasz, &munka.lanc, munka.crop.as_deref())
        }
    }
    .map_err(MentesHiba::irasi)
}

#[cfg(test)]
#[path = "szerkeszto_munkas_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "szerkeszto_munkas_jpeg_716_tesztek.rs"]
mod jpeg_716_tesztek;
