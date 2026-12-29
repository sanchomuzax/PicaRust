//! A képtáron kívüli "egyszer" mappák közös szabálya a két figyelőben (#695): mit kell
//! beolvasni, és a kihagyott mappából mi maradhat a képtárban.

use super::figyelt_gyokerek::feloldott_utvonal;
use super::Mappa;
use pr_scan::Lathatosag;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A figyelő két köre között megőrzött emlék.
#[derive(Debug, Default)]
pub(crate) struct FigyeloEmlek {
    /// A már naplózott mappák.
    pub(crate) ismert: HashSet<PathBuf>,
    /// A képtáron kívüli, már beolvasott "egyszer" mappák.
    pub(crate) egyszeri: HashMap<PathBuf, Egyszeri>,
    /// A parancssori induláskor már tárolt "egyszer" bejegyzések: ezeket a parancssori
    /// figyelő nem olvassa be, csak a futás közben hozzáadott mappát (#747).
    parancssori_regiek: Option<HashSet<PathBuf>>,
    /// A programból törölt mappák: ami alattuk eltűnt, nem marad meg a korábbi állapotból (#942).
    pub(crate) torolt: Vec<PathBuf>,
    /// Ebben a körben a program által kért mappák: az őket tartalmazó "egyszer" mappa
    /// újraolvasódik (#929).
    pub(crate) kert: Vec<PathBuf>,
    /// A parancssori kör sírkövei: az alattuk álló mappák eltűnése végleges (#1083).
    pub(crate) sirkovek: Vec<String>,
}

/// Egy beolvasott "egyszer" mappa emléke.
#[derive(Debug, Default)]
pub(crate) struct Egyszeri {
    /// A mappa kötete, amíg elérhető volt.
    pub(crate) kotet: Option<u64>,
    /// A kép nélkül maradt, de meglévő mappák a bejegyzéseik nevével.
    kiurultek: HashMap<PathBuf, BTreeSet<OsString>>,
}

/// Egy kör döntése a képtáron kívüli egyszeri mappákról.
pub(crate) struct Terv {
    /// Nem olvasott mappák: a korábbi állapotuk marad.
    pub(crate) kihagyott: Vec<PathBuf>,
    /// A kihagyottak közül a leválasztott köteten ülők.
    pub(crate) levaltak: Vec<PathBuf>,
    /// Most beolvasandó mappák.
    pub(crate) olvasando: Vec<PathBuf>,
}

impl FigyeloEmlek {
    pub(crate) fn uj(ismert: HashSet<PathBuf>) -> Self {
        Self {
            ismert,
            ..Self::default()
        }
    }

    /// A törölt mappa alól a lemezen már nem levő mappákat elhagyja: a törölt figyelt gyökér
    /// különben olvashatatlanként megmaradna. A figyelő szálán hívandó, a lemezt olvassa.
    pub(crate) fn torolteket_elhagy(&self, mappak: &mut Vec<Mappa>) {
        if !self.torolt.is_empty() {
            mappak.retain(|mappa| {
                !self.torolt.iter().any(|ut| mappa.ut.starts_with(ut)) || mappa.ut.exists()
            });
        }
    }

    /// Változatlan körben a már beolvasott mappa kimarad. `ujraolvas` körben, amikor a felület
    /// teljes listát kap, minden elérhető mappa beolvasódik, hogy a benne mentett és átnevezett
    /// kép is a listában legyen.
    pub(crate) fn terv(
        &self,
        egyszeri: &[PathBuf],
        elozo: &[Mappa],
        ujraolvas: bool,
        a_listaban: impl Fn(&Path) -> bool,
    ) -> Terv {
        let levaltak = self.levaltak(egyszeri, elozo);
        let kihagyott = egyszeri
            .iter()
            .filter(|ut| {
                levaltak.contains(ut)
                    || (!ujraolvas
                        && !self.kerve(ut)
                        && (a_listaban(ut) || self.egyszeri.contains_key(*ut))
                        && !self.visszatoltheto(ut))
            })
            .cloned()
            .collect::<Vec<_>>();
        let olvasando = egyszeri
            .iter()
            .filter(|ut| !kihagyott.contains(ut) && ut.is_dir())
            .cloned()
            .collect();
        Terv {
            kihagyott,
            levaltak,
            olvasando,
        }
    }

    /// A kör elején a felülettől átvett kérések; a lemezt a figyelő szála érinti.
    pub(crate) fn kert_atvetele(&mut self, utak: Vec<PathBuf>) {
        self.kert = utak.iter().map(|ut| feloldott_utvonal(ut)).collect();
    }

    fn kerve(&self, egyszeri: &Path) -> bool {
        self.kert.iter().any(|ut| ut.starts_with(egyszeri))
    }

    /// Azok a mappák, amelyeknek a kötete levált.
    pub(crate) fn levaltak(&self, egyszeri: &[PathBuf], elozo: &[Mappa]) -> Vec<PathBuf> {
        egyszeri
            .iter()
            .filter(|ut| {
                self.egyszeri
                    .get(*ut)
                    .and_then(|emlek| emlek.kotet)
                    .is_some_and(|kotet| levallt_kotet(ut, elozo, kotet))
            })
            .cloned()
            .collect()
    }

    /// Igaz, ha egy kiürült mappájában azóta megváltoztak a bejegyzések.
    fn visszatoltheto(&self, ut: &Path) -> bool {
        self.egyszeri.get(ut).is_some_and(|emlek| {
            emlek
                .kiurultek
                .iter()
                .any(|(mappa, nevek)| bejegyzesek(mappa).is_some_and(|most| most != *nevek))
        })
    }

    /// A parancssori induláskor már tárolt bejegyzések; a listáról lekerült bejegyzést elfelejti,
    /// így futás közben újra felvéve új bejegyzésnek számít (#747).
    pub(crate) fn parancssori_regiek(&mut self, egyszeriek: &[PathBuf]) -> HashSet<PathBuf> {
        let regiek = self
            .parancssori_regiek
            .get_or_insert_with(|| egyszeriek.iter().cloned().collect());
        regiek.retain(|ut| egyszeriek.contains(ut));
        regiek.clone()
    }

    /// A kör végén: a listáról lekerült és a törölt mappát elfelejti, hogy újra felvéve
    /// beolvasódjon; a többinek a kötetét és a most kiürült mappáit jegyzi fel. A leválasztott
    /// köteten ülő mappa emléke nem változik.
    pub(crate) fn feljegyez(&mut self, egyszeri: &[PathBuf], elozo: &[Mappa], mappak: &[Mappa]) {
        let levaltak = self.levaltak(egyszeri, elozo);
        self.egyszeri.retain(|ut, _| egyszeri.contains(ut));
        let kepes: HashSet<&Path> = mappak.iter().map(|mappa| mappa.ut.as_path()).collect();
        for ut in egyszeri.iter().filter(|ut| !levaltak.contains(ut)) {
            if !ut.is_dir() {
                self.egyszeri.remove(ut);
                continue;
            }
            let emlek = self.egyszeri.entry(ut.clone()).or_default();
            emlek.kotet = kotet_azonosito(ut);
            emlek.kiurultek = elozo
                .iter()
                .map(|mappa| mappa.ut.as_path())
                .filter(|mappa| mappa.starts_with(ut))
                .chain(emlek.kiurultek.keys().map(PathBuf::as_path))
                .filter(|mappa| !kepes.contains(mappa))
                .filter_map(|mappa| bejegyzesek(mappa).map(|nevek| (mappa.to_path_buf(), nevek)))
                .collect();
        }
    }
}

/// A mappa közvetlen bejegyzéseinek nevei; bejárás nélkül, egyetlen listázás.
fn bejegyzesek(mappa: &Path) -> Option<BTreeSet<OsString>> {
    std::fs::read_dir(mappa).ok().map(|tartalom| {
        tartalom
            .filter_map(Result::ok)
            .map(|bejegyzes| bejegyzes.file_name())
            .collect()
    })
}

/// Az "egyszer" mappa saját tartalma már a képtárban van. A mélyebb, külön befoglalt mappák
/// (a képtár, figyelt, "mindig" vagy másik "egyszer") képei nem számítanak bele: a gyökér fölött
/// vagy egymásba ágyazva beállított mappa így nem látszik beolvasottnak a mélyebb mappa miatt
/// (#747).
pub(crate) fn mar_beolvasott(egyszeri: &Path, elozo: &[Mappa], befoglalok: &[PathBuf]) -> bool {
    let melyebbek = befoglalok
        .iter()
        .filter(|ut| ut.as_path() != egyszeri && ut.starts_with(egyszeri))
        .collect::<Vec<_>>();
    elozo.iter().any(|mappa| {
        mappa.ut.starts_with(egyszeri) && !melyebbek.iter().any(|ut| mappa.ut.starts_with(ut))
    })
}

/// Egy kör egyszeri mappáinak képtár-részlete a parancssori figyelőben: a még be nem olvasott
/// mappa bejárva, a kihagyott mappa a korábbi állapotából. A második érték igaz, ha maradt elérhető
/// kihagyott mappa, amelyet változáskor újra kell olvasni, hogy a közben mentett kép is
/// megjelenjen (#747).
pub(crate) fn egyszeri_reszlet(
    emlek: &FigyeloEmlek,
    egyszeriek: &[PathBuf],
    regiek: &HashSet<PathBuf>,
    elozo: &[Mappa],
    ujraolvas: bool,
    gyoker: &Path,
    kizart: &[PathBuf],
) -> (Vec<Mappa>, bool) {
    let befoglalok = egyszeriek
        .iter()
        .cloned()
        .chain([gyoker.to_path_buf()])
        .collect::<Vec<_>>();
    // az induláskor már tárolt bejegyzés nem olvasódik be (#747)
    let mut terv = emlek.terv(egyszeriek, elozo, ujraolvas, |ut| {
        mar_beolvasott(ut, elozo, &befoglalok)
    });
    terv.olvasando.retain(|ut| !regiek.contains(ut));
    for ut in egyszeriek.iter().filter(|ut| regiek.contains(*ut)) {
        if !terv.kihagyott.contains(ut) {
            terv.kihagyott.push(ut.clone());
        }
    }
    let mut mappak = Vec::new();
    for ut in &terv.olvasando {
        let resz_kizarasok = kizart
            .iter()
            .filter(|kizaras| kizaras.starts_with(ut))
            .cloned()
            .collect::<Vec<_>>();
        let bejaras = pr_scan::fa_beolvas_hibaval_kizarasokkal(ut, &resz_kizarasok);
        // az olvashatatlan almappa és kép korábbi állapota marad, mint a rendes bejárásban
        let resz_elozo = elozo
            .iter()
            .filter(|mappa| mappa.ut.starts_with(ut))
            .cloned()
            .collect::<Vec<_>>();
        mappak.extend(super::mappak_egyesitese(&resz_elozo, bejaras));
    }
    let lathato = Lathatosag::uj(
        egyszeriek.iter().cloned(),
        kizart.iter().cloned().chain([gyoker.to_path_buf()]),
    );
    let talalt: HashSet<PathBuf> = mappak.iter().map(|mappa| mappa.ut.clone()).collect();
    mappak.extend(
        maradek(elozo, &terv, &lathato)
            .into_iter()
            .filter(|mappa| !talalt.contains(&mappa.ut)),
    );
    let kihagyva = terv
        .kihagyott
        .iter()
        .any(|ut| !regiek.contains(ut) && !terv.levaltak.contains(ut) && ut.is_dir());
    (mappak, kihagyva)
}

/// A kihagyott egyszeri mappák korábbi állapota: a leválasztott köteten ülő változatlanul, a
/// többiből csak a meglévő mappák meglévő képei. A `lathato` a kizárt és a külön bejárt ágakat
/// szűri ki.
pub(crate) fn maradek(elozo: &[Mappa], terv: &Terv, lathato: &Lathatosag) -> Vec<Mappa> {
    let alatta = |ut: &Path, gyokerek: &[PathBuf]| gyokerek.iter().any(|gy| ut.starts_with(gy));
    elozo
        .iter()
        .filter(|regi| alatta(&regi.ut, &terv.kihagyott))
        .filter(|regi| lathato.latszik(&feloldott_utvonal(&regi.ut)))
        .filter_map(|regi| {
            if alatta(&regi.ut, &terv.levaltak) {
                return Some(regi.clone());
            }
            if !regi.ut.is_dir() {
                return None;
            }
            let mut mappa = regi.clone();
            mappa.fotok.retain(|foto| foto.ut.is_file());
            // a kiürült mappa kimarad, mint a rendes bejárásból
            (!mappa.fotok.is_empty()).then_some(mappa)
        })
        .collect()
}

#[cfg(unix)]
pub(crate) fn kotet_azonosito(ut: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;

    let mut jelolt = Some(ut);
    while let Some(ut) = jelolt {
        if let Ok(metaadat) = std::fs::metadata(ut) {
            return Some(metaadat.dev());
        }
        jelolt = ut.parent();
    }
    None
}

#[cfg(windows)]
pub(crate) fn kotet_azonosito(ut: &Path) -> Option<u64> {
    use std::hash::{Hash, Hasher};

    let ut = ut.to_string_lossy();
    let ut = if let Some(maradek) = ut.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{maradek}")
    } else if let Some(maradek) = ut.strip_prefix(r"\\?\") {
        maradek.to_owned()
    } else {
        ut.into_owned()
    };
    let gyoker = if ut.as_bytes().get(1) == Some(&b':') {
        format!(r"{}\", &ut[..2])
    } else {
        let maradek = ut.strip_prefix(r"\\")?;
        let mut reszek = maradek.split('\\').filter(|resz| !resz.is_empty());
        let gep = reszek.next()?;
        let megosztas = reszek.next()?;
        format!(r"\\{gep}\{megosztas}")
    };
    if !Path::new(&gyoker).is_dir() {
        return None;
    }
    let mut kivonat = std::collections::hash_map::DefaultHasher::new();
    gyoker.to_lowercase().hash(&mut kivonat);
    Some(kivonat.finish())
}

/// Levált a kötet, ha más van a mappa helyén, volt benne kép, és egy sincs meg.
fn levallt_kotet(ut: &Path, elozo: &[Mappa], regi_kotet: u64) -> bool {
    if kotet_azonosito(ut) == Some(regi_kotet) {
        return false;
    }
    let mut kepek = elozo
        .iter()
        .filter(|mappa| mappa.ut.starts_with(ut))
        .flat_map(|mappa| &mappa.fotok)
        .peekable();
    kepek.peek().is_some() && !kepek.any(|foto| foto.ut.is_file())
}
