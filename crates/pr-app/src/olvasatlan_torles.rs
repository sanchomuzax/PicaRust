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

/// Egy elindított háttértörlés adatai. A sorszám az indításkori visszavonásszám: ha közben új
/// kép érkezik a mappába, a szám nő, és a szál ebből tudja, hogy a kérése elavult.
struct TorlesiKeres {
    kulcs: String,
    mappa: PathBuf,
    kepek: Vec<PathBuf>,
    visszavonas_sorszam: u64,
}

/// A már elindított és az indexfrissítésre váró olvasatlan-törlések befejezési jelzője.
#[derive(Clone)]
pub(crate) struct OlvasatlanTorlesVarakozas {
    index_ut: PathBuf,
    aktiv: Arc<(Mutex<usize>, Condvar)>,
    varando: Arc<AtomicBool>,
    kilepesi_varakozas_elindult: Arc<AtomicBool>,
    ujratorlendo: Arc<Mutex<UjratorlendoLista>>,
    indexben_torlesre_varo: Arc<Mutex<UjratorlendoLista>>,
    /// Mappánként hányszor vonta vissza új kép a függő törlést. Zárolási sorrend: előbb az
    /// `ujratorlendo`, utána ez.
    visszavonasok: Arc<Mutex<HashMap<String, u64>>>,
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
            visszavonasok: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn visszavonas_sorszam(&self, kulcs: &str) -> u64 {
        self.visszavonasok
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(kulcs)
            .copied()
            .unwrap_or(0)
    }

    /// A háttérszál törlése. Ha a kérést közben új kép visszavonta, a szál nem ír az indexbe, és
    /// a hibáját sem teszi vissza újrapróbálásra: a mappa az új kép miatt olvasatlan marad.
    fn torlest_vegrehajt(&self, index_ut: &Path, keres: TorlesiKeres) -> Result<bool, String> {
        let ervenyes = || self.visszavonas_sorszam(&keres.kulcs) == keres.visszavonas_sorszam;
        let eredmeny = olvasottra_allit(index_ut, &keres.mappa, ervenyes);
        // a visszavonás is ezt a zárat fogja, így a döntés és a visszatétel közé nem csúszhat be
        let mut ujratorlendo = self
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !ervenyes() {
            return eredmeny;
        }
        if eredmeny.is_ok() {
            drop(ujratorlendo);
            self.indexben_torlesre_varo
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&keres.kulcs);
            return eredmeny;
        }
        let (_, meglevo_kepek) = ujratorlendo
            .entry(keres.kulcs)
            .or_insert_with(|| (keres.mappa, Vec::new()));
        for kep in keres.kepek {
            if !meglevo_kepek.contains(&kep) {
                meglevo_kepek.push(kep);
            }
        }
        self.varando.store(true, Ordering::Release);
        eredmeny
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

    /// Egyszer indít kilépési mentést; későbbi híváskor az új munka csak a TSV-be kerül.
    pub(crate) fn kilepo_munkat_indit(&self) -> bool {
        if self
            .kilepesi_varakozas_elindult
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            self.kilepo_munkat_ment();
            return false;
        }
        if !self.varando.swap(false, Ordering::AcqRel) {
            return true;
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
        true
    }

    /// A második kilépési körben érkező munkát lemezre teszi, de nem indít új háttérszálat.
    fn kilepo_munkat_ment(&self) {
        let mut hatralevo = self
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        hatralevo.extend(
            self.indexben_torlesre_varo
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        );
        let hatralevo: Vec<(PathBuf, Vec<PathBuf>)> = hatralevo.into_values().collect();
        if !hatralevo.is_empty() {
            if let Err(hiba) = fuggoben_olvasott_ir(&self.index_ut, &hatralevo) {
                naplo(&format!(
                    "a második kilépési kör függő olvasásmentése nem sikerült: {hiba}"
                ));
            }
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
    #[cfg(test)]
    pub(crate) fn varj_kilepeskor(&self, hatarido: Duration) -> Option<bool> {
        if !self.kilepo_munkat_indit() {
            return None;
        }
        self.kilepo_munkat_varakozas(hatarido)
    }

    /// Az egyszer elindított kilépési munkát megvárja a közös határidő végéig.
    pub(crate) fn kilepo_munkat_varakozas(&self, hatarido: Duration) -> Option<bool> {
        let (aktiv, kesz) = &*self.aktiv;
        let mut aktiv = aktiv.lock().unwrap_or_else(PoisonError::into_inner);
        if *aktiv == 0 {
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
        #[cfg(test)]
        {
            *KILEPO_INDÍTÁS_DB
                .get_or_init(Default::default)
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(self.index_ut.clone())
                .or_default() += 1;
        }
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

    /// Új kép érkezett a mappába: a függő törlés érvényét veszti, a már futó szálé is.
    pub(crate) fn ujratorlendo_torol(&self, kulcs: &str) {
        let mut ujratorlendo = self
            .varakozas
            .ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        ujratorlendo.remove(kulcs);
        *self
            .varakozas
            .visszavonasok
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(kulcs.to_owned())
            .or_default() += 1;
        drop(ujratorlendo);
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
            self.torol_mappat(mappa, kulcs, kepek);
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
        self.torol_mappat(mappa, kulcs, kepek);
    }

    fn torol_mappat(&mut self, mappa: PathBuf, kulcs: String, kepek: Vec<PathBuf>) {
        let index_ut = self.index_ut.clone();
        let ki = self.ki.clone();
        self.varakozas
            .indexben_torlesre_varo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(kulcs.clone(), (mappa.clone(), kepek.clone()));
        self.varakozas.munka_indul();
        let varakozas = self.varakozas.clone();
        let keres = TorlesiKeres {
            visszavonas_sorszam: varakozas.visszavonas_sorszam(&kulcs),
            kulcs: kulcs.clone(),
            mappa: mappa.clone(),
            kepek: kepek.clone(),
        };
        let inditas = std::thread::Builder::new()
            .name("picarust-olvasottra-allitas".to_owned())
            .spawn(move || {
                let _befejezo = OlvasatlanTorlesBefejezo(varakozas.clone());
                prioritas::sajat_szal(prioritas::HATTER);
                let eredmeny = varakozas.torlest_vegrehajt(&index_ut, keres);
                let _ = ki.send(Eredmeny::OlvasottraAllitva(eredmeny));
            });
        match inditas {
            Ok(_) => self.fuggoben += 1,
            Err(hiba) => {
                self.varakozas.munka_kesz();
                self.varakozas
                    .indexben_torlesre_varo
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&kulcs);
                self.varakozas
                    .ujratorlendo
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(kulcs, (mappa, kepek));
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

    /// A kilépési próbák az új szál indítását ellenőrzik ezzel a pillanatfelvétellel.
    #[cfg(test)]
    pub(crate) fn aktiv_munkak_szama(&self) -> usize {
        *self.aktiv.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A zárási próba a kilépő szálak indítását akkor is számolja, ha azok gyorsan befejeződnek.
    #[cfg(test)]
    pub(crate) fn teszt_kilepo_munkak_szama(&self) -> usize {
        KILEPO_INDÍTÁS_DB
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&self.index_ut)
            .copied()
            .unwrap_or_default()
    }

    /// A zárási teszt az első mentés után érkező újrapróbálható kérést teszi sorba.
    #[cfg(test)]
    pub(crate) fn teszt_ujratorlendo_felvesz(
        &self,
        kulcs: String,
        mappa: PathBuf,
        kepek: Vec<PathBuf>,
    ) {
        self.ujratorlendo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(kulcs, (mappa, kepek));
        self.varando.store(true, Ordering::Release);
    }
}

struct OlvasatlanTorlesBefejezo(OlvasatlanTorlesVarakozas);

impl Drop for OlvasatlanTorlesBefejezo {
    fn drop(&mut self) {
        self.0.munka_kesz();
    }
}

/// Az index az albumfrissítéssel és a kereséssel közös sorban dolgozik (`index_sor`). A sorra
/// várás alatt visszavont kérés nem ír: a közben beindexelt új kép jelölését törölné.
fn olvasottra_allit(
    index_ut: &Path,
    mappa: &Path,
    ervenyes: impl Fn() -> bool,
) -> Result<bool, String> {
    let _sor = index_sor::sorra_var(index_ut);
    if !ervenyes() {
        return Ok(false);
    }
    #[cfg(test)]
    teszt_torles_megallasa(index_ut);
    let mut index = Index::megnyit(index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(mappa)
        .map_err(|hiba| hiba.to_string())
}

fn kilepo_torles_vegrehajt(
    varakozas: &OlvasatlanTorlesVarakozas,
    hatralevo: &[(PathBuf, Vec<PathBuf>)],
) {
    let _ = fuggoben_olvasott_ir(&varakozas.index_ut, hatralevo);
    #[cfg(test)]
    if let Some(jelzo) = KILEPO_IRAS_JELZOK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&varakozas.index_ut)
    {
        let _ = jelzo.send(Instant::now());
    }
    let _sor = index_sor::sorra_var(&varakozas.index_ut);
    let mut feldolgozott = Vec::new();
    match Index::megnyit(&varakozas.index_ut) {
        Ok(mut index) => {
            for (mappa, uj_kepek) in hatralevo {
                #[cfg(test)]
                let torles_eredmeny =
                    tesztek::kilepo_olvasottra_allit(&mut index, &varakozas.index_ut, mappa);
                #[cfg(not(test))]
                let torles_eredmeny = index
                    .olvasottra_allit(mappa)
                    .map_err(|hiba| hiba.to_string());
                let torles_sikeres = match torles_eredmeny {
                    Ok(_) => true,
                    Err(hiba) => {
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
                if torles_sikeres && mind_indexelt {
                    feldolgozott.push(FuggobenOlvasott {
                        mappa: mappa.clone(),
                        kepek: uj_kepek.clone(),
                        ujabb_kep: false,
                    });
                }
            }
        }
        Err(hiba) => {
            naplo(&format!(
                "az index megnyitása kilépéskor nem sikerült: {hiba}"
            ));
        }
    }
    if !feldolgozott.is_empty() {
        if let Err(hiba) = fuggoben_olvasott_torol(&varakozas.index_ut, &feldolgozott) {
            naplo(&format!(
                "a sikeresen feldolgozott kilépési jelölések TSV-törlése nem sikerült: {hiba}"
            ));
        }
    }
}

fn fuggoben_olvasott_ut(index_ut: &Path) -> PathBuf {
    index_ut.with_file_name(FUGGOBEN_OLVASOTT_FAJL)
}

/// Az út a függő fájlban: Unixon a nyers bájtok, mert az index is bájtokkal azonosít, és a nem
/// UTF-8 nevű mappa útja másképp nem egyezne a visszaolvasás után.
fn hexbe(ut: &Path) -> String {
    #[cfg(unix)]
    let bajtok = std::os::unix::ffi::OsStrExt::as_bytes(ut.as_os_str());
    #[cfg(not(unix))]
    let szoveg = ut.to_string_lossy();
    #[cfg(not(unix))]
    let bajtok = szoveg.as_bytes();
    let mut ki = String::with_capacity(bajtok.len() * 2);
    for bajt in bajtok {
        ki.push_str(&format!("{bajt:02x}"));
    }
    ki
}

fn hexbol(hexa: &str) -> Option<PathBuf> {
    let (parok, maradek) = hexa.as_bytes().as_chunks::<2>();
    if !maradek.is_empty() {
        return None;
    }
    let mut bajtok = Vec::with_capacity(parok.len());
    for darab in parok {
        let resz = std::str::from_utf8(darab).ok()?;
        bajtok.push(u8::from_str_radix(resz, 16).ok()?);
    }
    #[cfg(unix)]
    let ut = <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(bajtok);
    #[cfg(not(unix))]
    let ut = std::ffi::OsString::from(String::from_utf8(bajtok).ok()?);
    Some(PathBuf::from(ut))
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

#[cfg(test)]
static KILEPO_INDÍTÁS_DB: std::sync::OnceLock<Mutex<HashMap<PathBuf, usize>>> =
    std::sync::OnceLock::new();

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
    let friss_mappak: HashSet<PathBuf> = tetelek.iter().map(|(mappa, _)| mappa.clone()).collect();
    for tetel in &mut meglevo {
        if friss_mappak.contains(&tetel.mappa) {
            tetel.ujabb_kep = false;
        }
    }
    meglevo.extend(tetelek.iter().map(|(mappa, kepek)| FuggobenOlvasott {
        mappa: mappa.clone(),
        kepek: kepek.clone(),
        ujabb_kep: false,
    }));
    fuggoben_olvasott_ment_zar_nelkul(index_ut, &mappankent_osszevon(meglevo))
}

/// Mappánként egy bejegyzés marad: a képek egyesítve, az újabb bejegyzés jelzője érvényes.
fn mappankent_osszevon(tetelek: Vec<FuggobenOlvasott>) -> Vec<FuggobenOlvasott> {
    let mut eredmeny: Vec<FuggobenOlvasott> = Vec::new();
    for tetel in tetelek {
        let Some(meglevo) = eredmeny.iter_mut().find(|elem| elem.mappa == tetel.mappa) else {
            eredmeny.push(tetel);
            continue;
        };
        meglevo.ujabb_kep = tetel.ujabb_kep;
        for kep in tetel.kepek {
            if !meglevo.kepek.contains(&kep) {
                meglevo.kepek.push(kep);
            }
        }
    }
    eredmeny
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
        tartalom.push_str(&hexbe(&tetel.mappa));
        if tetel.ujabb_kep {
            tartalom.push_str("\tU");
        }
        tartalom.push('\n');
        for kep in &tetel.kepek {
            tartalom.push_str("K\t");
            tartalom.push_str(&hexbe(kep));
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
type TorlesMegallito = (Sender<()>, std::sync::mpsc::Receiver<()>);

#[cfg(test)]
static TORLES_MEGALLITOK: std::sync::OnceLock<Mutex<HashMap<PathBuf, TorlesMegallito>>> =
    std::sync::OnceLock::new();

/// A következő törlőszál az érvényesség ellenőrzése után, az indexművelet előtt megáll: jelez a
/// kapott vevőn, és a kapott küldő jelére megy tovább. Így a próba a művelet közben érkező új
/// képet alvás nélkül tudja időzíteni.
#[cfg(test)]
pub(crate) fn teszt_torlest_megallit(
    index_ut: &Path,
) -> (std::sync::mpsc::Receiver<()>, Sender<()>) {
    let (megallt_ki, megallt_be) = std::sync::mpsc::channel();
    let (tovabb_ki, tovabb_be) = std::sync::mpsc::channel();
    TORLES_MEGALLITOK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(index_ut.to_path_buf(), (megallt_ki, tovabb_be));
    (megallt_be, tovabb_ki)
}

#[cfg(test)]
fn teszt_torles_megallasa(index_ut: &Path) {
    let megallito = TORLES_MEGALLITOK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(index_ut);
    if let Some((megallt, tovabb)) = megallito {
        let _ = megallt.send(());
        let _ = tovabb.recv_timeout(Duration::from_secs(10));
    }
}

#[cfg(test)]
static KILEPO_IRAS_JELZOK: std::sync::OnceLock<Mutex<HashMap<PathBuf, Sender<Instant>>>> =
    std::sync::OnceLock::new();

/// A kilépő szál a függő fájl kiírása után ide küldi a kiírás időpontját; a próbák erre várnak.
#[cfg(test)]
pub(crate) fn teszt_kilepo_iras_jelzo(index_ut: &Path) -> std::sync::mpsc::Receiver<Instant> {
    let (ki, be) = std::sync::mpsc::channel();
    KILEPO_IRAS_JELZOK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(index_ut.to_path_buf(), ki);
    be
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
    // csak a sorvéggel lezárt sor teljes: a csonka utolsó sor útja rövidebb lenne a valódinál
    let teljes_sorok = tartalom.rsplit_once('\n').map_or("", |(teljes, _)| teljes);
    for sor in teljes_sorok.lines() {
        if let Some(adat) = sor.strip_prefix("M\t") {
            let (hexa, jelolo) = adat.split_once('\t').unwrap_or((adat, ""));
            if let Some(ut) = hexbol(hexa) {
                eredmeny.push(FuggobenOlvasott {
                    mappa: ut,
                    kepek: Vec::new(),
                    ujabb_kep: jelolo == "U",
                });
            }
        } else if let Some(hexa) = sor.strip_prefix("K\t") {
            if let (Some(ut), Some(tetel)) = (hexbol(hexa), eredmeny.last_mut()) {
                tetel.kepek.push(ut);
            }
        }
    }
    mappankent_osszevon(eredmeny)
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

/// A sikeresen feldolgozott képeket veszi ki, az időközben hozzáírtakat megtartja. Az újabb kép
/// jelzője nem számít: a feldolgozott képek akkor is kivehetők, ha a jelölés nem jutott lemezre.
pub(crate) fn fuggoben_olvasott_torol(
    index_ut: &Path,
    tetelek: &[FuggobenOlvasott],
) -> std::io::Result<()> {
    let _zar = fuggoben_fajl_zar();
    let mut meglevo = fuggoben_olvasott_beolvas_zar_nelkul(index_ut);
    for tetel in tetelek {
        if tetel.kepek.is_empty() {
            meglevo.retain(|elem| elem.mappa != tetel.mappa);
            continue;
        }
        for elem in meglevo.iter_mut().filter(|elem| elem.mappa == tetel.mappa) {
            elem.kepek.retain(|kep| !tetel.kepek.contains(kep));
        }
        meglevo.retain(|elem| elem.mappa != tetel.mappa || !elem.kepek.is_empty());
    }
    fuggoben_olvasott_ment_zar_nelkul(index_ut, &meglevo)
}

#[cfg(test)]
#[path = "olvasatlan_torles_tesztek.rs"]
pub(crate) mod tesztek;

#[cfg(test)]
#[path = "olvasatlan_torles_538_tesztek.rs"]
mod torles_538_tesztek;
