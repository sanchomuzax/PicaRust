//! A rendszer fájlválasztója külső folyamatként (#562): Windowson a WinForms ablaka PowerShellből,
//! Linuxon zenity, ha az nincs, kdialog. A hívás a választó bezárásáig vár, ezért háttérszálra való.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::Arc;

use crate::mappa_tulajdonsag::zene_kiterjesztesek;

/// Amit a választó kínál: a címsor, a szűrő neve és a kiterjesztései.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FajlSzuro {
    pub(crate) cim: &'static str,
    pub(crate) nev: &'static str,
    pub(crate) kiterjesztesek: [&'static str; 2],
}

/// A választó: a választott fájl, vagy `None` a Mégse után. A próbák cserélik.
pub(crate) type FajlValaszto =
    Arc<dyn Fn(&FajlSzuro) -> Result<Option<PathBuf>, String> + Send + Sync>;

/// A PicasaPy `musicFileDialog` címe és szűrője (`picasapy_hu.ts`).
pub(crate) fn zene_szuro() -> FajlSzuro {
    FajlSzuro {
        cim: "Hangfájlok",
        nev: if cfg!(windows) {
            "Zenei fájlok (*.mp3, *.wma)"
        } else {
            "Zenei fájlok (*.mp3, *.m4a)"
        },
        kiterjesztesek: zene_kiterjesztesek(),
    }
}

/// Az éles választó.
pub(crate) fn rendszer_valaszto() -> FajlValaszto {
    Arc::new(valassz)
}

fn valassz(szuro: &FajlSzuro) -> Result<Option<PathBuf>, String> {
    let kimenet = futtat(szuro)?;
    kimenetbol(kimenet.status.code(), &kimenet.stdout, &kimenet.stderr)
}

#[cfg(windows)]
fn futtat(szuro: &FajlSzuro) -> Result<Output, String> {
    let mut parancs = Command::new("powershell.exe");
    parancs.args(["-NoProfile", "-STA", "-Command", &windows_parancs(szuro)]);
    // CREATE_NO_WINDOW: az ablakos program mellett ne villanjon fel konzolablak
    std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
    parancs.output().map_err(|hiba| hiba.to_string())
}

#[cfg(target_os = "macos")]
fn futtat(szuro: &FajlSzuro) -> Result<Output, String> {
    let [elso, masodik] = szuro.kiterjesztesek;
    let parancs = format!(
        "POSIX path of (choose file with prompt \"{}\" of type {{\"{elso}\", \"{masodik}\"}})",
        szuro.cim
    );
    Command::new("osascript")
        .args(["-e", &parancs])
        .output()
        .map_err(|hiba| hiba.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn futtat(szuro: &FajlSzuro) -> Result<Output, String> {
    match Command::new("zenity").args(zenity_ervek(szuro)).output() {
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => Command::new("kdialog")
            .args(kdialog_ervek(szuro))
            .output()
            .map_err(|hiba| format!("a zenity és a kdialog sem érhető el: {hiba}")),
        eredmeny => eredmeny.map_err(|hiba| hiba.to_string()),
    }
}

/// A PowerShell-parancs. A kimenet UTF-8 (BOM nélkül), különben az ékezetes útvonal sérül; hiba
/// esetén 2-es kilépési kód, hogy ne látsszon Mégsének.
#[cfg(any(windows, test))]
fn windows_parancs(szuro: &FajlSzuro) -> String {
    let idezve = |szoveg: &str| szoveg.replace('\'', "''");
    let [elso, masodik] = szuro.kiterjesztesek;
    format!(
        "$ErrorActionPreference='Stop'; try {{ \
         [Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false; \
         Add-Type -AssemblyName System.Windows.Forms; \
         $d=New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Title='{}'; $d.Filter='{}|*.{elso};*.{masodik}'; \
         if($d.ShowDialog() -eq 'OK'){{ [Console]::Out.Write($d.FileName) }} \
         }} catch {{ [Console]::Error.WriteLine($_); exit 2 }}",
        idezve(szuro.cim),
        idezve(szuro.nev),
    )
}

/// A zenity érvei; a GTK szűrője kis- és nagybetűre érzékeny, ezért a minta mindkettőt elfogadja.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn zenity_ervek(szuro: &FajlSzuro) -> Vec<String> {
    let minta = |kiterjesztes: &str| -> String {
        let betuk: String = kiterjesztes
            .chars()
            .map(|betu| {
                if betu.is_ascii_alphabetic() {
                    format!("[{betu}{}]", betu.to_ascii_uppercase())
                } else {
                    betu.to_string()
                }
            })
            .collect();
        format!("*.{betuk}")
    };
    let mintak = szuro.kiterjesztesek.map(minta).join(" ");
    let szurosor = format!("{} | {mintak}", szuro.nev);
    [
        "--file-selection",
        "--title",
        szuro.cim,
        "--file-filter",
        &szurosor,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// A kdialog érvei (a KDE szűrője nem érzékeny a betűméretre).
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn kdialog_ervek(szuro: &FajlSzuro) -> Vec<String> {
    let [elso, masodik] = szuro.kiterjesztesek;
    let szurosor = format!("*.{elso} *.{masodik}|{}", szuro.nev);
    ["--getopenfilename", ".", &szurosor, "--title", szuro.cim]
        .map(str::to_owned)
        .to_vec()
}

/// A választó folyamat eredménye: 0-s kilépésnél a kiírt útvonal (üresen Mégse), az 1-es is Mégse,
/// minden más hiba, a hibakimenet utolsó sorával.
fn kimenetbol(kod: Option<i32>, ki: &[u8], hibaki: &[u8]) -> Result<Option<PathBuf>, String> {
    match kod {
        Some(0) => {
            let ut = String::from_utf8_lossy(ki);
            let ut = ut
                .trim_start_matches('\u{feff}')
                .trim_end_matches(['\r', '\n']);
            Ok((!ut.is_empty()).then(|| PathBuf::from(ut)))
        }
        Some(1) => Ok(None),
        egyeb => Err(String::from_utf8_lossy(hibaki)
            .trim()
            .lines()
            .last()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                egyeb.map_or_else(
                    || "a választó megszakadt".to_owned(),
                    |kod| format!("kilépési kód: {kod}"),
                )
            })),
    }
}

#[cfg(test)]
#[path = "fajlvalaszto_tesztek.rs"]
mod tesztek;
