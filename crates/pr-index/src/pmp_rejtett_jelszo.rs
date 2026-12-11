//! A "Rejtett mappák" jelszólenyomatának átvétele a db3-ból (`rejtett_jelszo.py`).
//!
//! Az eredeti Picasa a jelszó 32 jegyű hex MD5 lenyomatát a db3 `catdata`
//! táblájának `info` oszlopába írja, a `Hidden Folders` gyűjtemény sorába.

use std::path::Path;

use crate::casefold::casefold;
use crate::pmp_column::{read_pmp_column, PmpValue};

const NAME_FILE: &str = "catdata_name.pmp";
const INFO_FILE: &str = "catdata_info.pmp";
const HIDDEN_FOLDERS_CATEGORY: &str = "hidden folders";

/// A db3-ban tárolt rejtett-jelszó lenyomata (kisbetűs hex MD5), vagy `None`,
/// ha nincs, nem olvasható vagy nem 32 jegyű hex.
pub fn read_hidden_password_hash(db3_dir: &Path) -> Option<String> {
    let nevek = read_pmp_column(&db3_dir.join(NAME_FILE), None).ok()?;
    let info = read_pmp_column(&db3_dir.join(INFO_FILE), None).ok()?;

    for (index, ertek) in nevek.values.iter().enumerate() {
        let PmpValue::Szoveg(nev) = ertek else {
            continue;
        };
        if casefold(nev.trim()) != HIDDEN_FOLDERS_CATEGORY {
            continue;
        }
        let Some(PmpValue::Szoveg(nyers_info)) = info.values.get(index) else {
            return None;
        };
        let tisztitott = nyers_info.trim();
        if tisztitott.len() == 32 && tisztitott.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(tisztitott.to_ascii_lowercase());
        }
        return None;
    }
    None
}
