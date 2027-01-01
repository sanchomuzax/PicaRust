//! Az alapértelmezett levelező neve a választó ablakhoz (#983, PicasaPy
//! `_get_default_mail_client_name`): Linuxon a `mailto` kezelőjének `.desktop` neve, Windowson a
//! társítás barátságos neve. Ha egyik sincs, a felület a saját feliratát mutatja.
//! Háttérszálon hívandó.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const VARAKOZAS: Duration = Duration::from_secs(2);
/// A PowerShell hidegindítása a fordítással együtt lassú gépen több másodperc.
const WINDOWS_VARAKOZAS: Duration = Duration::from_secs(10);

const WINDOWS_PARANCS: &str = "$ErrorActionPreference='Stop'; \
     Add-Type -TypeDefinition 'using System; using System.Text; \
     using System.Runtime.InteropServices; public static class PicaTarsitas { \
     [DllImport(\"shlwapi.dll\", CharSet=CharSet.Unicode)] public static extern int \
     AssocQueryStringW(int jelzok, int fajta, string tarsitas, string tovabbi, \
     StringBuilder ki, ref int hossz); }'; $n = New-Object Text.StringBuilder 512; $h = 512; \
     if ([PicaTarsitas]::AssocQueryStringW(0, 4, 'mailto', [NullString]::Value, $n, [ref]$h) -eq 0) \
     { [Console]::OutputEncoding = [Text.Encoding]::UTF8; [Console]::Out.Write($n.ToString()) }";

fn nem_ures(szoveg: &str) -> Option<String> {
    let szoveg = szoveg.trim();
    (!szoveg.is_empty()).then(|| szoveg.to_owned())
}

pub(super) fn rendszer_neve() -> Option<String> {
    if cfg!(windows) {
        let kimenet = idokorlattal(WINDOWS_VARAKOZAS, || {
            crate::elso_inditas::meghajtok::powershell_kimenet(WINDOWS_PARANCS)
        })?
        .ok()?;
        nem_ures(&String::from_utf8_lossy(&kimenet))
    } else if cfg!(target_os = "linux") {
        let azonosito = mailto_kezelo()?;
        let kornyezet = |nev: &str| std::env::var(nev).unwrap_or_default();
        let nyelvek = nyelv_jeloltek(&["LC_ALL", "LC_MESSAGES", "LANG"].map(kornyezet));
        desktop_fajl_neve(&azonosito, &adatmappak(), &nyelvek)
    } else {
        None
    }
}

/// A művelet eredménye, ha a határidőn belül elkészül. Elakadt lekérdezés után a küldés a
/// levelező neve nélkül folytatódik.
pub(super) fn idokorlattal<T: Send + 'static>(
    hatarido: Duration,
    muvelet: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (ki, be) = std::sync::mpsc::channel();
    let szal = std::thread::Builder::new()
        .name("levelezo-neve".to_owned())
        .spawn(move || ki.send(muvelet()).is_ok());
    if let Err(hiba) = szal {
        crate::naplo(&format!("levelező neve: a szál nem indult: {hiba}"));
        return None;
    }
    let eredmeny = be.recv_timeout(hatarido).ok();
    if eredmeny.is_none() {
        crate::naplo("levelező neve: a lekérdezés nem készült el időben");
    }
    eredmeny
}

/// Az `xdg-settings` `mailto` kezelője; a válaszára legfeljebb két másodpercet várunk.
fn mailto_kezelo() -> Option<String> {
    let mut folyamat = Command::new("xdg-settings")
        .args(["get", "default-url-scheme-handler", "mailto"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let hatarido = Instant::now() + VARAKOZAS;
    while folyamat.try_wait().ok()?.is_none() {
        if Instant::now() >= hatarido {
            if let Err(hiba) = folyamat.kill() {
                crate::naplo(&format!("xdg-settings leállítása: {hiba}"));
            }
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let kimenet = folyamat.wait_with_output().ok()?;
    if !kimenet.status.success() {
        return None;
    }
    nem_ures(&String::from_utf8_lossy(&kimenet.stdout))
}

fn adatmappak() -> Vec<PathBuf> {
    let sajat = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|haz| PathBuf::from(haz).join(".local").join("share"))
        });
    let rendszer = std::env::var_os("XDG_DATA_DIRS")
        .filter(|ertek| !ertek.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    sajat
        .into_iter()
        .chain(std::env::split_paths(&rendszer))
        .collect()
}

/// A nyelvi alakok a `.desktop` `Name[..]` kulcsaihoz, a pontosabbal elöl.
pub(super) fn nyelv_jeloltek(ertekek: &[String]) -> Vec<String> {
    let mut jeloltek: Vec<String> = Vec::new();
    for ertek in ertekek {
        let alap = ertek
            .split(['.', '@'])
            .next()
            .unwrap_or_default()
            .replace('-', "_");
        if alap.is_empty() || alap == "C" || alap == "POSIX" {
            continue;
        }
        let rovid = alap.split('_').next().unwrap_or_default().to_owned();
        for jelolt in [alap, rovid] {
            if !jeloltek.contains(&jelolt) {
                jeloltek.push(jelolt);
            }
        }
    }
    jeloltek
}

/// A `[Desktop Entry]` szakasz neve az első illeszkedő nyelven, különben a `Name`.
pub(super) fn desktop_nev(tartalom: &str, nyelvek: &[String]) -> Option<String> {
    let bejegyzes: Vec<(&str, &str)> = tartalom
        .lines()
        .map(str::trim)
        .skip_while(|sor| *sor != "[Desktop Entry]")
        .skip(1)
        .take_while(|sor| !sor.starts_with('['))
        .filter_map(|sor| sor.split_once('='))
        .map(|(kulcs, ertek)| (kulcs.trim(), ertek.trim()))
        .collect();
    nyelvek
        .iter()
        .map(|nyelv| format!("Name[{nyelv}]"))
        .chain(["Name".to_owned()])
        .find_map(|keresett| {
            bejegyzes
                .iter()
                .find(|(kulcs, _)| *kulcs == keresett)
                .and_then(|(_, ertek)| nem_ures(ertek))
        })
}

/// A kezelő `.desktop` fájljának neve az adatmappák sorrendjében; az útvonalat tartalmazó
/// azonosítót nem követjük.
pub(super) fn desktop_fajl_neve(
    azonosito: &str,
    mappak: &[PathBuf],
    nyelvek: &[String],
) -> Option<String> {
    if azonosito.contains(['/', '\\']) {
        return None;
    }
    let fajl = if azonosito.ends_with(".desktop") {
        azonosito.to_owned()
    } else {
        format!("{azonosito}.desktop")
    };
    mappak.iter().find_map(|mappa| {
        let tartalom = std::fs::read_to_string(mappa.join("applications").join(&fajl)).ok()?;
        desktop_nev(&tartalom, nyelvek)
    })
}

#[cfg(test)]
#[path = "level_kliens_tesztek.rs"]
mod tesztek;
