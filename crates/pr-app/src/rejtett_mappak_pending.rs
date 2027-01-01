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

pub(crate) fn ment(gyorstar: &Path, utak: &BTreeSet<String>) -> io::Result<bool> {
    let cel = fajl(gyorstar);
    if utak.is_empty() {
        return match std::fs::remove_file(cel) {
            Ok(()) => Ok(true),
            Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(hiba) => Err(hiba),
        };
    }
    let adat = pr_scan::watched::write_watched_folders(&utak.iter().cloned().collect::<Vec<_>>());
    match std::fs::read(&cel) {
        Ok(regi) if regi == adat => return Ok(false),
        Ok(_) => {}
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => {}
        Err(hiba) => return Err(hiba),
    }
    std::fs::create_dir_all(gyorstar)?;
    let atmeneti = gyorstar.join(format!(".{FAJL}.tmp-{}", std::process::id()));
    std::fs::write(&atmeneti, adat)?;
    if let Err(hiba) = std::fs::rename(&atmeneti, &cel) {
        let _ = std::fs::remove_file(atmeneti);
        return Err(hiba);
    }
    Ok(true)
}

/// A lemezen lévő listát egyszer a memóriabeli mellé veszi. Hamis, ha most nem olvasható:
/// ilyenkor menteni sem szabad, mert a korábbi kérések elvesznének. A sérült lista félrekerül.
pub(crate) fn betolt(gyorstar: &Path, pending: &mut BTreeSet<String>, betoltve: &mut bool) -> bool {
    if *betoltve {
        return true;
    }
    match olvas(gyorstar) {
        Ok(utak) => {
            pending.extend(utak);
            *betoltve = true;
        }
        Err(hiba) => {
            crate::naplo(&format!("a függő elrejtések listája nem olvasható: {hiba}"));
            let ut = fajl(gyorstar);
            *betoltve = hiba.kind() == io::ErrorKind::InvalidData
                && std::fs::rename(&ut, ut.with_extension("hibas")).is_ok();
        }
    }
    *betoltve
}

/// A mappát törölték: a szülője megvan, ő nincs. Ha a szülő sem érhető el, a meghajtó lehet
/// lecsatolva, ezért a kérés függőben marad.
fn torolt(mappa: &Path) -> bool {
    let nincs_meg = mappa
        .metadata()
        .is_err_and(|hiba| hiba.kind() == io::ErrorKind::NotFound);
    nincs_meg && mappa.parent().is_some_and(Path::is_dir)
}

pub(crate) fn ujraprobal(gyorstar: &Path, pending: &mut BTreeSet<String>) -> io::Result<()> {
    let kesz = pending
        .iter()
        .filter(|ut| {
            let mappa = Path::new(ut);
            torolt(mappa)
                || (mappa.is_dir() && set_folder_category(mappa, HIDDEN_FOLDERS_CATEGORY).is_ok())
        })
        .cloned()
        .collect::<Vec<_>>();
    for ut in kesz {
        pending.remove(&ut);
    }
    ment(gyorstar, pending).map(|_| ())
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

    use super::{betolt, fajl, ment, olvas, ujraprobal};

    fn hely(nev: &str) -> Result<std::path::PathBuf, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyorstar = std::env::temp_dir().join(format!(
            "picarust-fuggo-{nev}-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
        Ok(gyorstar)
    }

    #[test]
    fn mappa_942_a_lecsatolt_meghajto_mappaja_fuggoben_marad() -> Result<(), String> {
        let gyorstar = hely("lecsatolt")?;
        let ut = gyorstar.join("meghajto").join("mappa");
        let mut pending = BTreeSet::from([ut.to_string_lossy().into_owned()]);
        ujraprobal(&gyorstar, &mut pending).map_err(|hiba| hiba.to_string())?;
        let vissza = olvas(&gyorstar).map_err(|hiba| hiba.to_string())?;

        let _ = std::fs::remove_dir_all(&gyorstar);
        assert_eq!(pending.len(), 1);
        assert_eq!(vissza, pending);
        Ok(())
    }

    #[test]
    fn mappa_942_az_olvashatatlan_fuggo_lista_nem_vesz_el() -> Result<(), String> {
        let gyorstar = hely("olvashatatlan")?;
        let (mut pending, mut betoltve) = (BTreeSet::new(), false);
        // a lista helyén mappa áll: az olvasás átmeneti hibát ad, nem sérült tartalmat
        std::fs::create_dir(fajl(&gyorstar)).map_err(|hiba| hiba.to_string())?;
        assert!(!betolt(&gyorstar, &mut pending, &mut betoltve));
        std::fs::remove_dir(fajl(&gyorstar)).map_err(|hiba| hiba.to_string())?;

        // közben új kérés jött; amint a lista olvasható, a kettő együtt él tovább
        pending.insert("/keptar/uj".to_owned());
        let regi = BTreeSet::from(["/keptar/regi".to_owned()]);
        ment(&gyorstar, &regi).map_err(|hiba| hiba.to_string())?;
        assert!(betolt(&gyorstar, &mut pending, &mut betoltve));

        let _ = std::fs::remove_dir_all(&gyorstar);
        assert_eq!(pending.len(), 2, "{pending:?}");
        Ok(())
    }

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

    #[test]
    fn mappa_l3l4_azonos_fuggo_lista_nem_ir_lemezre() -> Result<(), String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyorstar = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "picarust-hidden-pending-stabil-{}-{sorszam}",
                std::process::id()
            ));
        let utak = [gyorstar.join("mappa").to_string_lossy().into_owned()]
            .into_iter()
            .collect::<BTreeSet<_>>();
        let cel = fajl(&gyorstar);

        assert!(ment(&gyorstar, &utak).map_err(|hiba| hiba.to_string())?);
        let file = std::fs::File::options()
            .write(true)
            .open(&cel)
            .map_err(|hiba| hiba.to_string())?;
        file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1))
            .map_err(|hiba| hiba.to_string())?;
        drop(file);
        let adat_elotte = std::fs::read(&cel).map_err(|hiba| hiba.to_string())?;
        let ido_elotte = std::fs::metadata(&cel)
            .and_then(|meta| meta.modified())
            .map_err(|hiba| hiba.to_string())?;
        assert!(!ment(&gyorstar, &utak).map_err(|hiba| hiba.to_string())?);
        let adat_utana = std::fs::read(&cel).map_err(|hiba| hiba.to_string())?;
        let ido_utana = std::fs::metadata(&cel)
            .and_then(|meta| meta.modified())
            .map_err(|hiba| hiba.to_string())?;

        let _ = std::fs::remove_dir_all(&gyorstar);
        assert_eq!(
            adat_utana, adat_elotte,
            "azonos lista mellett a fájl tartalma változott"
        );
        assert_eq!(
            ido_utana, ido_elotte,
            "azonos lista mellett a fájl módosítási ideje változott"
        );
        Ok(())
    }

    #[test]
    fn mappa_l3l4_torolt_mappa_kikerul_a_fuggo_listabol() -> Result<(), String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyorstar = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "picarust-hidden-pending-eltunt-{}-{sorszam}",
                std::process::id()
            ));
        let ut = gyorstar.join("mar-nincs").to_string_lossy().into_owned();
        let mut pending = [ut].into_iter().collect::<BTreeSet<_>>();
        ment(&gyorstar, &pending).map_err(|hiba| hiba.to_string())?;

        ujraprobal(&gyorstar, &mut pending).map_err(|hiba| hiba.to_string())?;

        let vissza = olvas(&gyorstar).map_err(|hiba| hiba.to_string())?;
        let _ = std::fs::remove_dir_all(&gyorstar);
        assert!(pending.is_empty(), "a törölt mappa függő rejtésben maradt");
        assert!(
            vissza.is_empty(),
            "a törölt mappa lemezen maradt a függő listában"
        );
        Ok(())
    }
}
