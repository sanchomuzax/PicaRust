//! A Duplikátum-kereső Slint-felülete és háttérszál-kezelése (#630, PicasaPy
//! `app/dedup_controller.py` és `DedupDialog.qml`).
//!
//! A felület szála itt sem nyúl a lemezhez: a fájlméret-, SHA-256-, dHash-számítás, a kép-
//! dekódolás, az áthelyezés és a kukába törlés is külön háttérszálon fut.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use pr_index::duplikatum_gyorsitar::HashKulcs;
use pr_index::Index;
use pr_scan::Mappa;
use pr_thumbs::belyegkep::{self, Pixelek};
use pr_thumbs::dhash::compute_dhash;
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};

use crate::duplikatum::{
    athelyezes_duplikatumok_mappaba, keres_duplikatumokat, HasonloCsoport, KeresesFazis,
    PontosCsoport, ALAP_PHASH_KUSZOB,
};
use crate::kijeloles::Kijeloles;
use crate::lomtar::kep_kukaba;
use crate::munkasok::{figyelt_gyokerek, picasa_gyorskulcs, Eredmeny, INDEX_FAJL};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::felulet_generalt::{DuplikatumAllapot, DuplikatumCsoport, DuplikatumKep};
use crate::AppWindow;

const HASH_FLUSHLIMIT: usize = 200;
const HALADAS_KOZ: Duration = Duration::from_millis(60);

struct CsoportAllapot {
    cim: String,
    kivalasztott: usize,
    utak: Vec<PathBuf>,
}

struct KepAdat {
    ut: PathBuf,
    mtime_ns: i128,
    meret: u64,
}

enum HatterUzenet {
    Haladas {
        fazis: KeresesFazis,
        kesz: usize,
        osszes: usize,
    },
    KeresesKesz {
        generacio: u64,
        pontos: Vec<PontosCsoport>,
        hasonlo: Vec<HasonloCsoport>,
        megszakitva: bool,
        hiba: Option<String>,
        belyegek: HashMap<PathBuf, Pixelek>,
    },
    MuveletKesz {
        generacio: u64,
        feloldott: HashSet<PathBuf>,
        hibak: Vec<String>,
        friss_mappak: Option<(Vec<Mappa>, pr_scan::Valtozasok)>,
    },
}

struct MuveletMunka {
    generacio: u64,
    torlendok: Vec<PathBuf>,
    kukaba: bool,
    teszt_kuka: Option<PathBuf>,
    gyoker: PathBuf,
    gyorstar: Option<PathBuf>,
    elozo_mappak: Vec<Mappa>,
    kuldo: Sender<HatterUzenet>,
}

enum HatokorCel {
    Kijeloles(Vec<KepAdat>),
    Mappa(PathBuf, Vec<KepAdat>),
    TeljesKonyvtar(Vec<KepAdat>),
}

/// A Duplikátum-kereső párbeszéd állapota a főablak ütemezőjében.
pub(crate) struct DuplikatumKezelo {
    generacio: u64,
    keres_folyamatban: bool,
    muvelet_folyamatban: bool,
    megszakit: Option<Arc<AtomicBool>>,
    hatter_ki: Sender<HatterUzenet>,
    hatter_be: Receiver<HatterUzenet>,
    csoportok: Vec<CsoportAllapot>,
    belyegek: HashMap<PathBuf, Image>,
    #[cfg(test)]
    teszt_kuka: Option<PathBuf>,
}

impl Default for DuplikatumKezelo {
    fn default() -> Self {
        let (hatter_ki, hatter_be) = mpsc::channel();
        Self {
            generacio: 0,
            keres_folyamatban: false,
            muvelet_folyamatban: false,
            megszakit: None,
            hatter_ki,
            hatter_be,
            csoportok: Vec::new(),
            belyegek: HashMap::new(),
            #[cfg(test)]
            teszt_kuka: None,
        }
    }
}

#[cfg(test)]
impl DuplikatumKezelo {
    pub(crate) fn teszt_kuka_beallit(&mut self, kuka: Option<PathBuf>) {
        self.teszt_kuka = kuka;
    }
}

/// A Slint `DuplikatumAllapot` visszahívásainak bekötése a főablak eseménysorába.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let g = app.global::<DuplikatumAllapot>();
    let ki = felulet_ki.clone();
    g.on_nyitas_kerve(move || {
        let _ = ki.send(FeluletiEsemeny::DuplikatumNyitas);
    });
    let ki = felulet_ki.clone();
    g.on_hatokor_valtozott(move |idx| {
        let _ = ki.send(FeluletiEsemeny::DuplikatumHatokor(idx));
    });
    let ki = felulet_ki.clone();
    g.on_kereses_kerve(move || {
        let _ = ki.send(FeluletiEsemeny::DuplikatumKereses);
    });
    let ki = felulet_ki.clone();
    g.on_megse_kerve(move || {
        let _ = ki.send(FeluletiEsemeny::DuplikatumMegse);
    });
    let ki = felulet_ki.clone();
    g.on_megtartando_kivalasztva(move |csoport, tag| {
        let _ = ki.send(FeluletiEsemeny::DuplikatumMegtartando(csoport, tag));
    });
    let ki = felulet_ki.clone();
    g.on_duplikatumok_mappaba_kerve(move |csoport| {
        let _ = ki.send(FeluletiEsemeny::DuplikatumMappaba(csoport));
    });
    let ki = felulet_ki.clone();
    g.on_lomtari_torles_kerve(move |csoport| {
        let _ = ki.send(FeluletiEsemeny::DuplikatumKukaba(csoport));
    });
    let ki = felulet_ki.clone();
    g.on_bezaras_kerve(move || {
        let _ = ki.send(FeluletiEsemeny::DuplikatumBezaras);
    });
}

impl DuplikatumKezelo {
    /// A főablak időzítőjében átveszi a háttérszálról érkező haladás- és eredményüzeneteket.
    pub(crate) fn utem(&mut self, app: &AppWindow, eredmeny_ki: &Sender<Eredmeny>) {
        while let Ok(uzenet) = self.hatter_be.try_recv() {
            match uzenet {
                HatterUzenet::Haladas {
                    fazis,
                    kesz,
                    osszes,
                } => {
                    if !self.keres_folyamatban {
                        continue;
                    }
                    let g = app.global::<DuplikatumAllapot>();
                    g.set_haladas_szoveg(haladas_felirat(fazis, kesz, osszes).into());
                    let arany = if osszes == 0 {
                        0.0
                    } else {
                        (kesz as f32 / osszes as f32).clamp(0.0, 1.0)
                    };
                    g.set_haladas_arany(arany);
                }
                HatterUzenet::KeresesKesz {
                    generacio,
                    pontos,
                    hasonlo,
                    megszakitva,
                    hiba,
                    belyegek,
                } => {
                    if generacio != self.generacio {
                        continue;
                    }
                    self.keres_folyamatban = false;
                    self.megszakit = None;
                    let g = app.global::<DuplikatumAllapot>();
                    g.set_keres_folyamatban(false);
                    g.set_haladas_szoveg(SharedString::default());
                    g.set_haladas_arany(0.0);

                    if let Some(szoveg) = hiba {
                        g.set_hiba_szoveg(szoveg.into());
                        g.set_nincs_talalat(false);
                        continue;
                    }
                    if megszakitva {
                        continue;
                    }

                    self.belyegek = belyegek
                        .into_iter()
                        .map(|(ut, px)| (ut, kep_slintbe(&px)))
                        .collect();
                    self.csoportok = csoportok_osszeallitasa(pontos, hasonlo);
                    g.set_nincs_talalat(self.csoportok.is_empty());
                    self.slint_csoportok_frissit(app);
                }
                HatterUzenet::MuveletKesz {
                    generacio,
                    feloldott,
                    hibak,
                    friss_mappak,
                } => {
                    if generacio != self.generacio {
                        continue;
                    }
                    self.muvelet_folyamatban = false;
                    if let Some((mappak, valtozasok)) = friss_mappak {
                        let _ = eredmeny_ki.send(Eredmeny::Valtozasok { valtozasok, mappak });
                    }
                    if !feloldott.is_empty() {
                        self.feloldottak_kivetele(&feloldott);
                        self.slint_csoportok_frissit(app);
                    }
                    let g = app.global::<DuplikatumAllapot>();
                    if let Some(elso_hiba) = hibak.first() {
                        g.set_hiba_szoveg(elso_hiba.clone().into());
                    }
                }
            }
        }
    }

    /// A párbeszéd megnyitása az aktuális kijelölés számával.
    pub(crate) fn nyitas(&mut self, app: &AppWindow, allapot: &Allapot, kijeloles: &Kijeloles) {
        self.leallit();
        self.generacio = self.generacio.wrapping_add(1);
        self.csoportok.clear();
        self.belyegek.clear();

        let kijelolt_db = kijeloles
            .kijelolt()
            .iter()
            .filter(|&&id| id < allapot.fotok.len())
            .count();
        let felirat = if kijelolt_db > 0 {
            format!("Kijelölt képek ({kijelolt_db})")
        } else {
            "Kijelölt képek (nincs)".to_owned()
        };
        let kezdo_hatokor = if kijelolt_db >= 2 { 0 } else { 1 };

        let g = app.global::<DuplikatumAllapot>();
        g.set_kijeloles_felirat(felirat.into());
        g.set_hatokor_index(kezdo_hatokor);
        g.set_keres_folyamatban(false);
        g.set_haladas_szoveg(SharedString::default());
        g.set_haladas_arany(0.0);
        g.set_hiba_szoveg(SharedString::default());
        g.set_nincs_talalat(false);
        self.slint_csoportok_frissit(app);
        g.set_nyitva(true);
    }

    /// Hatókör-váltás kezelése.
    pub(crate) fn hatokor_valtozott(&mut self, app: &AppWindow, index: i32) {
        let g = app.global::<DuplikatumAllapot>();
        g.set_hatokor_index(index);
        g.set_hiba_szoveg(SharedString::default());
    }

    /// Keresés indítása háttérszálon a kiválasztott hatókörön.
    pub(crate) fn kereses_inditasa(
        &mut self,
        app: &AppWindow,
        allapot: &Allapot,
        kijeloles: &Kijeloles,
        gyoker: &Path,
        gyorstar: Option<&Path>,
    ) {
        if self.keres_folyamatban {
            return;
        }
        self.generacio = self.generacio.wrapping_add(1);
        let generacio = self.generacio;
        let stop = Arc::new(AtomicBool::new(false));
        self.megszakit = Some(Arc::clone(&stop));
        self.keres_folyamatban = true;
        self.csoportok.clear();
        self.belyegek.clear();

        let g = app.global::<DuplikatumAllapot>();
        let hatokor_idx = g.get_hatokor_index();
        g.set_keres_folyamatban(true);
        g.set_haladas_szoveg("Fájlok összehasonlítása…".into());
        g.set_haladas_arany(0.0);
        g.set_hiba_szoveg(SharedString::default());
        g.set_nincs_talalat(false);
        self.slint_csoportok_frissit(app);

        let allapot_kepek: Vec<KepAdat> = allapot
            .fotok
            .iter()
            .map(|f| KepAdat {
                ut: f.ut.clone(),
                mtime_ns: f.mtime_ns,
                meret: f.meret,
            })
            .collect();

        let cel = match hatokor_idx {
            0 => {
                let kijeloltek: Vec<KepAdat> = kijeloles
                    .kijelolt()
                    .iter()
                    .filter_map(|&id| allapot.fotok.get(id))
                    .map(|f| KepAdat {
                        ut: f.ut.clone(),
                        mtime_ns: f.mtime_ns,
                        meret: f.meret,
                    })
                    .collect();
                HatokorCel::Kijeloles(kijeloltek)
            }
            2 => HatokorCel::TeljesKonyvtar(allapot_kepek),
            _ => {
                let mappa = aktiv_mappa_ut(app, allapot).unwrap_or_else(|| gyoker.to_path_buf());
                HatokorCel::Mappa(mappa, allapot_kepek)
            }
        };

        let rejtettek = app
            .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
            .get_rejtettek_latszanak();
        let gyorstar = gyorstar.map(Path::to_path_buf);
        let kuldo = self.hatter_ki.clone();

        let _ = thread::Builder::new()
            .name("picarust-duplikatum-kereso".to_owned())
            .spawn(move || {
                keres_hatterszalon(generacio, cel, rejtettek, gyorstar, stop, kuldo);
            });
    }

    /// Futó keresés megszakítása.
    pub(crate) fn megse(&mut self) {
        if let Some(stop) = &self.megszakit {
            stop.store(true, Ordering::SeqCst);
        }
    }

    /// Megtartandó bélyegkép kiválasztása egy csoporton belül.
    pub(crate) fn megtartando(&mut self, app: &AppWindow, csoport_idx: i32, kep_idx: i32) {
        let (Ok(ci), Ok(ki)) = (usize::try_from(csoport_idx), usize::try_from(kep_idx)) else {
            return;
        };
        let Some(csoport) = self.csoportok.get_mut(ci) else {
            return;
        };
        if ki < csoport.utak.len() {
            csoport.kivalasztott = ki;
            self.slint_csoportok_frissit(app);
        }
    }

    /// A csoport többi tagjának áthelyezése a forrásmappa `Duplikátumok` alkönyvtárába.
    pub(crate) fn duplikatumok_mappaba(
        &mut self,
        app: &AppWindow,
        csoport_idx: i32,
        gyoker: &Path,
        gyorstar: Option<&Path>,
        elozo_mappak: &[Mappa],
    ) {
        self.muvelet_inditasa(app, csoport_idx, gyoker, gyorstar, elozo_mappak, false);
    }

    /// A csoport többi tagjának áthelyezése a Kukába / Lomtárba.
    pub(crate) fn lomtarba(
        &mut self,
        app: &AppWindow,
        csoport_idx: i32,
        gyoker: &Path,
        gyorstar: Option<&Path>,
        elozo_mappak: &[Mappa],
    ) {
        self.muvelet_inditasa(app, csoport_idx, gyoker, gyorstar, elozo_mappak, true);
    }

    /// Párbeszéd bezárása és az eredmény-erőforrások elengedése.
    pub(crate) fn bezaras(&mut self, app: &AppWindow) {
        self.leallit();
        self.generacio = self.generacio.wrapping_add(1);
        self.csoportok.clear();
        self.belyegek.clear();
        let g = app.global::<DuplikatumAllapot>();
        g.set_nyitva(false);
        g.set_keres_folyamatban(false);
        g.set_haladas_szoveg(SharedString::default());
        g.set_haladas_arany(0.0);
        g.set_hiba_szoveg(SharedString::default());
        g.set_nincs_talalat(false);
        self.slint_csoportok_frissit(app);
    }

    fn leallit(&mut self) {
        if let Some(stop) = self.megszakit.take() {
            stop.store(true, Ordering::SeqCst);
        }
        self.keres_folyamatban = false;
    }

    fn muvelet_inditasa(
        &mut self,
        app: &AppWindow,
        csoport_idx: i32,
        gyoker: &Path,
        gyorstar: Option<&Path>,
        elozo_mappak: &[Mappa],
        kukaba: bool,
    ) {
        if self.muvelet_folyamatban {
            return;
        }
        let Ok(ci) = usize::try_from(csoport_idx) else {
            return;
        };
        let Some(csoport) = self.csoportok.get(ci) else {
            return;
        };
        let Some(megtartando) = csoport.utak.get(csoport.kivalasztott) else {
            return;
        };
        let torlendok: Vec<PathBuf> = csoport
            .utak
            .iter()
            .filter(|ut| *ut != megtartando)
            .cloned()
            .collect();
        if torlendok.is_empty() {
            return;
        }

        self.muvelet_folyamatban = true;
        app.global::<DuplikatumAllapot>()
            .set_hiba_szoveg(SharedString::default());

        let generacio = self.generacio;
        let gyoker = gyoker.to_path_buf();
        let gyorstar = gyorstar.map(Path::to_path_buf);
        let regiek = elozo_mappak.to_vec();
        let kuldo = self.hatter_ki.clone();
        #[cfg(test)]
        let teszt_kuka = self.teszt_kuka.clone();

        let _ = thread::Builder::new()
            .name("picarust-duplikatum-muvelet".to_owned())
            .spawn(move || {
                #[cfg(test)]
                let teszt_kuka = teszt_kuka;
                #[cfg(not(test))]
                let teszt_kuka: Option<PathBuf> = None;
                muvelet_hatterszalon(MuveletMunka {
                    generacio,
                    torlendok,
                    kukaba,
                    teszt_kuka,
                    gyoker,
                    gyorstar,
                    elozo_mappak: regiek,
                    kuldo,
                });
            });
    }

    fn feloldottak_kivetele(&mut self, feloldott: &HashSet<PathBuf>) {
        let mut marado = Vec::with_capacity(self.csoportok.len());
        for mut csoport in std::mem::take(&mut self.csoportok) {
            csoport.utak.retain(|ut| !feloldott.contains(ut));
            if csoport.utak.len() >= 2 {
                csoport.kivalasztott = 0;
                marado.push(csoport);
            }
        }
        self.csoportok = marado;
    }

    fn slint_csoportok_frissit(&self, app: &AppWindow) {
        let slint_csoportok: Vec<DuplikatumCsoport> = self
            .csoportok
            .iter()
            .map(|csoport| {
                let kepek: Vec<DuplikatumKep> = csoport
                    .utak
                    .iter()
                    .map(|ut| {
                        let nev = ut
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        let belyegkep = self.belyegek.get(ut).cloned().unwrap_or_default();
                        DuplikatumKep {
                            ut: ut.to_string_lossy().into_owned().into(),
                            nev: nev.into(),
                            belyegkep,
                        }
                    })
                    .collect();
                DuplikatumCsoport {
                    cim: csoport.cim.clone().into(),
                    kivalasztott: i32::try_from(csoport.kivalasztott).unwrap_or(0),
                    kepek: ModelRc::new(VecModel::from(kepek)),
                }
            })
            .collect();
        app.global::<DuplikatumAllapot>()
            .set_csoportok(ModelRc::new(VecModel::from(slint_csoportok)));
    }
}

fn aktiv_mappa_ut(app: &AppWindow, allapot: &Allapot) -> Option<PathBuf> {
    let index = usize::try_from(app.get_aktiv_mappa()).ok()?;
    let elem = app.get_mappak().row_data(index)?;
    if elem.fajta == "folder" && !elem.ut.is_empty() {
        Some(PathBuf::from(elem.ut.as_str()))
    } else {
        allapot.mappa_utja(0).map(PathBuf::from)
    }
}

fn haladas_felirat(fazis: KeresesFazis, kesz: usize, osszes: usize) -> String {
    let cimke = match fazis {
        KeresesFazis::Pontos => "Fájlok összehasonlítása…",
        KeresesFazis::Phash => "Képek elemzése…",
    };
    if osszes > 0 {
        format!("{cimke} {kesz} / {osszes}")
    } else {
        cimke.to_owned()
    }
}

fn csoportok_osszeallitasa(
    pontos: Vec<PontosCsoport>,
    hasonlo: Vec<HasonloCsoport>,
) -> Vec<CsoportAllapot> {
    let mut lista = Vec::with_capacity(pontos.len() + hasonlo.len());
    for g in pontos {
        let cim = format!("Pontos duplikátumok ({} kép)", g.utak.len());
        lista.push(CsoportAllapot {
            cim,
            kivalasztott: 0,
            utak: g.utak,
        });
    }
    for g in hasonlo {
        let cim = format!("Hasonló képek ({}, távolság: {})", g.utak.len(), g.max_tavolsag);
        lista.push(CsoportAllapot {
            cim,
            kivalasztott: 0,
            utak: g.utak,
        });
    }
    lista
}

fn kepek_lekerese(
    cel: HatokorCel,
    rejtettek: bool,
    index: Option<&Index>,
) -> Result<Vec<KepAdat>, String> {
    let atalakit = |lista: Vec<pr_index::KepSor>| -> Vec<KepAdat> {
        lista
            .into_iter()
            .map(|k| KepAdat {
                ut: k.ut,
                mtime_ns: k.mtime_ns,
                meret: k.meret,
            })
            .collect()
    };
    match cel {
        HatokorCel::Kijeloles(kepek) => Ok(kepek),
        HatokorCel::Mappa(mappa, tartalek) => {
            if let Some(idx) = index {
                let eredmeny = idx
                    .kepek_mappa_alatt(&mappa, rejtettek)
                    .map_err(|h| h.to_string())?;
                if !eredmeny.is_empty() {
                    return Ok(atalakit(eredmeny));
                }
            }
            Ok(tartalek
                .into_iter()
                .filter(|k| k.ut.parent().is_some_and(|p| p.starts_with(&mappa)))
                .collect())
        }
        HatokorCel::TeljesKonyvtar(tartalek) => {
            if let Some(idx) = index {
                let eredmeny = idx.osszes_kep(rejtettek).map_err(|h| h.to_string())?;
                if !eredmeny.is_empty() {
                    return Ok(atalakit(eredmeny));
                }
            }
            Ok(tartalek)
        }
    }
}

struct GyorstarFolyamat {
    index: Option<Index>,
    kulcsok: HashMap<PathBuf, (i128, u64)>,
    elozetes_dhash: HashMap<PathBuf, u64>,
    elozetes_gyorskulcs: HashMap<PathBuf, u64>,
    uj_dhash: Vec<(HashKulcs, u64)>,
    uj_gyorskulcs: Vec<(HashKulcs, u64)>,
}

impl GyorstarFolyamat {
    fn urit(&mut self) {
        let Some(idx) = self.index.as_mut() else {
            return;
        };
        if !self.uj_dhash.is_empty() {
            let k = std::mem::take(&mut self.uj_dhash);
            let _ = idx.dhashek_mentese(&k);
        }
        if !self.uj_gyorskulcs.is_empty() {
            let k = std::mem::take(&mut self.uj_gyorskulcs);
            let _ = idx.gyorskulcsok_mentese(&k);
        }
    }

    fn dhash(&mut self, ut: &Path) -> Option<u64> {
        if let Some(&ertek) = self.elozetes_dhash.get(ut) {
            return Some(ertek);
        }
        let ertek = compute_dhash(ut)?;
        if let Some(&(mtime_ns, meret)) = self.kulcsok.get(ut) {
            self.uj_dhash.push(((ut.to_path_buf(), mtime_ns, meret), ertek));
            if self.uj_dhash.len() >= HASH_FLUSHLIMIT {
                if let Some(idx) = self.index.as_mut() {
                    let k = std::mem::take(&mut self.uj_dhash);
                    let _ = idx.dhashek_mentese(&k);
                }
            }
        }
        Some(ertek)
    }

    fn gyorskulcs(&mut self, ut: &Path) -> Option<u64> {
        if let Some(&ertek) = self.elozetes_gyorskulcs.get(ut) {
            return Some(ertek);
        }
        let ertek = picasa_gyorskulcs(ut)?;
        if let Some(&(mtime_ns, meret)) = self.kulcsok.get(ut) {
            self.uj_gyorskulcs
                .push(((ut.to_path_buf(), mtime_ns, meret), ertek));
            if self.uj_gyorskulcs.len() >= HASH_FLUSHLIMIT {
                if let Some(idx) = self.index.as_mut() {
                    let k = std::mem::take(&mut self.uj_gyorskulcs);
                    let _ = idx.gyorskulcsok_mentese(&k);
                }
            }
        }
        Some(ertek)
    }
}

fn keres_hatterszalon(
    generacio: u64,
    cel: HatokorCel,
    rejtettek: bool,
    gyorstar: Option<PathBuf>,
    stop: Arc<AtomicBool>,
    kuldo: Sender<HatterUzenet>,
) {
    let mut index = gyorstar
        .as_deref()
        .and_then(|g| Index::megnyit(&g.join(INDEX_FAJL)).ok());

    let kepek = match kepek_lekerese(cel, rejtettek, index.as_ref()) {
        Ok(lista) => lista,
        Err(hiba) => {
            let _ = kuldo.send(HatterUzenet::KeresesKesz {
                generacio,
                pontos: Vec::new(),
                hasonlo: Vec::new(),
                megszakitva: false,
                hiba: Some(hiba),
                belyegek: HashMap::new(),
            });
            return;
        }
    };

    let hash_kulcsok: Vec<HashKulcs> = kepek
        .iter()
        .map(|k| (k.ut.clone(), k.mtime_ns, k.meret))
        .collect();
    let elozetes_dhash = index
        .as_ref()
        .and_then(|idx| idx.dhashek_betoltese(&hash_kulcsok).ok())
        .unwrap_or_default();
    let elozetes_gyorskulcs = index
        .as_ref()
        .and_then(|idx| idx.gyorskulcsok_betoltese(&hash_kulcsok).ok())
        .unwrap_or_default();

    let mut kulcs_terkep = HashMap::with_capacity(kepek.len());
    let mut utak = Vec::with_capacity(kepek.len());
    for k in &kepek {
        kulcs_terkep.insert(k.ut.clone(), (k.mtime_ns, k.meret));
        utak.push(k.ut.clone());
    }

    let cache = RefCell::new(GyorstarFolyamat {
        index: index.take(),
        kulcsok: kulcs_terkep.clone(),
        elozetes_dhash,
        elozetes_gyorskulcs,
        uj_dhash: Vec::new(),
        uj_gyorskulcs: Vec::new(),
    });

    let mut utolso_kuld = Instant::now() - HALADAS_KOZ;
    let mut utolso_fazis: Option<KeresesFazis> = None;

    let jelentes = keres_duplikatumokat(
        &utak,
        ALAP_PHASH_KUSZOB,
        |fazis, kesz, osszes| {
            if stop.load(Ordering::Relaxed) {
                return true;
            }
            let most = Instant::now();
            if utolso_fazis != Some(fazis)
                || kesz == osszes
                || most.duration_since(utolso_kuld) >= HALADAS_KOZ
            {
                utolso_fazis = Some(fazis);
                utolso_kuld = most;
                let _ = kuldo.send(HatterUzenet::Haladas {
                    fazis,
                    kesz,
                    osszes,
                });
            }
            stop.load(Ordering::Relaxed)
        },
        || stop.load(Ordering::Relaxed),
        |ut| cache.borrow_mut().dhash(ut),
        |ut| cache.borrow_mut().gyorskulcs(ut),
    );

    cache.borrow_mut().urit();

    let mut belyegek = HashMap::new();
    if !jelentes.megszakitva {
        let mut szukseges = HashSet::new();
        for g in &jelentes.pontos_csoportok {
            szukseges.extend(g.utak.iter().cloned());
        }
        for g in &jelentes.hasonlo_csoportok {
            szukseges.extend(g.utak.iter().cloned());
        }
        for ut in szukseges {
            let betoltott = match (gyorstar.as_deref(), kulcs_terkep.get(&ut)) {
                (Some(g), Some(&(mtime_ns, meret))) => {
                    belyegkep::betolt_vagy_keszit(&ut, meret, mtime_ns, g, |_| {})
                }
                _ => belyegkep::tajolt_belyegkep(&ut),
            };
            if let Ok(px) = betoltott {
                belyegek.insert(ut, px);
            }
        }
    }

    let _ = kuldo.send(HatterUzenet::KeresesKesz {
        generacio,
        pontos: jelentes.pontos_csoportok,
        hasonlo: jelentes.hasonlo_csoportok,
        megszakitva: jelentes.megszakitva,
        hiba: None,
        belyegek,
    });
}

fn muvelet_hatterszalon(munka: MuveletMunka) {
    let MuveletMunka {
        generacio,
        torlendok,
        kukaba,
        teszt_kuka,
        gyoker,
        gyorstar,
        elozo_mappak,
        kuldo,
    } = munka;
    let mut feloldott = HashSet::new();
    let mut hibak = Vec::new();

    for ut in torlendok {
        if kukaba {
            match kep_kukaba(&ut, teszt_kuka.as_deref()) {
                Ok(eredmeny) => {
                    feloldott.insert(ut);
                    if let Some(utolagos) = eredmeny.utolagos_hiba {
                        hibak.push(utolagos);
                    }
                }
                Err(hiba) => hibak.push(hiba),
            }
        } else {
            match athelyezes_duplikatumok_mappaba(&ut) {
                Ok(_) => {
                    feloldott.insert(ut);
                }
                Err(hiba) => hibak.push(hiba),
            }
        }
    }

    let friss_mappak = if feloldott.is_empty() {
        None
    } else {
        let mappak = if let Some(g) = gyorstar.as_deref() {
            let beallitas = figyelt_gyokerek::indulo_beallitas(g, &gyoker);
            let kizart =
                figyelt_gyokerek::kizart_a_sajat_adatmappaval(&beallitas.kizart_gyokerek, g);
            let uj_mappak = figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(
                &gyoker,
                &beallitas.figyelt_gyokerek,
                &kizart,
            );
            if let Ok(mut idx) = Index::megnyit(&g.join(INDEX_FAJL)) {
                let _ = idx.frissit(&uj_mappak);
            }
            uj_mappak
        } else {
            pr_scan::fa_beolvas(&gyoker)
        };
        let valtozasok = pr_scan::kulonbseg(&elozo_mappak, &mappak);
        Some((mappak, valtozasok))
    };

    let _ = kuldo.send(HatterUzenet::MuveletKesz {
        generacio,
        feloldott,
        hibak,
        friss_mappak,
    });
}
