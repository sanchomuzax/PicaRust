//! Az ablakra húzás próbái (#1020): a rendszer húzás eseményei,
//! ideiglenes mappákkal.
use super::*;
use crate::athelyezes::tesztek::{ir, Tar};
use crate::ures_allapot::tesztek::probaablak;
use slint::{ComponentHandle, Model};
use std::fs;
use std::sync::mpsc;
use std::time::{Duration, Instant};
type Eredmeny = Result<(), String>;
/// Vár, amíg a feltétel igaz lesz, vagy lejár az idő.
fn varj(mut feltetel: impl FnMut() -> bool) -> bool {
    let hatarido = Instant::now() + Duration::from_secs(10);
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        if feltetel() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    feltetel()
}
/// Rövid várakozás annak kimondására, hogy a feltétel nem teljesül.
fn varj_rovid(mut feltetel: impl FnMut() -> bool) -> bool {
    (0..30).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        slint::platform::update_timers_and_animations();
        feltetel()
    })
}
/// Az újraolvasási esemény mappái, a többi eseményt kihagyva.
fn ujratoltes_mappai(
    be: &mpsc::Receiver<FeluletiEsemeny>,
) -> Result<Vec<std::path::PathBuf>, String> {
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
/// A rács fejléc sorai a megadott mappákkal, ahogy újraolvasás után állnak.
fn fejlecsorok(app: &crate::AppWindow, utak: &[&std::path::Path]) {
    let sorok = utak
        .iter()
        .map(|ut| crate::Sor {
            fejlec: true,
            mappa_ut: ut.to_string_lossy().into_owned().into(),
            ..crate::Sor::default()
        })
        .collect::<Vec<_>>();
    app.set_sorok(slint::ModelRc::new(slint::VecModel::from(sorok)));
}

#[test]
fn a_huzott_mappa_es_kep_a_figyelt_mappak_koze_kerul_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-felvetel")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = tar.mappa("Nyári képek")?;
    let almappa = mappa.join("almappa");
    ir(&almappa.join("kep.jpg"), b"kep")?;
    ir(&mappa.join("masik.jpg"), b"kep")?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker, gyorstar.clone(), ki, None, None);
    // a húzás az ablak felett keretet mutat, ejtés után eltűnik
    rendszer_ki
        .send(RendszerHuzas::Felette)
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        varj(|| app.global::<HuzasAllapot>().get_huzas_felett()),
        "húzás közben a keret látszik"
    );
    rendszer_ki
        .send(RendszerHuzas::Elhagyta)
        .map_err(|h| h.to_string())?;
    assert!(
        varj(|| !app.global::<HuzasAllapot>().get_huzas_felett()),
        "a keret, ha a húzás elhagyja az ablakot, eltűnik"
    );
    rendszer_ki
        .send(RendszerHuzas::Felette)
        .map_err(|h| h.to_string())?;
    assert!(
        varj(|| app.global::<HuzasAllapot>().get_huzas_felett()),
        "ejtés előtt a keret látszik"
    );
    // a mappa, az almappa képe és a mappa ismét: csak a legfelső marad
    for ut in [mappa.clone(), almappa.join("kep.jpg"), mappa.clone()] {
        rendszer_ki
            .send(RendszerHuzas::Ejtett(ut))
            .map_err(|hiba| hiba.to_string())?;
    }
    let mappak = ujratoltes_mappai(&be)?;
    assert_eq!(
        mappak,
        vec![mappa.clone()],
        "csak a legfelső mappa kerül be"
    );
    let figyelt =
        fs::read_to_string(gyorstar.join("watchedfolders.txt")).map_err(|hiba| hiba.to_string())?;
    assert!(
        figyelt.contains(&mappa.to_string_lossy().into_owned()),
        "a mappa a figyelt mappák között van: {figyelt}"
    );
    assert!(
        varj(|| !app.global::<HuzasAllapot>().get_huzas_felett()),
        "ejtés után a keret eltűnik"
    );
    // a felület a felvett mappára ugrik
    let cel = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&mappa);
    fejlecsorok(&app, &[&cel]);
    assert!(
        varj(|| {
            app.global::<HibasavAllapot>()
                .get_megnyitando_mappa()
                .as_str()
                == cel.to_string_lossy()
        }),
        "a megnyitandó mappa a felvett mappa"
    );
    assert_eq!(
        app.global::<HuzasAllapot>().get_uzenet().as_str(),
        "",
        "támogatott elemnél nincs elutasító üzenet"
    );
    Ok(())
}

#[test]
fn a_figyelt_os_alatti_mappa_nem_kerul_be_kulon_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-figyelt-os")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let almappa = gyoker.join("almappa");
    ir(&almappa.join("kep.jpg"), b"kep")?;
    // a fő gyökér már figyelt, az almappája külön nem kerülhet be
    fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[gyoker.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker.clone(), gyorstar.clone(), ki, None, None);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(almappa.clone()))
        .map_err(|hiba| hiba.to_string())?;
    let mappak = ujratoltes_mappai(&be)?;
    assert_eq!(
        mappak,
        Vec::<std::path::PathBuf>::new(),
        "újraolvasás indul, de az almappa nem lesz külön gyökér"
    );
    let figyelt = fs::read(gyorstar.join("watchedfolders.txt")).map_err(|hiba| hiba.to_string())?;
    let figyelt =
        pr_scan::watched::read_watched_folders(&figyelt).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        figyelt,
        vec![gyoker.to_string_lossy().into_owned()],
        "az almappa nem került be külön a figyelt mappák közé"
    );
    // az ugrás az almappára szól, nem a figyelt ős felé
    let cel = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&almappa);
    fejlecsorok(&app, &[&cel]);
    assert!(
        varj(|| {
            app.global::<HibasavAllapot>()
                .get_megnyitando_mappa()
                .as_str()
                == cel.to_string_lossy()
        }),
        "a megnyitandó mappa az ejtett almappa"
    );
    Ok(())
}

#[test]
fn a_nem_tamogatott_elem_uzenete_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-elutasitas")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let jegyzet = gyoker.join("jegyzet.txt");
    ir(&jegyzet, b"szoveg")?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker, gyorstar.clone(), ki, None, None);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(jegyzet))
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        varj(|| !app.global::<HuzasAllapot>().get_uzenet().is_empty()),
        "a buborék üzenete megérkezik"
    );
    let uzenet = app.global::<HuzasAllapot>().get_uzenet();
    assert!(
        uzenet.contains("jegyzet.txt"),
        "az üzenet megnevezi az elemet: {uzenet}"
    );
    assert_eq!(
        app.global::<HibasavAllapot>().get_szoveg().as_str(),
        "",
        "az elutasítás csak buborék"
    );
    assert!(
        be.try_recv().is_err(),
        "elutasított elemnél nincs újraolvasás"
    );
    assert!(
        !gyorstar.join("watchedfolders.txt").exists(),
        "elutasított elemnél a figyelt mappák fájlja nem készül el"
    );
    Ok(())
}

#[test]
fn az_ablak_huzas_esemenyei_1020() -> Eredmeny {
    let (ki, be) = mpsc::channel();
    let ut = std::path::PathBuf::from("/kepek/Nyári képek");
    rendszer_esemeny(&ki, &winit::event::WindowEvent::HoveredFile(ut.clone()));
    rendszer_esemeny(&ki, &winit::event::WindowEvent::HoveredFileCancelled);
    rendszer_esemeny(&ki, &winit::event::WindowEvent::DroppedFile(ut.clone()));
    rendszer_esemeny(&ki, &winit::event::WindowEvent::Focused(true));
    assert!(
        matches!(be.try_recv(), Ok(RendszerHuzas::Felette)),
        "a lebegő fájl keretet kér"
    );
    assert!(
        matches!(be.try_recv(), Ok(RendszerHuzas::Elhagyta)),
        "a lemondott húzás a keretet leveszi"
    );
    match be.try_recv() {
        Ok(RendszerHuzas::Ejtett(ejtett)) => assert_eq!(ejtett, ut),
        _ => return Err("az ejtett fájl útja nem érkezett meg".to_owned()),
    }
    assert!(be.try_recv().is_err(), "más ablak esemény nem húzás");
    Ok(())
}
/// Az újraolvasás eredményének mappái, a beállítás üzenetét kihagyva.
fn ujraolvasott_mappak(
    gyoker: std::path::PathBuf,
    gyorstar: std::path::PathBuf,
    csak_gyoker: bool,
    gyokerek: Vec<std::path::PathBuf>,
) -> Result<Vec<pr_scan::Mappa>, String> {
    let (ki, be) = mpsc::channel();
    crate::munkasok::picasa::indit_mappak_ujratoltes_gyokerekkel(
        gyoker,
        gyorstar,
        ki,
        csak_gyoker,
        gyokerek,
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

/// Vár a kezelő ütemében, amíg a feltétel igaz lesz.
fn varj_kezelo(
    proba: &mut crate::felulet::racs_tesztek::Proba,
    feltetel: impl Fn(&crate::felulet::racs_tesztek::Proba) -> bool,
) -> bool {
    let hatarido = Instant::now() + Duration::from_secs(10);
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
        if feltetel(proba) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    feltetel(proba)
}

#[test]
fn ket_mappa_utan_az_utolsora_ugrik_es_az_eredmeny_latszik_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-ket-mappa")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let kulso = tar.mappa("kulso")?;
    let elso = tar.mappa("elso")?;
    let masodik = tar.mappa("masodik")?;
    let ures = tar.mappa("ures")?;
    ir(&kulso.join("kulso.jpg"), b"kep")?;
    ir(&elso.join("egy.jpg"), b"kep")?;
    ir(&masodik.join("ketto.jpg"), b"kep")?;
    ir(&masodik.join("almappa").join("harom.jpg"), b"kep")?;
    fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[kulso.to_string_lossy().into_owned()]),
    )
    .map_err(|h| h.to_string())?;
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
    proba.kezelo.gyoker = gyoker.clone();
    // a Picasa-átvétel útja húzás nélkül változatlan: a figyelt mappa bekerül
    proba
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::PicasaMappakUjratoltese(gyorstar.clone()))
        .map_err(|h| h.to_string())?;
    assert!(
        varj_kezelo(&mut proba, |p| p
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .any(|f| f.ut == kulso.join("kulso.jpg"))),
        "az átvett figyelt mappa képe a listán van"
    );
    proba.kezelo.inditsd_a_keresot(&proba.app, &gyorstar);
    proba.kezelo.keress(&proba.app, "nincsilyen");
    proba
        .kezelo
        .varj_keresesre(&proba.app, Duration::from_secs(10))?;
    assert!(proba.kezelo.allapot.borrow().szurt(), "a keresés szűr");
    let (_idozito, rendszer_ki) = bekot(
        &proba.app,
        gyoker,
        gyorstar,
        proba.kezelo.felulet_ki.clone(),
        None,
        Some(proba.kezelo.allapot.clone()),
    );
    for ut in [elso, masodik.clone(), ures] {
        rendszer_ki
            .send(RendszerHuzas::Ejtett(ut))
            .map_err(|h| h.to_string())?;
    }
    // az utolsó kész mappa a második, pontosan, nem az almappája, és a
    // keresésből is kilép az ugrás, ahogy a PicasaPy mappa választása
    assert!(
        varj_kezelo(&mut proba, |p| {
            let aktiv = usize::try_from(p.app.get_aktiv_mappa())
                .ok()
                .and_then(|sor| p.app.get_mappak().row_data(sor));
            !p.kezelo.allapot.borrow().szurt()
                && aktiv.is_some_and(|sor| {
                    std::path::Path::new(sor.ut.as_str()).file_name()
                        == Some(std::ffi::OsStr::new("masodik"))
                })
        }),
        "az ugrás a keresésből az utolsó kész, pontos mappára szól"
    );
    assert!(
        proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .any(|f| f.ut == masodik.join("ketto.jpg")),
        "az ejtett mappa képe a rácsban van"
    );
    Ok(())
}

#[test]
fn a_huzas_hozzaad_a_felvett_gyokerekhez_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-gyokerek")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let regi = tar.mappa("regi")?;
    let uj = tar.mappa("uj")?;
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
    proba
        .kezelo
        .importalas
        .importalt_gyokerek(Some(vec![regi.clone()]));
    proba
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::ImportUtaniUjratoltes(
            gyorstar,
            vec![uj.clone()],
        ))
        .map_err(|h| h.to_string())?;
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.kezelo.importalas.importalt_gyokerek(None),
        vec![regi, uj],
        "a húzás hozzáad a felvett gyökerekhez, nem cseréli őket"
    );
    Ok(())
}

#[test]
fn egyedul_ejtett_kep_szuloje_kerul_be_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-egy-kep")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = tar.mappa("kepek")?;
    ir(&mappa.join("kep.jpg"), b"kep")?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker, gyorstar.clone(), ki, None, None);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(mappa.join("kep.jpg")))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(ujratoltes_mappai(&be)?, vec![mappa.clone()]);
    let figyelt =
        fs::read_to_string(gyorstar.join("watchedfolders.txt")).map_err(|hiba| hiba.to_string())?;
    assert!(
        figyelt.contains(&mappa.to_string_lossy().into_owned()),
        "a kép szülőmappája a figyelt mappák között van: {figyelt}"
    );
    Ok(())
}

#[test]
fn masodik_huzas_utan_az_elso_kulso_mappa_megmarad_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-masodik")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let elso = tar.mappa("kulso-elso")?;
    let masodik = tar.mappa("kulso-masodik")?;
    ir(&elso.join("egy.jpg"), b"kep")?;
    ir(&masodik.join("ketto.jpg"), b"kep")?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker.clone(), gyorstar.clone(), ki, None, None);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(elso.clone()))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(ujratoltes_mappai(&be)?, vec![elso.clone()]);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(masodik.clone()))
        .map_err(|hiba| hiba.to_string())?;
    let mappak = ujratoltes_mappai(&be)?;
    assert_eq!(
        mappak,
        vec![masodik.clone()],
        "a húzás csak a saját mappáját adja hozzá"
    );
    // parancssori gyökérnél is mindkét külső mappa a listán marad
    let olvasott =
        ujraolvasott_mappak(gyoker, gyorstar, true, vec![elso.clone(), masodik.clone()])?;
    for mappa in [elso, masodik] {
        assert!(
            olvasott.iter().any(|sor| sor.ut == mappa),
            "a külső mappa megmarad: {}",
            mappa.display()
        );
    }
    Ok(())
}

#[test]
fn az_ablak_bekotese_es_az_esemeny_utja_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-bekotes")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = tar.mappa("huzott")?;
    ir(&mappa.join("kep.jpg"), b"kep")?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let rogzitett: std::rc::Rc<std::cell::RefCell<Option<mpsc::Sender<RendszerHuzas>>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));
    let masolat = std::rc::Rc::clone(&rogzitett);
    let (_idozito, _rendszer_ki) =
        bekot_bekotessel(&app, gyoker, gyorstar, ki, None, None, move |ki| {
            *masolat.borrow_mut() = Some(ki);
        });
    let ablak_ki = rogzitett
        .borrow_mut()
        .take()
        .ok_or("az ablak eseményeinek bekötése nem történt meg")?;
    ablak_ki
        .send(RendszerHuzas::Felette)
        .map_err(|h| h.to_string())?;
    assert!(
        varj(|| app.global::<HuzasAllapot>().get_huzas_felett()),
        "a bekötött esemény keretet mutat"
    );
    ablak_ki
        .send(RendszerHuzas::Ejtett(mappa.clone()))
        .map_err(|h| h.to_string())?;
    assert_eq!(
        ujratoltes_mappai(&be)?,
        vec![mappa],
        "a bekötött ejtés felvételt indít"
    );
    Ok(())
}

#[test]
fn ismert_mappa_ujra_huzasa_az_uj_kepet_is_behozza_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-ismert")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = tar.mappa("ismert")?;
    ir(&mappa.join("elso.jpg"), b"kep")?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker.clone(), gyorstar.clone(), ki, None, None);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(mappa.clone()))
        .map_err(|h| h.to_string())?;
    assert_eq!(ujratoltes_mappai(&be)?, vec![mappa.clone()]);
    ir(&mappa.join("masodik.jpg"), b"kep")?;
    rendszer_ki
        .send(RendszerHuzas::Ejtett(mappa.clone()))
        .map_err(|h| h.to_string())?;
    let mappak = ujratoltes_mappai(&be)?;
    let olvasott = ujraolvasott_mappak(gyoker, gyorstar, false, mappak)?;
    let sor = olvasott
        .iter()
        .find(|sor| sor.ut == mappa)
        .ok_or("a mappa nincs a listán")?;
    assert!(
        sor.fotok
            .iter()
            .any(|foto| foto.ut == mappa.join("masodik.jpg")),
        "az új kép az újra húzás után a listán van"
    );
    Ok(())
}

#[test]
fn kizart_mappa_rahuzasakor_a_kizaras_feloldodik_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-kizart")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = tar.mappa("kizart")?;
    let almappa = mappa.join("almappa");
    ir(&almappa.join("kep.jpg"), b"kep")?;
    let kizartak = [
        mappa.to_string_lossy().into_owned(),
        almappa.join("belso").to_string_lossy().into_owned(),
    ];
    fs::write(
        gyorstar.join("scanlist.txt"),
        pr_scan::scanlist::write_scan_list(&[], &kizartak, &[]),
    )
    .map_err(|h| h.to_string())?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker.clone(), gyorstar.clone(), ki, None, None);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(almappa.clone()))
        .map_err(|h| h.to_string())?;
    let mappak = ujratoltes_mappai(&be)?;
    let lista = crate::beallitas_tar::scanlista_beolvas(&gyorstar);
    assert_eq!(
        lista.excluded,
        vec![mappa.to_string_lossy().into_owned()],
        "csak a húzott út alatti kizárás oldódik fel, az ősé megmarad"
    );
    // ismert mappánál a kizárás nem oldódik fel
    fs::write(
        gyorstar.join("scanlist.txt"),
        pr_scan::scanlist::write_scan_list(&[], &[almappa.to_string_lossy().into_owned()], &[]),
    )
    .map_err(|h| h.to_string())?;
    rendszer_ki
        .send(RendszerHuzas::Ejtett(almappa.clone()))
        .map_err(|h| h.to_string())?;
    assert_eq!(
        ujratoltes_mappai(&be)?,
        Vec::<std::path::PathBuf>::new(),
        "az ismert mappa nem lesz külön gyökér, az megkerülné a kizárást"
    );
    let lista = crate::beallitas_tar::scanlista_beolvas(&gyorstar);
    assert_eq!(
        lista.excluded,
        vec![almappa.to_string_lossy().into_owned()],
        "ismert mappa frissítése nem oldja fel a kizárást"
    );
    let olvasott = ujraolvasott_mappak(gyoker, gyorstar, false, mappak)?;
    // futtatva mérve: a PicasaPy (sync_tree) sem veszi fel, amíg a kizárás él
    assert!(
        olvasott.iter().all(|sor| sor.ut != almappa),
        "a kizárt mappa a frissítéstől nem kerül vissza"
    );
    Ok(())
}

#[test]
fn eltavolitott_mappa_rahuzasakor_a_sirko_torlodik_1083() -> Eredmeny {
    use crate::munkasok::figyelt_gyokerek::{sirko_felvetele, sirkovek};
    let tar = Tar::uj("huzas-sirko")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = tar.mappa("eltavolitott")?;
    ir(&mappa.join("kep.jpg"), b"kep")?;
    sirko_felvetele(&gyorstar, &mappa.to_string_lossy())?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker.clone(), gyorstar.clone(), ki, None, None);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(mappa.clone()))
        .map_err(|h| h.to_string())?;
    let mappak = ujratoltes_mappai(&be)?;
    assert!(
        sirkovek(&gyorstar).is_empty(),
        "a húzás feloldja a sírkövet"
    );
    let olvasott = ujraolvasott_mappak(gyoker, gyorstar, false, mappak)?;
    assert!(olvasott.iter().any(|sor| sor.ut == mappa));
    Ok(())
}

#[test]
fn almappas_mappanal_az_ugras_az_elso_kepes_almappat_varja_1020() -> Eredmeny {
    let tar = Tar::uj("huzas-almappas")?;
    let gyoker = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = tar.mappa("szulo")?;
    let almappa = mappa.join("almappa");
    ir(&almappa.join("kep.jpg"), b"kep")?;
    let (_ablak, app) = probaablak()?;
    let (ki, be) = mpsc::channel();
    let (_idozito, rendszer_ki) = bekot(&app, gyoker, gyorstar, ki, None, None);
    rendszer_ki
        .send(RendszerHuzas::Ejtett(mappa.clone()))
        .map_err(|h| h.to_string())?;
    assert_eq!(ujratoltes_mappai(&be)?, vec![mappa]);
    // a keresésből kilépés más sorokat hoz: a cél ettől nem veszhet el
    app.global::<HibasavAllapot>()
        .set_megnyitando_mappa(Default::default());
    fejlecsorok(
        &app,
        &[std::path::Path::new("mas"), std::path::Path::new("mappa")],
    );
    assert!(
        !varj_rovid(|| !app
            .global::<HibasavAllapot>()
            .get_megnyitando_mappa()
            .is_empty()),
        "idegen sorokra nincs ugrás"
    );
    // a fejlécsor késve érkezik új sorokkal: az ugrás akkor néz újra
    let cel = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&almappa);
    fejlecsorok(&app, &[&cel]);
    assert!(
        varj(|| app
            .global::<HibasavAllapot>()
            .get_megnyitando_mappa()
            .as_str()
            == cel.to_string_lossy()),
        "az ugrás az első képes almappára szól"
    );
    Ok(())
}

fn ablak_kep(
    p: &mut crate::felulet::racs_tesztek::Proba,
) -> std::result::Result<image::RgbImage, String> {
    slint::platform::update_timers_and_animations();
    p.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    p.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let nyers = puffer.iter().flat_map(|k| [k.r, k.g, k.b]).collect();
    image::RgbImage::from_raw(1000, 680, nyers)
        .ok_or_else(|| "a kirajzolt puffer mérete nem egyezik".to_owned())
}

/// A húzás kerete a PicasaPy képéhez mérve, a buborék helye a mért helyhez
/// (`tests/huzas_1020_picasapy.py`). A buborék sötét háttere szándékos eltérés: a
/// PicasaPyé átlátszó, a fehér szövege nem olvasható.
#[test]
fn a_keret_es_a_buborek_helye_a_picasapyval_egyezik_1020() -> Eredmeny {
    use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
    use std::io::Write;

    const KUSZOB: u8 = 64;
    let mut p = crate::felulet::racs_tesztek::Proba::uj(680)?;
    let nyugalmi = ablak_kep(&mut p)?;
    p.app.global::<HuzasAllapot>().set_huzas_felett(true);
    let keretes = ablak_kep(&mut p)?;
    p.app.global::<HuzasAllapot>().set_huzas_felett(false);
    for (nev, [x, y, szel, mag]) in [
        ("keret", [0, 300, 12, 100]),
        ("keret-sarok", [0, 563, 12, 12]),
    ] {
        let referencia = image::open(picasapy_referencia_fajl(&format!(
            "picasapy-huzas-1020/{nev}.png"
        ))?)
        .map_err(|hiba| format!("{nev} nem olvasható: {hiba}"))?
        .into_rgb8();
        let kivagas = |kep| image::imageops::crop_imm(kep, x, y, szel, mag).to_image();
        let elteres = kepek_osszevetese(&kivagas(&keretes), &referencia, KUSZOB)?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: huzas-{nev} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
        assert!(elteres.eltero_arany() <= 0.05, "{nev}: eltérés 5% felett");
        // ellenpróba: a keret nélküli rajz nem mehet át
        let ures = kepek_osszevetese(&kivagas(&nyugalmi), &referencia, KUSZOB)?;
        assert!(
            ures.eltero_arany() > 0.2,
            "{nev}: a keret hiánya nem látszana"
        );
    }
    // a felső szél a menüsor és az eszköztár alatt kezdődik
    assert_eq!(keretes.get_pixel(500, 63), nyugalmi.get_pixel(500, 63));
    assert_eq!(keretes.get_pixel(500, 64).0, [0x83, 0xa7, 0xbd]);

    p.app
        .global::<HuzasAllapot>()
        .set_uzenet("Nem került be (nem kép vagy mappa): jegyzet.txt".into());
    let buborekos = ablak_kep(&mut p)?;
    let valtozott: Vec<(u32, u32)> = buborekos
        .enumerate_pixels()
        .filter(|(x, y, k)| *k != nyugalmi.get_pixel(*x, *y))
        .map(|(x, y, _)| (x, y))
        .collect();
    let szelso = |ertekek: Vec<u32>| -> Option<(u32, u32)> {
        Some((*ertekek.iter().min()?, *ertekek.iter().max()? + 1))
    };
    let vizszintes = szelso(valtozott.iter().map(|p| p.0).collect()).ok_or("nincs buborék")?;
    let fuggoleges = szelso(valtozott.iter().map(|p| p.1).collect()).ok_or("nincs buborék")?;
    // a mért hely: 352,504 296x31
    assert!(
        vizszintes.0.abs_diff(352) <= 3 && vizszintes.1.abs_diff(648) <= 3,
        "a buborék vízszintes helye: {vizszintes:?}"
    );
    assert!(
        fuggoleges.0.abs_diff(504) <= 1 && fuggoleges.1.abs_diff(535) <= 1,
        "a buborék függőleges helye: {fuggoleges:?}"
    );
    // a hosszú szöveg több sorba törik, a doboz vele nő
    p.app
        .global::<HuzasAllapot>()
        .set_uzenet("egy hosszú fájlnév ".repeat(20).into());
    let hosszu = ablak_kep(&mut p)?;
    let felso = hosszu
        .enumerate_pixels()
        .filter(|(x, y, k)| *k != nyugalmi.get_pixel(*x, *y))
        .map(|(_, y, _)| y)
        .min()
        .ok_or("nincs hosszú buborék")?;
    assert!(
        felso + 12 <= fuggoleges.0,
        "a hosszú buborék teteje: {felso}"
    );
    Ok(())
}
