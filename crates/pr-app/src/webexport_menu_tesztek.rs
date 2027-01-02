//! A weboldal-export három menüpontja valódi egérkattintással (#991): a menüsoré és a mappasor
//! helyi menüjéé a megfelelő forrással kéri a párbeszédet.

use super::*;
use crate::WebExportAllapot;

type Keresek = Rc<RefCell<Vec<(bool, String)>>>;

/// A párbeszéd megnyitása helyett feljegyzi a kérést.
fn figyel(proba: &Proba) -> Keresek {
    let keresek = Keresek::default();
    let jegyzet = Rc::clone(&keresek);
    proba
        .app
        .global::<WebExportAllapot>()
        .on_nyitas_kerve(move |ftp, forras| jegyzet.borrow_mut().push((ftp, forras.into())));
    keresek
}

#[test]
fn a_mappa_menu_webexport_sora_a_megnyitott_mappat_keri_991() -> Result<(), String> {
    let proba = Proba::uj()?;
    let keresek = figyel(&proba);
    let sorok = proba.menut_nyit(3)?;
    proba.sorra_kattint(&proba.keresd(&sorok, "menuFolderWebExport")?);
    assert_eq!(*keresek.borrow(), [(false, String::new())]);
    assert_eq!(proba.nyitott(), -1, "a menü nyitva maradt");
    Ok(())
}

#[test]
fn a_mappasor_webexport_sora_a_jobb_gombbal_valasztott_mappat_keri_991() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let mappak = helyi.proba.app.get_mappak();
    let mut celzott = mappak.row_data(1).ok_or("hiányzik a második mappa")?;
    celzott.ut = "/kepek/ketto".into();
    mappak.set_row_data(1, celzott);
    let keresek = figyel(&helyi.proba);
    let sorok = helyi.menut_nyit(helyi.mappasor_kozepe(1))?;
    helyi.sorra_kattint(&sorok, "folderMenuExportAsHtml")?;
    assert_eq!(
        *keresek.borrow(),
        [(false, "folder:/kepek/ketto".to_owned())]
    );
    assert!(!helyi.nyitva(), "a helyi menü nyitva maradt");
    Ok(())
}

#[test]
fn az_eszkozok_kiserleti_ftp_sora_kozzetetelt_ker_991() -> Result<(), String> {
    let proba = Proba::uj()?;
    let keresek = figyel(&proba);
    let sorok = proba.menut_nyit(6)?;
    let kiserleti = proba.keresd(&sorok, "menuToolsExperimental")?;
    let alpanel = proba.tetel(kiserleti.panel, kiserleti.sor)?.almenu;
    proba.sorra_kattint(&kiserleti);
    let alsorok = proba.panel_sorai(alpanel);
    proba.sorra_kattint(&proba.keresd(&alsorok, "menuToolsPublishFtp")?);
    // Windowson nincs kulcstár-kötés: a szürke sorra kattintás semmit nem kér
    let vart: &[(bool, String)] = if cfg!(windows) {
        &[]
    } else {
        &[(true, String::new())]
    };
    assert_eq!(keresek.borrow().as_slice(), vart);
    Ok(())
}

#[test]
fn menukattintastol_az_elkeszult_oldalig_egyben_991() -> Result<(), String> {
    struct MappaOr(std::path::PathBuf);
    impl Drop for MappaOr {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    let proba = Proba::uj()?;
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let gyoker = MappaOr(std::env::temp_dir().join(format!("picasapy-menu-e2e-{ns}")));
    let keptar = gyoker.0.join("keptar").join("2024-nyar");
    let cel = gyoker.0.join("weboldal");
    std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
    let kep_ut = keptar.join("foto.jpg");
    image::RgbImage::from_pixel(320, 240, image::Rgb([40, 120, 200]))
        .save(&kep_ut)
        .map_err(|h| h.to_string())?;
    let meret = std::fs::metadata(&kep_ut).map_err(|h| h.to_string())?.len();

    let mut allapot =
        crate::racsmodell::Allapot::uj(4, std::sync::Arc::new(crate::feladat::Sorban::uj()));
    allapot.hozzaad(
        crate::tipusok::Mappa {
            ut: keptar.clone(),
            nev: "2024-nyar".to_owned(),
            fotok: vec![crate::tipusok::Foto {
                ut: kep_ut,
                meret,
                mtime_ns: 1,
            }],
        },
        1,
    );
    proba
        .app
        .set_mappak(ModelRc::new(VecModel::from(vec![MappaElem {
            nev: "2024-nyar".into(),
            ut: keptar.to_string_lossy().into_owned().into(),
            db: 1,
            fajta: "folder".into(),
            ..MappaElem::default()
        }])));
    proba.app.set_aktiv_mappa(0);

    let valasztott = cel.clone();
    let vez = crate::webexport_felulet::bekot(
        &proba.app,
        Rc::new(RefCell::new(allapot)),
        None,
        crate::webexport_felulet::WebExportKornyezet {
            mappa_valaszto: std::sync::Arc::new(move |_, _| Ok(Some(valasztott.clone()))),
            ..crate::webexport_felulet::WebExportKornyezet::default()
        },
    );

    let sorok = proba.menut_nyit(3)?;
    proba.sorra_kattint(&proba.keresd(&sorok, "menuFolderWebExport")?);

    let var = |feltetel: &dyn Fn(&crate::AppWindow) -> bool| -> Result<(), String> {
        let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < hatarido {
            slint::platform::update_timers_and_animations();
            vez.utem_most(&proba.app);
            proba.rajz();
            if feltetel(&proba.app) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Err("időtúllépés a teljes webexport menüpróbában".to_owned())
    };

    var(&|a| a.global::<WebExportAllapot>().get_nyitva())?;
    let f = proba.app.global::<WebExportAllapot>();
    let (lx, ly) = (f.get_lap_x(), f.get_lap_y());
    proba.kattint(lx + 710.0, ly + 157.0); // Tallózás…
    var(&|a| a.global::<WebExportAllapot>().get_celmappa().as_str() == cel.to_string_lossy())?;
    proba.kattint(lx + 643.0, ly + 494.0); // Exportálás
    var(&|a| {
        !a.global::<WebExportAllapot>().get_kesz_mappa().is_empty()
            || !a.global::<WebExportAllapot>().get_hiba_uzenet().is_empty()
    })?;

    assert_eq!(f.get_hiba_uzenet().as_str(), "");
    assert!(cel.join("index.html").is_file());
    assert!(cel.join("index0.html").is_file());
    assert!(cel.join("thumbnail").join("foto.jpg").is_file());
    assert!(cel.join("image").join("foto.jpg").is_file());
    Ok(())
}
