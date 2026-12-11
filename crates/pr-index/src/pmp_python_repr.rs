//! A Python `repr` alakja a PicasaPy hibaszövegeivel és naplósoraival egyező kiíráshoz.

use std::ffi::OsStr;
use std::path::Path;

/// Az útvonal egy egysége a Python szövegében: karakter vagy helyettesítő (`surrogateescape`).
#[derive(Clone, Copy)]
enum Egyseg {
    Karakter(char),
    Helyettesito(u16),
}

#[cfg(unix)]
fn egysegek(ut: &OsStr) -> Vec<Egyseg> {
    use std::os::unix::ffi::OsStrExt;

    ut.as_bytes()
        .utf8_chunks()
        .flat_map(|darab| {
            let nyers = darab
                .invalid()
                .iter()
                .map(|bajt| Egyseg::Helyettesito(0xDC00 + u16::from(*bajt)));
            darab.valid().chars().map(Egyseg::Karakter).chain(nyers)
        })
        .collect()
}

#[cfg(windows)]
fn egysegek(ut: &OsStr) -> Vec<Egyseg> {
    use std::os::windows::ffi::OsStrExt;

    char::decode_utf16(ut.encode_wide())
        .map(|egyseg| match egyseg {
            Ok(karakter) => Egyseg::Karakter(karakter),
            Err(hiba) => Egyseg::Helyettesito(hiba.unpaired_surrogate()),
        })
        .collect()
}

/// A Python idézőjele: kettős, ha aposztróf van a szövegben és kettős idézőjel nincs.
fn idezojel(aposztrof_van: bool, kettos_van: bool) -> char {
    if aposztrof_van && !kettos_van {
        '"'
    } else {
        '\''
    }
}

/// A `str` és a `bytes` közös jelölései; `None`, ha a karakterre nincs ilyen.
fn kozos_jeloles(karakter: char, idezo: char) -> Option<String> {
    Some(match karakter {
        '\\' => r"\\".to_string(),
        '\t' => r"\t".to_string(),
        '\n' => r"\n".to_string(),
        '\r' => r"\r".to_string(),
        _ if karakter == idezo => format!("\\{idezo}"),
        _ => return None,
    })
}

/// A nem nyomtatható karakter számjeles jelölése a kódpont nagysága szerint.
fn szamjeles_jeloles(kod: u32) -> String {
    match kod {
        0..=0xFF => format!("\\x{kod:02x}"),
        0x100..=0xFFFF => format!("\\u{kod:04x}"),
        _ => format!("\\U{kod:08x}"),
    }
}

/// A Python `str.isprintable` megfelelője egy karakterre: a Cc, Cf, Co, Zl, Zp és Zs (a sima
/// szóköz kivételével), valamint a nemkarakterek nem nyomtathatók. A többi ki nem osztott
/// kódpontot nyomtathatónak vesszük, mert a std nem kérdezi le. A `char::escape_debug` itt nem
/// jó: a kombináló jeleket (például a macOS NFD-ékezeteit) is jelöli, a Python nem.
fn nyomtathato(karakter: char) -> bool {
    karakter == ' '
        || !(karakter.is_control()
            || karakter.is_whitespace()
            || formazo_jel(karakter)
            || maganhasznalatu_vagy_nemkarakter(karakter))
}

/// A Unicode 15.0 (Python 3.12) Cf, azaz formázó kategóriája.
fn formazo_jel(karakter: char) -> bool {
    matches!(
        karakter,
        '\u{ad}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0001}'
            | '\u{e0020}'..='\u{e007f}'
    )
}

/// A magánhasználatú tartományok (Co) és a nemkarakterek.
fn maganhasznalatu_vagy_nemkarakter(karakter: char) -> bool {
    matches!(
        karakter,
        '\u{e000}'..='\u{f8ff}'
            | '\u{f0000}'..='\u{ffffd}'
            | '\u{100000}'..='\u{10fffd}'
            | '\u{fdd0}'..='\u{fdef}'
    ) || u32::from(karakter) & 0xFFFE == 0xFFFE
}

/// Egy útvonal a Python `repr(str(ut))` alakjában.
pub(crate) fn ut_repr(ut: &Path) -> String {
    let egysegek = egysegek(ut.as_os_str());
    let van = |keresett: char| {
        egysegek
            .iter()
            .any(|egyseg| matches!(egyseg, Egyseg::Karakter(karakter) if *karakter == keresett))
    };
    let idezo = idezojel(van('\''), van('"'));
    let mut ki = String::from(idezo);
    for egyseg in &egysegek {
        match *egyseg {
            Egyseg::Helyettesito(kod) => ki.push_str(&szamjeles_jeloles(u32::from(kod))),
            Egyseg::Karakter(karakter) => match kozos_jeloles(karakter, idezo) {
                Some(jeloles) => ki.push_str(&jeloles),
                None if nyomtathato(karakter) => ki.push(karakter),
                None => ki.push_str(&szamjeles_jeloles(u32::from(karakter))),
            },
        }
    }
    ki.push(idezo);
    ki
}

/// Bájtsor a Python `repr(bytes)` alakjában.
pub(crate) fn bajt_repr(bajtok: &[u8]) -> String {
    let idezo = idezojel(bajtok.contains(&b'\''), bajtok.contains(&b'"'));
    let mut ki = format!("b{idezo}");
    for &bajt in bajtok {
        let karakter = char::from(bajt);
        match kozos_jeloles(karakter, idezo) {
            Some(jeloles) => ki.push_str(&jeloles),
            None if (0x20..0x7F).contains(&bajt) => ki.push(karakter),
            None => ki.push_str(&szamjeles_jeloles(u32::from(bajt))),
        }
    }
    ki.push(idezo);
    ki
}

#[cfg(test)]
#[path = "pmp_python_repr_450_tesztek.rs"]
mod pmp_python_repr_450_tesztek;
