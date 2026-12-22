//! Az olvasatlan mappajelölés törlése az indexben, háttérszálon (#502).
//!
//! A felület szála nem végez adatbázis-műveletet: a memóriabeli jelölés azonnal törlődik, az
//! indexbeli törlés háttérszálon fut, eredménye eseményben érkezik; a hiba csak naplóba kerül.
//! Ugyanígy tesz a PicasaPy (`_clear_unread`).

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use pr_index::Index;

use crate::munkasok::Eredmeny;
use crate::{index_sor, naplo, oldalsav, prioritas};

const FUGGOBEN_OLVASOTT_FAJL: &str = "fuggoben_olvasott.tsv";

type UjratorlendoLista = HashMap<String, (PathBuf, Vec<PathBuf>)>;

/// A már elindított és az indexfrissítésre váró olvasatlan-törlések befejezési jelzője.
#[derive(Clone)]
pub(crate) struct OlvasatlanTorlesVarakozas {
    index_ut: PathBuf,
    aktiv: Arc<(Mutex<usize>, Condvar)>,
    varando: Arc<AtomicBool>,
    kilepesi_varakozas_elindult: Arc<AtomicBool>,
    ujratorlendo: Arc<Mutex<UjratorlendoLista>>,
    indexben_torlesre_varo: Arc<Mutex<UjratorlendoLista>>,
}

impl OlvasatlanTorlesVarakozas {
    fn uj(index_ut: PathBuf) -> Self {
        Self {
            index_ut,
            aktiv: Arc::new((Mutex::new(0), Condvar::new())),
            varando: Arc::new(AtomicBool::new(false)),
            kilepesi_varakozas_elindult: Arc::new(AtomicBool::new(false)),
            ujratorlendo: Arc::new(Mutex::new(HashMap::new())),
            indexben_torlesre_varo: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn munka_indul(&self) {
        self.aktiv_novel();
        self.varando.store(true, Ordering::Release);
    }

    fn aktiv_novel(&self) {
        let (aktiv, _) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        *aktiv += 1;
    }

    fn munka_kesz(&self) {
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        *aktiv = aktiv.saturating_sub(1);
        if *aktiv == 0 {
            kesz.notify_all();
        }
    }

    /// A még ki nem írt olvasottságmentés indítása a többi kilépési várakozás előtt.
    pub(crate) fn kilepo_munkat_indit(&self) {
        if !self.varando.swap(false, Ordering::AcqRel) {
            return;
        }
        let mut hatralevo = self
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
            .collect::<UjratorlendoLista>();
        hatralevo.extend(
            self.indexben_torlesre_varo
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .map(|(kulcs, adat)| (kulcs.clone(), adat.clone())),
        );
        let hatralevo: Vec<(PathBuf, Vec<PathBuf>)> = hatralevo.into_values().collect();
        if !hatralevo.is_empty() {
            self.inditsd_kilepo_torlest(&hatralevo);
        }
    }

    /// A függő indexmunkák mappái; ezek jelölését egy friss lista nem írhatja vissza.
    pub(crate) fn torlesre_varo_mappak(&self) -> HashSet<PathBuf> {
        let mut mappak: HashSet<PathBuf> = self
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .map(|(mappa, _)| mappa.clone())
            .collect();
        mappak.extend(
            self.indexben_torlesre_varo
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .values()
                .map(|(mappa, _)| mappa.clone()),
        );
        mappak
    }

    /// Kilépéskor megvárja a futó és a függő újratörléseket, legfeljebb a megadott időtartamig.
    pub(crate) fn varj_kilepeskor(&self, hatarido: Duration) -> Option<bool> {
        self.kilepo_munkat_indit();
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        if *aktiv == 0 {
            return None;
        }
        if self
            .kilepesi_varakozas_elindult
            .swap(true, Ordering::AcqRel)
        {
            return None;
        }
        let hatar = Instant::now() + hatarido;
        while *aktiv > 0 {
            let hatralevo = hatar.saturating_duration_since(Instant::now());
            if hatralevo.is_zero() {
                naplo("az olvasatlan jelölés törlése bezáráskor túllépte a határidőt");
                return Some(false);
            }
            let eredmeny = kesz.wait_timeout(aktiv, hatralevo);
            let (kovetkezo, varakozas) = eredmeny.unwrap_or_else(PoisonError::into_inner);
            aktiv = kovetkezo;
            if varakozas.timed_out() && *aktiv > 0 {
                naplo("az olvasatlan jelölés törlése bezáráskor túllépte a határidőt");
                return Some(false);
            }
        }
        Some(true)
    }

    fn inditsd_kilepo_torlest(&self, hatralevo: &[(PathBuf, Vec<PathBuf>)]) {
        self.aktiv_novel();
        let varakozas = self.clone();
        let szal_hatralevo = hatralevo.to_vec();
        let inditas = std::thread::Builder::new()
            .name("picarust-olvasottra-kilepes".to_owned())
            .spawn(move || {
                let _befejezo = OlvasatlanTorlesBefejezo(varakozas.clone());
                prioritas::sajat_szal(prioritas::HATTER);
                kilepo_torles_vegrehajt(&varakozas, &szal_hatralevo);
            });
        if let Err(hiba) = inditas {
            self.munka_kesz();
            naplo(&format!(
                "a kilépéskori olvasatlan-törlés nem indult el: {hiba}"
            ));
        }
    }
}

/// A háttérben futó törlések indítója és nyilvántartója.
pub(crate) struct OlvasatlanTorlo {
    index_ut: PathBuf,
    ki: Sender<Eredmeny>,
    fuggoben: usize,
    varakozas: OlvasatlanTorlesVarakozas,
}

impl OlvasatlanTorlo {
    pub(crate) fn uj(index_ut: PathBuf, ki: Sender<Eredmeny>) -> Self {
        Self {
            varakozas: OlvasatlanTorlesVarakozas::uj(index_ut.clone()),
            index_ut,
            ki,
            fuggoben: 0,
        }
    }

    pub(crate) fn ujratorlendo_felvesz(
        &self,
        kulcs: String,
        mappa: PathBuf,
        uj_kepek: Vec<PathBuf>,
    ) {
        self.varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(kulcs, (mappa, uj_kepek));
        self.varakozas.varando.store(true, Ordering::Release);
    }

    pub(crate) fn ujratorlendo_torol(&self, kulcs: &str) {
        self.varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(kulcs);
        self.varakozas
            .indexben_torlesre_varo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(kulcs);
    }

    pub(crate) fn ujratorlendo_indit(&mut self) {
        let mappak: Vec<(String, PathBuf, Vec<PathBuf>)> = self
            .varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
            .map(|(kulcs, (mappa, kepek))| (kulcs, mappa, kepek))
            .collect();
        for (kulcs, mappa, kepek) in mappak {
            self.torol_mappat(mappa, Some((kulcs, kepek)));
        }
    }

    /// Háttérszálon törli a mappa jelölését az indexben; az eredmény `OlvasottraAllitva`
    /// eseményként érkezik vissza.
    pub(crate) fn torol(&mut self, mappa: PathBuf) {
        let kulcs = oldalsav::osszehasonlito_alak(&mappa.to_string_lossy());
        let kepek = self
            .varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&kulcs)
            .map_or_else(Vec::new, |(_, kepek)| kepek.clone());
        self.torol_mappat(mappa, Some((kulcs, kepek)));
    }

    fn torol_mappat(&mut self, mappa: PathBuf, ujratorlendo: Option<(String, Vec<PathBuf>)>) {
        let index_ut = self.index_ut.clone();
        let ki = self.ki.clone();
        if let Some((kulcs, kepek)) = &ujratorlendo {
            self.varakozas
                .indexben_torlesre_varo
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(kulcs.clone(), (mappa.clone(), kepek.clone()));
        }
        self.varakozas.munka_indul();
        let varakozas = self.varakozas.clone();
        let szal_ujratorlendo = ujratorlendo.clone();
        let hibakor_mappa = mappa.clone();
        let inditas = std::thread::Builder::new()
            .name("picarust-olvasottra-allitas".to_owned())
            .spawn(move || {
                let _befejezo = OlvasatlanTorlesBefejezo(varakozas.clone());
                prioritas::sajat_szal(prioritas::HATTER);
                let szal_hibakor_mappa = mappa.clone();
                let eredmeny = olvasottra_allit(&index_ut, &mappa);
                if let Some((kulcs, kepek)) = szal_ujratorlendo {
                    if eredmeny.is_ok() {
                        varakozas
                            .indexben_torlesre_varo
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .remove(&kulcs);
                    } else {
                        let mut ujratorlendo = varakozas
                            .ujratorlendo
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner);
                        let (_, meglevokepek) = ujratorlendo
                            .entry(kulcs)
                            .or_insert_with(|| (szal_hibakor_mappa, Vec::new()));
                        for kep in kepek {
                            if !meglevokepek.contains(&kep) {
                                meglevokepek.push(kep);
                            }
                        }
                        varakozas.varando.store(true, Ordering::Release);
                    }
                }
                let _ = ki.send(Eredmeny::OlvasottraAllitva(eredmeny));
            });
        match inditas {
            Ok(_) => self.fuggoben += 1,
            Err(hiba) => {
                self.varakozas.munka_kesz();
                if let Some((kulcs, kepek)) = ujratorlendo {
                    self.varakozas
                        .indexben_torlesre_varo
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&kulcs);
                    self.varakozas
                        .ujratorlendo
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(kulcs, (hibakor_mappa, kepek));
                }
                naplo(&format!(
                    "az olvasatlan jelölés törlése nem indult el: {hiba}"
                ));
            }
        }
    }

    pub(crate) fn varakozas(&self) -> OlvasatlanTorlesVarakozas {
        self.varakozas.clone()
    }

    /// A háttérszál eredménye: a hiba naplóba kerül, a megnyitás már megtörtént.
    pub(crate) fn kesz(&mut self, eredmeny: &Result<bool, String>) {
        self.fuggoben = self.fuggoben.saturating_sub(1);
        if let Err(hiba) = eredmeny {
            naplo(&format!(
                "az olvasatlan jelölés törlése nem sikerült: {hiba}"
            ));
        }
    }

    /// Hány törlés fut még; a tesztek ezt várják ki.
    #[cfg(test)]
    pub(crate) fn fuggoben(&self) -> usize {
        self.fuggoben
    }
}

impl OlvasatlanTorlesVarakozas {
    /// Megvárja az összes elindított törlőszál befejezését a tesztek takarítása előtt.
    #[cfg(test)]
    pub(crate) fn kivar(&self) {
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        while *aktiv > 0 {
            aktiv = kesz.wait(aktiv).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

struct OlvasatlanTorlesBefejezo(OlvasatlanTorlesVarakozas);

impl Drop for OlvasatlanTorlesBefejezo {
    fn drop(&mut self) {
        self.0.munka_kesz();
    }
}

/// Az index az albumfrissítéssel és a kereséssel közös sorban dolgozik (`index_sor`).
fn olvasottra_allit(index_ut: &Path, mappa: &Path) -> Result<bool, String> {
    let _sor = index_sor::sorra_var(index_ut);
    let mut index = Index::megnyit(index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(mappa)
        .map_err(|hiba| hiba.to_string())
}

fn kilepo_torles_vegrehajt(
    varakozas: &OlvasatlanTorlesVarakozas,
    hatralevo: &[(PathBuf, Vec<PathBuf>)],
) {
    #[cfg(test)]
    if let Some(ido) = KILEPO_IRAS_KESLELTETESEK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&varakozas.index_ut)
    {
        std::thread::sleep(ido);
    }
    let _ = fuggoben_olvasott_ir(&varakozas.index_ut, hatralevo);
    let _sor = index_sor::sorra_var(&varakozas.index_ut);
    let mut minden_torolheto = true;
    match Index::megnyit(&varakozas.index_ut) {
        Ok(mut index) => {
            for (mappa, uj_kepek) in hatralevo {
                let torles_sikeres = match index.olvasottra_allit(mappa) {
                    Ok(_) => true,
                    Err(hiba) => {
                        minden_torolheto = false;
                        naplo(&format!(
                            "az olvasatlan jelölés kilépéskori törlése nem sikerült: {hiba}"
                        ));
                        false
                    }
                };
                let mind_indexelt = index.kepek(mappa).is_ok_and(|kepek| {
                    let ismert: std::collections::HashSet<PathBuf> =
                        kepek.into_iter().map(|kep| kep.ut).collect();
                    uj_kepek.iter().all(|kep| ismert.contains(kep))
                });
                if !torles_sikeres || !mind_indexelt {
                    minden_torolheto = false;
                }
            }
        }
        Err(hiba) => {
            naplo(&format!(
                "az index megnyitása kilépéskor nem sikerült: {hiba}"
            ));
            minden_torolheto = false;
        }
    }
    if minden_torolheto {
        let feldolgozott: Vec<FuggobenOlvasott> = hatralevo
            .iter()
            .map(|(mappa, kepek)| FuggobenOlvasott {
                mappa: mappa.clone(),
                kepek: kepek.clone(),
                ujabb_kep: false,
            })
            .collect();
        let _ = fuggoben_olvasott_torol(&varakozas.index_ut, &feldolgozott);
    }
}

fn fuggoben_olvasott_ut(index_ut: &Path) -> PathBuf {
    index_ut.with_file_name(FUGGOBEN_OLVASOTT_FAJL)
}

fn hexbe(szoveg: &str) -> String {
    let mut ki = String::with_capacity(szoveg.len() * 2);
    for bajt in szoveg.as_bytes() {
        ki.push_str(&format!("{bajt:02x}"));
    }
    ki
}

fn hexbol(hexa: &str) -> Option<String> {
    let (parok, maradek) = hexa.as_bytes().as_chunks::<2>();
    if !maradek.is_empty() {
        return None;
    }
    let mut bajtok = Vec::with_capacity(parok.len());
    for darab in parok {
        let resz = std::str::from_utf8(darab).ok()?;
        bajtok.push(u8::from_str_radix(resz, 16).ok()?);
    }
    String::from_utf8(bajtok).ok()
}

/// A kilépéskor elmentett megnyitott képek és az első indexfrissítés döntése.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FuggobenOlvasott {
    pub(crate) mappa: PathBuf,
    pub(crate) kepek: Vec<PathBuf>,
    /// Igaz, ha a mentés után újabb kép érkezett, ezért a mappát olvasatlanul kell hagyni.
    pub(crate) ujabb_kep: bool,
}

static FUGGOBEN_FAJL_ZAR: std::sync::OnceLock<Mutex<()>> = std::sync::OnceLock::new();

fn fuggoben_fajl_zar() -> std::sync::MutexGuard<'static, ()> {
    FUGGOBEN_FAJL_ZAR
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn fuggoben_olvasott_ir(
    index_ut: &Path,
    tetelek: &[(PathBuf, Vec<PathBuf>)],
) -> std::io::Result<()> {
    let _zar = fuggoben_fajl_zar();
    let mut meglevo = fuggoben_olvasott_beolvas_zar_nelkul(index_ut);
    meglevo.extend(tetelek.iter().map(|(mappa, kepek)| FuggobenOlvasott {
        mappa: mappa.clone(),
        kepek: kepek.clone(),
        ujabb_kep: false,
    }));
    fuggoben_olvasott_ment_zar_nelkul(index_ut, &meglevo)
}

fn fuggoben_olvasott_ment_zar_nelkul(
    index_ut: &Path,
    tetelek: &[FuggobenOlvasott],
) -> std::io::Result<()> {
    let cel = fuggoben_olvasott_ut(index_ut);
    if tetelek.is_empty() {
        match std::fs::remove_file(cel) {
            Ok(()) => return Ok(()),
            Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(hiba) => return Err(hiba),
        }
    }
    let mut tartalom = String::new();
    for tetel in tetelek {
        tartalom.push_str("M\t");
        tartalom.push_str(&hexbe(&tetel.mappa.to_string_lossy()));
        if tetel.ujabb_kep {
            tartalom.push_str("\tU");
        }
        tartalom.push('\n');
        for kep in &tetel.kepek {
            tartalom.push_str("K\t");
            tartalom.push_str(&hexbe(&kep.to_string_lossy()));
            tartalom.push('\n');
        }
    }
    #[cfg(test)]
    FUGGOBEN_IRAS_SZALAK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(
            cel.clone(),
            std::thread::current().name().unwrap_or("").to_owned(),
        );
    let eredmeny = atomi_fajlba_ir(&cel, |ut| {
        let mut fajl = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(ut)?;
        fajl.write_all(tartalom.as_bytes())?;
        fajl.sync_all()
    });
    if let Err(hiba) = &eredmeny {
        naplo(&format!(
            "a függőben lévő olvasott mappák mentése nem sikerült: {hiba}"
        ));
    }
    eredmeny
}

fn atomi_fajlba_ir(
    cel: &Path,
    iras: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    static SORSZAM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nev = cel
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new(FUGGOBEN_OLVASOTT_FAJL));
    let mut ideiglenes_nev = std::ffi::OsString::from(".");
    ideiglenes_nev.push(nev);
    ideiglenes_nev.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        SORSZAM.fetch_add(1, Ordering::Relaxed)
    ));
    let ideiglenes = cel.with_file_name(ideiglenes_nev);
    let eredmeny = iras(&ideiglenes).and_then(|()| std::fs::rename(&ideiglenes, cel));
    if eredmeny.is_err() {
        let _ = std::fs::remove_file(ideiglenes);
    }
    eredmeny
}

#[cfg(test)]
static FUGGOBEN_IRAS_SZALAK: std::sync::OnceLock<Mutex<HashMap<PathBuf, String>>> =
    std::sync::OnceLock::new();

#[cfg(test)]
static KILEPO_IRAS_KESLELTETESEK: std::sync::OnceLock<Mutex<HashMap<PathBuf, Duration>>> =
    std::sync::OnceLock::new();

#[cfg(test)]
pub(crate) fn kilepo_irast_kesleltet(index_ut: &Path, ido: Duration) {
    KILEPO_IRAS_KESLELTETESEK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(index_ut.to_path_buf(), ido);
}

pub(crate) fn fuggoben_olvasott_beolvas(index_ut: &Path) -> Vec<FuggobenOlvasott> {
    let _zar = fuggoben_fajl_zar();
    fuggoben_olvasott_beolvas_zar_nelkul(index_ut)
}

fn fuggoben_olvasott_beolvas_zar_nelkul(index_ut: &Path) -> Vec<FuggobenOlvasott> {
    let Ok(tartalom) = std::fs::read_to_string(fuggoben_olvasott_ut(index_ut)) else {
        return Vec::new();
    };
    let mut eredmeny: Vec<FuggobenOlvasott> = Vec::new();
    for sor in tartalom.lines() {
        if let Some(adat) = sor.strip_prefix("M\t") {
            let (hexa, jelolo) = adat.split_once('\t').unwrap_or((adat, ""));
            if let Some(ut) = hexbol(hexa) {
                eredmeny.push(FuggobenOlvasott {
                    mappa: PathBuf::from(ut),
                    kepek: Vec::new(),
                    ujabb_kep: jelolo == "U",
                });
            }
        } else if let Some(hexa) = sor.strip_prefix("K\t") {
            if let (Some(ut), Some(tetel)) = (hexbol(hexa), eredmeny.last_mut()) {
                tetel.kepek.push(PathBuf::from(ut));
            }
        }
    }
    eredmeny
}

/// Azt, hogy érkezett-e újabb kép, a képfájl frissítése előtt lemezre írja.
pub(crate) fn fuggoben_olvasott_ujabb_kep_jelol(
    index_ut: &Path,
    tetelek: &[FuggobenOlvasott],
) -> std::io::Result<()> {
    let _zar = fuggoben_fajl_zar();
    let mut meglevo = fuggoben_olvasott_beolvas_zar_nelkul(index_ut);
    let mut valtozott = false;
    for tetel in tetelek.iter().filter(|tetel| tetel.ujabb_kep) {
        let mut keresett = tetel.clone();
        keresett.ujabb_kep = false;
        if let Some(talalat) = meglevo.iter_mut().find(|elem| **elem == keresett) {
            talalat.ujabb_kep = true;
            valtozott = true;
        }
    }
    if valtozott {
        #[cfg(test)]
        if FUGGOBEN_IRAS_HIBA_EGYSZER
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(index_ut)
            .unwrap_or(false)
        {
            return Err(std::io::Error::other("szimulált függőfájl-írási hiba"));
        }
        fuggoben_olvasott_ment_zar_nelkul(index_ut, &meglevo)?;
    }
    Ok(())
}

#[cfg(test)]
static FUGGOBEN_IRAS_HIBA_EGYSZER: std::sync::OnceLock<Mutex<HashMap<PathBuf, bool>>> =
    std::sync::OnceLock::new();

#[cfg(test)]
pub(crate) fn teszt_fuggoben_iras_hiba_egyszer(index_ut: &Path) {
    FUGGOBEN_IRAS_HIBA_EGYSZER
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(index_ut.to_path_buf(), true);
}

/// A sikeresen feldolgozott pillanatképeket veszi ki, az időközben hozzáírtakat megtartja.
pub(crate) fn fuggoben_olvasott_torol(
    index_ut: &Path,
    tetelek: &[FuggobenOlvasott],
) -> std::io::Result<()> {
    let _zar = fuggoben_fajl_zar();
    let mut meglevo = fuggoben_olvasott_beolvas_zar_nelkul(index_ut);
    for tetel in tetelek {
        if let Some(hely) = meglevo.iter().position(|elem| elem == tetel) {
            meglevo.remove(hely);
        }
    }
    fuggoben_olvasott_ment_zar_nelkul(index_ut, &meglevo)
}

#[cfg(test)]
mod tesztek {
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
                "pr-538-fuggoben-{}-{}",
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
    fn lejart_hataridonel_a_hatter_szal_ment_az_indexsor_elott() -> Result<(), String> {
        let konyvtar = TesztKonyvtar::uj()?;
        let index_ut = konyvtar.0.join("index.sqlite");
        let mappa = konyvtar.0.join("Ékezetes mappa");
        let kep = mappa.join("Árvíztűrő.jpg");
        let varakozas = OlvasatlanTorlesVarakozas::uj(index_ut.clone());
        varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert("kulcs".to_owned(), (mappa.clone(), vec![kep]));
        varakozas.varando.store(true, Ordering::Release);
        let fajl = fuggoben_olvasott_ut(&index_ut);
        FUGGOBEN_IRAS_SZALAK
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&fajl);

        let sor = index_sor::sorra_var(&index_ut);
        let eredmeny = varakozas.varj_kilepeskor(Duration::from_millis(30));
        let megvan_a_zar_alatt = std::fs::read(&fajl).is_ok();
        let iro_szal = FUGGOBEN_IRAS_SZALAK
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&fajl)
            .cloned();
        drop(sor);
        varakozas.kivar();

        assert_eq!(eredmeny, Some(false), "a határidőnek lejártnak kell lennie");
        assert!(
            megvan_a_zar_alatt,
            "a függő fájlnak az indexsor előtt meg kell lennie"
        );
        assert_eq!(
            iro_szal.as_deref(),
            Some("picarust-olvasottra-kilepes"),
            "a függő fájlt a kilépő háttérszálnak kell kiírnia"
        );
        Ok(())
    }

    #[test]
    fn fuggoben_fajl_atomi_irasa_es_hibas_sorokkal_is_beolvashato() -> Result<(), String> {
        let konyvtar = TesztKonyvtar::uj()?;
        let index_ut = konyvtar.0.join("index.sqlite");
        let fajl = fuggoben_olvasott_ut(&index_ut);
        std::fs::write(&fajl, "régi teljes adat").map_err(|hiba| hiba.to_string())?;

        let eredmeny = atomi_fajlba_ir(&fajl, |ideiglenes| {
            std::fs::write(ideiglenes, b"M\tcsont")?;
            Err(std::io::Error::other("szimulált írási hiba"))
        });
        assert!(eredmeny.is_err());
        assert_eq!(
            std::fs::read_to_string(&fajl).map_err(|hiba| hiba.to_string())?,
            "régi teljes adat",
            "a félbeszakadt írás nem ronthatja el a korábbi fájlt"
        );

        let mappa = konyvtar.0.join("Árvíztűrő tükörfúrógép");
        let kep = mappa.join("Ősz.jpg");
        let tetelek = [(mappa.clone(), vec![kep.clone()])];
        fuggoben_olvasott_ir(&index_ut, &tetelek).map_err(|hiba| hiba.to_string())?;
        let mut tartalom = std::fs::read_to_string(&fajl).map_err(|hiba| hiba.to_string())?;
        tartalom.push_str("M\tzz\nK\tc3");
        std::fs::write(&fajl, tartalom).map_err(|hiba| hiba.to_string())?;
        assert_eq!(
            fuggoben_olvasott_beolvas(&index_ut),
            vec![FuggobenOlvasott {
                mappa: mappa.clone(),
                kepek: vec![kep.clone()],
                ujabb_kep: false,
            }],
            "a csonka utolsó sor és a hibás hexa ne dobja el az érvényes, ékezetes utat"
        );
        Ok(())
    }

    #[test]
    fn ket_kilepes_fuggo_bejegyzesei_zart_indexnel_osszeadodnak_538() -> Result<(), String> {
        let konyvtar = TesztKonyvtar::uj()?;
        let index_ut = konyvtar.0.join("index.sqlite");
        std::fs::create_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
        let elso = konyvtar.0.join("első mappa");
        let elso_kep = elso.join("a.jpg");
        let masodik = konyvtar.0.join("második mappa");
        let masodik_kep = masodik.join("b.jpg");

        fuggoben_olvasott_ir(&index_ut, &[(elso.clone(), vec![elso_kep.clone()])])
            .map_err(|hiba| hiba.to_string())?;
        fuggoben_olvasott_ir(&index_ut, &[(masodik.clone(), vec![masodik_kep.clone()])])
            .map_err(|hiba| hiba.to_string())?;

        assert_eq!(
            fuggoben_olvasott_beolvas(&index_ut),
            vec![
                FuggobenOlvasott {
                    mappa: elso,
                    kepek: vec![elso_kep],
                    ujabb_kep: false,
                },
                FuggobenOlvasott {
                    mappa: masodik.clone(),
                    kepek: vec![masodik_kep.clone()],
                    ujabb_kep: false,
                },
            ],
            "a második kilépés nem írhatja felül az első függő bejegyzését"
        );

        let mut elso_feldolgozva = fuggoben_olvasott_beolvas(&index_ut)[0].clone();
        elso_feldolgozva.ujabb_kep = true;
        fuggoben_olvasott_ujabb_kep_jelol(&index_ut, &[elso_feldolgozva.clone()])
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(
            fuggoben_olvasott_beolvas(&index_ut)[0],
            elso_feldolgozva,
            "a frissítés utáni törlési hiba döntését lemezre kell tenni"
        );
        fuggoben_olvasott_torol(&index_ut, &[elso_feldolgozva]).map_err(|hiba| hiba.to_string())?;
        assert_eq!(
            fuggoben_olvasott_beolvas(&index_ut),
            vec![FuggobenOlvasott {
                mappa: masodik.clone(),
                kepek: vec![masodik_kep.clone()],
                ujabb_kep: false,
            }],
            "csak a sikeresen feldolgozott bejegyzés távolítható el"
        );
        fuggoben_olvasott_torol(
            &index_ut,
            &[FuggobenOlvasott {
                mappa: masodik,
                kepek: vec![masodik_kep],
                ujabb_kep: false,
            }],
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(
            !fuggoben_olvasott_ut(&index_ut).exists(),
            "az üres függőfájlt törölni kell"
        );
        Ok(())
    }
}

#[cfg(test)]
#[path = "olvasatlan_torles_538_tesztek.rs"]
mod torles_538_tesztek;
