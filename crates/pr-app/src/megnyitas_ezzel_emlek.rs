//! A megjegyzett választás (#332): a választóban elfogadott program MIME-típusonként, a program
//! adatmappájának `tarsitasok.ini` fájljában, `típus=azonosító` soronként. A PicasaPy nem jegyez
//! meg választást; ezt a #332 jegy kéri. Csak a háttérszálon hívható.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

fn tabla(fajl: &Path) -> BTreeMap<String, String> {
    // a hiányzó vagy sérült fájl üres: a megjegyzés elveszhet, a megnyitás nem akadhat el
    std::fs::read_to_string(fajl)
        .unwrap_or_default()
        .lines()
        .filter_map(|sor| sor.split_once('='))
        .map(|(tipus, azonosito)| (tipus.to_owned(), azonosito.to_owned()))
        .collect()
}

/// A típushoz megjegyzett program azonosítója.
pub fn olvas(fajl: &Path, tipus: &str) -> Option<String> {
    tabla(fajl).remove(tipus)
}

/// A típus programjának megjegyzése. Az írás átnevezéssel történik, hogy a fájl ne maradhasson
/// félig kész.
pub fn irj(fajl: &Path, tipus: &str, azonosito: &str) -> io::Result<()> {
    if tipus.contains(['=', '\n', '\r']) || azonosito.contains(['\n', '\r']) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let mut ujak = tabla(fajl);
    ujak.insert(tipus.to_owned(), azonosito.to_owned());
    let szoveg: String = ujak
        .iter()
        .map(|(tipus, azonosito)| format!("{tipus}={azonosito}\n"))
        .collect();
    if let Some(mappa) = fajl.parent() {
        std::fs::create_dir_all(mappa)?;
    }
    let ideiglenes = fajl.with_extension(format!("{}.uj", std::process::id()));
    std::fs::write(&ideiglenes, szoveg)?;
    std::fs::rename(&ideiglenes, fajl)
}

#[cfg(test)]
#[path = "megnyitas_ezzel_emlek_tesztek.rs"]
mod tesztek;
