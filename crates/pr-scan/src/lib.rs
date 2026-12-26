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
    kezi_sorrend(ut, &mut fotok);
    almappak.sort();
    (
        fotok,
        almappak,
        van_engedelyezett_media,
        van_kikapcsolt_media,
    )
}

/// A mappa kézi sorrendje (#935): ini `priority=` szerint, a hely nélküli
/// képek a végén casefold névsorrendben; az ini csak változáskor olvasódik újra.
pub fn kezi_sorrend(mappa: &Path, fotok: &mut [Foto]) {
    let helyek = ini_helyek(mappa);
    let nev = |f: &Foto| {
        f.ut.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    fotok.sort_by(|bal, jobb| {
        let (bal_hely, jobb_hely) = (helyek.get(&nev(bal)), helyek.get(&nev(jobb)));
        bal_hely
            .is_none()
            .cmp(&jobb_hely.is_none())
            .then_with(|| {
                bal_hely
                    .copied()
                    .unwrap_or(0.0)
                    .total_cmp(&jobb_hely.copied().unwrap_or(0.0))
            })
            .then_with(|| nev_kulcs(&nev(bal)).cmp(&nev_kulcs(&nev(jobb))))
            .then_with(|| bal.ut.cmp(&jobb.ut))
    });
}

/// A PicasaPy `str.casefold` név kulcsa a gyári alakokkal (#935).
fn nev_kulcs(nev: &str) -> String {
    const CSEREK: [(char, &str); 11] = [
        ('\u{df}', "ss"),
        ('\u{1e9e}', "ss"),
        ('\u{17f}', "s"),
        ('\u{3c2}', "\u{3c3}"),
        ('\u{fb00}', "ff"),
        ('\u{fb01}', "fi"),
        ('\u{fb02}', "fl"),
        ('\u{fb03}', "ffi"),
        ('\u{fb04}', "ffl"),
        ('\u{fb05}', "st"),
        ('\u{fb06}', "st"),
    ];
    let mut ki = String::with_capacity(nev.len());
    for jel in nev.chars() {
        match CSEREK.iter().find(|(forras, _)| *forras == jel) {
            Some((_, csere)) => ki.push_str(csere),
            None => ki.extend(jel.to_lowercase()),
        }
    }
    ki
}

type Helyek = std::collections::HashMap<String, f64>;
type IniTar =
    std::sync::Mutex<std::collections::HashMap<PathBuf, (i128, u64, std::sync::Arc<Helyek>)>>;
static INI_HELYEK: OnceLock<IniTar> = OnceLock::new();

/// Az ini `priority=` helyei; változatlan módosítási időnél a gyorsítótárból.
fn ini_helyek(mappa: &Path) -> std::sync::Arc<Helyek> {
    let Some((ini, adat)) = [".picasa.ini", "Picasa.ini"]
        .iter()
        .map(|nev| mappa.join(nev))
        .find_map(|ini| std::fs::metadata(&ini).ok().map(|adat| (ini, adat)))
    else {
        return std::sync::Arc::new(Helyek::new());
    };
    let kulcs = (modositasi_ido_ns(&adat), adat.len());
    let tar = INI_HELYEK.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let tarolt = tar.lock().ok().and_then(|t| t.get(&ini).cloned());
    if let Some((ido, meret, helyek)) = tarolt {
        if (ido, meret) == kulcs {
            return helyek;
        }
    }
    let helyek = std::sync::Arc::new(ini_helyek_beolvas(&ini));
    if let Ok(mut tarolt) = tar.lock() {
        if tarolt.len() > 4096 {
            tarolt.clear();
        }
        tarolt.insert(ini, (kulcs.0, kulcs.1, std::sync::Arc::clone(&helyek)));
    }
    helyek
}

fn ini_helyek_beolvas(ini: &Path) -> Helyek {
    let Ok(bajtok) = std::fs::read(ini) else {
        return Helyek::new();
    };
    let bajtok = bajtok.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bajtok);
    let szoveg = match std::str::from_utf8(bajtok) {
        Ok(szoveg) => szoveg.to_owned(),
        Err(_) => bajtok.iter().map(|bajt| char::from(*bajt)).collect(),
    };
    let mut helyek = Helyek::new();
    let mut szakasz = String::new();
    for sor in szoveg.lines().map(str::trim) {
        if let Some(nev) = sor.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            szakasz = nev.to_owned();
        } else if let Some((kulcs, ertek)) = sor.split_once('=') {
            if kulcs.trim().eq_ignore_ascii_case("priority") {
                let hely = ertek.trim().parse::<f64>().ok().filter(|h| h.is_finite());
                if let Some(hely) = hely {
                    helyek.insert(szakasz.clone(), hely);
                }
            }
        }
    }
    helyek
}

/// Egyetlen mappa közvetlen képei kézi sorrendben (#935), almappa bejárás nélkül.
pub fn mappa_beolvas(ut: &Path) -> Mappa {
    let (fotok, _, _, _) = tartalom(ut, &[]);
    let nev = ut
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Mappa {
        ut: ut.to_path_buf(),
        nev,
        fotok,
    }
}

#[cfg(test)]
mod kezi_sorrend_tesztek {
    use super::*;

    fn nevek(fotok: &[Foto]) -> Vec<String> {
        let nev = |f: &Foto| f.ut.file_name().map(|n| n.to_string_lossy().into_owned());
        fotok.iter().filter_map(nev).collect()
    }

    #[test]
    fn a_kezi_sorrend_ini_bol_jon_es_egy_mappa_nem_jarja_be_az_almappat() -> Result<(), String> {
        let mappa = std::env::temp_dir().join(format!("picarust-935-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(mappa.join("al")).map_err(|hiba| hiba.to_string())?;
        for ut in ["b.jpg", "a.jpg", "al/c.jpg"] {
            std::fs::write(mappa.join(ut), b"x").map_err(|hiba| hiba.to_string())?;
        }
        let ini = b"[a.jpg]\nPriority=2.0\n[b.jpg]\nPRIORITY = 1.0\n";
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
        assert_eq!(nevek(&mappa_beolvas(&mappa).fotok), ["b.jpg", "a.jpg"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let ini = mappa.join(".picasa.ini");
            std::fs::set_permissions(&ini, std::fs::Permissions::from_mode(0o000))
                .map_err(|h| h.to_string())?;
            let kapott = nevek(&mappa_beolvas(&mappa).fotok);
            std::fs::set_permissions(&ini, std::fs::Permissions::from_mode(0o644))
                .map_err(|h| h.to_string())?;
            assert_eq!(kapott, ["b.jpg", "a.jpg"], "a gyorsítótár adja a helyeket");
        }
        let ini = b"[\xe9.jpg]\npriority=2.0\n[a.jpg]\npriority=1.0\n";
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
        let foto = |nev: &&str| Foto {
            ut: mappa.join(nev),
            meret: 1,
            mtime_ns: 1,
        };
        let mut fotok: Vec<Foto> = ["é.jpg", "a.jpg"].iter().map(foto).collect();
        kezi_sorrend(&mappa, &mut fotok);
        assert_eq!(nevek(&fotok), ["a.jpg", "é.jpg"]);
        std::fs::remove_file(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
        let mut fotok: Vec<Foto> = ["c.jpg", "B.jpg", "a.jpg"].iter().map(foto).collect();
        kezi_sorrend(&mappa, &mut fotok);
        assert_eq!(nevek(&fotok), ["a.jpg", "B.jpg", "c.jpg"]);
        Ok(())
    }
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
    kezi_sorrenddel(fa_beolvas_beallitasokkal(ut, &BejarasBeallitas::alap()))
}

/// A bejárt mappák képei a tárolt kézi sorrendben (#935).
fn kezi_sorrenddel(mut mappak: Vec<Mappa>) -> Vec<Mappa> {
    for mappa in &mut mappak {
        kezi_sorrend(&mappa.ut.clone(), &mut mappa.fotok);
    }
    mappak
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
    kezi_sorrenddel(fa_beolvas_beallitasokkal(ut, &beallitas))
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
    let mut mappak = kezi_sorrenddel(jarat.mappak);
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
    kezi_sorrenddel(fa_beolvas_beallitasokkal(ut, &beallitas))
}
