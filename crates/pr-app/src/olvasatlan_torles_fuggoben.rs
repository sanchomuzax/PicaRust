//! A függő olvasott mappák kilépési fájljának olvasása és írása.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, PoisonError};

use crate::naplo;

const FUGGOBEN_OLVASOTT_FAJL: &str = "fuggoben_olvasott.tsv";

pub(super) fn fuggoben_olvasott_ut(index_ut: &Path) -> PathBuf {
    index_ut.with_file_name(FUGGOBEN_OLVASOTT_FAJL)
}

/// Az út a függő fájlban: Unixon a nyers bájtok, mert az index is bájtokkal azonosít, és a nem
/// UTF-8 nevű mappa útja másképp nem egyezne a visszaolvasás után.
pub(super) fn hexbe(ut: &Path) -> String {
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

impl FuggobenOlvasott {
    /// A tétel a megadott képekre szűkítve: a törlés csak ezeket veszi ki a függő fájlból.
    pub(crate) fn csak_ezekkel(&self, kepek: &HashSet<PathBuf>) -> Self {
        Self {
            mappa: self.mappa.clone(),
            kepek: self
                .kepek
                .iter()
                .filter(|kep| kepek.contains(*kep))
                .cloned()
                .collect(),
            ujabb_kep: self.ujabb_kep,
        }
    }
}

/// A függő fájl zára alatt vezetett nyilvántartás. A fájlban a mappasorok összeolvadnak, ezért
/// ebből látszik, hogy egy mappát a pillanatfelvétel óta mentettek-e újra.
#[derive(Default)]
struct Mentesek {
    sorszam: u64,
    /// Függő fájlonként és mappánként az utolsó mentés sorszáma.
    utolso: HashMap<(PathBuf, PathBuf), u64>,
    /// Függő fájlonként és mappánként az újabb kép jelzésének sorszáma.
    ujabb: HashMap<(PathBuf, PathBuf), u64>,
}

/// A megnyitás sorszáma ugyanabban a sorban, mint a mentések és a jelzések.
pub(super) fn megnyitas_sorszam() -> u64 {
    let mut mentesek = fuggoben_fajl_zar();
    mentesek.sorszam += 1;
    mentesek.sorszam
}

/// A beolvasás helye a mentések sorában.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pillanat(u64);

static FUGGOBEN_FAJL_ZAR: std::sync::OnceLock<Mutex<Mentesek>> = std::sync::OnceLock::new();

fn fuggoben_fajl_zar() -> std::sync::MutexGuard<'static, Mentesek> {
    FUGGOBEN_FAJL_ZAR
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub(super) fn fuggoben_olvasott_ir(
    index_ut: &Path,
    tetelek: &[(PathBuf, Vec<PathBuf>)],
) -> std::io::Result<()> {
    let tetelek: Vec<(PathBuf, Vec<PathBuf>, u64)> = tetelek
        .iter()
        .map(|(mappa, kepek)| (mappa.clone(), kepek.clone(), u64::MAX))
        .collect();
    fuggoben_olvasott_ir_sorszammal(index_ut, &tetelek)
}

/// A kilépési mentés a megnyitás sorszáma: az újabb kép jelzőjét csak a jelzés újabb
/// megnyitás törli, a régebbi megnyitás a jelzőt meghagyja.
pub(super) fn fuggoben_olvasott_ir_sorszammal(
    index_ut: &Path,
    tetelek: &[(PathBuf, Vec<PathBuf>, u64)],
) -> std::io::Result<()> {
    let mut mentesek = fuggoben_fajl_zar();
    mentesek.sorszam += 1;
    let sorszam = mentesek.sorszam;
    mentesek.utolso.extend(
        tetelek
            .iter()
            .map(|(mappa, _, _)| ((index_ut.to_path_buf(), mappa.clone()), sorszam)),
    );
    let mut meglevo = fuggoben_olvasott_beolvas_zar_nelkul(index_ut);
    let regi_megnyitas: HashSet<PathBuf> = tetelek
        .iter()
        .filter(|(mappa, _, megnyitas)| {
            mentesek
                .ujabb
                .get(&(index_ut.to_path_buf(), mappa.clone()))
                .is_some_and(|jelzes| megnyitas <= jelzes)
        })
        .map(|(mappa, _, _)| mappa.clone())
        .collect();
    for tetel in &mut meglevo {
        if tetelek.iter().any(|(mappa, _, _)| *mappa == tetel.mappa)
            && !regi_megnyitas.contains(&tetel.mappa)
        {
            tetel.ujabb_kep = false;
        }
    }
    meglevo.extend(tetelek.iter().map(|(mappa, kepek, _)| FuggobenOlvasott {
        mappa: mappa.clone(),
        kepek: kepek.clone(),
        ujabb_kep: regi_megnyitas.contains(mappa),
    }));
    fuggoben_olvasott_ment_zar_nelkul(index_ut, &mappankent_osszevon(meglevo))
}

/// Mappánként egy bejegyzés marad: a képek egyesítve, az újabb bejegyzés jelzője érvényes.
pub(super) fn mappankent_osszevon(tetelek: Vec<FuggobenOlvasott>) -> Vec<FuggobenOlvasott> {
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

pub(super) fn atomi_fajlba_ir(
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
pub(super) static FUGGOBEN_IRAS_SZALAK: std::sync::OnceLock<Mutex<HashMap<PathBuf, String>>> =
    std::sync::OnceLock::new();

/// A függő tételek és az a pillanat, amelyhez a törlés a későbbi mentéseket méri.
pub(crate) fn fuggoben_olvasott_pillanatfelvetel(
    index_ut: &Path,
) -> (Vec<FuggobenOlvasott>, Pillanat) {
    let mentesek = fuggoben_fajl_zar();
    (
        fuggoben_olvasott_beolvas_zar_nelkul(index_ut),
        Pillanat(mentesek.sorszam),
    )
}

#[cfg(test)]
pub(crate) fn fuggoben_olvasott_beolvas(index_ut: &Path) -> Vec<FuggobenOlvasott> {
    fuggoben_olvasott_pillanatfelvetel(index_ut).0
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
    let mut mentesek = fuggoben_fajl_zar();
    let mut meglevo = fuggoben_olvasott_beolvas_zar_nelkul(index_ut);
    let mut valtozott = false;
    for tetel in tetelek.iter().filter(|tetel| tetel.ujabb_kep) {
        let mut keresett = tetel.clone();
        keresett.ujabb_kep = false;
        if let Some(talalat) = meglevo.iter_mut().find(|elem| **elem == keresett) {
            talalat.ujabb_kep = true;
            valtozott = true;
            mentesek.sorszam += 1;
            let sorszam = mentesek.sorszam;
            mentesek
                .ujabb
                .insert((index_ut.to_path_buf(), tetel.mappa.clone()), sorszam);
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

/// A feldolgozott tételek képeit veszi ki a függő fájlból. A mappa sora csak akkor tűnik el, ha
/// nem maradt benne kép, és a pillanatfelvétel óta nem mentették újra.
pub(crate) fn fuggoben_olvasott_torol(
    index_ut: &Path,
    tetelek: &[FuggobenOlvasott],
    pillanat: Pillanat,
) -> std::io::Result<()> {
    let mentesek = fuggoben_fajl_zar();
    let mut meglevo = fuggoben_olvasott_beolvas_zar_nelkul(index_ut);
    for tetel in tetelek {
        let ujra_mentett = mentesek
            .utolso
            .get(&(index_ut.to_path_buf(), tetel.mappa.clone()))
            .is_some_and(|sorszam| *sorszam > pillanat.0);
        meglevo = meglevo
            .into_iter()
            .filter_map(|elem| sor_a_feldolgozas_utan(elem, tetel, ujra_mentett))
            .collect();
    }
    fuggoben_olvasott_ment_zar_nelkul(index_ut, &meglevo)
}

/// A függő sor maradéka a tétel feldolgozása után; `None`, ha a sor elhagyható.
fn sor_a_feldolgozas_utan(
    elem: FuggobenOlvasott,
    tetel: &FuggobenOlvasott,
    ujra_mentett: bool,
) -> Option<FuggobenOlvasott> {
    if elem.mappa != tetel.mappa {
        return Some(elem);
    }
    // a pillanatfelvétel óta érkezett `U`: a sort a következő indulás dolgozza fel
    if !ujra_mentett && elem.ujabb_kep && !tetel.ujabb_kep {
        return Some(elem);
    }
    let feldolgozott: HashSet<&PathBuf> = tetel.kepek.iter().collect();
    let kepek: Vec<PathBuf> = elem
        .kepek
        .into_iter()
        .filter(|kep| !feldolgozott.contains(kep))
        .collect();
    // az újra mentett mappa sora maga a friss megnyitás, ezért képek nélkül is megmarad
    if kepek.is_empty() && !ujra_mentett {
        return None;
    }
    Some(FuggobenOlvasott {
        // a maradék sor nem felejtheti el, hogy a mappába újabb kép érkezett
        ujabb_kep: elem.ujabb_kep || (!ujra_mentett && tetel.ujabb_kep),
        mappa: elem.mappa,
        kepek,
    })
}
