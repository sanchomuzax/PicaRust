//! Az XMP-csomag bájtjainak szöveggé alakítása az `expat` (a Python `ElementTree` motorja) szerint.
//!
//! Támogatott: UTF-8 (BOM-mal vagy anélkül), UTF-16 (BOM-mal vagy az első bájtokból felismerve),
//! ISO-8859-1, US-ASCII, valamint a `kodlap.rs` egybájtos kódlapjai, a Python álneveivel. Más
//! kódolású csomag nem olvasható: ott a függvény `None`-t ad. A sorvégek normalizáltak.

use super::kodlap::{self, python_nev};
use super::kodlap_tablak as tablak;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kodolas {
    Utf8,
    Latin1,
    Ascii,
    Egybajtos(&'static kodlap::Magas),
    Utf16Le,
    Utf16Be,
}

/// A bájtok szöveggé alakítása; hibás vagy nem támogatott kódolásnál `None`.
pub(super) fn dekodol(bajtok: &[u8]) -> Option<String> {
    let (kodolas, tartalom) = felismer(bajtok);
    let (kodolas, szoveg) = match kodolas {
        Kodolas::Utf16Le | Kodolas::Utf16Be => (kodolas, utf16_szoveg(tartalom, kodolas)?),
        _ => {
            let deklaralt = nyolcbites_kodolas(deklaralt_nev(tartalom))?;
            (deklaralt, nyolcbites_szoveg(tartalom, deklaralt)?)
        }
    };
    if matches!(kodolas, Kodolas::Utf16Le | Kodolas::Utf16Be)
        && !utf16_deklaracio_egyezik(deklaralt_nev(szoveg.as_bytes()), kodolas)
    {
        return None;
    }
    Some(sorvegek(&szoveg))
}

/// A BOM és az első bájtok alapján: (kódolás, a BOM utáni tartalom).
fn felismer(bajtok: &[u8]) -> (Kodolas, &[u8]) {
    if let Some(tartalom) = bajtok.strip_prefix(b"\xef\xbb\xbf") {
        return (Kodolas::Utf8, tartalom);
    }
    if let Some(tartalom) = bajtok.strip_prefix(b"\xfe\xff") {
        return (Kodolas::Utf16Be, tartalom);
    }
    if let Some(tartalom) = bajtok.strip_prefix(b"\xff\xfe") {
        return (Kodolas::Utf16Le, tartalom);
    }
    match (bajtok.first(), bajtok.get(1)) {
        (Some(0), Some(_)) => (Kodolas::Utf16Be, bajtok),
        (Some(_), Some(0)) => (Kodolas::Utf16Le, bajtok),
        _ => (Kodolas::Utf8, bajtok),
    }
}

/// Az XML-deklaráció `encoding` értéke, ha a deklaráció a szöveg legelején áll.
///
/// Csak a kódolás kiválasztásához kell; a deklaráció helyességét az XML-olvasó ellenőrzi.
fn deklaralt_nev(tartalom: &[u8]) -> Option<String> {
    let fej = tartalom.strip_prefix(b"<?xml")?;
    if !matches!(fej.first(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
        return None;
    }
    let vege = fej.windows(2).position(|ablak| ablak == b"?>")?;
    let deklaracio = fej.get(..vege)?;
    let kulcs = deklaracio
        .windows(8)
        .position(|ablak| ablak == b"encoding")?;
    let mut hely = kulcs + 8;
    let szokoz = |hely: &mut usize| {
        while matches!(deklaracio.get(*hely), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            *hely += 1;
        }
    };
    szokoz(&mut hely);
    if deklaracio.get(hely) != Some(&b'=') {
        return None;
    }
    hely += 1;
    szokoz(&mut hely);
    let idezojel = *deklaracio.get(hely)?;
    if idezojel != b'"' && idezojel != b'\'' {
        return None;
    }
    let kezdet = hely + 1;
    let hossz = deklaracio
        .get(kezdet..)?
        .iter()
        .position(|bajt| *bajt == idezojel)?;
    let nev = deklaracio.get(kezdet..kezdet + hossz)?;
    String::from_utf8(nev.to_vec()).ok()
}

/// A Python által normalizált kódolásnév (kisbetű, a nem alfanumerikus jelek egy `_`).
fn normalizalt(nev: &str) -> String {
    let mut ki = String::with_capacity(nev.len());
    let mut elvalaszto = false;
    for jel in nev.chars() {
        if jel.is_ascii_alphanumeric() || jel == '.' {
            if elvalaszto && !ki.is_empty() {
                ki.push('_');
            }
            elvalaszto = false;
            ki.push(jel.to_ascii_lowercase());
        } else {
            elvalaszto = true;
        }
    }
    ki
}

/// Nyolcbites úton a deklarált kódolás; `None`, ha nem támogatott vagy 16 bites.
fn nyolcbites_kodolas(nev: Option<String>) -> Option<Kodolas> {
    let Some(nev) = nev else {
        return Some(Kodolas::Utf8);
    };
    let kisbetus = nev.to_ascii_lowercase();
    match kisbetus.as_str() {
        "utf-8" => return Some(Kodolas::Utf8),
        "iso-8859-1" => return Some(Kodolas::Latin1),
        "us-ascii" => return Some(Kodolas::Ascii),
        "utf-16" | "utf-16le" | "utf-16be" => return None,
        _ => {}
    }
    let normalt = normalizalt(&nev);
    if python_nev(&normalt, "latin_1", tablak::LATIN1_ALNEVEK) {
        Some(Kodolas::Latin1)
    } else if python_nev(&normalt, "ascii", tablak::ASCII_ALNEVEK)
        // Az `expat` a Python UTF-8 álneveit nem ismeri, a Python bájtonkénti táblájában pedig a
        // 0x80 feletti bájtok érvénytelenek: a csomagnak ASCII-nak kell lennie.
        || python_nev(&normalt, "utf_8", tablak::UTF8_ALNEVEK)
    {
        Some(Kodolas::Ascii)
    } else {
        kodlap::tabla(&normalt).map(Kodolas::Egybajtos)
    }
}

fn utf16_deklaracio_egyezik(nev: Option<String>, kodolas: Kodolas) -> bool {
    let Some(nev) = nev else {
        return true;
    };
    match nev.to_ascii_lowercase().as_str() {
        "utf-16" => true,
        "utf-16le" => kodolas == Kodolas::Utf16Le,
        "utf-16be" => kodolas == Kodolas::Utf16Be,
        _ => false,
    }
}

fn nyolcbites_szoveg(tartalom: &[u8], kodolas: Kodolas) -> Option<String> {
    match kodolas {
        Kodolas::Utf8 => std::str::from_utf8(tartalom).ok().map(str::to_owned),
        Kodolas::Latin1 => Some(tartalom.iter().map(|bajt| char::from(*bajt)).collect()),
        Kodolas::Ascii => tartalom
            .is_ascii()
            .then(|| tartalom.iter().map(|bajt| char::from(*bajt)).collect()),
        Kodolas::Egybajtos(magas) => kodlap::dekodol(tartalom, magas),
        Kodolas::Utf16Le | Kodolas::Utf16Be => None,
    }
}

fn utf16_szoveg(tartalom: &[u8], kodolas: Kodolas) -> Option<String> {
    let (parok, maradek) = tartalom.as_chunks::<2>();
    if !maradek.is_empty() {
        return None;
    }
    let egysegek = parok.iter().map(|par| match kodolas {
        Kodolas::Utf16Le => u16::from_le_bytes(*par),
        _ => u16::from_be_bytes(*par),
    });
    char::decode_utf16(egysegek)
        .collect::<Result<String, _>>()
        .ok()
}

/// A sorvégek normalizálása: `\r\n` és a magányos `\r` is `\n`.
fn sorvegek(szoveg: &str) -> String {
    if !szoveg.contains('\r') {
        return szoveg.to_owned();
    }
    let mut ki = String::with_capacity(szoveg.len());
    let mut jelek = szoveg.chars().peekable();
    while let Some(jel) = jelek.next() {
        if jel == '\r' {
            if jelek.peek() == Some(&'\n') {
                jelek.next();
            }
            ki.push('\n');
        } else {
            ki.push(jel);
        }
    }
    ki
}
