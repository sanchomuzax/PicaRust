//! A lemezről törölt képek a rácsban, a kijelölésben és a nyitott nézőben.

use super::super::*;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::munkasok::{Foto, Mappa};
use crate::ures_allapot::tesztek::probaablak;
use slint::PhysicalSize;
use std::sync::atomic::{AtomicUsize, Ordering};
type Proba = (
    Rc<slint::platform::software_renderer::MinimalSoftwareWindow>,
    AppWindow,
    Kezelo,
    PathBuf,
);
fn torles_proba() -> Result<Proba, String> {
    // a próbák egyszerre futnak: közös mappában egymás alól törölnék a fájlokat (#913)
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let gyoker = std::env::temp_dir().join(format!(
        "pr-torles-racs-{}-{}",
        std::process::id(),
        SORSZAM.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&gyoker);
    let gyorstar = gyoker.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        gyoker.clone(),
        gyorstar,
        Default::default(),
        Vec::new(),
    );
    let mappa_ut = gyoker.join("mappa");
    let fotok: Vec<Foto> = ["a.jpg", "b.jpg", "c.jpg"]
        .iter()
        .map(|nev| Foto {
            ut: mappa_ut.join(nev),
            meret: 4,
            mtime_ns: 0,
        })
        .collect();
    let mappa = Mappa {
        ut: mappa_ut.clone(),
        nev: "mappa".to_owned(),
        fotok,
    };
    kezelo.teszt_betolt_figyelo_nelkul(&app, vec![mappa])?;
    Ok((ablak, app, kezelo, mappa_ut))
}
fn torles_kesz(kezelo: &mut Kezelo, app: &AppWindow, ut: PathBuf) {
    let _ = kezelo
        .felulet_ki
        .send(FeluletiEsemeny::TorlesKesz(vec![ut]));
    kezelo.utem(app);
}
fn torles_utak(kezelo: &Kezelo) -> Vec<String> {
    kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .filter_map(|f| f.ut.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect()
}
#[test]
fn a_torles_kesz_frissiti_a_racsot_es_a_kijelolest() -> Result<(), String> {
    let (_ablak, app, mut kezelo, mappa_ut) = torles_proba()?;
    assert_eq!(torles_utak(&kezelo), ["a.jpg", "b.jpg", "c.jpg"]);
    kezelo.kijeloles.kijelol_listat(vec![1]);
    torles_kesz(&mut kezelo, &app, mappa_ut.join("b.jpg"));
    assert_eq!(
        torles_utak(&kezelo),
        ["a.jpg", "c.jpg"],
        "törölt sor maradt"
    );
    assert_eq!(kezelo.kijeloles.kijelolt(), [1], "nem lépett a következőre");
    torles_kesz(&mut kezelo, &app, mappa_ut.join("c.jpg"));
    assert_eq!(torles_utak(&kezelo), ["a.jpg"]);
    assert_eq!(kezelo.kijeloles.kijelolt(), [0], "nem az előző a kijelölt");
    Ok(())
}
/// Kikapcsolt Rejtett képek mellett a nézőben törölt kép után nem a rejtett nyílik meg (#718).
#[test]
fn a_torles_utan_nem_rejtett_kep_nyilik_meg() -> Result<(), String> {
    let (_ablak, app, mut kezelo, mappa_ut) = torles_proba()?;
    let rejtett = HashSet::from([mappa_ut.join("b.jpg")]);
    kezelo.allapot.borrow_mut().rejtettek_beallit(rejtett);
    app.set_nezo_nyitva(true);
    kezelo.allapot.borrow_mut().nezett = Some(0);
    app.set_nezo_cim(mappa_ut.join("a.jpg").display().to_string().into());
    torles_kesz(&mut kezelo, &app, mappa_ut.join("a.jpg"));
    assert!(
        app.get_nezo_cim().ends_with("c.jpg"),
        "néző: {}",
        app.get_nezo_cim()
    );
    // az utolsó látszó kép törlése után a rejtett megint nem léphet elő
    torles_kesz(&mut kezelo, &app, mappa_ut.join("c.jpg"));
    assert_eq!(torles_utak(&kezelo), ["b.jpg"]);
    assert!(
        app.get_nezo_cim().ends_with("c.jpg"),
        "néző: {}",
        app.get_nezo_cim()
    );
    Ok(())
}
/// Ha a törölt kép után már csak rejtett kép áll, a nagy kép az utolsó marad (#718).
#[test]
fn az_utolso_latszo_kep_torlese_utan_a_nagy_kep_marad() -> Result<(), String> {
    let (_ablak, app, mut kezelo, mappa_ut) = torles_proba()?;
    let rejtett = HashSet::from([mappa_ut.join("c.jpg")]);
    kezelo.allapot.borrow_mut().rejtettek_beallit(rejtett);
    app.set_nezo_nyitva(true);
    kezelo.allapot.borrow_mut().nezett = Some(1);
    app.set_nezo_cim(mappa_ut.join("b.jpg").display().to_string().into());
    torles_kesz(&mut kezelo, &app, mappa_ut.join("b.jpg"));
    assert_eq!(torles_utak(&kezelo), ["a.jpg", "c.jpg"]);
    assert!(
        app.get_nezo_cim().ends_with("b.jpg"),
        "néző: {}",
        app.get_nezo_cim()
    );
    Ok(())
}
#[test]
fn a_nezo_aga_torles_utan() -> Result<(), String> {
    let (_ablak, app, mut kezelo, mappa_ut) = torles_proba()?;
    app.set_nezo_nyitva(true);
    kezelo.allapot.borrow_mut().nezett = Some(1);
    app.set_nezo_cim(mappa_ut.join("b.jpg").display().to_string().into());
    kezelo.kijeloles.kijelol_listat(vec![1]);
    kezelo.kijeloles.kijelol_listat(vec![0]);
    torles_kesz(&mut kezelo, &app, mappa_ut.join("b.jpg"));
    assert_eq!(torles_utak(&kezelo), ["a.jpg", "c.jpg"]);
    assert_eq!(kezelo.kijeloles.kijelolt(), [1], "régi rácsindexből indult");
    assert!(
        app.get_nezo_cim().ends_with("c.jpg"),
        "néző: {}",
        app.get_nezo_cim()
    );
    let ismert = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
        &[10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120],
        2,
        2,
    );
    app.set_nezo_kep(slint::Image::from_rgb8(ismert));
    let kep_elotte = app
        .get_nezo_kep()
        .to_rgb8()
        .ok_or("nincs kép")?
        .as_bytes()
        .to_vec();
    torles_kesz(&mut kezelo, &app, mappa_ut.join("c.jpg"));
    assert_eq!(torles_utak(&kezelo), ["a.jpg"]);
    assert!(app.get_nezo_nyitva(), "a néző bezárult");
    assert!(
        app.get_nezo_cim().ends_with("c.jpg"),
        "útvonal: {}",
        app.get_nezo_cim()
    );
    assert_eq!(
        app.get_nezo_kep().to_rgb8().ok_or("eltűnt")?.as_bytes(),
        kep_elotte.as_slice(),
        "a beragadt kép tartalma megváltozott"
    );
    Ok(())
}
