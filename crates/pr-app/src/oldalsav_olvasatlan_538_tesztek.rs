//! A #538 harom ritkabb olvasatlan-jelolesi esetenek elfogadasi tesztjei.

use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

use slint::platform::WindowEvent;
use slint::PhysicalSize;

use super::super::mappalista_felulet_tesztek::TesztGyorstar;
use super::{
    harmadik_kep_ir, index_olvasatlan, inditas, kep_ir, masodik_kep_ir, megnyit_kattintassal,
    olvasatlan, varj_az_index_irasra, varj_eredmenyre,
};
use crate::albumok_olvasas::AlbumForras;
use crate::felulet::*;
use crate::munkasok::{Eredmeny, KeresoKeres, INDEX_FAJL};
use crate::szurogombok::SzuroAllapot;
use crate::ures_allapot::tesztek::probaablak;

fn kilepes_es_ellenorzes_hatarido(
    app: &AppWindow,
    gyorstar: &Path,
    gyoker: &Path,
    mappa: &Path,
    elvart_olvasatlan: bool,
) -> Result<(), String> {
    let kezelo_ujra = inditas(app, gyorstar, gyoker)?;
    assert_eq!(
        olvasatlan(&kezelo_ujra, mappa)?,
        elvart_olvasatlan,
        "ujrainditas utan varatlan olvasatlan allapot: {}",
        mappa.display()
    );
    Ok(())
}

#[test]
fn az_indexfrissites_elotti_megnyitas_es_az_elotte_kilepes_utan_sem_olvasatlan_es_max_ket_mp(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-538-kilepes-frissites-kozben")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;
    let mut elozo = pr_scan::fa_beolvas(&gyoker);
    let mut albumok = AlbumForras::uj(&gyorstar.0);
    albumok.olvas(&elozo);
    let mut ismert = HashSet::new();

    masodik_kep_ir(&mappa, 100)?;
    assert_eq!(
        crate::munkasok::mappafigyelo_lepes_gyorstarral(
            &gyoker,
            &gyorstar.0,
            &mut elozo,
            &mut ismert,
            kezelo.eredmeny_kuldo(),
        ),
        Some(true)
    );
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    assert!(olvasatlan(&kezelo, &mappa)?);

    // megnyitjuk a mappat meg az indexfrissites elott, es a korai torles befejezodik
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    varj_az_index_irasra(&app, &mut kezelo)?;

    // a hatterbeli indexfrissites lefutott (az uj kep es az olvasatlan jeloles mar az indexben
    // van), de a felulet meg nem kapta meg az AlbumAdat-ot; kozben az indexsor 250 ms-ig foglalt
    let _ = albumok.frissites(&elozo, true);
    let (indult_ki, indult_be) = std::sync::mpsc::channel();
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let keslelteto = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let _ = indult_ki.send(());
        std::thread::sleep(Duration::from_millis(250));
    });
    indult_be
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| format!("az indexsor kesleltetese nem indult el: {h}"))?;

    let kezdet = Instant::now();
    app.window().dispatch_event(WindowEvent::CloseRequested);
    let eltelt = kezdet.elapsed();
    keslelteto
        .join()
        .map_err(|_| "az indexsor késleltető szála pánikolt")?;
    assert!(
        eltelt <= Duration::from_secs(2),
        "a kilepes tul sokaig tartott: {eltelt:?}"
    );
    drop(kezelo);

    kilepes_es_ellenorzes_hatarido(&app, &gyorstar.0, &gyoker, &mappa, false)?;
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    Ok(())
}

#[test]
fn zart_indexsornal_a_kilepes_ket_masodpercen_belul_kilep_es_ujrainditas_utan_sem_olvasatlan(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-538-kilepes-hatarido")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;
    let mut elozo = pr_scan::fa_beolvas(&gyoker);
    let mut ismert = HashSet::new();
    masodik_kep_ir(&mappa, 100)?;
    assert_eq!(
        crate::munkasok::mappafigyelo_lepes_gyorstarral(
            &gyoker,
            &gyorstar.0,
            &mut elozo,
            &mut ismert,
            kezelo.eredmeny_kuldo(),
        ),
        Some(true)
    );
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());

    // az indexsor tovabb foglalt a 2 masodperces kilepesi hataridon tul
    let (felold_ki, felold_be) = std::sync::mpsc::channel();
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let zarolo = std::thread::spawn(move || {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        let _ = felold_be.recv();
    });
    std::thread::sleep(Duration::from_millis(50));

    let kezdet = Instant::now();
    app.window().dispatch_event(WindowEvent::CloseRequested);
    let eltelt = kezdet.elapsed();
    let _ = felold_ki.send(());
    zarolo
        .join()
        .map_err(|_| "az indexsor zároló szála pánikolt")?;
    assert!(
        eltelt <= Duration::from_millis(2400),
        "a kilepes tullepte a 2 masodperces hataridot: {eltelt:?}"
    );
    let varakozas = kezelo
        .oldalsav_kezelo
        .borrow()
        .olvasatlan_torles_varakozas();
    drop(kezelo);
    if let Some(varakozas) = varakozas {
        varakozas.kivar();
    }

    kilepes_es_ellenorzes_hatarido(&app, &gyorstar.0, &gyoker, &mappa, false)?;

    // a zaras utan erkezo ujabb kep viszont ujrainditaskor tovabbra is olvasatlan
    harmadik_kep_ir(&mappa, 140)?;
    kilepes_es_ellenorzes_hatarido(&app, &gyorstar.0, &gyoker, &mappa, true)?;
    Ok(())
}

#[test]
fn harom_indexhiba_utan_az_index_nelkuli_lista_nem_uriti_a_fuggo_torlest() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("olvasatlan-538-harom-hiba")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;
    let mut elozo = pr_scan::fa_beolvas(&gyoker);
    let mut albumok = AlbumForras::uj(&gyorstar.0);
    albumok.olvas(&elozo);
    let mut ismert = HashSet::new();

    masodik_kep_ir(&mappa, 100)?;
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &gyoker,
            &gyorstar.0,
            &mut elozo,
            &mut ismert,
            kezelo.eredmeny_kuldo(),
        ),
        Some(true)
    );
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    varj_az_index_irasra(&app, &mut kezelo)?;

    // harom egymas utani indexhiba -> index nelkuli lista (mappafigyelo utvonala)
    std::fs::write(
        mappa.join(".picasa.ini"),
        "[.album:uj]\nname=Uj\ntoken=uj\n",
    )
    .map_err(|h| h.to_string())?;
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let mentett_index = gyorstar.0.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|h| h.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|h| h.to_string())?;

    let figyelo_ki = kezelo.eredmeny_kuldo().clone();
    let _jelzo = crate::munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
        gyoker.clone(),
        gyorstar.0.clone(),
        ismert,
        elozo,
        figyelo_ki,
        Some(albumok),
    );

    // 3 * 1 mp utan jon az index nelkuli lista az ini uj albumaval
    let hatar = Instant::now() + Duration::from_secs(12);
    let mut jott_lista = false;
    while Instant::now() < hatar {
        while let Ok(eredmeny) = kezelo.be.try_recv() {
            kezelo.egy_eredmeny(&app, eredmeny);
        }
        if kezelo
            .oldalsav_kezelo
            .borrow()
            .albumok
            .albumlista
            .albumok()
            .iter()
            .any(|sor| sor.token() == "uj")
        {
            jott_lista = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(jott_lista, "a három indexhiba után nem jött tartalék lista");

    // helyreallitjuk az indexet, es megvarjuk a kovetkezo (valodi) indexfrissitest
    std::fs::remove_dir(&index_ut).map_err(|h| h.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|h| h.to_string())?;

    let mut van_valodi_frissites = false;
    let hatar = Instant::now() + Duration::from_secs(6);
    while Instant::now() < hatar {
        while let Ok(eredmeny) = kezelo.be.try_recv() {
            if matches!(eredmeny, Eredmeny::AlbumAdat(..)) {
                van_valodi_frissites = true;
            }
            kezelo.egy_eredmeny(&app, eredmeny);
        }
        if van_valodi_frissites {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    varj_az_index_irasra(&app, &mut kezelo)?;
    drop(kezelo);

    let kezelo_ujra = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&kezelo_ujra, &mappa)?,
        "a három indexhiba után kiürült a függő törlés, újraindításkor félkövér maradt"
    );
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    Ok(())
}

#[test]
fn a_keresoszal_ket_koros_indexhibaja_nem_torli_idore_elott_a_fuggo_torlest() -> Result<(), String>
{
    let gyorstar = TesztGyorstar::uj("olvasatlan-538-kereso-ket-kor")?;
    let gyoker = gyorstar.0.join("keptar");
    let mappa = gyoker.join("mappa");
    kep_ir(&mappa, 70)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));

    let mut kezelo = inditas(&app, &gyorstar.0, &gyoker)?;
    megnyit_kattintassal(&ablak, &app, &mut kezelo, &mappa)?;

    masodik_kep_ir(&mappa, 100)?;
    let uj_mappak = pr_scan::fa_beolvas(&gyoker);
    kezelo.egy_eredmeny(&app, Eredmeny::MappakUjratoltes(uj_mappak.clone()));
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Valtozasok { .. })
    })?;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .olvasatlan_torlese(&mappa.to_string_lossy());
    varj_az_index_irasra(&app, &mut kezelo)?;

    // 1. kor: a keresoszal Mappak-at kap, mikozben az index hibas
    kezelo.inditsd_a_keresot(&app, &gyorstar.0);
    let index_ut = gyorstar.0.join(INDEX_FAJL);
    let mentett_index = gyorstar.0.join("index.sqlite.bak");
    std::fs::rename(&index_ut, &mentett_index).map_err(|h| h.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|h| h.to_string())?;

    let kereso_ki = kezelo
        .kereses
        .borrow()
        .teszt_kereso_kuldo()
        .ok_or("nincs keresőküldő")?;
    kereso_ki
        .send(KeresoKeres::Mappak(uj_mappak.clone()))
        .map_err(|h| h.to_string())?;
    kereso_ki
        .send(KeresoKeres::Szures {
            sorszam: 1,
            szuro: SzuroAllapot::default().kereses("kep"),
            rejtettek_latszanak: false,
        })
        .map_err(|h| h.to_string())?;
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::Kereses { sorszam: 1, .. })
    })?;

    // 2. kor: az index helyreall, es jon a kulon AllapotAdatok keres
    std::fs::remove_dir(&index_ut).map_err(|h| h.to_string())?;
    std::fs::rename(&mentett_index, &index_ut).map_err(|h| h.to_string())?;
    kezelo.kereses.borrow_mut().teszt_allapot_adatkeres()?;
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::AllapotAdatok { .. })
    })?;
    varj_az_index_irasra(&app, &mut kezelo)?;

    // 3. kor: elso valoban sikeres Mappak + AllapotAdatok frissites
    kezelo.kereses.borrow_mut().mappak_valtoztak(uj_mappak);
    varj_eredmenyre(&app, &mut kezelo, |e| {
        matches!(e, Eredmeny::AllapotAdatok { .. })
    })?;
    varj_az_index_irasra(&app, &mut kezelo)?;
    drop(kezelo);

    let kezelo_ujra = inditas(&app, &gyorstar.0, &gyoker)?;
    assert!(
        !olvasatlan(&kezelo_ujra, &mappa)?,
        "a kétkörös indexhiba után kiürült a függő törlés, újraindításkor félkövér maradt"
    );
    assert!(index_olvasatlan(&gyorstar.0)?.is_empty());
    Ok(())
}
