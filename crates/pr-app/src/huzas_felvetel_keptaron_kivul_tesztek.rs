//! A képtáron kívüli, már figyelt mappa újra húzásának próbája (#1020).
use super::*;
use crate::athelyezes::tesztek::{ir, Tar};
use crate::ures_allapot::tesztek::probaablak;
use std::fs;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Az újraolvasási esemény mappái, a többi eseményt kihagyva.
fn ujratoltes_mappai(be: &mpsc::Receiver<FeluletiEsemeny>) -> Result<Vec<PathBuf>, String> {
    let hatarido = Instant::now() + Duration::from_secs(10);
    while Instant::now() < hatarido {
        match be.recv_timeout(Duration::from_millis(100)) {
            Ok(FeluletiEsemeny::ImportUtaniUjratoltes(_, mappak)) => return Ok(mappak),
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {
                slint::platform::update_timers_and_animations();
            }
            Err(hiba) => return Err(hiba.to_string()),
        }
    }
    Err("nem érkezett újraolvasási esemény".to_owned())
}

/// Az újraolvasás eredményének mappái parancssori képtárral.
fn ujraolvasott_mappak(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    gyokerek: Vec<PathBuf>,
) -> Result<Vec<pr_scan::Mappa>, String> {
    let (ki, be) = mpsc::channel();
    crate::munkasok::picasa::indit_mappak_ujratoltes_gyokerekkel(
        gyoker, gyorstar, ki, true, gyokerek,
    );
    let hatarido = Instant::now() + Duration::from_secs(10);
    while Instant::now() < hatarido {
        match be.recv_timeout(Duration::from_millis(100)) {
            Ok(crate::munkasok::Eredmeny::MappakUjratoltes(mappak)) => return Ok(mappak),
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(hiba) => return Err(hiba.to_string()),
        }
    }
    Err("nem érkezett meg az újraolvasott képtár".to_owned())
}

#[test]
fn keptaron_kivuli_figyelt_mappa_ujrahuzasa_a_lemezt_koveti_1020() -> Result<(), String> {
    let tar = Tar::uj("huzas-keptaron-kivul")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let kulso = tar.mappa("kulso")?;
    let almappa = kulso.join("almappa");
    ir(&kulso.join("elso.jpg"), b"kep")?;
    ir(&almappa.join("almappa-kep.jpg"), b"kep")?;
    // a külső mappa már figyelt, a parancssori képtár viszont másik mappa
    fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[kulso.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker.clone(), gyorstar.clone(), ki, None, None);
    // a lemez közben változott: az első kép eltűnt, új kép érkezett
    fs::remove_file(kulso.join("elso.jpg")).map_err(|hiba| hiba.to_string())?;
    ir(&kulso.join("masodik.jpg"), b"kep")?;
    rendszer_esemeny(
        &rendszer_ki,
        &winit::event::WindowEvent::DroppedFile(kulso.clone()),
    );
    let mappak = ujratoltes_mappai(&be)?;
    assert_eq!(mappak, vec![kulso.clone()], "az ismert külső mappa frissül");
    let olvasott = ujraolvasott_mappak(gyoker.clone(), gyorstar.clone(), mappak)?;
    let sor = olvasott
        .iter()
        .find(|sor| sor.ut == kulso)
        .ok_or("a külső mappa nincs a listán")?;
    assert!(
        sor.fotok
            .iter()
            .any(|foto| foto.ut == kulso.join("masodik.jpg")),
        "az új kép az újra húzás után a listán van"
    );
    assert!(
        !sor.fotok
            .iter()
            .any(|foto| foto.ut == kulso.join("elso.jpg")),
        "az eltűnt kép az újra húzás után nincs a listán"
    );
    // az almappa ejtése után a figyelt ős megy át, nem az almappa külön gyökérként
    rendszer_esemeny(
        &rendszer_ki,
        &winit::event::WindowEvent::DroppedFile(almappa),
    );
    assert_eq!(
        ujratoltes_mappai(&be)?,
        vec![kulso],
        "az almappa helyett a figyelt ős frissül"
    );
    Ok(())
}
