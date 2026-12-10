//! A Picasa-adatablak menüsoros nyitásának és egérútjának próbái.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};

use crate::beallitas_tar::BeallitasIro;
use crate::picasa_atvetel::{KeresesiKornyezet, UtvonalLekepzes};
use crate::picasa_atvetel_felulet::segedek::{
    kattint, picasa_ajanlat_gomb_kattint, picasa_menu_gomb_kattint, varj_feltetel, RajzoltSor,
    TesztPicasa,
};
use crate::ures_allapot::tesztek::probaablak;
use crate::MenuAllapot;

#[test]
fn eszkozok_menu_egeresemenyre_megnyitja_a_picasa_adatablakot() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ablak, app) = probaablak()?;
    crate::menusor_felulet::bekot(&app);
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );

    let rajzoltak = Rc::new(RefCell::new(Vec::<RajzoltSor>::new()));
    let naplo = Rc::clone(&rajzoltak);
    app.global::<MenuAllapot>().on_megjelent(
        move |panel, sor, _felirat: SharedString, _billentyu, x, y, szelesseg, m| {
            naplo.borrow_mut().push((panel, sor, x, y, szelesseg, m));
        },
    );
    app.global::<MenuAllapot>().set_jelentsen(true);

    for magassag in [675, 680, 685] {
        picasa_menu_gomb_kattint(&app, &ablak, &rajzoltak, magassag)?;

        assert!(
            app.get_picasa_dialog_open(),
            "a Picasa-adatablak nem nyílt meg valódi egéreseményre {magassag} px magasságnál"
        );
        assert_eq!(app.get_picasa_dialog_mode().as_str(), "adat");
        assert_eq!(app.get_picasa_dialog_szelesseg(), 620.0);
        assert_eq!(app.get_picasa_dialog_magassag(), 410.0);
        assert!(
            varj_feltetel(&ablak, || app.get_picasa_source_folder().as_str()
                == minta.adatmappa),
            "a párbeszéd nem töltötte elő a talált Picasa2 mappát"
        );
        if magassag == 675 {
            kattint(
                &app,
                app.get_picasa_import_gomb_x(),
                app.get_picasa_import_gomb_y(),
            );
            let vart = format!(
                "Az átvétel nem fejeződött be: Nem található thumbindex.db névindex a db3 \
                 könyvtárban: {}. Ellenőrizze, hogy a teljes Picasa adatbázis-mappát (db3) \
                 átmásolta-e; ha a fájl valóban hiányzik, indítsa el az eredeti Picasát azon a \
                 gépen, hogy újraépítse az adatbázist, majd próbálja meg újra az importot.",
                minta.adatmappa
            );
            assert!(
                varj_feltetel(&ablak, || app.get_picasa_import_headline().as_str() == vart),
                "az üres Picasa2-mappa olvasási hibája nem a PicasaPy szövege: {:?}",
                app.get_picasa_import_headline()
            );
        }
        kattint(
            &app,
            app.get_picasa_bezaras_gomb_x(),
            app.get_picasa_bezaras_gomb_y(),
        );
        assert!(!app.get_picasa_dialog_open());
    }
    Ok(())
}

#[test]
fn az_ajanlati_parbeszedben_csak_a_gomb_zar_es_az_esc_is_bezar() -> Result<(), String> {
    let minta = TesztPicasa::uj(false)?;
    let (_ablak, app) = probaablak()?;
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );
    assert!(varj_feltetel(&_ablak, || app.get_picasa_dialog_open()));

    let ures_sav_x = app.get_picasa_dialog_x() + app.get_picasa_dialog_szelesseg() - 190.0;
    let ures_sav_y = app.get_picasa_dialog_y() + app.get_picasa_dialog_magassag() - 33.0;
    kattint(&app, ures_sav_x, ures_sav_y);
    assert!(
        app.get_picasa_dialog_open(),
        "a gomb nélküli terület nem zárhatja be az ajánlatablakot"
    );

    kattint(&app, 5.0, 5.0);
    assert!(varj_feltetel(&_ablak, || !app.get_picasa_dialog_open()));

    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_dialog_open(true);
    app.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    app.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Escape.into(),
    });
    assert!(
        varj_feltetel(&_ablak, || !app.get_picasa_dialog_open()),
        "az Esc nem zárta be az ajánlatablakot"
    );
    Ok(())
}

#[test]
fn az_ures_javaslatlista_rejtett_es_a_felirat_a_picasapy_forditasa() -> Result<(), String> {
    let minta = TesztPicasa::uj(false)?;
    let (ablak, app) = probaablak()?;
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        KeresesiKornyezet::default(),
        UtvonalLekepzes::Azonos,
    );
    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_dialog_open(true);

    let hivatalos_felirat =
        "Nem találtunk korábbi Picasa-telepítést automatikusan. A mappáját kézzel is kitallózhatod.";
    assert!(varj_feltetel(&ablak, || {
        app.get_picasa_discovery_status().as_str() == hivatalos_felirat
    }));
    assert!(!app.get_picasa_lista_latszik());
    Ok(())
}

#[test]
fn az_adatablak_escre_bezarul_a_foablak_vissza_muvelete_nelkul() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (_ablak, app) = probaablak()?;
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        KeresesiKornyezet::default(),
        UtvonalLekepzes::Azonos,
    );
    let vissza_szamlalo = Arc::new(AtomicUsize::new(0));
    let vissza_jelzo = Arc::clone(&vissza_szamlalo);
    app.on_vissza(move || {
        vissza_jelzo.fetch_add(1, Ordering::SeqCst);
    });
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);

    app.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    app.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Escape.into(),
    });

    assert!(
        !app.get_picasa_dialog_open(),
        "az Esc nem zárta be az adatablakot"
    );
    assert_eq!(
        vissza_szamlalo.load(Ordering::SeqCst),
        0,
        "az Esc eljutott a főablak vissza műveletéhez"
    );
    Ok(())
}

#[test]
fn indulaskor_a_watched_folders_ajanlat_egeresemenyre_atveheto() -> Result<(), String> {
    let minta = TesztPicasa::uj(false)?;
    let (ervenyes, mar_figyelt, alatta, hianyzo) = minta.atveteli_mappak()?;
    let iro = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let (ablak, app) = probaablak()?;
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro)),
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );

    assert!(
        varj_feltetel(&ablak, || app.get_picasa_dialog_open()),
        "talált Picasa2 adatmappánál nem jelent meg induláskor az ajánlat"
    );
    assert_eq!(app.get_picasa_dialog_mode().as_str(), "ajanlat");
    assert_eq!(app.get_picasa_dialog_szelesseg(), 480.0);
    assert_eq!(app.get_picasa_dialog_magassag(), 420.0);
    let javaslatok = app.get_picasa_javaslatok();
    assert_eq!(javaslatok.row_count(), 3);
    assert_eq!(
        javaslatok
            .row_data(0)
            .map(|mappa| mappa.utvonal.to_string()),
        Some(ervenyes.clone())
    );
    assert_eq!(
        javaslatok
            .row_data(1)
            .map(|mappa| mappa.utvonal.to_string()),
        Some(alatta.clone())
    );
    assert!(javaslatok.row_data(0).is_some_and(|mappa| mappa.kijelolve));

    picasa_ajanlat_gomb_kattint(&app, false);
    assert!(
        varj_feltetel(&ablak, || !app.get_picasa_dialog_open()),
        "az Átvétel egéreseményre nem zárta be a párbeszédet"
    );
    assert!(varj_feltetel(&ablak, || {
        std::fs::read(minta.gyorstar.join("watchedfolders.txt")).is_ok_and(|bajtok| {
            pr_scan::watched::read_watched_folders(&bajtok).is_ok_and(|mappak| {
                mappak == vec![mar_figyelt.clone(), ervenyes.clone(), alatta.clone()]
            })
        })
    }));
    let mentett = std::fs::read(minta.gyorstar.join("watchedfolders.txt"))
        .map_err(|hiba| hiba.to_string())?;
    let mentett =
        pr_scan::watched::read_watched_folders(&mentett).map_err(|hiba| hiba.to_string())?;
    assert!(
        mentett.contains(&alatta),
        "a PicasaPy a figyelt gyökér alatti mappát is felveszi"
    );
    assert!(!mentett.contains(&hianyzo));
    iro.kivar();
    assert!(
        std::fs::read_to_string(minta.gyorstar.join("beallitasok.ini"))
            .is_ok_and(|tartalom| tartalom.contains("discovery/startupOfferDone=true")),
        "az elfogadott indulási ajánlat jelzője nem maradt meg"
    );
    Ok(())
}

#[test]
fn sikeres_atvetel_utan_ujratoltest_ker_a_keptarhoz() -> Result<(), String> {
    let minta = TesztPicasa::uj(false)?;
    let (ervenyes, _, _, _) = minta.atveteli_mappak()?;
    let iro = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let (ablak, app) = probaablak()?;
    let ujratoltes = Arc::new(AtomicBool::new(false));
    let ujratoltes_jelzo = Arc::clone(&ujratoltes);
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot_ujratoltes(
        &app,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro)),
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        move || ujratoltes_jelzo.store(true, Ordering::SeqCst),
    );

    assert!(varj_feltetel(&ablak, || app.get_picasa_dialog_open()));
    picasa_ajanlat_gomb_kattint(&app, false);
    assert!(
        varj_feltetel(&ablak, || ujratoltes.load(Ordering::SeqCst)),
        "a figyelt mappák sikeres mentése nem kért képtár-újratöltést"
    );
    assert!(
        std::fs::read_to_string(minta.gyorstar.join("watchedfolders.txt"))
            .is_ok_and(|tartalom| tartalom.contains(&ervenyes)),
        "az újratöltés kérése előtt a figyelt mappa nem került lemezre"
    );
    Ok(())
}

#[test]
fn az_indulasi_jelzo_az_indulasi_kereses_kozben_mar_tartos() -> Result<(), String> {
    let minta = TesztPicasa::uj(false)?;
    let iro = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let (ablak, app) = probaablak()?;
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro)),
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );

    let fajl = minta.gyorstar.join("beallitasok.ini");
    if varj_feltetel(&ablak, || {
        app.get_picasa_dialog_open()
            && std::fs::read_to_string(&fajl)
                .is_ok_and(|tartalom| tartalom.contains("discovery/startupOfferDone=true"))
    }) {
        return Ok(());
    }
    Err("az indulási ajánlat megjelenésekor nem íródott ki az indulási jelző".to_string())
}

#[test]
fn indulaskori_halassz_egeresemenyre_megjegyzi_az_ajanlatot() -> Result<(), String> {
    let minta = TesztPicasa::uj(false)?;
    let iro = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let (ablak, app) = probaablak()?;
    let _picasa = crate::picasa_atvetel_felulet::teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro)),
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );

    assert!(varj_feltetel(&ablak, || app.get_picasa_dialog_open()));
    assert_eq!(app.get_picasa_dialog_mode().as_str(), "ajanlat");
    picasa_ajanlat_gomb_kattint(&app, true);
    assert!(
        varj_feltetel(&ablak, || !app.get_picasa_dialog_open()),
        "a halasztás egéreseményre nem zárta be a párbeszédet"
    );
    iro.kivar();
    assert!(
        std::fs::read_to_string(minta.gyorstar.join("beallitasok.ini"))
            .is_ok_and(|tartalom| tartalom.contains("discovery/startupOfferDone=true")),
        "a halasztott indulási ajánlat nem lett feljegyezve"
    );
    assert!(
        !minta.gyorstar.join("watchedfolders.txt").exists(),
        "a halasztás nem vehet át mappát"
    );
    Ok(())
}
