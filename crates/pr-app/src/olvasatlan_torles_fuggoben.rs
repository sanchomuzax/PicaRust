//! A függő olvasott mappák kilépési fájljának olvasása és írása.

#[cfg(test)]
use std::collections::HashMap;
use std::collections::HashSet;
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

static FUGGOBEN_FAJL_ZAR: std::sync::OnceLock<Mutex<()>> = std::sync::OnceLock::new();

fn fuggoben_fajl_zar() -> std::sync::MutexGuard<'static, ()> {
    FUGGOBEN_FAJL_ZAR
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn fuggoben_olvasott_ir(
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
