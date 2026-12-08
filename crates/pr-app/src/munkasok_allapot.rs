//! Az állapotsor képenkénti adatai az indexből (a munkások háttérszálairól hívható).

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::Path;

use pr_index::{AllapotAdat, Hiba, Index};

use super::INDEX_FAJL;
use crate::naplo;

/// Az állapotsor képenkénti adatai, a kép útvonala szerint.
pub type AllapotAdatok = HashMap<OsString, AllapotAdat>;

/// Az index állapotsori sorai útvonal szerint kereshetően; csak háttérszálról hívható.
pub(super) fn allapot_adatok(index: &Index) -> Result<AllapotAdatok, Hiba> {
    let sorok = index.allapot_adatok()?;
    Ok(sorok
        .into_iter()
        .map(|(ut, adat)| (ut.into_os_string(), adat))
        .collect())
}

/// Az állapotsor adatai a (már frissített) indexből; olvasási hibánál üres tábla.
pub(super) fn allapot_adatok_indexbol(gyorstar: &Path) -> AllapotAdatok {
    Index::megnyit(&gyorstar.join(INDEX_FAJL))
        .and_then(|idx| allapot_adatok(&idx))
        .unwrap_or_else(|hiba| {
            naplo(&format!("allapotadat-olvasasi hiba: {hiba}"));
            AllapotAdatok::new()
        })
}
