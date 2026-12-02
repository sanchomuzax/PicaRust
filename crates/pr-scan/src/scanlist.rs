//! A beolvasott, kizárt és felvett mappák scanlist-modellje.

use crate::config_files::{read_path_list, write_path_list, InvalidUtf8Error};

/// A scanlista három sorrendtartó csoportja.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanList {
    pub scanned: Vec<String>,
    pub excluded: Vec<String>,
    pub included: Vec<String>,
}

/// Scanlista beolvasása. A `-` kizárást, a `+` felvételt jelöl.
/// Hibás UTF-8 esetén a hibás bájt helyét adja vissza, ahogy a PicasaPy is
/// dekódolási hibát dob.
pub fn read_scan_list(bytes: &[u8]) -> Result<ScanList, InvalidUtf8Error> {
    let mut result = ScanList::default();
    for line in read_path_list(bytes)? {
        if let Some(path) = line.strip_prefix('-') {
            result.excluded.push(path.to_owned());
        } else if let Some(path) = line.strip_prefix('+') {
            result.included.push(path.to_owned());
        } else {
            result.scanned.push(line);
        }
    }
    Ok(result)
}

/// A scanlista három csoportjának előállítása UTF-8 bájtokként.
#[must_use]
pub fn write_scan_list(scanned: &[String], excluded: &[String], included: &[String]) -> Vec<u8> {
    let mut lines = Vec::with_capacity(scanned.len() + excluded.len() + included.len());
    lines.extend(scanned.iter().cloned());
    lines.extend(excluded.iter().map(|path| format!("-{path}")));
    lines.extend(included.iter().map(|path| format!("+{path}")));
    write_path_list(&lines)
}
