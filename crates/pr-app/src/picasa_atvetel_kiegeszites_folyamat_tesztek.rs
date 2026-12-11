//! A #439 folyamatszintű próbái: a futtatott PicasaPy mért kimenete a valódi átvételi úton.
//!
//! Minden eset a gombnyomástól a háttérszálon és az üzeneteken át a valódi mentésig megy; az
//! elvárt értékek a `pmp_439_picasapy_folyamat_meres.py` generálta táblából jönnek.

use std::fs;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use super::kiegeszites_tesztek::{minimal_db3_ir, pmp_szoveg_oszlop};
use super::*;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::mappalista_nezet::TaroltErtek;
use crate::picasa_atvetel_felulet::segedek::{kattint, rajz, varj_feltetel, TesztPicasa};
use crate::ures_allapot::tesztek::probaablak;

include!("../tests/data/pmp_439_picasapy_folyamat_meres.rs");

const HIBAS_VEG: &str = "Az átvétel nem fejeződött be";

/// A mért eset mappái a lemezen; a hiányzó mappa a PicasaPy-hoz hasonlóan hibát okoz.
fn mappak_felvitele(
    minta: &TesztPicasa,
    eset: &FolyamatEset,
) -> Result<Vec<PicasaTelepites>, String> {
    let mut telepitesek = Vec::new();
    for (sorszam, mappa) in eset.mappak.iter().enumerate() {
        let db3 = minta.gyoker.join(format!("db3-{sorszam}"));
        if !mappa.hianyzik {
            let fotok = minta.gyoker.join(format!("fotok-{sorszam}"));
            fs::create_dir_all(&db3).map_err(|h| h.to_string())?;
            fs::create_dir_all(&fotok).map_err(|h| h.to_string())?;
            fs::write(fotok.join("a.jpg"), b"jpg").map_err(|h| h.to_string())?;
            minimal_db3_ir(&db3, &fotok)?;
            if let Some(jelszo) = mappa.jelszo {
                let nevek = pmp_szoveg_oszlop(0x00, &["Egyeb", "  hidden folders  "])?;
                fs::write(db3.join("catdata_name.pmp"), nevek).map_err(|h| h.to_string())?;
                let ertekek = pmp_szoveg_oszlop(0x00, &["x", jelszo])?;
                fs::write(db3.join("catdata_info.pmp"), ertekek).map_err(|h| h.to_string())?;
            }
            if let Some(xml) = mappa.contacts {
                let contacts = db3.join("contacts");
                fs::create_dir_all(&contacts).map_err(|h| h.to_string())?;
                fs::write(contacts.join("contacts.xml"), xml).map_err(|h| h.to_string())?;
            }
        }
        telepitesek.push(PicasaTelepites {
            cimke: format!("db3-{sorszam}"),
            picasa2_mappa: Some(db3.to_string_lossy().into_owned()),
            picasa2_albums_mappa: None,
            watched_folders_fajl: None,
        });
    }
    Ok(telepitesek)
}

fn eset_futtatasa(nev: &str) -> Result<(), String> {
    let eset = PICASAPY_FOLYAMAT_ESETEK
        .iter()
        .find(|eset| eset.nev == nev)
        .ok_or("nincs ilyen mért eset")?;
    let minta = TesztPicasa::uj(true)?;
    let mut elotte = vec![(
        "view/showHidden",
        TaroltErtek::Logikai(eset.kapcsolo_elotte),
    )];
    if let Some(jelszo) = eset.tarolt_elotte {
        elotte.push((
            "view/hiddenPasswordHash",
            TaroltErtek::Szoveg(jelszo.to_string()),
        ));
    }
    beallitas_tar::kiir(&minta.gyorstar, &elotte)?;
    let telepitesek = mappak_felvitele(&minta, eset)?;

    let index = minta.gyorstar.join(crate::munkasok::INDEX_FAJL);
    let sorok = Arc::new(Mutex::new(Vec::<String>::new()));
    let gyujto = Arc::clone(&sorok);
    let szolgaltatasok = Szolgaltatasok {
        adatimport: Arc::new(move |_, _, atad| {
            szalak::picasa_adatimport_futtatasa(
                &Muvelet::AutomatikusAdatAtvetel,
                &telepitesek,
                &index,
                atad,
            )
        }),
        naplozo: Arc::new(move |sor| {
            if let Ok(mut gyujtott) = gyujto.lock() {
                gyujtott.push(sor.to_string());
            }
        }),
        ..Szolgaltatasok::default()
    };

    let (ablak, app) = probaablak()?;
    let iro = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro)),
        minta.kornyezet(),
        UtvonalLekepzes::Alapertelmezett,
        szolgaltatasok,
        || {},
    );
    app.set_picasa_source_folder(minta.adatmappa.clone().into());
    app.invoke_picasa_import_requested();
    rajz(&ablak);
    kattint(
        &app,
        app.get_picasa_import_gomb_x(),
        app.get_picasa_import_gomb_y(),
    );
    assert!(
        varj_feltetel(&ablak, || {
            let cimsor = app.get_picasa_import_headline();
            cimsor.as_str() == "Kész." || cimsor.starts_with(HIBAS_VEG)
        }),
        "az átvétel nem fejeződött be: {:?}",
        app.get_picasa_import_headline()
    );
    iro.kivar();

    assert_eq!(
        app.get_picasa_import_headline().starts_with(HIBAS_VEG),
        eset.hibaval_zarult,
        "{nev}: a futás kimenetele"
    );
    assert_eq!(
        beallitas_tar::ertek(&minta.gyorstar, "view/hiddenPasswordHash").as_deref(),
        eset.tarolt_utana,
        "{nev}: a tárolt jelszó"
    );
    assert_eq!(
        beallitas_tar::ertek(&minta.gyorstar, "view/showHidden").as_deref() == Some("true"),
        eset.kapcsolo_utana,
        "{nev}: a rejtett képek kapcsolója"
    );
    // meglévő jelszónál és jelszó nélkül az átvétel a futó állapotot sem állítja
    let jelszoallapot = picasa.rejtett_jelszo_allapot();
    let atvette = eset.tarolt_utana != eset.tarolt_elotte;
    assert_eq!(
        jelszoallapot.van_jelszo(),
        atvette,
        "{nev}: a futó jelszóállapot"
    );
    assert_eq!(
        jelszoallapot.jelszo_kell(),
        atvette,
        "{nev}: az átvett jelszó zárol"
    );
    let sorok = sorok.lock().map_err(|h| h.to_string())?;
    assert_eq!(
        sorok.len(),
        eset.figyelmeztetesek.len(),
        "{nev}: a naplósorok: {sorok:?}"
    );
    for (sor, vart) in sorok.iter().zip(eset.figyelmeztetesek) {
        assert!(sor.starts_with(vart), "{nev}: {sor:?} nem {vart:?}");
    }
    Ok(())
}

#[test]
fn a_masodik_mappa_hibaja_nem_viszi_el_a_jelszot_es_a_figyelmeztetest() -> Result<(), String> {
    eset_futtatasa("masodik_mappa_hibaja")
}

#[test]
fn az_uj_jelszo_zarolja_a_rejtett_kepeket() -> Result<(), String> {
    eset_futtatasa("uj_jelszo_zarolja_a_rejtetteket")
}

#[test]
fn az_uj_jelszo_a_kikapcsolt_kapcsolot_sem_kapcsolja_be() -> Result<(), String> {
    eset_futtatasa("uj_jelszo_kikapcsolt_kapcsoloval")
}

#[test]
fn a_meglevo_jelszonal_jelszo_nelkuli_db3_semmit_nem_allit() -> Result<(), String> {
    eset_futtatasa("meglevo_jelszo_db3_nelkul")
}

#[test]
fn a_meglevo_jelszonal_a_db3_jelszava_semmit_nem_allit() -> Result<(), String> {
    eset_futtatasa("meglevo_jelszo_db3_jelszoval")
}

#[test]
fn jelszo_nelkul_az_atvetel_semmit_nem_allit() -> Result<(), String> {
    eset_futtatasa("nincs_jelszo_sehol")
}

#[test]
fn a_masodik_mappa_jelszava_is_atveheto() -> Result<(), String> {
    eset_futtatasa("csak_a_masodik_mappaban")
}

#[test]
fn ket_jelszo_kozul_az_elso_mappae_marad() -> Result<(), String> {
    eset_futtatasa("mindket_mappaban_az_elso_dont")
}

#[test]
fn a_hibas_contacts_xml_figyelmeztetese_a_valodi_uton_a_naploban_van() -> Result<(), String> {
    eset_futtatasa("hibas_xml_a_masodik_mappaban")
}

#[test]
fn minden_mert_esethez_tartozik_proba() {
    assert_eq!(PICASAPY_FOLYAMAT_ESETEK.len(), 9);
}
