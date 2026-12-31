//! Az Előnézet képeinek összegyűjtése (#996), a PicasaPy `collect_slides` szerint:
//! a mappa forrás az almappáival együtt, az album és a kijelölt képek az indexben
//! megtalált képeik; a rejtett kép és a videó kimarad, a lista útvonal szerint rendezett.
//! Háttérszálon fut, csak olvas.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// A vetítendő források: mappák (almappáikkal) és egyenként megnevezett képek.
#[derive(Default)]
pub(crate) struct VetitesKeres {
    pub(crate) mappak: Vec<PathBuf>,
    pub(crate) utak: Vec<PathBuf>,
}

/// A PicasaPy `normcase` rendezése: Windowson a kis- és nagybetű nem számít.
fn rendezo_kulcs(ut: &Path) -> String {
    let szoveg = ut.to_string_lossy();
    if cfg!(windows) {
        szoveg.to_lowercase()
    } else {
        szoveg.into_owned()
    }
}

fn gyujt_hibaval(index_fajl: &Path, keres: &VetitesKeres) -> Result<Vec<PathBuf>, pr_index::Hiba> {
    let index = pr_index::Index::megnyit_olvasasra(index_fajl)?;
    let utak: HashSet<&Path> = keres.utak.iter().map(PathBuf::as_path).collect();
    let egyedi_mappak: HashSet<&Path> = utak.iter().filter_map(|ut| ut.parent()).collect();
    let mut kepek = BTreeMap::new();
    for mappa in index.mappak()? {
        let alatta = keres.mappak.iter().any(|fent| mappa.ut.starts_with(fent));
        if !alatta && !egyedi_mappak.contains(mappa.ut.as_path()) {
            continue;
        }
        for kep in index.kepek_bongeszeshez(&mappa.ut)? {
            if kep.kind == "video" || kep.rejtett {
                continue;
            }
            if alatta || utak.contains(kep.ut.as_path()) {
                kepek.entry(rendezo_kulcs(&kep.ut)).or_insert(kep.ut);
            }
        }
    }
    Ok(kepek.into_values().collect())
}

/// Index hiba esetén naplósor készül, és a lista üres.
pub(crate) fn gyujt(gyorstar: &Path, keres: &VetitesKeres) -> Vec<PathBuf> {
    gyujt_hibaval(&gyorstar.join(crate::munkasok::INDEX_FAJL), keres).unwrap_or_else(|hiba| {
        crate::naplo(&format!("képernyővédő előnézet indexhiba: {hiba}"));
        Vec::new()
    })
}
