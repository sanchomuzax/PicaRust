//! Keresés a lemezen: a rendszer fájlkezelőjének parancssora (a PicasaPy `fileops/reveal.py`
//! mintája). Tiszta rész: a rendszert paraméterben kapja, a folyamatindítást az [`Indito`] végzi.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

/// Amelyik rendszer fájlkezelőjét hívjuk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    /// A futó rendszer.
    pub fn futo() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// Amit a fájlkezelőben meg kell mutatni.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Celpont {
    Kep(PathBuf),
    Mappa(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Argumentumok {
    /// Egyetlen, karakterre pontos parancssor-darab (Windows).
    Nyers(OsString),
    Lista(Vec<OsString>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parancssor {
    pub program: &'static str,
    pub argumentumok: Argumentumok,
}

/// A folyamat végének kivárása: a kilépési kód.
pub type Varakozas = Box<dyn FnOnce() -> io::Result<i32> + Send>;

pub trait Indito: Send + Sync {
    fn indit(&self, parancs: &Parancssor) -> io::Result<Varakozas>;
}

/// Egy fájl mappája; puszta fájlnévnél az aktuális mappa.
fn szulo(ut: &Path) -> &Path {
    ut.parent()
        .filter(|szulo| !szulo.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// Az Intéző csak a fordított perjelet érti.
fn windowsos(ut: &Path) -> OsString {
    ut.to_str().map_or_else(
        || ut.as_os_str().to_os_string(),
        |szoveg| OsString::from(szoveg.replace('/', "\\")),
    )
}

fn idezve(elotag: &str, ut: &Path) -> Argumentumok {
    let mut sor = OsString::from(elotag);
    sor.push("\"");
    sor.push(windowsos(ut));
    sor.push("\"");
    Argumentumok::Nyers(sor)
}

fn lista(elemek: &[&OsStr]) -> Argumentumok {
    Argumentumok::Lista(elemek.iter().map(|elem| (*elem).to_os_string()).collect())
}

pub fn parancssor(platform: Platform, cel: &Celpont) -> Parancssor {
    let (program, argumentumok) = match (platform, cel) {
        (Platform::Windows, Celpont::Kep(ut)) => ("explorer", idezve("/select,", ut)),
        (Platform::Windows, Celpont::Mappa(ut)) => ("explorer", idezve("", ut)),
        (Platform::MacOs, Celpont::Kep(ut)) => ("open", lista(&[OsStr::new("-R"), ut.as_os_str()])),
        (Platform::MacOs, Celpont::Mappa(ut)) => ("open", lista(&[ut.as_os_str()])),
        // Linuxon nincs közös kijelölő parancs: a fájl mappája nyílik meg
        (Platform::Linux, Celpont::Kep(ut)) => ("xdg-open", lista(&[szulo(ut).as_os_str()])),
        (Platform::Linux, Celpont::Mappa(ut)) => ("xdg-open", lista(&[ut.as_os_str()])),
    };
    Parancssor {
        program,
        argumentumok,
    }
}

/// Mappánként az első kép, a kapott sorrendben (a PicasaPy `revealPhotos` szabálya).
pub fn mappankent_az_elso(kepek: &[PathBuf]) -> Vec<PathBuf> {
    let mut mappak = std::collections::HashSet::new();
    kepek
        .iter()
        .filter(|kep| mappak.insert(szulo(kep)))
        .cloned()
        .collect()
}

/// Az Intéző a sikeres megnyitás után is nem nulla kóddal lép ki, ezért Windowson nem számít.
pub fn kilepes_hibas(platform: Platform, kod: i32) -> bool {
    platform != Platform::Windows && kod != 0
}

/// Az az útvonal, amelyet a hibaüzenet megnevez.
fn cel_utja(platform: Platform, cel: &Celpont) -> &Path {
    match cel {
        Celpont::Kep(ut) if platform == Platform::Linux => szulo(ut),
        Celpont::Kep(ut) | Celpont::Mappa(ut) => ut,
    }
}

fn nem_indult(program: &str, ut: &Path) -> String {
    format!(
        "A fájlkezelő megnyitása sikertelen ({program} hiányzik?): {}",
        ut.display()
    )
}

fn hibas_kod(kod: i32, ut: &Path) -> String {
    format!(
        "A fájlkezelő megnyitása sikertelen (kilépési kód: {kod}): {}",
        ut.display()
    )
}

/// Sorban elindítja a célpontokhoz tartozó fájlkezelőt, és megvárja mindet. Egy célpont
/// hibája nem állítja meg a többit. Háttérszálról hívandó.
pub fn futtat(
    platform: Platform,
    celok: &[Celpont],
    indito: &dyn Indito,
    jelents: &(dyn Fn(String) + Sync),
) {
    std::thread::scope(|hatokor| {
        for cel in celok {
            let parancs = parancssor(platform, cel);
            let program = parancs.program;
            let ut = cel_utja(platform, cel);
            let Ok(varakozas) = indito.indit(&parancs) else {
                jelents(nem_indult(program, ut));
                continue;
            };
            let kivaras = move || match varakozas() {
                Ok(kod) if kilepes_hibas(platform, kod) => jelents(hibas_kod(kod, ut)),
                Ok(_) => {}
                Err(_) => jelents(nem_indult(program, ut)),
            };
            if std::thread::Builder::new()
                .spawn_scoped(hatokor, kivaras)
                .is_err()
            {
                jelents(nem_indult(program, ut));
            }
        }
    });
}

#[cfg(test)]
#[path = "lemezen_megkeres_tesztek.rs"]
mod tesztek;
