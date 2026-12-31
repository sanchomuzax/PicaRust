//! Az ajánlatablak (PicasaImportDialog) felületi próbái, valódi egéreseményekkel.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use slint::platform::WindowEvent;
use slint::{LogicalPosition, Model, PhysicalSize};

use super::fajlmuveletek::{ELUTASITAS_MAR_FIGYELT, ELUTASITAS_NEM_MAPPA};
use super::*;
use crate::fajlmuveletek::{file_url_szoveg, UtSzabaly};
use crate::picasa_atvetel_felulet::segedek::{
    kattint, picasa_ajanlat_gomb_kattint, pumpal, varj_feltetel, TesztPicasa,
};
use crate::ures_allapot::tesztek::probaablak;

const AJANLAT_FELIRAT: &str =
    "Megtaláltuk a korábbi Picasa-telepítésedet. Ezeket a mappákat figyelte - átvegyük?";

fn valaszto_ezt(eredmeny: Result<Option<PathBuf>, String>) -> Szolgaltatasok {
    Szolgaltatasok {
        mappavalaszto: Arc::new(move |_, _| eredmeny.clone()),
        ..Szolgaltatasok::default()
    }
}

fn ajanlat_megnyitasa(app: &AppWindow) {
    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_dialog_open(true);
}

fn kezi_tallozas_kattintas(app: &AppWindow) {
    kattint(
        app,
        app.get_picasa_kezi_tallozas_gomb_x(),
        app.get_picasa_kezi_tallozas_gomb_y(),
    );
}

fn mentett_mappak(gyorstar: &Path) -> Result<Vec<String>, String> {
    let bajtok = std::fs::read(gyorstar.join("watchedfolders.txt")).map_err(|h| h.to_string())?;
    pr_scan::watched::read_watched_folders(&bajtok).map_err(|h| h.to_string())
}

#[test]
fn az_elso_inditas_migracios_aga_ujranyitja_az_ajanlatot_es_ujra_keres() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );
    assert!(!app.get_picasa_dialog_open());

    // a PicasaPy InitialScanDialog.importRequested -> discoveryController.openImportDialog()
    app.invoke_picasa_offer_requested();

    assert!(
        app.get_picasa_dialog_open(),
        "az ajánlat nem nyílt meg újra"
    );
    assert_eq!(app.get_picasa_dialog_mode().as_str(), "ajanlat");
    assert!(
        app.get_picasa_discovery_searching(),
        "az újranyitás nem indított új keresést (openAndDiscover)"
    );
    assert_eq!(app.get_picasa_javaslatok().row_count(), 0);
    assert!(
        varj_feltetel(&ablak, || app.get_picasa_javaslatok().row_count() == 2),
        "az újranyitott ajánlat nem kapta meg a WatchedFolders.txt javaslatait"
    );
    assert_eq!(app.get_picasa_statusz_kiirt().as_str(), AJANLAT_FELIRAT);
    assert!(!app.get_picasa_discovery_searching());
    Ok(())
}

#[test]
fn a_javaslatsor_szovegere_kattintas_nem_valtoztatja_a_jelolest() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    let utvonal = "/minta/fotok".to_string();
    let javaslatok = vec![JavasoltMappa {
        utvonal: utvonal.clone(),
        kijelolve: true,
    }];
    app.set_picasa_javaslatok(slint::ModelRc::new(slint::VecModel::from(vec![
        crate::PicasaMappaAjanlat {
            utvonal: utvonal.clone().into(),
            kijelolve: true,
        },
    ])));
    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_dialog_open(true);
    let allapot = Rc::new(std::cell::RefCell::new(Allapot {
        javaslatok,
        ..Allapot::default()
    }));
    let (ki, _be) = std::sync::mpsc::channel();
    kezelok::kezeloket_bekot(
        &app,
        &Kozos {
            allapot: Rc::clone(&allapot),
            ki,
            fo_gyoker: PathBuf::new(),
            gyorstar: PathBuf::new(),
        },
    );

    for (index, magassag) in [675, 680, 685].into_iter().enumerate() {
        ablak.set_size(PhysicalSize::new(1000, magassag));
        slint::platform::update_timers_and_animations();
        let panel_x = app.get_picasa_dialog_x();
        let panel_y = app.get_picasa_dialog_y();
        kattint(&app, panel_x + 60.0, panel_y + 80.0);

        assert!(
            app.get_picasa_javaslatok()
                .row_data(0)
                .is_some_and(|sor| sor.kijelolve),
            "a mappanév kattintása átváltotta a jelölést {magassag}px magasságnál"
        );
        kattint(&app, panel_x + 22.0, panel_y + 84.0);
        assert!(
            app.get_picasa_javaslatok()
                .row_data(0)
                .is_some_and(|sor| !sor.kijelolve),
            "a jelölőnégyzet nem váltott {magassag}px magasságnál"
        );
        if index < 2 {
            kattint(&app, panel_x + 22.0, panel_y + 84.0);
        }
    }
    Ok(())
}

#[test]
fn az_adatablak_megnyitasa_csak_a_felismert_mappat_kerdezi_nem_keres() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );

    app.invoke_picasa_import_requested();

    assert_eq!(app.get_picasa_dialog_mode().as_str(), "adat");
    assert!(
        !app.get_picasa_discovery_searching(),
        "az adatablak megnyitása felderítést indított (detectedDataFolder csak lekérdez)"
    );
    assert_eq!(app.get_picasa_discovery_status().as_str(), "");
    assert!(varj_feltetel(&ablak, || {
        app.get_picasa_source_folder().as_str() == minta.adatmappa
    }));
    assert_eq!(
        app.get_picasa_javaslatok().row_count(),
        0,
        "az adatablak megnyitása az ajánlat javaslatlistáját töltötte"
    );
    Ok(())
}

#[test]
fn a_mappavalaszto_inditasi_hibaja_az_ajanlatban_is_latszik() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        valaszto_ezt(Err("nincs zenity".to_string())),
        || {},
    );
    ajanlat_megnyitasa(&app);

    kezi_tallozas_kattintas(&app);

    assert!(
        varj_feltetel(&ablak, || app
            .get_picasa_statusz_kiirt()
            .contains("A mappaválasztó nem indult el: nincs zenity")),
        "az ajánlatban nem látszik a tallózási hiba: {:?}",
        app.get_picasa_statusz_kiirt()
    );
    assert!(app.get_picasa_dialog_open());
    Ok(())
}

/// A PicasaPy `manualFolderDialog.onAccepted` az `addWatchedFolder` után feltétel nélkül
/// bezárja a párbeszédet, és az elutasítás üzenetét az importablakban nem mutatja.
#[test]
fn az_elutasitott_kezi_mappa_a_picasapy_szerint_bezarja_a_parbeszedet_uzenet_nelkul(
) -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let hianyzo = minta.gyoker.join("nincs-ilyen-mappa");
    let ujratoltes = Arc::new(AtomicBool::new(false));
    let ujratoltes_jelzo = Arc::clone(&ujratoltes);
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        valaszto_ezt(Ok(Some(hianyzo))),
        move || ujratoltes_jelzo.store(true, Ordering::SeqCst),
    );
    ajanlat_megnyitasa(&app);

    kezi_tallozas_kattintas(&app);

    assert!(
        varj_feltetel(&ablak, || !app.get_picasa_dialog_open()),
        "az elutasított mappa után a párbeszéd nyitva maradt (a PicasaPy bezárja)"
    );
    pumpal(&ablak, Duration::from_millis(300));
    assert!(!app.get_picasa_dialog_open());
    assert_eq!(
        app.get_picasa_feedback().as_str(),
        "",
        "az importablak elutasítási üzenetet mutat, a PicasaPy nem"
    );
    assert!(
        !minta.gyorstar.join("watchedfolders.txt").exists(),
        "elutasított mappánál nem készülhet watchedfolders.txt"
    );
    assert!(
        !ujratoltes.load(Ordering::SeqCst),
        "semmi nem változott, mégis újraolvastatta a képtárat"
    );
    Ok(())
}

#[test]
fn az_mar_figyelt_kezi_mappa_is_bezarja_a_parbeszedet_es_nem_ir_ujra() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (_, mar_figyelt, _, _) = minta.atveteli_mappak()?;
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        valaszto_ezt(Ok(Some(PathBuf::from(&mar_figyelt)))),
        || {},
    );
    ajanlat_megnyitasa(&app);

    kezi_tallozas_kattintas(&app);

    assert!(
        varj_feltetel(&ablak, || !app.get_picasa_dialog_open()),
        "a már figyelt mappa után a párbeszéd nyitva maradt"
    );
    pumpal(&ablak, Duration::from_millis(300));
    assert_eq!(app.get_picasa_feedback().as_str(), "");
    assert_eq!(mentett_mappak(&minta.gyorstar)?, vec![mar_figyelt]);
    Ok(())
}

/// A mentés hibája a PicasaPyban sem látszik az importablakban: a párbeszéd azonnal zárul.
#[test]
fn a_kezi_tallozas_mentesi_hibaja_nem_nyitja_vissza_es_nem_ir_uzenetet() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ervenyes, _, _, _) = minta.atveteli_mappak()?;
    // a watchedfolders.txt helyén könyvtár áll: a beolvasás nem NotFound hibát ad
    std::fs::remove_file(minta.gyorstar.join("watchedfolders.txt"))
        .map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(minta.gyorstar.join("watchedfolders.txt"))
        .map_err(|hiba| hiba.to_string())?;
    let ujratoltes = Arc::new(AtomicBool::new(false));
    let ujratoltes_jelzo = Arc::clone(&ujratoltes);
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        valaszto_ezt(Ok(Some(PathBuf::from(ervenyes)))),
        move || ujratoltes_jelzo.store(true, Ordering::SeqCst),
    );
    ajanlat_megnyitasa(&app);

    kezi_tallozas_kattintas(&app);

    assert!(
        varj_feltetel(&ablak, || !app.get_picasa_dialog_open()),
        "a mentési hiba miatt a párbeszéd nyitva maradt"
    );
    pumpal(&ablak, Duration::from_millis(300));
    assert!(!app.get_picasa_dialog_open());
    assert_eq!(app.get_picasa_feedback().as_str(), "");
    assert!(!ujratoltes.load(Ordering::SeqCst));
    Ok(())
}

/// A `..` szegmens a figyelt gyökérre oldódik, és már figyeltnek számít (`Path.resolve()`).
#[test]
fn a_pontpont_szegmens_a_figyelt_gyokerre_oldodik_es_mar_figyeltnek_szamit() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (_, mar_figyelt, alatta, _) = minta.atveteli_mappak()?;

    let eredmeny = figyelt_mappak_mentese(
        &minta.gyoker.join("keptar"),
        &minta.gyorstar,
        &[format!("{alatta}/..")],
    )?;

    assert!(eredmeny.felvett.is_empty());
    assert_eq!(
        eredmeny.elutasitott,
        vec![(mar_figyelt.clone(), ELUTASITAS_MAR_FIGYELT)]
    );
    assert_eq!(mentett_mappak(&minta.gyorstar)?, vec![mar_figyelt]);
    Ok(())
}

#[test]
fn az_ervenyes_kezi_mappa_a_feloldott_alakjaban_kerul_a_fajlba() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (ervenyes, mar_figyelt, _, _) = minta.atveteli_mappak()?;
    let kerulo = format!("{ervenyes}/../ervenyes");
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        valaszto_ezt(Ok(Some(PathBuf::from(kerulo)))),
        || {},
    );
    ajanlat_megnyitasa(&app);

    kezi_tallozas_kattintas(&app);

    assert!(
        varj_feltetel(&ablak, || !app.get_picasa_dialog_open()),
        "az érvényes mappa nem zárta be a párbeszédet"
    );
    assert!(varj_feltetel(&ablak, || {
        mentett_mappak(&minta.gyorstar).is_ok_and(|mappak| mappak.len() == 2)
    }));
    assert_eq!(
        mentett_mappak(&minta.gyorstar)?,
        vec![mar_figyelt, ervenyes]
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_szimbolikus_link_a_figyelt_gyokerre_mar_figyeltnek_szamit() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (_, mar_figyelt, _, _) = minta.atveteli_mappak()?;
    let link = minta.gyoker.join("link-a-figyelt-mappara");
    std::os::unix::fs::symlink(&mar_figyelt, &link).map_err(|hiba| hiba.to_string())?;

    let eredmeny = figyelt_mappak_mentese(
        &minta.gyoker.join("keptar"),
        &minta.gyorstar,
        &[link.to_string_lossy().into_owned()],
    )?;

    assert!(eredmeny.felvett.is_empty());
    assert_eq!(
        eredmeny.elutasitott,
        vec![(mar_figyelt.clone(), ELUTASITAS_MAR_FIGYELT)]
    );
    assert_eq!(mentett_mappak(&minta.gyorstar)?, vec![mar_figyelt]);
    Ok(())
}

/// Ugyanaz a mappa záró perjellel és `file:` alakban is már figyelt, az alatta lévő
/// mappa viszont külön gyökérként is bekerülhet: az nem ismétlés.
#[test]
fn a_zaro_perjel_es_a_fajl_alak_nem_ismetli_a_figyelt_gyokeret() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let (_, mar_figyelt, alatta, _) = minta.atveteli_mappak()?;
    let szabaly = if cfg!(windows) {
        UtSzabaly::Windows
    } else {
        UtSzabaly::Posix
    };

    let eredmeny = figyelt_mappak_mentese(
        &minta.gyoker.join("keptar"),
        &minta.gyorstar,
        &[
            format!("{mar_figyelt}/"),
            file_url_szoveg(Path::new(&mar_figyelt), szabaly),
            alatta.clone(),
        ],
    )?;

    assert_eq!(eredmeny.felvett, vec![alatta.clone()]);
    assert_eq!(
        eredmeny.elutasitott,
        vec![
            (mar_figyelt.clone(), ELUTASITAS_MAR_FIGYELT),
            (mar_figyelt.clone(), ELUTASITAS_MAR_FIGYELT),
        ]
    );
    assert_eq!(mentett_mappak(&minta.gyorstar)?, vec![mar_figyelt, alatta]);
    Ok(())
}

#[test]
fn a_hibas_utf8_watched_folders_keresesi_hibakent_latszik_az_ajanlatban() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    std::fs::write(
        minta.gyoker.join("Google/Picasa2Albums/WatchedFolders.txt"),
        [0xff_u8, 0xfe, b'a', b'\n'],
    )
    .map_err(|hiba| hiba.to_string())?;
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );

    app.invoke_picasa_offer_requested();

    assert!(
        varj_feltetel(&ablak, || app
            .get_picasa_statusz_kiirt()
            .starts_with("A keresés nem sikerült:")),
        "a hibás UTF-8 fájl olvasási hibája elnyelődött: {:?}",
        app.get_picasa_statusz_kiirt()
    );
    assert_eq!(app.get_picasa_javaslatok().row_count(), 0);
    Ok(())
}

#[test]
fn az_ajanlat_tallozasa_nem_az_adat_mezobol_indul() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let hivasok = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
    let naplo = Arc::clone(&hivasok);
    let szolgaltatasok = Szolgaltatasok {
        mappavalaszto: Arc::new(move |kiindulo, cim| {
            if let Ok(mut hivasok) = naplo.lock() {
                hivasok.push((kiindulo.to_string(), cim.to_string()));
            }
            Ok(None)
        }),
        ..Szolgaltatasok::default()
    };
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot_szolgaltatasokkal(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
        szolgaltatasok,
        || {},
    );
    app.set_picasa_source_folder("/adat/mezo".into());
    ajanlat_megnyitasa(&app);

    kezi_tallozas_kattintas(&app);

    assert!(varj_feltetel(&ablak, || hivasok
        .lock()
        .is_ok_and(|hivasok| !hivasok.is_empty())));
    let hivasok = hivasok.lock().map_err(|hiba| hiba.to_string())?.clone();
    assert_eq!(
        hivasok,
        vec![(String::new(), "Kézi tallózás...".to_string())],
        "a kézi tallózás az adatablak mezőjéből indult"
    );
    Ok(())
}

#[test]
fn a_javaslatlista_kijelolese_a_valodi_vezerlon_at_menti_a_reszleges_atvetelt() -> Result<(), String>
{
    let minta = TesztPicasa::uj(false)?;
    let gyoker = minta.gyoker.join("sok-mappa");
    let mappak = (0..18)
        .map(|index| gyoker.join(format!("{index:02}")))
        .collect::<Vec<_>>();
    for mappa in &mappak {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    let lista = mappak
        .iter()
        .map(|mappa| mappa.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    std::fs::write(
        minta.gyoker.join("Google/Picasa2Albums/WatchedFolders.txt"),
        lista.join("\n"),
    )
    .map_err(|hiba| hiba.to_string())?;
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );
    assert!(varj_feltetel(&ablak, || app
        .get_picasa_javaslatok()
        .row_count()
        == 18));

    for _ in 0..18 {
        app.window().dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(400.0, 300.0),
            delta_x: 0.0,
            delta_y: -120.0,
        });
    }
    assert_ne!(
        app.get_picasa_lista_gorgetese(),
        0.0,
        "a lista nem gördült el"
    );
    assert!(app.get_picasa_lista_latszik());
    // a jelölést csak a jelölőnégyzet váltja (PicasaPy), ezért arra kattintunk
    let jelolo_y =
        app.get_picasa_dialog_y() + 68.0 + app.get_picasa_lista_gorgetese() + 17.0 * 26.0 + 17.0;
    kattint(&app, app.get_picasa_dialog_x() + 22.0, jelolo_y);
    assert!(
        varj_feltetel(&ablak, || app
            .get_picasa_javaslatok()
            .row_data(17)
            .is_some_and(|sor| !sor.kijelolve)),
        "a valódi vezérlő nem vette le a jelölést az utolsó sorról"
    );

    picasa_ajanlat_gomb_kattint(&app, false);

    let mut vart = vec![minta.gyoker.to_string_lossy().into_owned()];
    vart.extend(lista.iter().take(17).cloned());
    assert!(varj_feltetel(&ablak, || {
        mentett_mappak(&minta.gyorstar).is_ok_and(|mentett| mentett == vart)
    }));
    Ok(())
}

#[test]
fn a_teljesen_elutasitott_atvetel_nem_hoz_letre_fajlt() -> Result<(), String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("picarust-ures-atvetel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    let fo_gyoker = gyoker.join("keptar");
    let gyorstar = gyoker.join("gyorstar");
    let hianyzo = gyoker.join("nem-letezik");

    let eredmeny = figyelt_mappak_mentese(
        &fo_gyoker,
        &gyorstar,
        &[hianyzo.to_string_lossy().into_owned(), String::new()],
    )?;

    assert!(eredmeny.felvett.is_empty());
    assert_eq!(eredmeny.elutasitott.len(), 2);
    assert!(
        !gyorstar.join("watchedfolders.txt").exists() && !gyorstar.exists(),
        "az elutasított átvétel mégis létrehozott fájlt vagy mappát"
    );
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_valtozas_nelkuli_mentes_nem_olvastatja_ujra_a_keptarat() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    let (ki, _be) = std::sync::mpsc::channel();
    let ujratoltesek = std::cell::Cell::new(0_usize);
    let kuld = |eredmeny: Result<MentesEredmeny, String>| {
        uzenetet_feldolgoz(
            &app,
            &allapot,
            Uzenet::MentesKesz { eredmeny },
            Path::new("/fo"),
            Path::new("/gyorstar"),
            &ki,
            &|| ujratoltesek.set(ujratoltesek.get() + 1),
        );
    };

    kuld(Ok(MentesEredmeny {
        felvett: Vec::new(),
        elutasitott: vec![
            ("/mar".to_string(), ELUTASITAS_MAR_FIGYELT),
            ("/nincs".to_string(), ELUTASITAS_NEM_MAPPA),
        ],
        lathatova_valt: false,
    }));
    kuld(Err("nem írható".to_string()));
    let valtozas_nelkul = ujratoltesek.get();
    kuld(Ok(MentesEredmeny {
        felvett: vec!["/uj".to_string()],
        elutasitott: Vec::new(),
        lathatova_valt: false,
    }));
    let felvetel_utan = ujratoltesek.get();
    kuld(Ok(MentesEredmeny {
        felvett: Vec::new(),
        elutasitott: vec![("/mar".to_string(), ELUTASITAS_MAR_FIGYELT)],
        lathatova_valt: true,
    }));

    assert_eq!(
        valtozas_nelkul, 0,
        "változás nélkül is újraolvastatta a képtárat"
    );
    assert_eq!(
        felvetel_utan, 1,
        "a tényleges felvétel nem kért újratöltést"
    );
    assert_eq!(
        ujratoltesek.get(),
        2,
        "a rejtésből visszakapott mappa nem kért újratöltést"
    );
    Ok(())
}

/// A PicasaPy az `importFinished` jelre újratölti a képtárat (`application_startup_qml.py:283-285`),
/// hogy az átvett kulcsszavak, helyek és videódátumok a rácsban is látsszanak (#408).
#[test]
fn a_sikeres_adatatvetel_utan_ujraolvastatja_a_keptarat() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    let (ki, _be) = std::sync::mpsc::channel();
    let ujratoltesek = std::cell::Cell::new(0_usize);
    let kuld = |eredmeny: Result<Option<crate::picasa_atvetel::AdatImportEredmeny>, String>| {
        uzenetet_feldolgoz(
            &app,
            &allapot,
            Uzenet::AdatImportKesz(eredmeny),
            Path::new("/fo"),
            Path::new("/gyorstar"),
            &ki,
            &|| ujratoltesek.set(ujratoltesek.get() + 1),
        );
    };

    kuld(Err("a mappa nem olvasható".to_string()));
    kuld(Ok(None));
    let siker_nelkul = ujratoltesek.get();
    kuld(Ok(Some(crate::picasa_atvetel::AdatImportEredmeny {
        mappak: 1,
        kulcsszo: 2,
        ..Default::default()
    })));

    assert_eq!(
        siker_nelkul, 0,
        "sikertelen átvétel után is újraolvastatta a képtárat"
    );
    assert_eq!(
        ujratoltesek.get(),
        1,
        "a sikeres átvétel nem kért újratöltést"
    );
    Ok(())
}
