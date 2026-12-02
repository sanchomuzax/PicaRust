//! A képtár bejárása, a változások észlelése és a beállításlisták modellje.
//!
//! Ez a csomag olvassa a lemezről a mappák és a képfájlok listáját, és megmondja, mi változott két
//! bejárás között. A képtárba nem ír. A felülettől nem függ.
#![forbid(unsafe_code)]

pub mod config_files;
/// A PicasaPy első indítási mappalistájának és útvonalhibáinak felület nélküli modellje.
pub mod elso_inditas;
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
