//! Picasa-konfigurációk útvonallistái és kisbetűtől független fájlkeresése.

use std::error::Error;
use std::fmt::{Display, Formatter};

/// A lista bájtjai nem érvényes UTF-8 szöveget tartalmaznak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidUtf8Error {
    /// A hibás bájt nulla alapú indexe a BOM nélküli szövegben.
    pub byte_index: usize,
    /// A hibás bájtsorozat hossza, vagy `None`, ha a bemenet véget ért.
    pub error_len: Option<usize>,
}

impl Display for InvalidUtf8Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "érvénytelen UTF-8 a(z) {}. bájtnál",
            self.byte_index
        )
    }
}

impl Error for InvalidUtf8Error {}

/// A Picasa útvonallista bájtjainak soronkénti beolvasása.
///
/// A hiányzó fájlt a hívó üres bájtszeletként adja át. Az olvasás a PicasaPy
/// `utf-8-sig`, `splitlines()` és soronkénti `strip()` viselkedését követi.
/// A PicasaPy `utf-8-sig` dekódolója a hiányos, fájleleji BOM-prefixet is
/// eldobja. Hibás UTF-8 esetén a hibás bájt indexe a BOM nélküli szöveghez
/// igazodik.
pub fn read_path_list(bytes: &[u8]) -> Result<Vec<String>, InvalidUtf8Error> {
    const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
    if bytes.len() < BOM.len() && BOM.starts_with(bytes) {
        return Ok(Vec::new());
    }
    let bom_hossz = if bytes.starts_with(BOM) { 3 } else { 0 };
    let content = &bytes[bom_hossz..];
    let text = std::str::from_utf8(content).map_err(|error| InvalidUtf8Error {
        byte_index: error.valid_up_to(),
        error_len: error.error_len(),
    })?;
    Ok(python_splitlines(text)
        .into_iter()
        .map(|line| line.trim_matches(python_whitespace))
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Útvonallisták kiírása UTF-8 bájtokként, soronként LF-fel.
/// A PicasaPy Windowson CRLF-et ír; ez a modell minden platformon LF-et ad.
#[must_use]
pub fn write_path_list(paths: &[String]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for path in paths {
        bytes.extend_from_slice(path.as_bytes());
        bytes.push(b'\n');
    }
    bytes
}

/// A megadott mappában levő fájlnevek közül az első illeszkedő név.
///
/// A bemenet kizárólag fájlneveket tartalmazzon, fájlrendszeri olvasást a
/// hívó végez. Több kis- és nagybetűtől független találat esetén a PicasaPy
/// rendezett bejárásához igazodva a név szerint első találatot adja vissza.
/// A bemenet egy mappa fájlneveit adja, üres lista esetén nincs találat.
#[must_use]
pub fn find_config_file<'a>(filenames: &'a [String], filename: &str) -> Option<&'a str> {
    let target = filename.to_lowercase();
    filenames
        .iter()
        .filter(|name| name.to_lowercase() == target)
        .min()
        .map(String::as_str)
}

fn python_splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((index, character)) = chars.next() {
        if character == '\r' {
            lines.push(&text[start..index]);
            start = index + 1;
            if let Some(&(next_index, '\n')) = chars.peek() {
                chars.next();
                start = next_index + 1;
            }
        } else if python_line_separator(character) {
            lines.push(&text[start..index]);
            start = index + character.len_utf8();
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

fn python_line_separator(character: char) -> bool {
    matches!(
        character,
        '\n' | '\u{000B}'
            | '\u{000C}'
            | '\u{001C}'
            | '\u{001D}'
            | '\u{001E}'
            | '\u{0085}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

fn python_whitespace(character: char) -> bool {
    character.is_whitespace() || matches!(character, '\u{001C}'..='\u{001F}')
}
