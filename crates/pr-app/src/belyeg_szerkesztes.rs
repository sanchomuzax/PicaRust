//! A rács bélyegképei a kép `.picasa.ini` szerkesztéseivel (#549). Minden itteni művelet lemezt
//! olvas, ezért csak háttérszálról hívható.

use crate::feladat::Sorban;
use crate::munkasok::{Foto, Munka};
use crate::prioritas;
use pr_ini::IniDocument;
use pr_render::lanc::Lepes;
use pr_render::vagas::{alkalmaz_vagassal, tenyleges_lepesek};
use pr_thumbs::belyegkep::{self, Pixelek};
use std::collections::{HashMap, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, SystemTime};

/// A `pr-index` sorrendje: a mappa első meglévő ini fájlja számít.
const INI_NEVEK: [&str; 2] = [".picasa.ini", "Picasa.ini"];
/// Ennyi időnként nézi meg a figyelő, változott-e a megjelenített képek ini fájlja.
const FIGYELES: Duration = Duration::from_secs(1);
/// Legfeljebb ennyi képet figyelünk, hogy a másodpercenkénti fájlvizsgálat ne nőjön a képtárral.
/// Bőven több, mint ahány bélyegkép a memóriában marad; a kieső kép újrakéréskor friss ini-t kap.
const FIGYELT_HATAR: usize = 1200;

/// A mappa ini fájljának azonosítója: amíg nem változik, a tartalmát nem olvassuk újra.
#[derive(Clone, PartialEq)]
struct Ujjlenyomat {
    nev: &'static str,
    modositva: Option<SystemTime>,
    hossz: u64,
}

fn ujjlenyomat(mappa: &Path) -> Option<Ujjlenyomat> {
    INI_NEVEK.iter().find_map(|&nev| {
        let adat = std::fs::metadata(mappa.join(nev)).ok()?;
        adat.is_file().then(|| Ujjlenyomat {
            nev,
            modositva: adat.modified().ok(),
            hossz: adat.len(),
        })
    })
}

#[derive(Clone, Default)]
struct Olvasat {
    ini: Option<Ujjlenyomat>,
    dokumentum: Option<Arc<IniDocument>>,
}

/// Egy kép érvényes szerkesztése. Üres kulcs: nincs szerkesztés.
pub(crate) struct Szerkesztes {
    lepesek: Vec<Lepes>,
    kulcs: String,
    ini: Option<Ujjlenyomat>,
}

impl Szerkesztes {
    /// A lefutó lépések szövege: ez különbözteti meg a gyorstárban a szerkesztett bélyegképet.
    pub(crate) fn kulcs(&self) -> &str {
        &self.kulcs
    }

    fn uj(olvasat: &Olvasat, ut: &Path) -> Self {
        let nev = ut.file_name().and_then(|nev| nev.to_str());
        let lepesek = olvasat
            .dokumentum
            .as_deref()
            .zip(nev)
            .and_then(|(ini, nev)| ini.section(nev))
            .map(|szakasz| {
                let lanc = szakasz.get("filters").unwrap_or_default();
                tenyleges_lepesek(lanc, szakasz.get("crop"))
            })
            .unwrap_or_default();
        let kulcs = lepesek
            .iter()
            .map(|lepes| format!("{}={};", lepes.nev, lepes.parameterek.join(",")))
            .collect();
        Self {
            lepesek,
            kulcs,
            ini: olvasat.ini.clone(),
        }
    }
}

/// Egy megjelenített kép: melyik ini-állapotból, milyen kulccsal készült.
struct Figyelt {
    id: usize,
    foto: Foto,
    ini: Option<Ujjlenyomat>,
    kulcs: String,
}

#[derive(Default)]
struct Allapot {
    /// Mappánként az utoljára beolvasott ini.
    olvasatok: HashMap<PathBuf, Olvasat>,
    /// Mappánként a megjelenített képek, útvonal szerint.
    figyeltek: HashMap<PathBuf, HashMap<PathBuf, Figyelt>>,
    /// A figyelt képek útvonalai a legrégebben kérttől a legfrissebbig.
    sorrend: VecDeque<PathBuf>,
}

impl Allapot {
    fn nyilvantart(&mut self, mappa: &Path, figyelt: Figyelt) {
        let ut = figyelt.foto.ut.clone();
        let ismert = self
            .figyeltek
            .entry(mappa.to_path_buf())
            .or_default()
            .insert(ut.clone(), figyelt)
            .is_some();
        if ismert {
            self.sorrend.retain(|regi| regi != &ut);
        }
        self.sorrend.push_back(ut);
        while self.sorrend.len() > FIGYELT_HATAR {
            self.legregebbit_elenged();
        }
    }

    fn legregebbit_elenged(&mut self) {
        let Some(ut) = self.sorrend.pop_front() else {
            return;
        };
        let Some(mappa) = ut.parent() else {
            return;
        };
        if let Some(kepek) = self.figyeltek.get_mut(mappa) {
            kepek.remove(&ut);
            if kepek.is_empty() {
                self.figyeltek.remove(mappa);
            }
        }
    }
}

/// A bélyegkép-szálak közös tudása a szerkesztésekről.
#[derive(Default)]
pub(crate) struct Szerkesztesek {
    allapot: Mutex<Allapot>,
}

impl Szerkesztesek {
    pub(crate) fn uj() -> Self {
        Self::default()
    }

    /// A kép mostani szerkesztése; az olvashatatlan vagy sérült ini nem szerkeszt.
    pub(crate) fn olvas(&self, ut: &Path) -> Szerkesztes {
        let olvasat = ut.parent().and_then(|mappa| self.mappa_olvasat(mappa));
        Szerkesztes::uj(&olvasat.unwrap_or_default(), ut)
    }

    /// Nyilvántartja a megjelenített képet, hogy a figyelő észrevegye a változását.
    pub(crate) fn figyel(&self, id: usize, foto: &Foto, szerkesztes: &Szerkesztes) {
        let Some(mappa) = foto.ut.parent() else {
            return;
        };
        let figyelt = Figyelt {
            id,
            foto: foto.clone(),
            ini: szerkesztes.ini.clone(),
            kulcs: szerkesztes.kulcs.clone(),
        };
        self.zar().nyilvantart(mappa, figyelt);
    }

    /// Csak akkor futtatja a `tegyed`-et, ha a kép nyilvántartott kulcsa még a `kulcs`. A zár
    /// alatt fut, így elavult kép nem előzheti meg a frisset.
    pub(crate) fn ha_ervenyes<R>(
        &self,
        ut: &Path,
        kulcs: &str,
        tegyed: impl FnOnce() -> R,
    ) -> Option<R> {
        let allapot = self.zar();
        let figyelt = ut
            .parent()
            .and_then(|mappa| allapot.figyeltek.get(mappa))
            .and_then(|kepek| kepek.get(ut));
        figyelt.is_none_or(|f| f.kulcs == kulcs).then(tegyed)
    }

    /// Az ini változása óta más szerkesztésű megjelenített képek munkái; mindegyik egyszer jön.
    pub(crate) fn valtozasok(&self) -> Vec<Munka> {
        let mappak: Vec<PathBuf> = self.zar().figyeltek.keys().cloned().collect();
        mappak
            .iter()
            .flat_map(|mappa| self.mappa_valtozasai(mappa))
            .collect()
    }

    fn mappa_valtozasai(&self, mappa: &Path) -> Vec<Munka> {
        let most = ujjlenyomat(mappa);
        let valtozott = self
            .zar()
            .figyeltek
            .get(mappa)
            .is_some_and(|kepek| kepek.values().any(|figyelt| figyelt.ini != most));
        // az eltűnt vagy el nem érhető mappa a mappafigyelő dolga, a képei maradnak
        if !valtozott || !mappa.is_dir() {
            return Vec::new();
        }
        // az éppen nem olvasható ini a következő körben újra sorra kerül
        let Some(olvasat) = self.mappa_olvasat(mappa) else {
            return Vec::new();
        };
        let mut allapot = self.zar();
        let Some(kepek) = allapot.figyeltek.get_mut(mappa) else {
            return Vec::new();
        };
        let mut munkak = Vec::new();
        for figyelt in kepek.values_mut().filter(|f| f.ini != olvasat.ini) {
            let uj = Szerkesztes::uj(&olvasat, &figyelt.foto.ut);
            figyelt.ini = uj.ini;
            if figyelt.kulcs != uj.kulcs {
                figyelt.kulcs = uj.kulcs;
                munkak.push(Munka {
                    id: figyelt.id,
                    foto: figyelt.foto.clone(),
                    mutat: true,
                });
            }
        }
        munkak
    }

    /// A mappa ini fájlja a gyorsítótárból vagy a lemezről; `None`, ha van, de nem olvasható.
    fn mappa_olvasat(&self, mappa: &Path) -> Option<Olvasat> {
        let ini = ujjlenyomat(mappa);
        if let Some(olvasat) = self.zar().olvasatok.get(mappa).filter(|o| o.ini == ini) {
            return Some(olvasat.clone());
        }
        let dokumentum = match &ini {
            Some(ujj) => {
                let bajtok = std::fs::read(mappa.join(ujj.nev)).ok()?;
                IniDocument::parse(&bajtok).ok().map(Arc::new)
            }
            None => None,
        };
        let olvasat = Olvasat { ini, dokumentum };
        self.zar()
            .olvasatok
            .insert(mappa.to_path_buf(), olvasat.clone());
        Some(olvasat)
    }

    fn zar(&self) -> MutexGuard<'_, Allapot> {
        self.allapot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A szerkesztett bélyegkép gyorstárfájlja; szerkesztés nélkül a szokásos név.
pub(crate) fn gyorstar_ut(foto: &Foto, gyorstar: &Path, szerkesztes: &Szerkesztes) -> PathBuf {
    belyegkep::gyorstar_ut_lanccal(
        gyorstar,
        &foto.ut,
        foto.meret,
        foto.mtime_ns,
        &szerkesztes.kulcs,
    )
}

/// A kép bélyegképe a szerkesztéssel; ha a renderelés elhasal, a nyers kép jön.
pub(crate) fn belyegkep_szerkesztve(
    foto: &Foto,
    gyorstar: &Path,
    szerkesztes: &Szerkesztes,
    cache_hiba: impl FnOnce(&str),
) -> Result<Pixelek, String> {
    belyegkep::betolt_vagy_keszit_szerkesztve(
        &foto.ut,
        foto.meret,
        foto.mtime_ns,
        gyorstar,
        &szerkesztes.kulcs,
        |kep, arany| {
            catch_unwind(AssertUnwindSafe(|| {
                alkalmaz_vagassal(&szerkesztes.lepesek, &kep, arany)
            }))
            .ok()
        },
        cache_hiba,
    )
}

/// Másodpercenként sorba teszi a megváltozott szerkesztésű képeket, amíg a szálak élnek.
pub(crate) fn indit_figyelo(figyelt: Weak<Szerkesztesek>, munkak: Arc<Sorban<Munka>>) {
    std::thread::spawn(move || {
        prioritas::sajat_szal(prioritas::HATTER);
        loop {
            std::thread::sleep(FIGYELES);
            let Some(szerkesztesek) = figyelt.upgrade() else {
                break;
            };
            for munka in szerkesztesek.valtozasok() {
                munkak.surgos(munka);
            }
        }
    });
}

#[cfg(test)]
#[path = "belyeg_szerkesztes_tesztek.rs"]
mod tesztek;
