//! Mi kerülhet ki a függő olvasott mappák fájljából az indexolvasás után (#664). A lemezt is
//! nézi, ezért csak háttérszálon hívható.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use pr_index::{Hiba, Index};

use crate::naplo;
use crate::olvasatlan_torles::FuggobenOlvasott;

#[cfg(test)]
std::thread_local! {
    static TESZT_KEPEK_HIBA: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// A próba a megadott mappa indexbeli képeinek olvasását egyszer meghiúsítja.
#[cfg(test)]
pub(super) fn teszt_kepek_hiba_egyszer(mappa: &std::path::Path) {
    TESZT_KEPEK_HIBA.with(|hiba| hiba.replace(Some(mappa.to_path_buf())));
}

/// A feldolgozott tételek és az első hiba. Egy mappa sikertelen képolvasása csak azt a mappát
/// hagyja ki; a hibát a hívó a többi takarítása után adja vissza.
pub(super) fn feldolgozott_tetelek<'a>(
    index: &Index,
    tetelek: impl Iterator<Item = &'a FuggobenOlvasott>,
    ujabb_mappak: &HashSet<PathBuf>,
) -> (Vec<FuggobenOlvasott>, Option<Hiba>) {
    let mut feldolgozott = Vec::new();
    let mut elso_hiba = None;
    for tetel in tetelek {
        match feldolgozott_tetel(index, tetel, ujabb_mappak.contains(&tetel.mappa)) {
            Ok(tetel) => feldolgozott.push(tetel),
            Err(hiba) => {
                naplo(&format!(
                    "a függő olvasott mappa képeinek olvasása nem sikerült: {hiba}"
                ));
                elso_hiba.get_or_insert(hiba);
            }
        }
    }
    (feldolgozott, elso_hiba)
}

/// A feldolgozott tétel: a függő fájlból az indexben már meglévő és a lemezről eltűnt kép
/// kerülhet ki.
fn feldolgozott_tetel(
    index: &Index,
    tetel: &FuggobenOlvasott,
    ujabb_kep: bool,
) -> Result<FuggobenOlvasott, Hiba> {
    #[cfg(test)]
    if TESZT_KEPEK_HIBA.with(|hiba| {
        hiba.borrow_mut()
            .take_if(|mappa| *mappa == tetel.mappa)
            .is_some()
    }) {
        return Err(Hiba::Lekerdezes("szimulált képolvasási hiba".to_owned()));
    }
    let mut elintezett: HashSet<PathBuf> = index
        .kepek(&tetel.mappa)?
        .into_iter()
        .map(|kep| kep.ut)
        .collect();
    elintezett.extend(eltunt_kepek(tetel));
    Ok(FuggobenOlvasott {
        ujabb_kep: tetel.ujabb_kep || ujabb_kep,
        ..tetel.csak_ezekkel(&elintezett)
    })
}

/// A tétel biztosan eltűnt képei. Az olvasási hiba nem hiány: olvasható mappában a nem található
/// fájl tűnt el, olvasható szülőben a nem található mappa minden képe. Ha a szülő sem érhető el
/// (leválasztott meghajtó, hálózati hiba), egyik sem.
fn eltunt_kepek(tetel: &FuggobenOlvasott) -> Vec<PathBuf> {
    match std::fs::read_dir(&tetel.mappa) {
        Ok(_) => tetel
            .kepek
            .iter()
            .filter(|kep| nem_talalhato(kep))
            .cloned()
            .collect(),
        Err(hiba) if hiba.kind() == ErrorKind::NotFound && szulo_olvashato(&tetel.mappa) => {
            tetel.kepek.clone()
        }
        Err(_) => Vec::new(),
    }
}

fn nem_talalhato(kep: &Path) -> bool {
    std::fs::symlink_metadata(kep).is_err_and(|hiba| hiba.kind() == ErrorKind::NotFound)
}

fn szulo_olvashato(mappa: &Path) -> bool {
    mappa
        .parent()
        .is_some_and(|szulo| std::fs::read_dir(szulo).is_ok())
}
