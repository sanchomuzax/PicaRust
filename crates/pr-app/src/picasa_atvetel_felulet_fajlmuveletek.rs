use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use crate::picasa_atvetel::{KonyvtarBejegyzes, KonyvtarForras};

use super::utvonal::normalizal_utvonal;
use super::TallozasiCel;

/// A figyelt mappák mentésének eredménye: mi került a fájlba, és mit utasítottunk el, miért.
#[derive(Debug, Default)]
pub(crate) struct MentesEredmeny {
    /// A ténylegesen felvett (feloldott alakú) útvonalak.
    pub(super) felvett: Vec<String>,
    /// Az elutasított útvonalak az okkódjukkal (`ELUTASITAS_*`).
    pub(super) elutasitott: Vec<(String, &'static str)>,
    /// Már figyelt, de eddig rejtett mappa vált láthatóvá: a képtárat újra kell olvasni (#1205).
    pub(super) lathatova_valt: bool,
}

impl MentesEredmeny {
    /// Más mappák látszanak, mint eddig: a képtárat újra kell olvasni.
    pub(crate) fn valtozott(&self) -> bool {
        !self.felvett.is_empty() || self.lathatova_valt
    }
}

/// Több háttérszál is vehet fel mappát (#1100): zár nélkül az egyik a másik közben felvett
/// mappáját írná felül.
static FIGYELT_MENTES_ZAR: Mutex<()> = Mutex::new(());

/// Felveszi az új figyelt mappákat. Ha egyik sem érvényes, a fájlhoz nem nyúl: a PicasaPy
/// `addWatchedFolder` is csak az elfogadott mappát perzisztálja.
pub(crate) fn figyelt_mappak_mentese(
    fo_gyoker: &Path,
    gyorstar: &Path,
    ujak: &[String],
) -> Result<MentesEredmeny, String> {
    let _zar = FIGYELT_MENTES_ZAR
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let fajl = gyorstar.join("watchedfolders.txt");
    let (mut meglevok, fajl_letezik) = match fs::read(&fajl) {
        Ok(bajtok) => (
            pr_scan::watched::read_watched_folders(&bajtok).map_err(|hiba| hiba.to_string())?,
            true,
        ),
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => (Vec::new(), false),
        Err(hiba) => return Err(hiba.to_string()),
    };
    if !fajl_letezik && meglevok.is_empty() {
        let fo_gyoker = fo_gyoker.to_string_lossy().into_owned();
        if fo_gyoker.chars().count() >= 3 {
            meglevok.push(fo_gyoker);
        }
    }
    let windows_e = cfg!(windows);
    let (felvett, elutasitott) = uj_figyelt_mappak_szurese(&meglevok, ujak, windows_e);
    // a kért mappa a már figyeltek közt is lehet rejtett: a saját kizárása feloldódik (#1205)
    let kert: Vec<String> = elutasitott
        .iter()
        .filter(|(_, ok)| *ok == ELUTASITAS_MAR_FIGYELT)
        .map(|(ut, _)| ut.clone())
        .chain(felvett.iter().cloned())
        .collect();
    // ha nem írható, a mappa rejtve maradna: a felhasználó hibát kap, nem hallgatást (#1206)
    let lathatova_valt =
        crate::munkasok::figyelt_gyokerek::sajat_kizaras_feloldasa(gyorstar, &kert)?;
    if felvett.is_empty() {
        return Ok(MentesEredmeny {
            felvett,
            elutasitott,
            lathatova_valt,
        });
    }
    let mappak = figyelt_mappak_egyesitese(meglevok, &felvett, windows_e);
    fs::create_dir_all(gyorstar).map_err(|hiba| hiba.to_string())?;
    let ideiglenes = gyorstar.join(format!(
        "watchedfolders.txt.tmp.{}-{}",
        std::process::id(),
        KOVETKEZO_WATCHED_MENTES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    fs::write(
        &ideiglenes,
        pr_scan::watched::write_watched_folders(&mappak),
    )
    .map_err(|hiba| hiba.to_string())?;
    if let Err(hiba) = fs::rename(&ideiglenes, &fajl) {
        let _ = fs::remove_file(&ideiglenes);
        return Err(hiba.to_string());
    }
    // az újra felvett mappa sírköve törlődik, különben láthatatlan maradna (#1083)
    if let Err(hiba) = crate::munkasok::figyelt_gyokerek::sirkovek_torlese(gyorstar, &felvett) {
        crate::naplo(&format!("a felvett mappa sírköve nem törölhető: {hiba}"));
    }
    Ok(MentesEredmeny {
        felvett,
        elutasitott,
        lathatova_valt,
    })
}

/// A PicasaPy `watchedFolderRejected` okkódjai (a mért `addWatchedFolder` szerint).
pub(super) const ELUTASITAS_URES: &str = "ures-utvonal";
pub(super) const ELUTASITAS_MAR_FIGYELT: &str = "mar-figyelt";
pub(super) const ELUTASITAS_NEM_MAPPA: &str = "nem-mappa";

/// A már figyelt gyökerek útvonalkulcsai (a PicasaPy `path_key`-je: feloldott alak).
pub(super) fn figyelt_kulcsok(meglevok: &[String], windows_e: bool) -> HashSet<String> {
    meglevok
        .iter()
        .map(|ut| kulcs(ut, windows_e))
        .filter(|kulcs| !kulcs.is_empty())
        .collect()
}

fn kulcs(utvonal: &str, windows_e: bool) -> String {
    let feloldott = normalizal_utvonal(utvonal, windows_e);
    crate::picasa_atvetel::utvonal_kulcs(&feloldott, windows_e)
}

/// A PicasaPy `addWatchedFolder` döntése: az üres útvonalat, a már figyelt (vagy ugyanebben
/// a körben már felvett) gyökeret és a nem létező mappát elutasítja, az okkal együtt. A figyelt
/// gyökér alatti almappát elfogadja, mert a `_find_root` csak pontos útvonalkulcs-egyezést néz.
pub(super) fn figyelt_mappa_elutasitasa(
    ut: &str,
    latott: &HashSet<String>,
    windows_e: bool,
) -> Option<&'static str> {
    let ut = ut.trim();
    let kulcs = kulcs(ut, windows_e);
    if ut.is_empty() || kulcs.is_empty() {
        return Some(ELUTASITAS_URES);
    }
    if latott.contains(&kulcs) {
        return Some(ELUTASITAS_MAR_FIGYELT);
    }
    if !Path::new(ut).is_dir() {
        return Some(ELUTASITAS_NEM_MAPPA);
    }
    None
}

type SzurtMappak = (Vec<String>, Vec<(String, &'static str)>);

fn uj_figyelt_mappak_szurese(meglevok: &[String], ujak: &[String], windows_e: bool) -> SzurtMappak {
    let mut latott = figyelt_kulcsok(meglevok, windows_e);
    let mut felvett = Vec::new();
    let mut elutasitott = Vec::new();
    for ut in ujak {
        let feloldott = normalizal_utvonal(ut, windows_e);
        if let Some(ok) = figyelt_mappa_elutasitasa(&feloldott, &latott, windows_e) {
            // üres útvonalnál a PicasaPy a kapott szöveget mutatja, nem az üres feloldottat
            let mutatott = if feloldott.is_empty() {
                ut.clone()
            } else {
                feloldott
            };
            elutasitott.push((mutatott, ok));
            continue;
        }
        latott.insert(kulcs(&feloldott, windows_e));
        felvett.push(feloldott);
    }
    (felvett, elutasitott)
}

static KOVETKEZO_WATCHED_MENTES: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

pub(super) fn figyelt_mappak_egyesitese(
    meglevok: Vec<String>,
    ujak: &[String],
    windows_e: bool,
) -> Vec<String> {
    let mut latott: HashSet<String> = meglevok
        .iter()
        .map(|ut| crate::picasa_atvetel::utvonal_kulcs(ut, windows_e))
        .collect();
    let mut mappak = meglevok;
    for ut in ujak.iter().filter(|ut| !ut.trim().is_empty()) {
        if latott.insert(crate::picasa_atvetel::utvonal_kulcs(ut, windows_e)) {
            mappak.push(ut.clone());
        }
    }
    mappak
}

pub(super) struct Fajlrendszer;

impl KonyvtarForras for Fajlrendszer {
    fn konyvtar_e(&self, utvonal: &str) -> bool {
        fs::metadata(utvonal).is_ok_and(|adat| adat.is_dir())
    }

    fn bejegyzesek(&self, utvonal: &str) -> Vec<KonyvtarBejegyzes> {
        if !self.konyvtar_e(utvonal) {
            return Vec::new();
        }
        fs::read_dir(utvonal)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|bejegyzes| {
                let tipus = bejegyzes.metadata().ok()?;
                Some(KonyvtarBejegyzes {
                    nev: bejegyzes.file_name().to_string_lossy().into_owned(),
                    konyvtar_e: tipus.is_dir(),
                    fajl_e: tipus.is_file(),
                })
            })
            .collect()
    }

    fn fajl_bajtok(&self, utvonal: &str) -> Result<Option<Vec<u8>>, String> {
        match fs::read(utvonal) {
            Ok(bajtok) => Ok(Some(bajtok)),
            Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(hiba) => Err(hiba.to_string()),
        }
    }
}

pub(super) fn mappavalaszto_cime(cel: TallozasiCel) -> &'static str {
    match cel {
        TallozasiCel::Ajanlat => "Kézi tallózás...",
        TallozasiCel::Adat => "Válassza ki a Picasa2-adatmappát",
    }
}

/// A kezdőmappa környezeti változóban megy át, így az útvonal jelei nem kerülnek a parancsba.
#[cfg(any(windows, test))]
pub(super) const WINDOWS_KIINDULO_VALTOZO: &str = "PICARUST_KIINDULO";

/// A Windows mai mappaválasztója, a régi, fás ablak helyett (#1206). Ha az nem hozható létre, a
/// régi ablak nyílik; a választott út UTF-8-ban jön vissza, különben az ékezetek elvesznének.
#[cfg(any(windows, test))]
pub(super) fn windows_mappavalaszto_parancs(cim: &str) -> String {
    let cim = cim.replace('\'', "''");
    let ut = format!("$env:{WINDOWS_KIINDULO_VALTOZO}");
    format!(
        "{MAPPAVALASZTO_SZKRIPT}\ntry {{ [Console]::Out.Write([PicaRustMappavalaszto]::Valassz('{cim}', {ut})) }} \
         catch {{ Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; \
         $d.Description='{cim}'; if({ut}){{$d.SelectedPath={ut}}}; \
         if($d.ShowDialog() -eq 'OK'){{[Console]::Out.Write($d.SelectedPath)}} }}"
    )
}

#[cfg(any(windows, test))]
const MAPPAVALASZTO_SZKRIPT: &str = include_str!("mappavalaszto_windows.ps1");

/// Konzolablak nélkül futó PowerShell: az ablakos program mellett nem nyílhat fekete ablak (#1206).
#[cfg(windows)]
fn windows_powershell(szkript: &str, kiindulo: &str) -> Result<std::process::Output, String> {
    let mut parancs = Command::new("powershell.exe");
    parancs
        .args(["-NoProfile", "-STA", "-Command", szkript])
        .env(WINDOWS_KIINDULO_VALTOZO, kiindulo);
    std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
    parancs.output().map_err(|hiba| hiba.to_string())
}

pub(crate) fn konyvtarvalaszto(kiindulo: &str, cim: &str) -> Result<Option<PathBuf>, String> {
    // a kezdőmappát a linuxos és a windowsos választó használja, a macOS-es nem
    #[cfg(target_os = "macos")]
    let _ = kiindulo;
    #[cfg(target_os = "windows")]
    let kimenet = windows_powershell(&windows_mappavalaszto_parancs(cim), kiindulo)?;

    #[cfg(target_os = "macos")]
    let kimenet = Command::new("osascript")
        .args([
            "-e",
            &format!("POSIX path of (choose folder with prompt \\\"{cim}\\\")"),
        ])
        .output()
        .map_err(|hiba| hiba.to_string())?;

    #[cfg(all(unix, not(target_os = "macos")))]
    let kimenet = linux_mappavalaszto(kiindulo, cim)?;

    if !kimenet.status.success() {
        return Ok(None);
    }
    let ut = String::from_utf8_lossy(&kimenet.stdout)
        .trim_end_matches(['\r', '\n'])
        .to_owned();
    if ut.is_empty() {
        Ok(None)
    } else {
        Ok(Some(PathBuf::from(ut)))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_mappavalaszto(kiindulo: &str, cim: &str) -> Result<std::process::Output, String> {
    let mut zenity = Command::new("zenity");
    zenity.args(["--file-selection", "--directory", "--title", cim]);
    if !kiindulo.is_empty() {
        zenity.arg(format!("--filename={kiindulo}"));
    }
    match zenity.output() {
        Ok(kimenet) => Ok(kimenet),
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => {
            let mut kdialog = Command::new("kdialog");
            kdialog.args(["--getexistingdirectory", kiindulo, "--title", cim]);
            kdialog.output().map_err(|hiba| hiba.to_string())
        }
        Err(hiba) => Err(hiba.to_string()),
    }
}

/// A Picasa valódi adatbázismappája (#1206): a `Picasa2` alatti `db3`, ha a megadott mappában
/// magában nincs `thumbindex.db`. Más mappa változatlan. Háttérszálon hívandó.
pub(super) fn db3_mappa(mappa: &Path) -> PathBuf {
    let bejegyzes = |szulo: &Path, nev: &str| {
        fs::read_dir(szulo).ok()?.flatten().find(|elem| {
            elem.file_name()
                .to_str()
                .is_some_and(|talalt| talalt.eq_ignore_ascii_case(nev))
        })
    };
    if bejegyzes(mappa, "thumbindex.db").is_some() {
        return mappa.to_path_buf();
    }
    bejegyzes(mappa, "db3")
        .map(|elem| elem.path())
        .filter(|ut| ut.is_dir())
        .unwrap_or_else(|| mappa.to_path_buf())
}

/// Az átvett adatbázishoz tartozó `Google` mappa: ebből adódnak a Picasa figyelt mappái.
pub(super) fn google_mappa(db3: &Path) -> Option<&Path> {
    let picasa2 = if db3
        .file_name()
        .is_some_and(|nev| nev.eq_ignore_ascii_case("db3"))
    {
        db3.parent()?
    } else {
        db3
    };
    picasa2.parent()
}

#[cfg(all(test, windows))]
mod windows_tesztek {
    use super::*;

    /// Az új mappaválasztó a valódi Windowson felépül, és az ékezetes kezdőmappát visszaadja
    /// (#1206). Ablakot nem nyit.
    #[test]
    fn a_mappavalaszto_felepul_es_az_ekezetes_utat_visszaadja_1206() -> Result<(), String> {
        let mappa = std::env::temp_dir().join(format!("Képek őű {}", std::process::id()));
        fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        let szkript = format!(
            "{MAPPAVALASZTO_SZKRIPT}\n[Console]::Out.Write([PicaRustMappavalaszto]::Proba('Próba', $env:{WINDOWS_KIINDULO_VALTOZO}))"
        );
        let kimenet = windows_powershell(&szkript, &mappa.to_string_lossy())?;
        let _ = fs::remove_dir_all(&mappa);
        let hiba = String::from_utf8_lossy(&kimenet.stderr);
        assert!(kimenet.status.success(), "{hiba}");
        let ut = String::from_utf8_lossy(&kimenet.stdout);
        let vart = mappa.file_name().unwrap_or_default().to_string_lossy();
        assert!(ut.ends_with(vart.as_ref()), "{ut} ({hiba})");
        Ok(())
    }
}
