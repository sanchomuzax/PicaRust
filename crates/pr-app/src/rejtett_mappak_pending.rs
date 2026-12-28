//! Az írási hiba miatt memóriában elrejtett mappák függő állapota (#942).

use std::collections::{BTreeSet, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use pr_ini::folder_category::{set_folder_category, HIDDEN_FOLDERS_CATEGORY};

use crate::albumlista::AlbumLista;
use crate::albumok_olvasas::RejtettAdatok;
use crate::munkasok::Mappa;

const FAJL: &str = "hiddenfolders-pending.txt";

fn fajl(gyorstar: &Path) -> PathBuf {
    gyorstar.join(FAJL)
}

pub(crate) fn olvas(gyorstar: &Path) -> io::Result<BTreeSet<String>> {
    let ut = fajl(gyorstar);
    let bajtok = match std::fs::read(ut) {
        Ok(bajtok) => bajtok,
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(hiba) => return Err(hiba),
    };
    let utak = pr_scan::watched::read_watched_folders(&bajtok)
        .map_err(|hiba| io::Error::new(io::ErrorKind::InvalidData, hiba.to_string()))?;
    Ok(utak.into_iter().collect())
}

pub(crate) fn olvas_vagy_ures(gyorstar: &Path) -> BTreeSet<String> {
    olvas(gyorstar).unwrap_or_else(|hiba| {
        crate::naplo(&format!("a függő elrejtések listája nem olvasható: {hiba}"));
        BTreeSet::new()
    })
}

pub(crate) fn ment(gyorstar: &Path, utak: &BTreeSet<String>) -> io::Result<()> {
    let cel = fajl(gyorstar);
    if utak.is_empty() {
        return match std::fs::remove_file(cel) {
            Ok(()) => Ok(()),
            Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(hiba) => Err(hiba),
        };
    }
    std::fs::create_dir_all(gyorstar)?;
    let atmeneti = gyorstar.join(format!(".{FAJL}.tmp-{}", std::process::id()));
    std::fs::write(
        &atmeneti,
        pr_scan::watched::write_watched_folders(&utak.iter().cloned().collect::<Vec<_>>()),
    )?;
    if let Err(hiba) = std::fs::rename(&atmeneti, &cel) {
        let _ = std::fs::remove_file(atmeneti);
        return Err(hiba);
    }
    Ok(())
}

pub(crate) fn ujraprobal(gyorstar: &Path, pending: &mut BTreeSet<String>) -> io::Result<()> {
    let kesz = pending
        .iter()
        .filter(|ut| set_folder_category(Path::new(ut), HIDDEN_FOLDERS_CATEGORY).is_ok())
        .cloned()
        .collect::<Vec<_>>();
    for ut in kesz {
        pending.remove(&ut);
    }
    ment(gyorstar, pending)
}

/// A könyvtár függő rejtésű mappái.
fn fuggo_mappak<'a>(gyorstar: &Path, konyvtar: &'a [Mappa]) -> impl Iterator<Item = &'a Mappa> {
    let fuggo = olvas_vagy_ures(gyorstar);
    konyvtar
        .iter()
        .filter(move |mappa| fuggo.contains(mappa.ut.to_string_lossy().as_ref()))
}

/// Az újraolvasott rejtett adatokban a függő mappák is rejtettek.
pub(crate) fn hozzaad(gyorstar: &Path, konyvtar: &[Mappa], adatok: &mut RejtettAdatok) {
    for mappa in fuggo_mappak(gyorstar, konyvtar) {
        adatok.mappak.insert(mappa.ut.clone());
        adatok
            .kepek
            .extend(mappa.fotok.iter().map(|foto| foto.ut.clone()));
    }
}

/// Az albumlista frissítése sem hozhatja vissza a függő rejtésű mappát.
pub(crate) fn listaba(index_ut: &Path, lista: AlbumLista, konyvtar: &[Mappa]) -> AlbumLista {
    let Some(gyorstar) = index_ut.parent() else {
        return lista;
    };
    let mut mappak = lista.rejtett_mappak().clone();
    let mut kepek = HashSet::new();
    for mappa in fuggo_mappak(gyorstar, konyvtar) {
        mappak.insert(mappa.ut.clone());
        kepek.extend(mappa.fotok.iter().map(|foto| foto.ut.clone()));
    }
    lista.rejtett_mappakkal(mappak, kepek)
}

#[cfg(test)]
mod tesztek {
    use std::collections::BTreeSet;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{ment, olvas};

    #[test]
    fn a_fuggoben_levo_mappak_listaja_visszaolvashato() -> Result<(), String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyorstar = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "picarust-hidden-pending-{}-{sorszam}",
                std::process::id()
            ));
        std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
        let utak = ["/keptar/egy", "/keptar/kettő"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();

        ment(&gyorstar, &utak).map_err(|hiba| hiba.to_string())?;
        let vissza = olvas(&gyorstar).map_err(|hiba| hiba.to_string())?;

        let _ = std::fs::remove_dir_all(&gyorstar);
        assert_eq!(vissza, utak);
        Ok(())
    }
}
