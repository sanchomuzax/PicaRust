//! Az importálás panel csatolt meghajtóinak felderítése és fájltallózója (#629).

#[cfg(all(unix, not(target_os = "macos")))]
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use crate::importalas::Meghajto;

/// Külső mappa-választó függvény típusa (a tesztekben felülírható): `(kiinduló mappa, cím)`.
pub(crate) type MappaValaszto = crate::picasa_atvetel_felulet::MappaValaszto;

/// Külső több-fájlos választó függvény típusa (a tesztekben felülírható).
pub(crate) type TobbFajlValaszto = Arc<dyn Fn() -> Result<Vec<PathBuf>, String> + Send + Sync>;

/// Csatolt meghajtók listázója (a tesztekben felülírható).
pub(crate) type MeghajtoFelderito = Arc<dyn Fn() -> Vec<Meghajto> + Send + Sync>;

/// Igaz, ha a megadott gyökérben létezik `DCIM` mappa (kis- és nagybetű független).
pub(crate) fn van_dcim_mappa(gyoker: &Path) -> bool {
    let Ok(bejar) = fs::read_dir(gyoker) else {
        return false;
    };
    bejar.filter_map(Result::ok).any(|bejegyzes| {
        bejegyzes
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case("dcim")
            && bejegyzes.file_type().is_ok_and(|tipus| tipus.is_dir())
    })
}

/// Csatolt cserélhető meghajtók felderítése a futó rendszeren (háttérszálon hívandó).
pub(crate) fn rendszer_meghajtok() -> Vec<Meghajto> {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux_meghajtok()
    }
    #[cfg(target_os = "macos")]
    {
        macos_meghajtok()
    }
    #[cfg(target_os = "windows")]
    {
        windows_meghajtok()
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_meghajtok() -> Vec<Meghajto> {
    let Ok(mountinfo) = fs::read_to_string("/proc/self/mountinfo") else {
        return Vec::new();
    };
    linux_mountinfo_pontok(&mountinfo)
        .into_iter()
        .filter(|(ut, _)| Path::new(ut).is_dir())
        .map(|(ut, nev)| {
            let dcim = van_dcim_mappa(Path::new(&ut));
            Meghajto::uj(&ut, &nev, dcim)
        })
        .collect()
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn linux_mountinfo_pontok(mountinfo: &str) -> Vec<(String, String)> {
    const HALOZATI_TIPUSOK: &[&str] = &[
        "nfs",
        "nfs4",
        "cifs",
        "smb3",
        "smbfs",
        "sshfs",
        "fuse.sshfs",
        "davfs",
    ];
    let mut talalt: HashMap<String, String> = HashMap::new();
    for sor in mountinfo.lines() {
        let mezok: Vec<&str> = sor.split_whitespace().collect();
        if mezok.len() < 6 {
            continue;
        }
        if let Some(elvalaszto) = mezok.iter().position(|&m| m == "-") {
            if let Some(&fs_tipus) = mezok.get(elvalaszto + 1) {
                if HALOZATI_TIPUSOK.contains(&fs_tipus) {
                    continue;
                }
            }
        }
        let nyers_ut = mezok[4]
            .replace("\\040", " ")
            .replace("\\011", "\t")
            .replace("\\012", "\n")
            .replace("\\134", "\\");
        let ut = Path::new(&nyers_ut);
        if !ut.is_absolute() {
            continue;
        }
        let media_alatt = (ut.starts_with("/media") && ut != Path::new("/media"))
            || (ut.starts_with("/run/media") && ut != Path::new("/run/media"));
        if !media_alatt {
            continue;
        }
        let nev = ut
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| nyers_ut.clone());
        talalt.insert(nyers_ut, nev);
    }
    let mut rendezett: Vec<_> = talalt.into_iter().collect();
    rendezett.sort_by(|a, b| a.0.cmp(&b.0));
    rendezett
}

#[cfg(target_os = "macos")]
fn macos_meghajtok() -> Vec<Meghajto> {
    let Ok(bejar) = fs::read_dir("/Volumes") else {
        return Vec::new();
    };
    let mut kotetek: Vec<(PathBuf, String)> = bejar
        .filter_map(Result::ok)
        .filter(|bejegyzes| {
            !bejegyzes.file_type().is_ok_and(|t| t.is_symlink()) && bejegyzes.path().is_dir()
        })
        .map(|bejegyzes| {
            (
                bejegyzes.path(),
                bejegyzes.file_name().to_string_lossy().into_owned(),
            )
        })
        .collect();
    kotetek.sort();
    kotetek
        .iter()
        .map(|(ut, nev)| Meghajto::uj(&ut.to_string_lossy(), nev, van_dcim_mappa(ut)))
        .collect()
}

#[cfg(target_os = "windows")]
fn windows_meghajtok() -> Vec<Meghajto> {
    // A hálózati meghajtó a típusa alapján marad ki, még a készültség lekérdezése előtt (PicasaPy
    // `discover_windows_mounted_sources`); a kötetcímke ékezetei UTF-8-ban érkeznek.
    let parancs = "[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false; \
        [IO.DriveInfo]::GetDrives() | \
        Where-Object { $_.DriveType -ne 'Network' -and $_.IsReady } | \
        ForEach-Object { \"$($_.Name)|$($_.DriveType)|$($_.VolumeLabel)\" }";
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", parancs]);
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
    let Ok(ki) = cmd.output() else {
        return Vec::new();
    };
    if !ki.status.success() {
        return Vec::new();
    }
    windows_meghajto_sorok(&String::from_utf8_lossy(&ki.stdout), van_dcim_mappa)
}

/// A meghajtólista `útvonal|típus|címke` soraiból a források: a cserélhető meghajtók, és a többi
/// helyi kötet közül az, amelynek a gyökerében `DCIM` mappa áll (PicasaPy
/// `discover_windows_mounted_sources`).
#[cfg(any(windows, test))]
pub(crate) fn windows_meghajto_sorok(kimenet: &str, van_dcim: fn(&Path) -> bool) -> Vec<Meghajto> {
    kimenet
        .lines()
        .filter_map(|sor| {
            let mut mezok = sor.splitn(3, '|');
            let ut = mezok.next()?.trim();
            let tipus = mezok.next()?.trim();
            let cimke = mezok.next().unwrap_or_default().trim();
            if ut.is_empty() {
                return None;
            }
            let dcim = van_dcim(Path::new(ut));
            if tipus != "Removable" && !dcim {
                return None;
            }
            let nev = if cimke.is_empty() { ut } else { cimke };
            Some(Meghajto::uj(ut, nev, dcim))
        })
        .collect()
}

/// A Windows `OpenFileDialog.Filter` szövege a PicasaPy három szűrőjével (`ImportSourceDialog.qml`
/// `nameFilters`), a közös kiterjesztéslistából.
#[cfg(any(windows, test))]
pub(crate) fn windows_fajlszuro() -> String {
    let (kepek, filmek) = pr_scan::fajltipusok::tallozo_kiterjesztesek();
    let mintak = |lista: &[&str]| {
        lista
            .iter()
            .map(|k| format!("*.{k}"))
            .collect::<Vec<_>>()
            .join(";")
    };
    let (kep, film) = (mintak(&kepek), mintak(&filmek));
    format!("Kép- és filmfájlok|{kep};{film}|Képfájlok|{kep}|Minden fájl (*.*)|*.*")
}

/// Több fájl kiválasztása a rendszer párbeszédével (háttérszálon hívandó).
pub(crate) fn rendszer_tobb_fajl_valaszto() -> Result<Vec<PathBuf>, String> {
    #[cfg(windows)]
    {
        let parancs = [
            "$ErrorActionPreference='Stop'; \
            [Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false; \
            Add-Type -AssemblyName System.Windows.Forms; \
            $d=New-Object System.Windows.Forms.OpenFileDialog; \
            $d.Multiselect=$true; \
            $d.Title='Fájlok/mappa importálása'; \
            $d.Filter='",
            &windows_fajlszuro(),
            "'; \
            if($d.ShowDialog() -eq 'OK'){ foreach($f in $d.FileNames){ [Console]::Out.WriteLine($f) } }",
        ]
        .concat();
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-STA", "-Command", &parancs]);
        std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000);
        let kimenet = cmd.output().map_err(|e| e.to_string())?;
        if !kimenet.status.success() {
            return Ok(Vec::new());
        }
        Ok(String::from_utf8_lossy(&kimenet.stdout)
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect())
    }
    #[cfg(target_os = "macos")]
    {
        let kimenet = Command::new("osascript")
            .args([
                "-e",
                "set fs to choose file with prompt \"Fájlok/mappa importálása\" with multiple selections allowed\nset out to \"\"\nrepeat with f in fs\nset out to out & (POSIX path of f) & linefeed\nend repeat\nreturn out",
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !kimenet.status.success() {
            return Ok(Vec::new());
        }
        Ok(String::from_utf8_lossy(&kimenet.stdout)
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let kimenet = match Command::new("zenity")
            .args([
                "--file-selection",
                "--multiple",
                "--separator=\n",
                "--title",
                "Fájlok/mappa importálása",
            ])
            .output()
        {
            Ok(k) => k,
            Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => Command::new("kdialog")
                .args([
                    "--getopenfilename",
                    ".",
                    "--multiple",
                    "--separate-output",
                    "--title",
                    "Fájlok/mappa importálása",
                ])
                .output()
                .map_err(|e| e.to_string())?,
            Err(hiba) => return Err(hiba.to_string()),
        };
        if !kimenet.status.success() {
            return Ok(Vec::new());
        }
        Ok(String::from_utf8_lossy(&kimenet.stdout)
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect())
    }
}

#[cfg(test)]
#[path = "importalas_felulet_eszkozok_tesztek.rs"]
mod tesztek;
