//! Fájlok kukába helyezése (freedesktop.org Trash / Windows lomtár) a kísérőikkel és azok
//! `.picasa.ini` szakaszaival együtt (`fileops/trash.py`, `fileops/photo_delete.py`).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_ini::iras::{dokumentum_frissit, van_szakasz};

use crate::athelyezes::kisero;
use crate::fajlmuveletek::nev_bontas;
use crate::oldalsav::iso_datum_ns;

/// A kuka-törlés eredménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KepTorlesEredmeny {
    /// A kukába helyezett kép új útvonala (rendszer-kukánál `None`, ha nem freedesktop).
    pub kuka_ut: Option<PathBuf>,
    /// Ha a kép eltűnt, de egy kísérő vagy ini-szakasz visszamaradt, annak hibaüzenete.
    pub utolagos_hiba: Option<String>,
}

/// Egy képet és kísérőit a kukába helyezi, majd törli a kísérők `.picasa.ini` szakaszait. A kép
/// saját szakasza megmarad: visszaállításkor a csillag, a felirat és a szerkesztés is visszatér.
pub(crate) fn kep_kukaba(
    ut: &Path,
    teszt_kuka: Option<&Path>,
) -> Result<KepTorlesEredmeny, String> {
    if !ut.is_file() {
        return Err(format!("a fájl nem található: {}", ut.display()));
    }
    let kiserok: Vec<PathBuf> = kisero::kiserok(ut)
        .map_err(|h| format!("a kísérőfájlok nem olvashatók: {h}"))?
        .into_iter()
        .map(|(_, kisero_ut)| kisero_ut)
        .collect();

    let kuka_ut = if let Some(kuka) = teszt_kuka {
        Some(freedesktop_kukaba(ut, kuka).map_err(|h| h.to_string())?)
    } else {
        rendszer_kukaba(ut)?
    };

    let mut utolagos_hibak = Vec::new();
    for kisero in &kiserok {
        let eredmeny = if let Some(kuka) = teszt_kuka {
            freedesktop_kukaba(kisero, kuka).map(|_| ())
        } else {
            rendszer_kukaba(kisero)
                .map(|_| ())
                .map_err(io::Error::other)
        };
        if let Err(hiba) = eredmeny {
            utolagos_hibak.push(format!("{}: {hiba}", kisero.display()));
        } else {
            ini_szakasz_torles_gyujt(kisero, &mut utolagos_hibak);
        }
    }

    let utolagos_hiba = if utolagos_hibak.is_empty() {
        None
    } else {
        Some(utolagos_hibak.join("; "))
    };
    Ok(KepTorlesEredmeny {
        kuka_ut,
        utolagos_hiba,
    })
}

fn ini_szakasz_torles_gyujt(fajl: &Path, hibak: &mut Vec<String>) {
    let Some(szulo) = fajl.parent() else {
        return;
    };
    let Some(nev) = fajl.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    for ini_nev in [".picasa.ini", "Picasa.ini"] {
        let ini = szulo.join(ini_nev);
        if !ini.is_file() {
            continue;
        }
        match van_szakasz(&ini, nev) {
            Ok(true) => {
                if let Err(hiba) = dokumentum_frissit(&ini, false, |dok| dok.szakasz_torolve(nev)) {
                    hibak.push(format!("{}: {hiba}", ini.display()));
                }
            }
            Ok(false) => {}
            Err(hiba) => hibak.push(format!("{}: {hiba}", ini.display())),
        }
    }
}

fn rendszer_kukaba(ut: &Path) -> Result<Option<PathBuf>, String> {
    #[cfg(unix)]
    {
        let kuka = freedesktop_kuka_mappa()?;
        let cel = freedesktop_kukaba(ut, &kuka).map_err(|h| h.to_string())?;
        Ok(Some(cel))
    }
    #[cfg(windows)]
    {
        windows_lomtarba(ut)?;
        Ok(None)
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err("a lomtár ezen a rendszeren nem támogatott".to_owned())
    }
}

#[cfg(unix)]
fn freedesktop_kuka_mappa() -> Result<PathBuf, String> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
        return Ok(PathBuf::from(xdg).join("Trash"));
    }
    let home = std::env::var_os("HOME")
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "a HOME környezeti változó nincs beállítva".to_owned())?;
    Ok(PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("Trash"))
}

#[cfg(windows)]
fn windows_lomtarba(ut: &Path) -> Result<(), String> {
    // nem `canonicalize`: annak `\\?\` előtagját a Windows lomtára nem fogadja el
    let teljes = std::path::absolute(ut).unwrap_or_else(|_| ut.to_path_buf());
    let allapot = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Add-Type -AssemblyName Microsoft.VisualBasic; \
             [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile(\
             $env:PICARUST_TRASH_UT, 'OnlyErrorDialogs', 'SendToRecycleBin')",
        ])
        .env("PICARUST_TRASH_UT", &teljes)
        .status()
        .map_err(|h| format!("a Windows lomtár nem indítható: {h}"))?;
    if allapot.success() {
        Ok(())
    } else {
        Err(format!(
            "a Windows lomtárba helyezés sikertelen ({allapot})"
        ))
    }
}

fn freedesktop_kukaba(ut: &Path, kuka_mappa: &Path) -> io::Result<PathBuf> {
    let files = kuka_mappa.join("files");
    let info = kuka_mappa.join("info");
    fs::create_dir_all(&files)?;
    fs::create_dir_all(&info)?;

    let eredeti_nev = ut
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "hiányzó fájlnév"))?;
    let teljes_ut = fs::canonicalize(ut).unwrap_or_else(|_| ut.to_path_buf());
    let datum = aktualis_trash_datum();
    let trashinfo_tartalom = format!(
        "[Trash Info]\nPath={}\nDeletionDate={datum}\n",
        percent_kodol_utvonal(&teljes_ut)
    );

    let (cel_fajl, info_fajl) = egyedi_kuka_hely(&files, &info, &eredeti_nev, &trashinfo_tartalom)?;
    if let Err(hiba) = fajl_athelyezes_kuka(ut, &cel_fajl) {
        let _ = fs::remove_file(&info_fajl);
        return Err(hiba);
    }
    Ok(cel_fajl)
}

fn egyedi_kuka_hely(
    files: &Path,
    info: &Path,
    eredeti_nev: &str,
    trashinfo_tartalom: &str,
) -> io::Result<(PathBuf, PathBuf)> {
    let (torzs, kit) = nev_bontas(eredeti_nev);
    let mut sorszam = 0_usize;
    loop {
        let jelolt_nev = if sorszam == 0 {
            eredeti_nev.to_owned()
        } else {
            format!("{torzs}_{sorszam}{kit}")
        };
        let cel_fajl = files.join(&jelolt_nev);
        if cel_fajl.symlink_metadata().is_ok() {
            sorszam += 1;
            continue;
        }
        let info_fajl = info.join(format!("{jelolt_nev}.trashinfo"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&info_fajl)
        {
            Ok(mut handle) => {
                if let Err(hiba) = handle.write_all(trashinfo_tartalom.as_bytes()) {
                    let _ = fs::remove_file(&info_fajl);
                    return Err(hiba);
                }
                return Ok((cel_fajl, info_fajl));
            }
            Err(hiba) if hiba.kind() == io::ErrorKind::AlreadyExists => {
                sorszam += 1;
            }
            Err(hiba) => return Err(hiba),
        }
    }
}

fn fajl_athelyezes_kuka(forras: &Path, cel: &Path) -> io::Result<()> {
    match fs::rename(forras, cel) {
        Ok(()) => Ok(()),
        Err(hiba) if masik_fajlrendszer_e(&hiba) => {
            fs::copy(forras, cel)?;
            if let Err(torles_hiba) = fs::remove_file(forras) {
                let _ = fs::remove_file(cel);
                return Err(torles_hiba);
            }
            Ok(())
        }
        Err(hiba) => Err(hiba),
    }
}

fn masik_fajlrendszer_e(hiba: &io::Error) -> bool {
    hiba.kind() == io::ErrorKind::CrossesDevices || hiba.raw_os_error() == Some(18)
}

fn aktualis_trash_datum() -> String {
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i128::try_from(d.as_nanos()).ok())
        .unwrap_or(0);
    iso_datum_ns(ns).unwrap_or_else(|| "1970-01-01T00:00:00".to_owned())
}

fn percent_kodol_utvonal(ut: &Path) -> String {
    let bajtok: Vec<u8> = {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            ut.as_os_str().as_bytes().to_vec()
        }
        #[cfg(not(unix))]
        {
            ut.to_string_lossy().as_bytes().to_vec()
        }
    };
    let mut kimenet = String::with_capacity(bajtok.len());
    for b in bajtok {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            kimenet.push(char::from(b));
        } else {
            kimenet.push_str(&format!("%{b:02X}"));
        }
    }
    kimenet
}

#[cfg(test)]
#[path = "lomtar_tesztek.rs"]
mod tesztek;
