//! A képtár bejárása, a változások észlelése és a beállításlisták modellje.
//!
//! Ez a csomag olvassa a lemezről a mappák és a képfájlok listáját, és megmondja, mi változott két
//! bejárás között. A képtárba nem ír. A felülettől nem függ.
#![forbid(unsafe_code)]

pub mod bejaras_szabalyok;
mod casefold;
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
pub use casefold::casefold;
pub use elerhetoseg::{
    elso_bejegyzes, levalasztottnak_latszik, szulo_elerheto, ures_csatolasi_pont_olvasoval,
    ures_vagy_olvashatatlan, ures_vagy_olvashatatlan_olvasoval, ElsoBejegyzes,
};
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
    tartalom_friss(ut, kikapcsolt, false)
}

fn tartalom_friss(
    ut: &Path,
    kikapcsolt: &[Csoport],
    ini_ujraolvas: bool,
) -> (Vec<Foto>, Vec<(PathBuf, bool)>, bool, bool) {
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
    kezi_sorrend_belso(ut, &mut fotok, ini_ujraolvas);
    almappak.sort();
    (
        fotok,
        almappak,
        van_engedelyezett_media,
        van_kikapcsolt_media,
    )
}

/// A mappanézet sorrendje (#935), ahogy a PicasaPy-ban: ini `priority=` szerint, a hely
/// nélküli képek a végén casefold névsorrendben. A keresés a saját sorrendjét a rácsban
/// kapja. Az ini csak változáskor olvasódik újra.
pub fn kezi_sorrend(mappa: &Path, fotok: &mut [Foto]) {
    kezi_sorrend_belso(mappa, fotok, false);
}

/// [`kezi_sorrend`] a gyorsítótár megkerülésével, az imént írt ini után (#935).
pub fn kezi_sorrend_ujraolvasva(mappa: &Path, fotok: &mut [Foto]) {
    kezi_sorrend_belso(mappa, fotok, true);
}

/// A mappa `priority=` helyei fájlnév szerint, a lemezről frissen (#935). A rendező és a
/// rács ugyanezt az olvasót használja.
pub fn priority_helyek(mappa: &Path) -> std::collections::HashMap<String, f64> {
    (*ini_helyek(mappa, true)).clone()
}

fn kezi_sorrend_belso(mappa: &Path, fotok: &mut [Foto], ini_ujraolvas: bool) {
    let helyek = ini_helyek(mappa, ini_ujraolvas);
    // a kulcs képenként egyszer készül: ez minden mappa beolvasásakor fut
    let mut kulcsolt: Vec<(Option<f64>, String, Foto)> = fotok
        .iter()
        .map(|foto| {
            let nev = foto
                .ut
                .file_name()
                .map(|nev| nev.to_string_lossy().into_owned())
                .unwrap_or_default();
            (helyek.get(&nev).copied(), casefold(&nev), foto.clone())
        })
        .collect();
    kulcsolt.sort_by(|bal, jobb| {
        bal.0
            .is_none()
            .cmp(&jobb.0.is_none())
            .then_with(|| bal.0.unwrap_or(0.0).total_cmp(&jobb.0.unwrap_or(0.0)))
            .then_with(|| bal.1.cmp(&jobb.1))
            .then_with(|| bal.2.ut.cmp(&jobb.2.ut))
    });
    for (hely, (_, _, foto)) in fotok.iter_mut().zip(kulcsolt) {
        *hely = foto;
    }
}

type Helyek = std::collections::HashMap<String, f64>;
type IniTar =
    std::sync::Mutex<std::collections::HashMap<PathBuf, (i128, u64, std::sync::Arc<Helyek>)>>;
static INI_HELYEK: OnceLock<IniTar> = OnceLock::new();

/// Az ini `priority=` helyei; változatlan módosítási időnél a gyorsítótárból.
fn ini_helyek(mappa: &Path, ujraolvas: bool) -> std::sync::Arc<Helyek> {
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
    if !ujraolvas {
        if let Some((ido, meret, helyek)) = &tarolt {
            if (*ido, *meret) == kulcs {
                return std::sync::Arc::clone(helyek);
            }
        }
    }
    let Some(helyek) = ini_helyek_beolvas(&ini) else {
        return tarolt
            .map(|(_, _, helyek)| helyek)
            .unwrap_or_else(|| std::sync::Arc::new(Helyek::new()));
    };
    let helyek = std::sync::Arc::new(helyek);
    if let Ok(mut tarolt) = tar.lock() {
        if tarolt.len() > 4096 {
            tarolt.clear();
        }
        tarolt.insert(ini, (kulcs.0, kulcs.1, std::sync::Arc::clone(&helyek)));
    }
    helyek
}

fn ini_helyek_beolvas(ini: &Path) -> Option<Helyek> {
    let Ok(bajtok) = std::fs::read(ini) else {
        return None;
    };
    let bajtok = bajtok.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bajtok);
    let szoveg = match std::str::from_utf8(bajtok) {
        Ok(szoveg) => szoveg.to_owned(),
        Err(_) => bajtok.iter().map(|bajt| char::from(*bajt)).collect(),
    };
    let mut helyek = Helyek::new();
    // a szóköz nélküli `priority=` kulcs első előfordulása erősebb a szóközösnél: a
    // PicasaPy is ezt olvassa, és a pr-ini is ezt írja át
    let mut pontos = std::collections::HashSet::new();
    let mut szakasz = String::new();
    for nyers in szoveg.lines() {
        let sor = nyers.trim();
        if let Some(nev) = sor.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            szakasz = nev.to_owned();
            continue;
        }
        let Some((kulcs, ertek)) = nyers.split_once('=') else {
            continue;
        };
        if !kulcs.trim().eq_ignore_ascii_case("priority") {
            continue;
        }
        let hely = ertek.trim().parse::<f64>().ok().filter(|h| h.is_finite());
        let Some(hely) = hely else {
            continue;
        };
        if !kulcs.eq_ignore_ascii_case("priority") {
            helyek.entry(szakasz.clone()).or_insert(hely);
        } else if pontos.insert(szakasz.clone()) {
            helyek.insert(szakasz.clone(), hely);
        }
    }
    Some(helyek)
}

/// Egyetlen mappa közvetlen képei kézi sorrendben (#935), almappa bejárás nélkül.
pub fn mappa_beolvas(ut: &Path) -> Mappa {
    let (fotok, _, _, _) = tartalom_friss(ut, &[], true);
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

#[cfg(test)]
mod kezi_sorrend_tesztek {
    use super::*;

    fn nevek(fotok: &[Foto]) -> Vec<String> {
        let nev = |f: &Foto| f.ut.file_name().map(|n| n.to_string_lossy().into_owned());
        fotok.iter().filter_map(nev).collect()
    }

    #[test]
    fn a_kezi_sorrend_ini_bol_jon_es_egy_mappa_nem_jarja_be_az_almappat() -> Result<(), String> {
        let mappa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("picarust-935-scan-{}", std::process::id()));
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
        // a hely nélküliek casefold sorrendben jönnek (ϐ a β alakja, ezért γ előtti)
        std::fs::write(mappa.join(".picasa.ini"), "[x.jpg]\npriority=1.0\n")
            .map_err(|h| h.to_string())?;
        let mut fotok: Vec<Foto> = ["γ.jpg", "ϐ.jpg"].iter().map(foto).collect();
        kezi_sorrend_ujraolvasva(&mappa, &mut fotok);
        assert_eq!(nevek(&fotok), ["ϐ.jpg", "γ.jpg"]);
        // kézi hely nélkül is a casefold névsor a mappanézet sorrendje
        std::fs::remove_file(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
        let mut fotok: Vec<Foto> = ["γ.jpg", "ϐ.jpg"].iter().map(foto).collect();
        kezi_sorrend(&mappa, &mut fotok);
        assert_eq!(nevek(&fotok), ["ϐ.jpg", "γ.jpg"]);
        Ok(())
    }

    #[test]
    fn kezi_hely_nelkul_a_bejaras_a_picasapy_nevsorat_adja() -> Result<(), String> {
        // a futtatott PicasaPy mappanézete: a, B, c, Z, á (#935)
        let mappa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("picarust-935-nevsor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        for nev in ["á.jpg", "B.jpg", "Z.jpg", "a.jpg", "c.jpg"] {
            std::fs::write(mappa.join(nev), b"x").map_err(|hiba| hiba.to_string())?;
        }
        let vart = ["a.jpg", "B.jpg", "c.jpg", "Z.jpg", "á.jpg"];
        assert_eq!(nevek(&fa_beolvas(&mappa)[0].fotok), vart);
        assert_eq!(nevek(&mappa_beolvas(&mappa).fotok), vart);
        Ok(())
    }

    #[test]
    fn a_pontos_priority_kulcs_erosebb_a_szokozosnel() -> Result<(), String> {
        // a régi, szóközös sor nem takarja el az imént írt kulcsot
        let mappa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("picarust-935-kulcs-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        let ini = "[a.jpg]\npriority = 1.0\npriority=5.0\npriority=7.0\n\
                   [b.jpg]\n priority = 2.0 \n";
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
        let helyek = priority_helyek(&mappa);
        assert_eq!(helyek.get("a.jpg"), Some(&5.0));
        assert_eq!(helyek.get("b.jpg"), Some(&2.0));
        Ok(())
    }

    #[test]
    #[cfg(unix)]
    fn a_beolvasasi_hiba_ures_sorrendje_nem_ragad_a_tarban() -> Result<(), String> {
        use std::fs::File;

        let mappa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("picarust-935-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        for nev in ["a.jpg", "b.jpg"] {
            std::fs::write(mappa.join(nev), b"x").map_err(|hiba| hiba.to_string())?;
        }
        let ini = mappa.join(".picasa.ini");
        std::fs::create_dir(&ini).map_err(|hiba| hiba.to_string())?;
        for index in 0..64 {
            std::fs::write(ini.join(format!("{index:02}.x")), b"x")
                .map_err(|hiba| hiba.to_string())?;
        }
        let regi_adat = std::fs::metadata(&ini).map_err(|hiba| hiba.to_string())?;
        let regi_ido = regi_adat.modified().map_err(|hiba| hiba.to_string())?;
        let regi_meret = regi_adat.len() as usize;
        assert_eq!(nevek(&mappa_beolvas(&mappa).fotok), ["a.jpg", "b.jpg"]);

        std::fs::remove_dir_all(&ini).map_err(|hiba| hiba.to_string())?;
        let tartalom = "[a.jpg]\npriority=2.0\n[b.jpg]\npriority=1.0\n";
        if tartalom.len() > regi_meret {
            return Err("a próbában a ini-könyvtár rövidebb a sorrendadatnál".to_owned());
        }
        let mut bajtok = tartalom.as_bytes().to_vec();
        bajtok.resize(regi_meret, b' ');
        std::fs::write(&ini, bajtok).map_err(|hiba| hiba.to_string())?;
        File::options()
            .write(true)
            .open(&ini)
            .and_then(|fajl| fajl.set_times(std::fs::FileTimes::new().set_modified(regi_ido)))
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(nevek(&mappa_beolvas(&mappa).fotok), ["b.jpg", "a.jpg"]);
        assert_eq!(
            nevek(&fa_beolvas(&mappa)[0].fotok),
            ["b.jpg", "a.jpg"],
            "a közös tár is a lemezről olvasott sorrendet adja"
        );
        Ok(())
    }
}
