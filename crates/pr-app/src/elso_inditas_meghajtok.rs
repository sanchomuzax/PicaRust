//! A Windows logikai meghajtóinak listája a széles kereséshez (#410).
//!
//! A mérce a PicasaPy `_windows_meghajtok` (`folder_tree_controller.py`): a `GetLogicalDrives`
//! minden betűjele számít, az üres cserélhető és az épp nem elérhető meghajtó is; hogy egy
//! meghajtó beolvasható-e, a figyelt mappa felvétele dönti el. A közvetlen hívás `unsafe` vagy
//! új külső csomag volna, ezért a rendszer PowerShellje futtatja: a .NET
//! `[IO.Directory]::GetLogicalDrives()` ugyanezt a Win32-hívást adja. Hiba esetén a lista üres,
//! ahogy a PicasaPyban is.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use crate::naplo;

const PARANCS: &str = "[IO.Directory]::GetLogicalDrives()";

/// A meghajtólistát adó, beadható függvény. Csak akkor fut le, amikor a széles keresés mappái
/// kellenek, így a már beállított program indulását nem lassítja.
#[derive(Clone)]
pub(crate) struct Meghajtolista(Arc<dyn Fn() -> Vec<String> + Send + Sync>);

impl Meghajtolista {
    pub(crate) fn uj(lista: impl Fn() -> Vec<String> + Send + Sync + 'static) -> Self {
        Self(Arc::new(lista))
    }

    pub(crate) fn lekerdez(&self) -> Vec<String> {
        (self.0)()
    }
}

impl Default for Meghajtolista {
    fn default() -> Self {
        Self::uj(Vec::new)
    }
}

impl std::fmt::Debug for Meghajtolista {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Meghajtolista")
    }
}

/// A futó Windows logikai meghajtói betűrendben, `C:\` alakban. Háttérszálon hívandó.
pub(crate) fn logikai_meghajtok() -> Vec<String> {
    match powershell_kimenet(PARANCS) {
        Ok(kimenet) => meghajtok_a_kimenetbol(&kimenet),
        Err(hiba) => {
            naplo(&format!(
                "elso inditas: a meghajtok nem kerhetok le: {hiba}"
            ));
            Vec::new()
        }
    }
}

/// A rendszer PowerShelljével futtatott parancs szabványos kimenete; a sikertelen futás hiba.
/// Háttérszálon hívandó: folyamatot indít.
pub(crate) fn powershell_kimenet(parancs_szoveg: &str) -> Result<Vec<u8>, String> {
    sikeres_kimenet(powershell_parancs(parancs_szoveg).output())
}

/// Mint a `powershell_kimenet`, de az adatot a szabványos bemeneten adja át: a parancssor hossza
/// így nem függ az adat mennyiségétől.
pub(crate) fn powershell_kimenet_bemenettel(
    parancs_szoveg: &str,
    bemenet: String,
) -> Result<Vec<u8>, String> {
    let mut folyamat = powershell_parancs(parancs_szoveg)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|hiba| hiba.to_string())?;
    let cso = folyamat.stdin.take();
    // külön szálon ír: a megtelt kimenő cső különben mindkét oldalt megállítaná
    let iro =
        std::thread::spawn(move || cso.map_or(Ok(()), |mut cso| cso.write_all(bemenet.as_bytes())));
    let kimenet = sikeres_kimenet(folyamat.wait_with_output())?;
    iro.join()
        .map_err(|_| "a bemenet írása megszakadt".to_owned())?
        .map_err(|hiba| hiba.to_string())?;
    Ok(kimenet)
}

fn powershell_parancs(parancs_szoveg: &str) -> Command {
    let mut parancs = Command::new(powershell());
    parancs.args(["-NoProfile", "-NonInteractive", "-Command", parancs_szoveg]);
    // CREATE_NO_WINDOW: az ablakos program mellett ne villanjon fel konzolablak
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
    parancs
}

fn sikeres_kimenet(eredmeny: std::io::Result<Output>) -> Result<Vec<u8>, String> {
    match eredmeny {
        Ok(ki) if ki.status.success() => Ok(ki.stdout),
        Ok(ki) => Err(ki.status.to_string()),
        Err(hiba) => Err(hiba.to_string()),
    }
}

/// A PowerShell teljes útvonala: a program mellé tett azonos nevű fájl nem futhat le helyette.
fn powershell() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe")
}

/// A kimenet soraiból a meghajtógyökerek; minden más sor (például figyelmeztetés) kimarad.
fn meghajtok_a_kimenetbol(kimenet: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(kimenet)
        .lines()
        .filter_map(|sor| match sor.trim().as_bytes() {
            [betu, b':', b'\\'] if betu.is_ascii_alphabetic() => {
                Some(format!("{}:\\", char::from(betu.to_ascii_uppercase())))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tesztek {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use pr_scan::elso_inditas::ElsoInditasValasztas;

    use super::*;
    use crate::elso_inditas::Kornyezet;

    /// A három betűjel: üres cserélhető (A), rendszer (C) és leválasztott hálózati (Z) meghajtó.
    const HAROM: [&str; 3] = [r"A:\", r"C:\", r"Z:\"];

    fn gep(windows: bool, hivasok: &Arc<AtomicUsize>) -> Kornyezet {
        let hivasok = Arc::clone(hivasok);
        Kornyezet {
            windows,
            home: r"C:\Users\felhasznalo".to_owned(),
            meghajtok: Meghajtolista::uj(move || {
                hivasok.fetch_add(1, Ordering::SeqCst);
                HAROM.map(str::to_owned).to_vec()
            }),
            ..Kornyezet::default()
        }
    }

    #[test]
    fn a_windowsos_szeles_kereses_a_beadott_lista_minden_meghajtojat_adja() {
        let hivasok = Arc::new(AtomicUsize::new(0));

        let kapott = gep(true, &hivasok).mappak(ElsoInditasValasztas::Szeles);

        assert_eq!(kapott, HAROM, "egyik sem esik ki létezéspróbán");
    }

    #[test]
    fn a_meghajtolista_csak_a_windowsos_szeles_kereseshez_fut() {
        let hivasok = Arc::new(AtomicUsize::new(0));

        let _ = gep(true, &hivasok).mappak(ElsoInditasValasztas::Szuku);
        let _ = gep(false, &hivasok).mappak(ElsoInditasValasztas::Szeles);
        assert_eq!(hivasok.load(Ordering::SeqCst), 0);

        let _ = gep(true, &hivasok).mappak(ElsoInditasValasztas::Szeles);
        assert_eq!(hivasok.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_kimenetbol_csak_a_meghajtogyokerek_maradnak_sorrendben() {
        let kimenet = b"A:\\\r\nC:\\\r\n\r\nWARNING: C:\\ valami\r\nd:\\\r\n";

        assert_eq!(
            meghajtok_a_kimenetbol(kimenet),
            [r"A:\", r"C:\", r"D:\"].map(str::to_owned)
        );
        assert!(meghajtok_a_kimenetbol(b"").is_empty());
    }

    /// A valódi lekérdezés; csak a Windows CI futtatja.
    #[cfg(windows)]
    #[test]
    fn windowson_a_rendszermeghajto_szerepel_a_listaban() {
        let rendszer = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
        let gyoker = format!("{}\\", rendszer.to_ascii_uppercase());

        let kapott = logikai_meghajtok();

        assert!(kapott.contains(&gyoker), "{gyoker} nincs benne: {kapott:?}");
    }
}
