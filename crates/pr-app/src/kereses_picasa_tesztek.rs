//! A keresőmező és a Picasa-párbeszéd együttműködése a valódi ablakban (#333): a billentyűfókusz,
//! és a kézi tallózással átvett mappa újraolvasása a felület vezérlőjén át. A próbapad a keresősávé.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};

use super::{rajz, Proba, MEZO, VARAKOZAS};
use crate::felulet::picasa_ujratoltes_kerese;
use crate::picasa_atvetel::{KeresesiKornyezet, UtvonalLekepzes};
use crate::picasa_atvetel_felulet::segedek::kattint;
use crate::picasa_atvetel_felulet::{teszthez_bekot_szolgaltatasokkal, Szolgaltatasok};

/// Az induláskori ajánlat akkor is megnyílhat, amikor a fókusz a keresőmezőben áll: a gépelés és
/// az Esc ilyenkor a párbeszédé, a mező tartalma nem változhat (mint a többi modális ablaknál).
#[test]
fn a_picasa_parbeszed_megnyitasa_leveszi_a_fokuszt_a_keresomezorol() -> Result<(), String> {
    let mut p = Proba::uj("picasa-fokusz")?;
    p.kattint(MEZO);
    p.gepel("hegy");
    assert_eq!(p.mezo(), "hegy");
    let halasztasok = Rc::new(Cell::new(0_u32));
    let szamlalo = Rc::clone(&halasztasok);
    p.app
        .on_picasa_halasztas_kerve(move || szamlalo.set(szamlalo.get() + 1));

    p.app.set_picasa_dialog_mode("ajanlat".into());
    p.app.set_picasa_dialog_open(true);
    // az eseményhurok köre: a `changed` kezelők a billentyű érkezése előtt lefutnak
    slint::platform::update_timers_and_animations();
    rajz(&p.ablak);
    p.gepel("x");
    p.esc();

    assert_eq!(
        p.mezo(),
        "hegy",
        "a gépelés vagy az Esc a párbeszéd alatti keresőmezőbe jutott"
    );
    assert_eq!(
        halasztasok.get(),
        1,
        "az Esc nem jutott el az ajánlat halasztásáig"
    );
    Ok(())
}

/// A kézi tallózással felvett mappa a valódi vezérlőn át kerül a rácsba: a mentés kéri az
/// újratöltést (`FeluletiEsemeny::PicasaMappakUjratoltese`), a vezérlő újraolvastatja a figyelt
/// gyökereket, összeveti a képtárral, és az új mappa megjelenik az állapotban.
#[test]
fn a_kezi_tallozassal_atvett_mappa_a_felulet_vezerlojen_at_a_racsba_kerul() -> Result<(), String> {
    let mut p = Proba::uj("picasa-ujratoltes")?;
    let gyoker = p._mappa.0.clone();
    let gyorstar = gyoker.join("gyorstar");
    let valasztott = gyoker.join("atvett");
    let uj_mappa = valasztott.join("atvett-album");
    std::fs::create_dir_all(&uj_mappa).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    RgbImage::from_pixel(16, 12, Rgb([22, 88, 140]))
        .save_with_format(uj_mappa.join("atvett.png"), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    // a képtár gyökere már figyelt: az átvétel mellé kerül az újabb gyökér
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[p.keptar.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;
    let kivalasztott = valasztott.clone();
    let szolgaltatasok = Szolgaltatasok {
        mappavalaszto: Arc::new(move |_, _| Ok(Some(kivalasztott.clone()))),
        ..Szolgaltatasok::default()
    };
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &p.app,
        gyorstar.clone(),
        None,
        KeresesiKornyezet::default(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        picasa_ujratoltes_kerese(p.kezelo.felulet_ki.clone(), gyorstar),
    );
    assert!(
        p.kezelo
            .allapot
            .borrow()
            .mappa_index_ut(&uj_mappa.to_string_lossy())
            .is_none(),
        "az új mappa már az átvétel előtt a rácsban volt"
    );
    p.app.set_picasa_dialog_mode("ajanlat".into());
    p.app.set_picasa_dialog_open(true);
    rajz(&p.ablak);

    kattint(
        &p.app,
        p.app.get_picasa_kezi_tallozas_gomb_x(),
        p.app.get_picasa_kezi_tallozas_gomb_y(),
    );

    let veg = Instant::now() + VARAKOZAS;
    loop {
        p.kezelo.utem(&p.app);
        slint::platform::update_timers_and_animations();
        let bent = p
            .kezelo
            .allapot
            .borrow()
            .mappa_index_ut(&uj_mappa.to_string_lossy())
            .is_some();
        if bent {
            break;
        }
        if Instant::now() > veg {
            return Err("az átvett mappa nem került a rácsba az újratöltés után".to_string());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        !p.app.get_picasa_dialog_open(),
        "az átvétel után a párbeszéd nyitva maradt"
    );
    Ok(())
}

/// Az adatimport figyelt mappái a valódi vezérlőn át a bal oldali listába kerülnek (#1206):
/// a mentés újratöltést kér, a vezérlő újraolvastatja a figyelt gyökereket, és az új mappa
/// almappájával együtt megjelenik az állapotban.
#[test]
fn az_adatimport_figyelt_mappaja_a_bal_oldali_listaba_kerul_1206() -> Result<(), String> {
    let mut p = Proba::uj("picasa-bal-lista")?;
    let gyoker = p._mappa.0.clone();
    let gyorstar = gyoker.join("gyorstar");
    let atvett = gyoker.join("figyelt");
    let uj_mappa = atvett.join("figyelt-album");
    std::fs::create_dir_all(&uj_mappa).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    RgbImage::from_pixel(16, 12, Rgb([88, 140, 22]))
        .save_with_format(uj_mappa.join("figyelt.png"), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[p.keptar.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;
    let figyelt_ut = atvett.to_string_lossy().into_owned();
    let szolgaltatasok = Szolgaltatasok {
        adatimport: Arc::new(move |_, _, atad| {
            atad(
                crate::picasa_atvetel_felulet::AdatImportReszlet::FigyeltMappak(
                    crate::picasa_atvetel_felulet::FigyeltLista::Utak(vec![figyelt_ut.clone()], 0),
                ),
            );
            Ok(Some(crate::picasa_atvetel::AdatImportEredmeny::default()))
        }),
        ..Szolgaltatasok::default()
    };
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &p.app,
        gyorstar.clone(),
        None,
        KeresesiKornyezet::default(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        picasa_ujratoltes_kerese(p.kezelo.felulet_ki.clone(), gyorstar),
    );
    assert!(
        p.kezelo
            .allapot
            .borrow()
            .mappa_index_ut(&uj_mappa.to_string_lossy())
            .is_none(),
        "az új mappa már az átvétel előtt a bal oldali listában volt"
    );
    p.app.set_picasa_source_folder("/minta/Picasa2".into());
    p.app.invoke_picasa_import_requested();
    rajz(&p.ablak);
    kattint(
        &p.app,
        p.app.get_picasa_import_gomb_x(),
        p.app.get_picasa_import_gomb_y(),
    );
    let veg = Instant::now() + VARAKOZAS;
    loop {
        p.kezelo.utem(&p.app);
        slint::platform::update_timers_and_animations();
        if p.kezelo
            .allapot
            .borrow()
            .mappa_index_ut(&uj_mappa.to_string_lossy())
            .is_some()
        {
            break;
        }
        if Instant::now() > veg {
            return Err("az átvett mappa nem került a bal oldali listába".to_string());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
