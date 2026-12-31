use super::*;
use crate::picasa_atvetel::PicasaTelepites;
use crate::picasa_atvetel_felulet::segedek::{picasa_ajanlat_gomb_kattint, varj_uzenetre};
use crate::ures_allapot::tesztek::probaablak;
use slint::Model;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

#[test]
fn figyelt_mappak_egyesitese_windows_utvonalbetut_ignorala() {
    let mappak = figyelt_mappak_egyesitese(
        vec!["C:\\Photos".to_string()],
        &["c:/photos/.".to_string(), "C:\\PHOTOS\\".to_string()],
        true,
    );

    assert_eq!(mappak, vec!["C:\\Photos"]);
}

/// Két egymás után elfogadott importálási cél figyelése egyszerre menthet (#1100).
#[test]
fn a_parhuzamos_figyelt_mappa_mentesek_egyike_sem_vesz_el_1100() -> Result<(), String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!(
            "picarust-watched-parhuzamos-{}",
            std::process::id()
        ));
    let _ = std::fs::remove_dir_all(&gyoker);
    let fo_gyoker = gyoker.join("keptar");
    let gyorstar = gyoker.join("gyorstar");
    let ujak: Vec<_> = (0..8).map(|i| gyoker.join(format!("uj{i}"))).collect();
    for mappa in ujak.iter().chain([&fo_gyoker, &gyorstar]) {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    let fajl = gyorstar.join("watchedfolders.txt");
    for kor in 0..20 {
        let _ = std::fs::remove_file(&fajl);
        let rajt = std::sync::Barrier::new(ujak.len());
        std::thread::scope(|hatokor| {
            let szalak: Vec<_> = ujak
                .iter()
                .map(|uj| {
                    let (rajt, fo_gyoker, gyorstar) = (&rajt, &fo_gyoker, &gyorstar);
                    hatokor.spawn(move || {
                        rajt.wait();
                        let cel = [uj.to_string_lossy().into_owned()];
                        figyelt_mappak_mentese(fo_gyoker, gyorstar, &cel).map(|_| ())
                    })
                })
                .collect();
            szalak.into_iter().try_for_each(|szal| {
                szal.join()
                    .map_err(|_| "a mentő szál elszállt".to_owned())?
            })
        })?;
        let mentett = std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?;
        let mentett =
            pr_scan::watched::read_watched_folders(&mentett).map_err(|hiba| hiba.to_string())?;
        let megvan = ujak
            .iter()
            .filter(|uj| mentett.contains(&uj.to_string_lossy().into_owned()))
            .count();
        assert_eq!(megvan, ujak.len(), "a(z) {kor}. körben elveszett mappa");
    }
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn figyelt_mappak_mentese_atmeneti_fajlon_keresztul_cserel() -> Result<(), String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("picarust-watched-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    let fo_gyoker = gyoker.join("keptar");
    let gyorstar = gyoker.join("gyorstar");
    let mar_figyelt = gyoker.join("mar-figyelt");
    let mar_figyelt_alfolder = mar_figyelt.join("alfolder");
    let uj = gyoker.join("uj");
    let hianyzo = gyoker.join("nem-letezik");
    std::fs::create_dir_all(&fo_gyoker).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&mar_figyelt_alfolder).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&uj).map_err(|hiba| hiba.to_string())?;
    let fajl = gyorstar.join("watchedfolders.txt");
    std::fs::write(
        &fajl,
        pr_scan::watched::write_watched_folders(&[mar_figyelt.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;

    figyelt_mappak_mentese(
        &fo_gyoker,
        &gyorstar,
        &[
            uj.to_string_lossy().into_owned(),
            mar_figyelt_alfolder.to_string_lossy().into_owned(),
            hianyzo.to_string_lossy().into_owned(),
        ],
    )?;

    let mentett = std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        pr_scan::watched::read_watched_folders(&mentett).map_err(|hiba| hiba.to_string())?,
        vec![
            mar_figyelt.to_string_lossy(),
            uj.to_string_lossy(),
            mar_figyelt_alfolder.to_string_lossy()
        ]
    );
    assert!(std::fs::read_dir(&gyorstar)
        .map_err(|hiba| hiba.to_string())?
        .all(|bejegyzes| bejegyzes
            .map(|bejegyzes| !bejegyzes.file_name().to_string_lossy().contains(".tmp."))
            .unwrap_or(false)));
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn kezi_tallozas_az_mar_figyelt_gyoker_alatti_mappat_elfogadja() -> Result<(), String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("picarust-tallozas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    let fo_gyoker = gyoker.join("keptar");
    let gyorstar = gyoker.join("gyorstar");
    let mar_figyelt = gyoker.join("mar-figyelt");
    let kivalasztott = mar_figyelt.join("alfolder");
    std::fs::create_dir_all(&fo_gyoker).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&kivalasztott).map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[mar_figyelt.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;

    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    let (ki, be) = std::sync::mpsc::channel();
    uzenetet_feldolgoz(
        &app,
        &allapot,
        Uzenet::TallozasKesz {
            cel: TallozasiCel::Ajanlat,
            valasztott: Some(kivalasztott.clone()),
            hiba: None,
        },
        &fo_gyoker,
        &gyorstar,
        &ki,
        &|| {},
    );
    match varj_uzenetre(&be).map_err(|hiba| hiba.to_string())? {
        Uzenet::MentesKesz {
            eredmeny: Ok(eredmeny),
        } => assert_eq!(
            eredmeny.felvett.len(),
            1,
            "a tallózott mappa nem került fel"
        ),
        Uzenet::MentesKesz {
            eredmeny: Err(hiba),
        } => return Err(hiba),
        _ => return Err("a kézi tallózás mentési válasza hibás típusú".to_string()),
    }
    let mentett =
        std::fs::read(gyorstar.join("watchedfolders.txt")).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        pr_scan::watched::read_watched_folders(&mentett).map_err(|hiba| hiba.to_string())?,
        vec![
            mar_figyelt.to_string_lossy(),
            kivalasztott.to_string_lossy()
        ]
    );
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A mért PicasaPy `addWatchedFolder` esetei: ugyanaz a hat út, ugyanabban a sorrendben,
/// ugyanazzal az eredménnyel és okkóddal, mint a `picasa_atvetel_meres.py` mérésében.
#[test]
fn a_mappaszuro_a_mert_picasapy_addwatchedfolder_dontest_koveti() -> Result<(), String> {
    use super::fajlmuveletek::{figyelt_kulcsok, figyelt_mappa_elutasitasa};
    use crate::picasa_atvetel::meres;

    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("picarust-mappaszuro-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    let fo_gyoker = gyoker.join("kepek");
    let almappa = fo_gyoker.join("alma");
    let uj_mappa = gyoker.join("masik");
    let hianyzo = gyoker.join("nincs-ilyen");
    let gyorstar = gyoker.join("gyorstar");
    for mappa in [&almappa, &uj_mappa, &gyorstar] {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    let fajl = gyorstar.join("watchedfolders.txt");
    std::fs::write(
        &fajl,
        pr_scan::watched::write_watched_folders(&[fo_gyoker.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;

    let esetek: [(&str, String, bool, &str); 6] = [
        (
            "üres",
            String::new(),
            meres::WATCHED_FILTER_EMPTY_ACCEPTED,
            meres::WATCHED_FILTER_EMPTY_REASON,
        ),
        (
            "azonos gyökér",
            fo_gyoker.to_string_lossy().into_owned(),
            meres::WATCHED_FILTER_SAME_ROOT_ACCEPTED,
            meres::WATCHED_FILTER_SAME_ROOT_REASON,
        ),
        (
            "almappa",
            almappa.to_string_lossy().into_owned(),
            meres::WATCHED_FILTER_SUBFOLDER_ACCEPTED,
            meres::WATCHED_FILTER_SUBFOLDER_REASON,
        ),
        (
            "hiányzó mappa",
            hianyzo.to_string_lossy().into_owned(),
            meres::WATCHED_FILTER_MISSING_ACCEPTED,
            meres::WATCHED_FILTER_MISSING_REASON,
        ),
        (
            "új mappa",
            uj_mappa.to_string_lossy().into_owned(),
            meres::WATCHED_FILTER_NEW_FOLDER_ACCEPTED,
            meres::WATCHED_FILTER_NEW_FOLDER_REASON,
        ),
        (
            "ismételt új mappa",
            uj_mappa.to_string_lossy().into_owned(),
            meres::WATCHED_FILTER_REPEAT_ACCEPTED,
            meres::WATCHED_FILTER_REPEAT_REASON,
        ),
    ];
    let windows_e = cfg!(windows);
    for (nev, ut, vart_felvett, vart_ok) in esetek {
        let elotte = pr_scan::watched::read_watched_folders(
            &std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?,
        )
        .map_err(|hiba| hiba.to_string())?;
        let ok = figyelt_mappa_elutasitasa(&ut, &figyelt_kulcsok(&elotte, windows_e), windows_e);
        figyelt_mappak_mentese(&fo_gyoker, &gyorstar, std::slice::from_ref(&ut))?;
        let utana = pr_scan::watched::read_watched_folders(
            &std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?,
        )
        .map_err(|hiba| hiba.to_string())?;
        assert_eq!(utana.len() > elotte.len(), vart_felvett, "{nev}: felvétel");
        assert_eq!(ok.unwrap_or(""), vart_ok, "{nev}: elutasítás oka");
    }
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn atvetel_nelkul_meglevo_figyelt_fajlnek_megorizi_a_fo_gyokeret() -> Result<(), String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("picarust-watched-fo-gyoker-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    let fo_gyoker = gyoker.join("keptar");
    let gyorstar = gyoker.join("gyorstar");
    std::fs::create_dir_all(&fo_gyoker).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    let atvett = gyoker.join("atvett");
    std::fs::create_dir_all(&atvett).map_err(|hiba| hiba.to_string())?;

    figyelt_mappak_mentese(
        &fo_gyoker,
        &gyorstar,
        &[atvett.to_string_lossy().into_owned()],
    )?;

    let mentett =
        std::fs::read(gyorstar.join("watchedfolders.txt")).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        pr_scan::watched::read_watched_folders(&mentett).map_err(|hiba| hiba.to_string())?,
        vec![fo_gyoker.to_string_lossy(), atvett.to_string_lossy()]
    );
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn ures_watched_fajl_mentesekor_nem_kerul_vissza_a_fo_gyoker() -> Result<(), String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("picarust-watched-ures-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    let fo_gyoker = gyoker.join("keptar");
    let gyorstar = gyoker.join("gyorstar");
    let uj = gyoker.join("uj");
    std::fs::create_dir_all(&fo_gyoker).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&uj).map_err(|hiba| hiba.to_string())?;
    let fajl = gyorstar.join("watchedfolders.txt");
    std::fs::write(&fajl, []).map_err(|hiba| hiba.to_string())?;

    figyelt_mappak_mentese(&fo_gyoker, &gyorstar, &[uj.to_string_lossy().into_owned()])?;

    let mentett = std::fs::read(&fajl).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        pr_scan::watched::read_watched_folders(&mentett).map_err(|hiba| hiba.to_string())?,
        vec![uj.to_string_lossy()],
        "a létező, üres fájl az üres gyűjteményt jelenti, nem hiányzó fájlt"
    );
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_felderites_koveti_a_konyvtari_szimbolikus_linket() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("picarust-picasa-symlink-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    let cel = gyoker.join("eredeti");
    let link = gyoker.join("Google");
    std::fs::create_dir_all(cel.join("Picasa2")).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(cel.join("Picasa2Albums")).map_err(|hiba| hiba.to_string())?;
    symlink(&cel, &link).map_err(|hiba| hiba.to_string())?;

    let telepitesek = crate::picasa_atvetel::felderit_telepiteseket(
        &Fajlrendszer,
        &KeresesiKornyezet {
            kezi_jeloltek: vec![link.to_string_lossy().into_owned()],
            ..KeresesiKornyezet::default()
        },
    );

    assert_eq!(telepitesek.len(), 1);
    assert_eq!(
        telepitesek[0].picasa2_mappa.as_deref(),
        Some(link.join("Picasa2").to_string_lossy().as_ref())
    );
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_windows_mappavalaszto_parancs_betolti_a_winforms_tipust() {
    let parancs = windows_mappavalaszto_parancs("Válassza ki a Picasa2-adatmappát");
    // a mai mappaválasztó nyílik, a régi, fás ablak csak a hibája után (#1206)
    assert!(
        parancs.find("::Valassz(") < parancs.find("Add-Type -AssemblyName System.Windows.Forms;")
    );
    assert!(parancs.contains("UTF8Encoding"), "az ékezetes út elveszne");
    assert!(parancs.contains("FolderBrowserDialog"));
    assert!(parancs.contains("Válassza ki a Picasa2-adatmappát"));
}

/// A windowsos mappaválasztó a kapott kezdőmappából indul; az útvonal környezeti változóban
/// megy át, a parancs szövegébe nem kerül.
#[test]
fn a_windows_mappavalaszto_a_kornyezeti_valtozoban_kapott_mappabol_indul() {
    let parancs = windows_mappavalaszto_parancs("Célmappa kiválasztása…");
    assert!(
        parancs.contains("kiválasztása…', $env:PICARUST_KIINDULO)"),
        "{parancs}"
    );
    let beallitas = "if($env:PICARUST_KIINDULO){$d.SelectedPath=$env:PICARUST_KIINDULO};";
    let helye = parancs.find(beallitas);
    assert!(helye.is_some(), "{parancs}");
    assert!(helye < parancs.find("$d.ShowDialog()"), "{parancs}");
}

#[test]
fn indulasi_kereses_eredmenye_nem_csereli_le_a_menu_adatablakot() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    let (ki, _be) = std::sync::mpsc::channel();
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);
    let adat = FelderitesiAdat {
        telepitesek: vec![PicasaTelepites {
            cimke: "Teszt".to_string(),
            picasa2_mappa: Some("/minta/Picasa2".to_string()),
            picasa2_albums_mappa: None,
            watched_folders_fajl: None,
        }],
        javaslatok: Vec::new(),
    };

    uzenetet_feldolgoz(
        &app,
        &allapot,
        Uzenet::IndulasiFelderites {
            mar_megvolt: false,
            adat: Some(adat),
        },
        Path::new("."),
        Path::new(".tmp"),
        &ki,
        &|| {},
    );

    assert!(app.get_picasa_dialog_open());
    assert_eq!(app.get_picasa_dialog_mode().as_str(), "adat");
    Ok(())
}

/// Ha az induláskori keresés szála el sem indul, a keresés akkor is lezárul: különben a
/// `keres_fut` örökre igaz marad, és sem új keresés, sem várakoztatott import nem indul.
#[test]
fn az_indulasi_kereses_szalinditasi_hibaja_is_lezarja_a_keresest() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let (ki, be) = std::sync::mpsc::channel();
    let hibazo_indito = |_nev: &str, _munka: Box<dyn FnOnce() + Send>| {
        Err(std::io::Error::other("nincs több szál"))
    };

    szalak::inditsd_indulasi_felderitest_szallal(
        ki.clone(),
        (
            PathBuf::from(".tmp"),
            KeresesiKornyezet::default(),
            UtvonalLekepzes::Azonos,
            None,
        ),
        &hibazo_indito,
    );

    let uzenet = varj_uzenetre(&be)
        .map_err(|hiba| format!("a szálindítási hiba után nem érkezett üzenet: {hiba}"))?;
    assert!(
        matches!(uzenet, Uzenet::IndulasiFelderites { adat: None, .. }),
        "a hibaág nem üres induláskori eredményt küldött"
    );
    let allapot = Rc::new(RefCell::new(Allapot {
        keres_fut: true,
        ..Allapot::default()
    }));
    uzenetet_feldolgoz(
        &app,
        &allapot,
        uzenet,
        Path::new("."),
        Path::new(".tmp"),
        &ki,
        &|| {},
    );
    assert!(
        !allapot.borrow().keres_fut,
        "a keres_fut igaz maradt a sikertelen szálindítás után"
    );
    Ok(())
}

#[test]
fn a_halasztas_utan_keso_indulasi_talalat_nem_nyitja_ujra_az_ajanlatot() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot {
        keres_fut: true,
        ..Allapot::default()
    }));
    let (ki, _be) = std::sync::mpsc::channel();
    kezelok::kezeloket_bekot(
        &app,
        &Kozos {
            allapot: Rc::clone(&allapot),
            ki: ki.clone(),
            fo_gyoker: PathBuf::new(),
            gyorstar: PathBuf::new(),
        },
    );
    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_dialog_open(true);
    picasa_ajanlat_gomb_kattint(&app, true);
    assert!(!app.get_picasa_dialog_open());

    uzenetet_feldolgoz(
        &app,
        &allapot,
        Uzenet::IndulasiFelderites {
            mar_megvolt: false,
            adat: Some(FelderitesiAdat {
                telepitesek: vec![PicasaTelepites {
                    cimke: "Teszt".to_string(),
                    picasa2_mappa: Some("/minta/Picasa2".to_string()),
                    picasa2_albums_mappa: None,
                    watched_folders_fajl: None,
                }],
                javaslatok: Vec::new(),
            }),
        },
        Path::new("."),
        Path::new(".tmp"),
        &ki,
        &|| {},
    );

    assert!(
        !app.get_picasa_dialog_open(),
        "a késői induláskori találat felülírta a Most nem választást"
    );
    Ok(())
}

#[test]
fn a_varakozo_automatikus_import_melle_ero_felismeres_nem_tolti_ki_a_mezot() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot {
        varakozo_automatikus_import: true,
        ..Allapot::default()
    }));
    let (ki, _be) = std::sync::mpsc::channel();
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);
    app.set_picasa_source_folder("".into());

    uzenetet_feldolgoz(
        &app,
        &allapot,
        Uzenet::AdatMappaFelismerve(Some("/minta/Picasa2".to_string())),
        Path::new("."),
        Path::new(".tmp"),
        &ki,
        &|| {},
    );

    assert_eq!(
        app.get_picasa_source_folder().as_str(),
        "",
        "a keresés közben felismert mappa megváltoztatta a már elindított automatikus importot"
    );
    Ok(())
}

#[test]
fn a_most_nem_torli_a_tallozasi_visszajelzest() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    let (ki, _be) = std::sync::mpsc::channel();
    kezelok::kezeloket_bekot(
        &app,
        &Kozos {
            allapot,
            ki,
            fo_gyoker: PathBuf::new(),
            gyorstar: PathBuf::new(),
        },
    );
    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_feedback("A mappaválasztó nem indult el.".into());
    app.set_picasa_discovery_status("Nem találtunk korábbi Picasa-telepítést.".into());
    app.set_picasa_dialog_open(true);

    picasa_ajanlat_gomb_kattint(&app, true);

    assert_eq!(app.get_picasa_feedback().as_str(), "");
    assert_eq!(
        app.get_picasa_statusz_kiirt().as_str(),
        "Nem találtunk korábbi Picasa-telepítést."
    );
    Ok(())
}

fn hibazo_szalindito(_nev: &str, _munka: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
    Err(std::io::Error::other("nincs több szál"))
}

#[test]
fn az_adatimport_szalinditasi_hibaja_uzenetet_ad_es_feloldja_a_gombokat() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    allapot.borrow_mut().adat.futas_beallit(true);
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);
    app.set_picasa_import_running(true);
    let (ki, be) = std::sync::mpsc::channel();

    szalak::inditsd_picasa_adatimportot_szallal(
        ki.clone(),
        crate::picasa_atvetel::Muvelet::AutomatikusAdatAtvetel,
        Vec::new(),
        crate::picasa_atvetel::KeresesiKornyezet::default(),
        Arc::new(|_, _, _| Ok(None)),
        &hibazo_szalindito,
    );
    let uzenet = varj_uzenetre(&be).map_err(|hiba| {
        format!("az adatimport szálindítási hibája nem küldött UI-üzenetet: {hiba}")
    })?;
    uzenetet_feldolgoz(
        &app,
        &allapot,
        uzenet,
        Path::new("."),
        Path::new(".tmp"),
        &ki,
        &|| {},
    );

    assert!(!app.get_picasa_import_running());
    assert!(app.get_picasa_import_headline().contains("nincs több szál"));
    Ok(())
}

#[test]
fn a_tallozas_szalinditasi_hibaja_visszajelzest_ad_a_feluletnek() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    app.set_picasa_dialog_mode("adat".into());
    app.set_picasa_dialog_open(true);
    let (ki, be) = std::sync::mpsc::channel();

    szalak::inditsd_tallozast_szallal(
        ki.clone(),
        TallozasiCel::Adat,
        String::new(),
        "Válassza ki a Picasa2-adatmappát",
        Arc::new(|_, _| Ok(None)),
        &hibazo_szalindito,
    );
    let uzenet = varj_uzenetre(&be).map_err(|hiba| {
        format!("a tallózás szálindítási hibája nem küldött UI-üzenetet: {hiba}")
    })?;
    uzenetet_feldolgoz(
        &app,
        &allapot,
        uzenet,
        Path::new("."),
        Path::new(".tmp"),
        &ki,
        &|| {},
    );

    assert!(app.get_picasa_feedback().contains("nincs több szál"));
    Ok(())
}

#[test]
fn a_figyelt_mappak_mentesenek_szalhibaja_uzenetet_ad_a_feluletnek() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let allapot = Rc::new(RefCell::new(Allapot::default()));
    app.set_picasa_dialog_mode("ajanlat".into());
    let (ki, be) = std::sync::mpsc::channel();

    szalak::inditsd_figyelt_mappak_menteset_szallal(
        ki.clone(),
        PathBuf::from("."),
        PathBuf::from(".tmp"),
        Vec::new(),
        &hibazo_szalindito,
    );
    let uzenet = varj_uzenetre(&be).map_err(|hiba| {
        format!("a figyeltmappa-mentés szálindítási hibája nem küldött UI-üzenetet: {hiba}")
    })?;
    uzenetet_feldolgoz(
        &app,
        &allapot,
        uzenet,
        Path::new("."),
        Path::new(".tmp"),
        &ki,
        &|| {},
    );

    assert!(app.get_picasa_dialog_open());
    assert!(app.get_picasa_feedback().contains("nincs több szál"));
    Ok(())
}

#[test]
fn nyitott_adatablak_bezarasa_utan_megjelenik_a_fuggoben_levo_indulasi_ajanlat(
) -> Result<(), String> {
    use crate::beallitas_tar::BeallitasIro;
    use crate::picasa_atvetel_felulet::segedek::{varj_feltetel, TesztPicasa};

    let minta = TesztPicasa::uj(false)?;
    let iro = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro)),
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );

    // Az induláskori háttérkeresés vége előtt megnyitjuk a Picasa-adatok ablakot.
    app.invoke_picasa_import_requested();
    assert!(app.get_picasa_dialog_open());
    assert_eq!(app.get_picasa_dialog_mode().as_str(), "adat");

    // Megvárjuk, hogy az induláskori keresés feldolgozódjon; az adatablak nyitva marad.
    assert!(
        varj_feltetel(&ablak, || app.get_picasa_javaslatok().row_count() > 0),
        "az induláskori keresés nem töltötte fel a javaslatokat"
    );
    assert!(app.get_picasa_dialog_open());
    assert_eq!(app.get_picasa_dialog_mode().as_str(), "adat");

    // Az adatablak bezárásakor a függőben lévő indulási ajánlatnak meg kell jelennie.
    app.invoke_picasa_bezaras_kerve();
    assert!(
        varj_feltetel(&ablak, || {
            app.get_picasa_dialog_open() && app.get_picasa_dialog_mode().as_str() == "ajanlat"
        }),
        "az adatablak bezárása után sem nyílt meg az induláskori ajánlat"
    );
    assert!(app.get_picasa_javaslatok().row_count() > 0);
    iro.kivar();
    assert!(
        std::fs::read_to_string(minta.gyorstar.join("beallitasok.ini"))
            .is_ok_and(|tartalom| tartalom.contains("discovery/startupOfferDone=true")),
        "a megjelenített indulási ajánlat után a jelző nem került mentésre"
    );
    Ok(())
}

#[test]
fn nyitott_adatablak_alatt_elmaradt_ajanlat_ujrainditaskor_meg_mindig_megjelenik(
) -> Result<(), String> {
    use crate::beallitas_tar::BeallitasIro;
    use crate::picasa_atvetel_felulet::segedek::{varj_feltetel, TesztPicasa};

    let minta = TesztPicasa::uj(false)?;
    let iro = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let (ablak, app) = probaablak()?;
    let picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro)),
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );
    app.invoke_picasa_import_requested();
    assert!(varj_feltetel(&ablak, || {
        app.get_picasa_javaslatok().row_count() > 0
    }));
    iro.kivar();
    assert!(
        !std::fs::read_to_string(minta.gyorstar.join("beallitasok.ini"))
            .is_ok_and(|tartalom| tartalom.contains("discovery/startupOfferDone=true")),
        "a meg nem jelent ajánlat mellett is mentésre került a startupOfferDone jelző"
    );
    drop(picasa);
    drop(app);
    drop(iro);

    // A felhasználó bezárta a programot az adatablak bezárása nélkül: a következő
    // indításkor az ajánlatnak továbbra is meg kell jelennie.
    let iro2 = Rc::new(BeallitasIro::indit(minta.gyorstar.clone()));
    let app2 = AppWindow::new().map_err(|h| h.to_string())?;
    let _picasa2 = teszthez_bekot(
        &app2,
        minta.gyorstar.clone(),
        Some(Rc::clone(&iro2)),
        minta.kornyezet(),
        UtvonalLekepzes::Azonos,
    );
    assert!(
        varj_feltetel(&ablak, || {
            app2.get_picasa_dialog_open() && app2.get_picasa_dialog_mode().as_str() == "ajanlat"
        }),
        "a nyitott adatablak miatt elmaradt ajánlat a következő indításkor sem jött fel"
    );
    Ok(())
}
