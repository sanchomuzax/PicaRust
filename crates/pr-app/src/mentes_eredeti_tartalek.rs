//! A külső módosítás ujjlenyomatának tartaléka arra a mentésre, amelyiknek az állapotfájlja nem
//! volt írható (#928). Mérce a PicasaPy `edit/saved_fingerprint.py`: a tár ott is a fotómappán
//! kívül, az adatgyökérben van. Képenként egy fájl, a neve az útvonal lenyomata; a tartalma a
//! megőrzött eredeti mérete és a mentett kép tartalom-aláírása.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::allapot::allapotfajl;
use super::ujjlenyomat::tartalom_alairas;
use super::{halozati, kulso_valtozas, masolat_merete, pillanatkepek};

const MAPPA: &str = "mentett-ujjlenyomatok";

fn bejegyzes(gyorstar: &Path, ut: &Path) -> PathBuf {
    let nev: String = crate::gyujtemeny_jelszo::sha256(ut.as_os_str().as_encoded_bytes())
        .iter()
        .map(|bajt| format!("{bajt:02x}"))
        .collect();
    gyorstar.join(MAPPA).join(nev)
}

/// Van-e a legutóbbi mentés mellett állapotfájl; ha van, az dönt, nem a tartalék.
fn allapotfajlos(ut: &Path) -> bool {
    pillanatkepek(ut)
        .ok()
        .and_then(|mut kepek| kepek.pop())
        .is_some_and(|(_, pillanatkep)| allapotfajl(&pillanatkep).is_file())
}

fn jegyzet(ut: &Path) -> io::Result<Vec<u8>> {
    let meret = masolat_merete(ut).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let mut adat = meret.to_be_bytes().to_vec();
    adat.extend_from_slice(&tartalom_alairas(&fs::read(ut)?));
    Ok(adat)
}

fn torol(gyorstar: &Path, ut: &Path) -> io::Result<()> {
    match fs::remove_file(bejegyzes(gyorstar, ut)) {
        Err(hiba) if hiba.kind() != io::ErrorKind::NotFound => Err(hiba),
        _ => Ok(()),
    }
}

fn ir(gyorstar: &Path, ut: &Path) -> io::Result<()> {
    if halozati(ut) || allapotfajlos(ut) {
        return torol(gyorstar, ut);
    }
    let cel = bejegyzes(gyorstar, ut);
    fs::create_dir_all(gyorstar.join(MAPPA))?;
    fs::write(cel, jegyzet(ut)?)
}

/// Sikeres mentés után. A mentés nem bukhat rajta, a hiba csak naplóba kerül.
pub(crate) fn tartalek_rogzitese(gyorstar: &Path, ut: &Path) {
    if let Err(hiba) = ir(gyorstar, ut) {
        crate::naplo(&format!("a mentési ujjlenyomat nem rögzíthető: {hiba}"));
    }
}

/// Visszaállítás és a Mentés visszavonása után a bejegyzés elavult.
pub(crate) fn tartalek_elfelejtese(gyorstar: &Path, ut: &Path) {
    if let Err(hiba) = torol(gyorstar, ut) {
        crate::naplo(&format!("a mentési ujjlenyomat nem törölhető: {hiba}"));
    }
}

fn tartalek_szerint_valtozott(gyorstar: &Path, ut: &Path) -> bool {
    if halozati(ut) || allapotfajlos(ut) {
        return false;
    }
    let Ok(tarolt) = fs::read(bejegyzes(gyorstar, ut)) else {
        return false;
    };
    // más méretű eredetinél a bejegyzés egy régebbi mentésé
    jegyzet(ut).is_ok_and(|mostani| {
        tarolt.len() == mostani.len() && tarolt[..8] == mostani[..8] && tarolt != mostani
    })
}

/// Igaz, ha a kép a mentés óta a programon kívül módosult: az állapotfájl szerint, ennek híján
/// az adatmappa tartaléka szerint.
pub(crate) fn kulso_valtozas_tartalekkal(ut: &Path, gyorstar: Option<&Path>) -> bool {
    kulso_valtozas(ut) || gyorstar.is_some_and(|gyorstar| tartalek_szerint_valtozott(gyorstar, ut))
}
