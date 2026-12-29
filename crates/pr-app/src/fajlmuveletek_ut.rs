//! Lexikális útvonalkulcs- és fájlnévkulcs-normalizálás (#302).
//!
//! A `PicasaPy` `paths.normalize_path` függvénye helyi útvonalra `Path.resolve()`-ot
//! hív (feloldja a szimbolikus linkeket és az aktuális munkakönyvtárhoz képesti
//! relatív utakat). Ez a modell lemezhozzáférés nélkül, tisztán lexikálisan
//! dolgozik (`normcase(normpath)` / `flat_key` / hálózati UNC-kulcs), ezért
//! szimbolikus linket és relatív utat nem tud feloldani a lemezen: a feloldott
//! út átadása a hívó felelőssége.
//!
//! A `UtSzabaly::Windows` fájlnév- és kis-/nagybetű-szabályai a PicasaPy
//! kódja (`copy.py`, `move.py`, `batch.py`, `originals_names.py` és a Python
//! `os.path.exists()` / `ntpath.normcase`) alapján készültek, mert Linuxon a
//! Windows-fájlrendszer nem mérhető közvetlenül.

use std::path::{Path, PathBuf};

use super::purepath::{tiszta_ut, utnev};
use super::urlalak::url_helyi_utja;

/// Melyik rendszer útvonal- és fájlnévszabályai érvényesek.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum UtSzabaly {
    /// Linux és macOS: kis- és nagybetűre érzékeny, elválasztó csak `/`.
    #[default]
    Posix,
    /// Windows: kis- és nagybetűre érzéketlen, `/` és `\` azonos elválasztó.
    Windows,
}

impl UtSzabaly {
    /// A futó rendszer útvonalszabálya.
    #[must_use]
    pub const fn futo() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Posix
        }
    }
}

/// Fájlnév-összehasonlító kulcs: Linuxon pontos, Windowson kisbetűs.
#[must_use]
pub(crate) fn fajlnev_kulcs(nev: &str, szabaly: UtSzabaly) -> String {
    match szabaly {
        UtSzabaly::Posix => nev.to_owned(),
        UtSzabaly::Windows => nev.to_lowercase(),
    }
}

/// A `PicasaPy` `formatting.to_local_path`: a `file:` URL feloldása a
/// `QUrl.toLocalFile` szabálya szerint, majd a `str(Path(...))` alak.
#[must_use]
pub(crate) fn helyi_ut_szoveg(ut: &Path, szabaly: UtSzabaly) -> String {
    let nyers = ut.to_string_lossy();
    let tiszta = nyers.trim();
    let helyi = match tiszta.strip_prefix("file:") {
        Some(maradek) => meghajto_elotti_per_nelkul(url_helyi_utja(maradek), szabaly),
        None => tiszta.to_owned(),
    };
    if helyi.is_empty() {
        helyi
    } else {
        tiszta_ut(&helyi, szabaly)
    }
}

/// Windowson a `file:///C:/...` alakból maradó `/C:/...` vezető pere elmarad.
fn meghajto_elotti_per_nelkul(ut: String, szabaly: UtSzabaly) -> String {
    let bajtok = ut.as_bytes();
    let meghajtos = szabaly == UtSzabaly::Windows
        && bajtok.first() == Some(&b'/')
        && bajtok.get(1).is_some_and(u8::is_ascii_alphabetic)
        && bajtok.get(2) == Some(&b':');
    if meghajtos {
        ut[1..].to_owned()
    } else {
        ut
    }
}

/// Helyi célmappa átalakítása `PathBuf`-ba (`file:` URL esetén annak feloldásával).
#[must_use]
pub(crate) fn helyi_celmappa(ut: &Path, szabaly: UtSzabaly) -> PathBuf {
    let szoveg = helyi_ut_szoveg(ut, szabaly);
    if szoveg.is_empty() {
        PathBuf::new()
    } else {
        PathBuf::from(szoveg)
    }
}

/// Tisztán lexikális útvonalkulcs (`normcase(normpath)`), lemezhozzáférés nélkül.
///
/// A `PicasaPy` `paths.normalize_path` függvényétől eltérően nem hív
/// `Path.resolve()`-ot: szimbolikus linket és relatív utat nem old fel.
#[must_use]
pub fn utkulcs(ut: &Path, szabaly: UtSzabaly) -> String {
    let tiszta = helyi_ut_szoveg(ut, szabaly);
    if tiszta.is_empty() {
        return String::new();
    }
    match szabaly {
        UtSzabaly::Posix => posix_normpath(&tiszta),
        UtSzabaly::Windows => windows_normkey(&tiszta),
    }
}

fn normalizal_szegmensek<'a>(
    reszek: impl Iterator<Item = &'a str>,
    van_gyoker: bool,
) -> Vec<&'a str> {
    let mut verem: Vec<&'a str> = Vec::new();
    for elem in reszek {
        if elem.is_empty() || elem == "." {
            continue;
        }
        if elem == ".." {
            if !verem.is_empty() && verem.last().copied() != Some("..") {
                verem.pop();
            } else if !van_gyoker {
                verem.push("..");
            }
        } else {
            verem.push(elem);
        }
    }
    verem
}

fn posix_normpath(ut: &str) -> String {
    let kezdo = if ut.starts_with("//") && !ut.starts_with("///") {
        "//"
    } else if ut.starts_with('/') {
        "/"
    } else {
        ""
    };
    let verem = normalizal_szegmensek(ut.split('/'), !kezdo.is_empty());
    if kezdo.is_empty() && verem.is_empty() {
        ".".to_owned()
    } else {
        format!("{kezdo}{}", verem.join("/"))
    }
}

fn windows_normkey(ut: &str) -> String {
    let kis = ut.replace('/', "\\").to_lowercase();
    if let Some(maradek) = kis.strip_prefix("\\\\") {
        let nem_ures: Vec<&str> = maradek.split('\\').filter(|s| !s.is_empty()).collect();
        if nem_ures.len() >= 2 {
            let szerver = nem_ures[0];
            let megosztas = nem_ures[1];
            let verem = normalizal_szegmensek(nem_ures[2..].iter().copied(), true);
            return if verem.is_empty() {
                format!("\\\\{szerver}\\{megosztas}")
            } else {
                format!("\\\\{szerver}\\{megosztas}\\{}", verem.join("\\"))
            };
        }
        let verem = normalizal_szegmensek(nem_ures.into_iter(), true);
        return format!("\\\\{}", verem.join("\\"));
    }

    let bajtok = kis.as_bytes();
    if bajtok.len() >= 2 && bajtok[0].is_ascii_alphabetic() && bajtok[1] == b':' {
        let meghajto = &kis[..2];
        let tobbi = &kis[2..];
        let abszolut = tobbi.starts_with('\\');
        let verem = normalizal_szegmensek(tobbi.split('\\'), abszolut);
        return if abszolut {
            format!("{meghajto}\\{}", verem.join("\\"))
        } else if verem.is_empty() {
            format!("{meghajto}.")
        } else {
            format!("{meghajto}{}", verem.join("\\"))
        };
    }

    if let Some(tobbi) = kis.strip_prefix('\\') {
        let verem = normalizal_szegmensek(tobbi.split('\\'), true);
        return format!("\\{}", verem.join("\\"));
    }

    let verem = normalizal_szegmensek(kis.split('\\'), false);
    if verem.is_empty() {
        ".".to_owned()
    } else {
        verem.join("\\")
    }
}

pub(crate) fn ut_szulo_szoveg(ut: &Path, szabaly: UtSzabaly) -> Option<String> {
    match szabaly {
        UtSzabaly::Posix => ut.parent().map(|sz| sz.to_string_lossy().into_owned()),
        UtSzabaly::Windows => {
            let nyers = ut.to_string_lossy();
            let tiszta = nyers.trim_end_matches(['/', '\\']);
            if let Some(hely) = tiszta.rfind(['/', '\\']) {
                if hely == 0 {
                    Some(tiszta[..1].to_owned())
                } else if tiszta[..hely].ends_with(':') {
                    Some(format!("{}\\", &tiszta[..hely]))
                } else {
                    Some(tiszta[..hely].to_owned())
                }
            } else if tiszta.as_bytes().get(1) == Some(&b':') {
                Some(tiszta[..2].to_owned())
            } else {
                None
            }
        }
    }
}

/// A fájlnév a PicasaPy `Path(ut).name` szabálya szerint, a megadott útszabállyal.
pub(crate) fn fajlnev_szoveg(ut: &Path, szabaly: UtSzabaly) -> String {
    utnev(&ut.to_string_lossy(), szabaly)
}

/// A fájl szülőmappájának lexikálisan normalizált útvonalkulcsa (`.` és `..` nélkül).
#[must_use]
pub(crate) fn ut_szulo_kulcs(ut: &Path, szabaly: UtSzabaly) -> Option<String> {
    let kulcs = utkulcs(ut, szabaly);
    if kulcs.is_empty() {
        return None;
    }
    ut_szulo_szoveg(Path::new(&kulcs), szabaly).filter(|sz| !sz.is_empty())
}
