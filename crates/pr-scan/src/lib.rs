//! A képtár bejárása, a változások észlelése és a beállításlisták modellje.
//!
//! Ez a csomag olvassa a lemezről a mappák és a képfájlok listáját, és megmondja, mi változott két
//! bejárás között. A képtárba nem ír. A felülettől nem függ.
#![forbid(unsafe_code)]

pub mod config_files;
pub mod exclude;
pub mod fajltipusok;
pub mod kulonbseg;
pub mod mappakezelo;
pub mod scanlist;
pub mod watched;
use fajltipusok::{media_fajta, media_fajta_engedelyezessel, Csoport};
pub use kulonbseg::{kulonbseg, Valtozasok};

#[cfg(test)]
mod config_lista_tesztek;

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq)]
pub struct Foto {
    pub ut: PathBuf,
    pub meret: u64,
    pub mtime_ns: u128,
}

impl Foto {
    /// A fájl PicasaPy szerinti médiafajtája.
    pub fn fajta(&self) -> Option<fajltipusok::Fajta> {
        media_fajta(&self.ut)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mappa {
    pub ut: PathBuf,
    pub nev: String,
    pub fotok: Vec<Foto>,
}

/// A bejárás elérhető eredményei és azok a mappák, amelyekről nem olvasható a tartalom.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bejaras {
    pub mappak: Vec<Mappa>,
    pub olvashatatlan_mappak: Vec<PathBuf>,
}

pub fn kep_e(ut: &Path) -> bool {
    media_fajta(ut).is_some()
}

/// Egy mappa közvetlen képei és almappái, név szerint. A parancsikon-mappákat kihagyja.
fn tartalom(ut: &Path, kikapcsolt: &[Csoport]) -> (Vec<Foto>, Vec<PathBuf>, bool, bool) {
    let mut fotok = Vec::new();
    let mut almappak = Vec::new();
    let mut van_engedelyezett_media = false;
    let mut van_kikapcsolt_media = false;
    let Ok(bejegyzesek) = std::fs::read_dir(ut) else {
        return (
            fotok,
            almappak,
            van_engedelyezett_media,
            van_kikapcsolt_media,
        );
    };
    for bejegyzes in bejegyzesek.flatten() {
        let Ok(fajta) = bejegyzes.file_type() else {
            continue;
        };
        let ut = bejegyzes.path();
        if fajta.is_dir() {
            almappak.push(ut);
        } else if fajta.is_file() {
            if media_fajta_engedelyezessel(&ut, kikapcsolt).is_some() {
                van_engedelyezett_media = true;
                let Ok(adat) = bejegyzes.metadata() else {
                    continue;
                };
                let mtime_ns = adat
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                fotok.push(Foto {
                    ut,
                    meret: adat.len(),
                    mtime_ns,
                });
            } else if media_fajta(&ut).is_some() {
                van_kikapcsolt_media = true;
            }
        }
    }
    fotok.sort_by(|a, b| a.ut.cmp(&b.ut));
    almappak.sort();
    (
        fotok,
        almappak,
        van_engedelyezett_media,
        van_kikapcsolt_media,
    )
}

pub fn almappak(ut: &Path) -> Vec<PathBuf> {
    tartalom(ut, &[]).1
}

/// A mappa és alfái közül minden, amelyikben van kép.
pub fn fa_beolvas(ut: &Path) -> Vec<Mappa> {
    fa_beolvas_kikapcsolt_csoportokkal(ut, &[])
}

/// Bejárja a képtárat úgy, hogy a nem olvasható mappákat külön jelzi.
///
/// A gyökér `NotFound` vagy `NotADirectory` hibája, valamint az üres gyökér
/// ismeretlen részfát jelent. Bejárás közben ugyanezek a hibák megszűnt
/// útvonalat jelentenek. Minden más `read_dir` hiba ismeretlen részfa, amelyet
/// a hívó az előző állapotból tarthat meg. A meglévő `fa_beolvas` változat
/// viselkedése ettől független.
pub fn fa_beolvas_hibaval(ut: &Path) -> Bejaras {
    let mut bejaras = Bejaras::default();
    fa_beolvas_hibaval_belso(ut, &[], &mut bejaras, true);
    bejaras.olvashatatlan_mappak.sort();
    bejaras.olvashatatlan_mappak.dedup();
    bejaras
}

fn fa_beolvas_hibaval_belso(
    ut: &Path,
    kikapcsolt: &[Csoport],
    bejaras: &mut Bejaras,
    gyoker: bool,
) {
    let bejegyzesek = match std::fs::read_dir(ut) {
        Ok(bejegyzesek) => bejegyzesek,
        Err(hiba)
            if matches!(
                hiba.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            if gyoker {
                bejaras.olvashatatlan_mappak.push(ut.to_path_buf());
            }
            return;
        }
        Err(_) => {
            bejaras.olvashatatlan_mappak.push(ut.to_path_buf());
            return;
        }
    };

    let mut fotok = Vec::new();
    let mut almappak = Vec::new();
    let mut van_engedelyezett_media = false;
    let mut van_kikapcsolt_media = false;
    let mut van_bejegyzes = false;
    for bejegyzes in bejegyzesek {
        let bejegyzes = match bejegyzes {
            Ok(bejegyzes) => bejegyzes,
            Err(_) => {
                bejaras.olvashatatlan_mappak.push(ut.to_path_buf());
                return;
            }
        };
        van_bejegyzes = true;
        let fajta = match bejegyzes.file_type() {
            Ok(fajta) => fajta,
            Err(_) => {
                bejaras.olvashatatlan_mappak.push(ut.to_path_buf());
                return;
            }
        };
        let fajl_ut = bejegyzes.path();
        if fajta.is_dir() {
            almappak.push(fajl_ut);
        } else if fajta.is_file() {
            if media_fajta_engedelyezessel(&fajl_ut, kikapcsolt).is_some() {
                van_engedelyezett_media = true;
                let adat = match bejegyzes.metadata() {
                    Ok(adat) => adat,
                    Err(_) => {
                        bejaras.olvashatatlan_mappak.push(ut.to_path_buf());
                        return;
                    }
                };
                let mtime_ns = adat
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                fotok.push(Foto {
                    ut: fajl_ut,
                    meret: adat.len(),
                    mtime_ns,
                });
            } else if media_fajta(&fajl_ut).is_some() {
                van_kikapcsolt_media = true;
            }
        }
    }
    fotok.sort_by(|a, b| a.ut.cmp(&b.ut));
    almappak.sort();
    if !fotok.is_empty() || (!van_engedelyezett_media && van_kikapcsolt_media) {
        let nev = ut
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| ut.display().to_string());
        bejaras.mappak.push(Mappa {
            ut: ut.to_path_buf(),
            nev,
            fotok,
        });
    }
    if gyoker && !van_bejegyzes {
        bejaras.olvashatatlan_mappak.push(ut.to_path_buf());
    }
    for al in almappak {
        fa_beolvas_hibaval_belso(&al, kikapcsolt, bejaras, false);
    }
}

/// A mappa és alfái bejárása a hívó által kikapcsolt fájltípus-csoportokkal.
pub fn fa_beolvas_kikapcsolt_csoportokkal(ut: &Path, kikapcsolt: &[Csoport]) -> Vec<Mappa> {
    let (fotok, almappak, van_engedelyezett_media, van_kikapcsolt_media) = tartalom(ut, kikapcsolt);
    let mut ki = Vec::new();
    if !fotok.is_empty() || (!van_engedelyezett_media && van_kikapcsolt_media) {
        let nev = ut
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| ut.display().to_string());
        ki.push(Mappa {
            ut: ut.to_path_buf(),
            nev,
            fotok,
        });
    }
    for al in almappak {
        ki.extend(fa_beolvas_kikapcsolt_csoportokkal(&al, kikapcsolt));
    }
    ki
}
