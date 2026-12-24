//! Az olvasatlan mappajelölés törlése az indexben, háttérszálon (#502).
//!
//! A felület szála nem végez adatbázis-műveletet: a memóriabeli jelölés azonnal törlődik, az
//! indexbeli törlés háttérszálon fut, eredménye eseményben érkezik; a hiba csak naplóba kerül.
//! Ugyanígy tesz a PicasaPy (`_clear_unread`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use pr_index::Index;

#[path = "olvasatlan_torles_fuggoben.rs"]
mod fuggoben;

#[cfg(test)]
use fuggoben::fuggoben_olvasott_ir;
#[cfg(test)]
use fuggoben::{
    atomi_fajlba_ir, fuggoben_olvasott_ut, hexbe, mappankent_osszevon, FUGGOBEN_IRAS_SZALAK,
};
#[cfg(test)]
pub(crate) use fuggoben::{fuggoben_olvasott_beolvas, teszt_fuggoben_iras_hiba_egyszer};
use fuggoben::{fuggoben_olvasott_ir_sorszammal, megnyitas_sorszam};
pub(crate) use fuggoben::{
    fuggoben_olvasott_pillanatfelvetel, fuggoben_olvasott_torol, fuggoben_olvasott_ujabb_kep_jelol,
    FuggobenOlvasott,
};

use crate::munkasok::Eredmeny;
use crate::{index_sor, naplo, oldalsav, prioritas};

type UjratorlendoLista = HashMap<String, (PathBuf, Vec<PathBuf>)>;

/// Ennyit hagy meg a bezárási esemény köre a közös határidőből, hogy a két kör között érkező
/// megnyitás mentése (lemezre ürítéssel együtt) még lefusson.
const MASODIK_KILEPESI_KOR_TARTALEK: Duration = Duration::from_millis(500);

#[cfg(test)]
static KILEPO_INDÍTÁS_DB: std::sync::OnceLock<Mutex<HashMap<PathBuf, usize>>> =
    std::sync::OnceLock::new();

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
    /// Az olvasatlan-törlésre a bezárás minden köre ugyanezen a határidőn osztozik.
    kilepesi_hatar: Arc<OnceLock<Instant>>,
    ujratorlendo: Arc<Mutex<UjratorlendoLista>>,
    indexben_torlesre_varo: Arc<Mutex<UjratorlendoLista>>,
    /// Mappánként hányszor vonta vissza új kép a függő törlést. Zárolási sorrend: előbb az
    /// `ujratorlendo`, utána ez.
    visszavonasok: Arc<Mutex<HashMap<String, u64>>>,
    /// Mappánként a megnyitás sorszáma, a függő fájl jelzései közös sorban.
    megnyitasok: Arc<Mutex<HashMap<String, u64>>>,
}

impl OlvasatlanTorlesVarakozas {
    fn uj(index_ut: PathBuf) -> Self {
        Self {
            index_ut,
            aktiv: Arc::new((Mutex::new(0), Condvar::new())),
            varando: Arc::new(AtomicBool::new(false)),
            kilepesi_varakozas_elindult: Arc::new(AtomicBool::new(false)),
            kilepesi_hatar: Arc::new(OnceLock::new()),
            ujratorlendo: Arc::new(Mutex::new(HashMap::new())),
            indexben_torlesre_varo: Arc::new(Mutex::new(HashMap::new())),
            visszavonasok: Arc::new(Mutex::new(HashMap::new())),
            megnyitasok: Arc::new(Mutex::new(HashMap::new())),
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

    /// A sikeresen feldolgozott kérés lekerül a függő indexmunkákról, ha nem jött helyette újabb.
    fn indexben_torlest_lezar(&self, mappa: &Path, kepek: &[PathBuf]) {
        let kulcs = oldalsav::osszehasonlito_alak(&mappa.to_string_lossy());
        let mut varo = self
            .indexben_torlesre_varo
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if varo
            .get(&kulcs)
            .is_some_and(|(aktualis_mappa, aktualis)| aktualis_mappa == mappa && aktualis == kepek)
        {
            varo.remove(&kulcs);
        }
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

    /// Egyszer indít kilépési indexmunkát; a további körök csak a függő fájlba mentenek,
    /// háttérszálon. Igaz, ha ez volt az első kör.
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
        let hatralevo = self.hatralevo_munkak();
        if !hatralevo.is_empty() {
            self.inditsd_kilepo_torlest(&hatralevo);
        }
        true
    }

    /// Az újrapróbálandó és a még folyamatban lévő törlések, mappánként egy tételként.
    fn hatralevo_munkak(&self) -> Vec<(PathBuf, Vec<PathBuf>, u64)> {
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
        let megnyitasok = self
            .megnyitasok
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        hatralevo
            .into_iter()
            .map(|(kulcs, (mappa, kepek))| {
                let megnyitas = megnyitasok.get(&kulcs).copied().unwrap_or(u64::MAX);
                (mappa, kepek, megnyitas)
            })
            .collect()
    }

    /// Egy későbbi kilépési kör az előző óta érkezett megnyitásokat menti; indexmunkát nem indít.
    fn kilepo_munkat_ment(&self) {
        if !self.varando.swap(false, Ordering::AcqRel) {
            return;
        }
        let hatralevo = self.hatralevo_munkak();
        if !hatralevo.is_empty() {
            self.inditsd_kilepo_mentest(hatralevo);
        }
    }

    fn inditsd_kilepo_mentest(&self, hatralevo: Vec<(PathBuf, Vec<PathBuf>, u64)>) {
        self.aktiv_novel();
        let varakozas = self.clone();
        let index_ut = self.index_ut.clone();
        let inditas = std::thread::Builder::new()
            .name("picarust-olvasottra-kilepes".to_owned())
            .spawn(move || {
                let _befejezo = OlvasatlanTorlesBefejezo(varakozas);
                prioritas::sajat_szal(prioritas::HATTER);
                if let Err(hiba) = fuggoben_olvasott_ir_sorszammal(&index_ut, &hatralevo) {
                    naplo(&format!(
                        "a második kilépési kör függő olvasásmentése nem sikerült: {hiba}"
                    ));
                }
            });
        if let Err(hiba) = inditas {
            self.munka_kesz();
            naplo(&format!(
                "a második kilépési kör függő mentése nem indult el: {hiba}"
            ));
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
        self.kilepo_munkat_indit();
        self.kilepo_munkat_varakozas(hatarido)
    }

    /// Az olvasatlan-törlés közös határideje: az első hívás javaslata marad érvényben.
    pub(crate) fn kozos_kilepesi_hatar(&self, javasolt: Instant) -> Instant {
        *self.kilepesi_hatar.get_or_init(|| javasolt)
    }

    /// A kilépési munkát a közös határidőig várja; ha még jön egy kör, tartalékot hagy a közben
    /// érkező megnyitás mentésére.
    pub(crate) fn kilepo_munkat_varakozas_hatarig(
        &self,
        hatar: Instant,
        jon_meg_kor: bool,
    ) -> Option<bool> {
        let marad = hatar.saturating_duration_since(Instant::now());
        // a záró kör saját keretet kap: a közös határidőt a beállítások írása és a
        // szerkesztőmunkás várakozása is elhasználta, a mentő szálra akkor is várni kell
        let varakozas = if jon_meg_kor {
            marad.saturating_sub(MASODIK_KILEPESI_KOR_TARTALEK)
        } else {
            marad.max(MASODIK_KILEPESI_KOR_TARTALEK)
        };
        self.kilepo_munkat_varakozas(varakozas)
    }

    /// A futó munkákat legfeljebb a megadott ideig várja.
    fn kilepo_munkat_varakozas(&self, hatarido: Duration) -> Option<bool> {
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

    fn inditsd_kilepo_torlest(&self, hatralevo: &[(PathBuf, Vec<PathBuf>, u64)]) {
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
            .megnyitasok
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(kulcs.clone(), megnyitas_sorszam());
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
        self.varakozas
            .megnyitasok
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(kulcs.clone(), megnyitas_sorszam());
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
    hatralevo: &[(PathBuf, Vec<PathBuf>, u64)],
) {
    let _ = fuggoben_olvasott_ir_sorszammal(&varakozas.index_ut, hatralevo);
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
    // ami eddig a függő fájlba került, azt a most következő olvasottra állítás még lefedi
    let (pillanatkep, pillanat) = fuggoben_olvasott_pillanatfelvetel(&varakozas.index_ut);
    let mut feldolgozott = Vec::new();
    match Index::megnyit(&varakozas.index_ut) {
        Ok(mut index) => {
            for (mappa, uj_kepek, _) in hatralevo {
                #[cfg(test)]
                let torles =
                    tesztek::kilepo_olvasottra_allit(&mut index, &varakozas.index_ut, mappa);
                #[cfg(not(test))]
                let torles = index
                    .olvasottra_allit(mappa)
                    .map_err(|hiba| hiba.to_string());
                let Some(indexelt) = indexelt_kepek_torles_utan(&index, mappa, torles) else {
                    continue;
                };
                feldolgozott.extend(
                    pillanatkep
                        .iter()
                        .filter(|tetel| tetel.mappa == *mappa)
                        .map(|tetel| FuggobenOlvasott {
                            ujabb_kep: false,
                            ..tetel.csak_ezekkel(&indexelt)
                        }),
                );
                if uj_kepek.iter().all(|kep| indexelt.contains(kep)) {
                    varakozas.indexben_torlest_lezar(mappa, uj_kepek);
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
        if let Err(hiba) = fuggoben_olvasott_torol(&varakozas.index_ut, &feldolgozott, pillanat) {
            naplo(&format!(
                "a sikeresen feldolgozott kilépési jelölések TSV-törlése nem sikerült: {hiba}"
            ));
        }
    }
}

/// A mappa indexelt képei, ha az olvasottra állítás sikerült; hibánál naplóz, és `None`.
fn indexelt_kepek_torles_utan(
    index: &Index,
    mappa: &Path,
    torles: Result<bool, String>,
) -> Option<HashSet<PathBuf>> {
    let kepek = torles.and_then(|_| index.kepek(mappa).map_err(|hiba| hiba.to_string()));
    match kepek {
        Ok(kepek) => Some(kepek.into_iter().map(|kep| kep.ut).collect()),
        Err(hiba) => {
            naplo(&format!(
                "az olvasatlan jelölés kilépéskori törlése nem sikerült: {hiba}"
            ));
            None
        }
    }
}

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

#[cfg(test)]
#[path = "olvasatlan_torles_tesztek.rs"]
pub(crate) mod tesztek;

#[cfg(test)]
#[path = "olvasatlan_torles_538_tesztek.rs"]
mod torles_538_tesztek;

#[cfg(test)]
#[path = "olvasatlan_torles_664_tesztek.rs"]
mod tesztek_664;
