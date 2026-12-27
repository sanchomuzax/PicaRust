//! A képtár bejárása, a változások észlelése és a beállításlisták modellje.
//!
//! Ez a csomag olvassa a lemezről a mappák és a képfájlok listáját, és megmondja, mi változott két
//! bejárás között. A képtárba nem ír. A felülettől nem függ.
#![forbid(unsafe_code)]

pub mod bejaras_szabalyok;
pub mod config_files;
mod elerhetoseg;
/// A PicasaPy első indítási mappalistájának és útvonalhibáinak felület nélküli modellje.
pub mod elso_inditas;
pub mod exclude;
pub mod fajltipusok;
#[cfg(any(not(unix), test))]
mod kotetkulcs;
pub mod kulonbseg;
pub mod lathatosag;
pub mod mappakezelo;
pub mod scanlist;
pub mod watched;
pub use bejaras_szabalyok::{fa_beolvas_beallitasokkal, BejarasBeallitas, NevSzuro};
pub use elerhetoseg::levalasztottnak_latszik;
use fajltipusok::{media_fajta, media_fajta_engedelyezessel, Csoport};
pub use kulonbseg::{kulonbseg, Valtozasok};
pub use lathatosag::Lathatosag;

#[cfg(test)]
mod config_lista_tesztek;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq)]
pub struct Foto {
    pub ut: PathBuf,
    pub meret: u64,
    /// A módosítási idő a Unix-korszakhoz mérve, nanoszekundumban; 1970 előtt negatív, mint a
    /// PicasaPy `st_mtime_ns` értéke.
    pub mtime_ns: i128,
}

/// A fájl módosítási ideje a Unix-korszakhoz mérve, előjeles nanoszekundumban. Ha a rendszer nem
/// ad módosítási időt, 0.
#[must_use]
pub fn modositasi_ido_ns(adat: &std::fs::Metadata) -> i128 {
    match adat.modified().map(|ido| ido.duration_since(UNIX_EPOCH)) {
        Ok(Ok(utana)) => utana.as_nanos() as i128,
        Ok(Err(elotte)) => -(elotte.duration().as_nanos() as i128),
        Err(_) => 0,
    }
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

/// A bejárás elérhető eredményei, azok a mappák, amelyekről nem olvasható a tartalom, és a
/// megtalált mappák olvashatatlan adatú képei.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bejaras {
    pub mappak: Vec<Mappa>,
    pub olvashatatlan_mappak: Vec<PathBuf>,
    /// A megtalált mappákban listázott képfájlok, amelyek adata nem olvasható (törött vagy
    /// elérhetetlen fájllink, I/O-hiba). A [`Mappa::fotok`] listában nincsenek; a hívó az előző
    /// rekordjukat tarthatja meg (#316).
    pub olvashatatlan_kepek: Vec<PathBuf>,
}

pub fn kep_e(ut: &Path) -> bool {
    media_fajta(ut).is_some()
}

/// Egy mappa közvetlen képei név szerint, almappák nélkül (a gyorsnéző induló mappája).
pub fn mappa_kepei(ut: &Path) -> Vec<Foto> {
    tartalom(ut, &[]).0
}

/// Egy mappa közvetlen képei és almappái, név szerint. A parancsikon-mappákat kihagyja.
fn tartalom(ut: &Path, kikapcsolt: &[Csoport]) -> (Vec<Foto>, Vec<(PathBuf, bool)>, bool, bool) {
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
            almappak.push((ut, false));
        } else if fajta.is_symlink() {
            // A DirEntry metadata nem megbízhatóan követi a linket minden platformon;
            // a fájlrendszer metadata függvénye a link célját adja vissza.
            if std::fs::metadata(&ut).is_ok_and(|adat| adat.is_dir()) {
                almappak.push((ut, true));
            }
        } else if fajta.is_file() {
            if media_fajta_engedelyezessel(&ut, kikapcsolt).is_some() {
                van_engedelyezett_media = true;
                let Ok(adat) = bejegyzes.metadata() else {
                    continue;
                };
                fotok.push(Foto {
                    ut,
                    meret: adat.len(),
                    mtime_ns: modositasi_ido_ns(&adat),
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

static ALMAPPAK_NEVSZURO: OnceLock<NevSzuro> = OnceLock::new();

pub fn almappak(ut: &Path) -> Vec<PathBuf> {
    let szuro = ALMAPPAK_NEVSZURO.get_or_init(NevSzuro::alapertelmezett);
    almappak_szurovel(ut, szuro)
}

pub(crate) fn almappak_szurovel(ut: &Path, szuro: &NevSzuro) -> Vec<PathBuf> {
    let (_, mappak, _, _) = tartalom(ut, &[]);
    let gyoker_feloldott = std::fs::canonicalize(ut).ok();
    let gyoker_kizart = gyoker_feloldott
        .as_deref()
        .is_some_and(|gyoker| szuro.feloldott_kizart(gyoker));
    if gyoker_kizart {
        return Vec::new();
    }
    let kell_utvonalat_szurni = gyoker_feloldott
        .as_deref()
        .is_none_or(|gyoker| szuro.van_kizaro_elotag_alatta(gyoker));
    if !mappak.iter().any(|(_, szimlink)| *szimlink) {
        let mut ki = Vec::new();
        for (mappa, _) in mappak {
            let Some(nev) = mappa.file_name().map(|nev| nev.to_string_lossy()) else {
                continue;
            };
            if nev.starts_with('.') || szuro.konyvtar_kizart(&nev) {
                continue;
            }
            if kell_utvonalat_szurni {
                let feloldott = if let Some(gyoker) = &gyoker_feloldott {
                    gyoker.join(nev.as_ref())
                } else {
                    let Ok(feloldott) = std::fs::canonicalize(&mappa) else {
                        continue;
                    };
                    feloldott
                };
                if szuro.feloldott_kizart(&feloldott) {
                    continue;
                }
            }
            ki.push(mappa);
        }
        return ki;
    }
    let mut latott = HashSet::new();
    if let Some(gyoker_feloldott) = &gyoker_feloldott {
        latott.insert(gyoker_feloldott.clone());
    }
    let mut ki = Vec::new();
    for (mappa, szimlink) in mappak {
        let Some(nev) = mappa.file_name().map(|nev| nev.to_string_lossy()) else {
            continue;
        };
        if nev.starts_with('.') || szuro.konyvtar_kizart(&nev) {
            continue;
        }
        let feloldott = if szimlink {
            let Ok(feloldott) = std::fs::canonicalize(&mappa) else {
                continue;
            };
            feloldott
        } else if let Some(gyoker_feloldott) = &gyoker_feloldott {
            gyoker_feloldott.join(nev.as_ref())
        } else {
            let Ok(feloldott) = std::fs::canonicalize(&mappa) else {
                continue;
            };
            feloldott
        };
        if szuro.feloldott_kizart(&feloldott) || !latott.insert(feloldott) {
            continue;
        }
        ki.push(mappa);
    }
    ki
}

/// A mappa és alfái közül minden, amelyikben van kép.
///
/// A bejárás szabályai a PicasaPy-éi (rejtett almappák, linkek, gyári névszűrő), az
/// ini-only mappa nélkül: ld. [`bejaras_szabalyok`].
pub fn fa_beolvas(ut: &Path) -> Vec<Mappa> {
    fa_beolvas_beallitasokkal(ut, &BejarasBeallitas::alap())
}

/// Bejárja a képtárat úgy, hogy a nem olvasható mappákat külön jelzi.
///
/// A bejárás szabályai a [`fa_beolvas`] szabályai (#306): ld. [`bejaras_szabalyok`]. A nem
/// olvasható mappa és a ki nem deríthető linkcél ismeretlen részfa, amelyet a hívó az előző
/// állapotból tarthat meg; a megszűnt útvonal, így a törött mappalink, nem az. A megtalált mappa
/// olvashatatlan adatú képei, a törött fájllink is, a [`Bejaras::olvashatatlan_kepek`] listában
/// vannak (#316).
///
/// A gyökér is ismeretlen részfa, ha a bejárás sem képet, sem `.picasa.ini` vagy `Picasa.ini`
/// fájlt nem talál, és a névszűrő sem hagyott ki almappát: a PicasaPy `sync_tree` ilyenkor nem
/// takarít (#254, #282, #306). Ez fedi a hiányzó, a fájlra cserélt, az üres és a csak nem kép
/// fájlt tartalmazó gyökeret is.
///
/// A listázható, de be nem járható (`r--`) mappa nem találat és nem ismeretlen részfa, mert egy
/// képének sem olvasható az adata; az almappái ismeretlen részfák. Az előző állapotból kimaradó
/// mappáról a hívó a [`levalasztottnak_latszik`] függvénnyel dönti el, megtartja-e (#316).
pub fn fa_beolvas_hibaval(ut: &Path) -> Bejaras {
    fa_beolvas_hibaval_kizarasokkal(ut, &[])
}

/// A mappa és alfái bejárása a scanlist kizárt mappáinak kihagyásával (#360), mint a
/// [`fa_beolvas`].
///
/// A kizárt mappa és a fája kimarad (ld. [`bejaras_szabalyok`] 6.). A szándékosan kizárt gyökér
/// üres találat, nem ismeretlen részfa: a hívó nem tartja meg az előző állapotát.
pub fn fa_beolvas_kizarasokkal(ut: &Path, kizart: &[PathBuf]) -> Vec<Mappa> {
    let beallitas = BejarasBeallitas::alap().kizartakkal(kizart.to_vec());
    fa_beolvas_beallitasokkal(ut, &beallitas)
}

/// A [`fa_beolvas_hibaval`] a scanlist kizárt mappáinak kihagyásával (#360).
pub fn fa_beolvas_hibaval_kizarasokkal(ut: &Path, kizart: &[PathBuf]) -> Bejaras {
    // A csak inis mappa is találat, mint a PicasaPy indexbejárásánál (`include_ini_only`).
    let beallitas = BejarasBeallitas::alap()
        .ini_mappakkal(true)
        .kizartakkal(kizart.to_vec());
    let jarat = bejaras_szabalyok::bejar(ut, &beallitas, true);
    let gyoker_elerheto = !jarat.mappak.is_empty() || jarat.nevszurt || jarat.kizarva;
    let mut olvashatatlan_mappak = jarat.olvashatatlan;
    if !gyoker_elerheto {
        olvashatatlan_mappak.push(ut.to_path_buf());
    }
    olvashatatlan_mappak.sort();
    olvashatatlan_mappak.dedup();
    let mut olvashatatlan_kepek = jarat.hibas_kepek;
    olvashatatlan_kepek.sort();
    // Kikapcsolt fájltípus nélkül kép nélküli találat csak ini miatt keletkezik.
    let mut mappak = jarat.mappak;
    mappak.retain(|mappa| !mappa.fotok.is_empty());
    Bejaras {
        mappak,
        olvashatatlan_mappak,
        olvashatatlan_kepek,
    }
}

/// A mappa és alfái bejárása a hívó által kikapcsolt fájltípus-csoportokkal.
pub fn fa_beolvas_kikapcsolt_csoportokkal(ut: &Path, kikapcsolt: &[Csoport]) -> Vec<Mappa> {
    let mut beallitas = BejarasBeallitas::alap();
    beallitas.kikapcsolt = kikapcsolt.to_vec();
    fa_beolvas_beallitasokkal(ut, &beallitas)
}
