//! A #602 üres albumának valódi Fájl menüútja és PicasaPy-képpróbája.

use super::*;
use crate::felulet_generalt::KeresoAllapot;
use crate::{MappaElem, MenuAllapot};
use pr_index::Index;
use slint::platform::Key;
use slint::{ModelRc, VecModel};

fn uj_album_mentesi_hiba(
    proba: &mut Proba,
    mappa: Option<PathBuf>,
    sorok_elotte: usize,
) -> Result<(), String> {
    if let Some(mappa) = mappa {
        proba
            .app
            .set_mappak(ModelRc::new(VecModel::from(vec![MappaElem {
                nev: "mappa".into(),
                db: 0,
                fajta: "folder".into(),
                ut: mappa.to_string_lossy().as_ref().into(),
                ..MappaElem::default()
            }])));
        proba.app.set_aktiv_mappa(0);
    } else {
        proba.app.set_mappak(ModelRc::new(VecModel::default()));
        proba.app.set_aktiv_mappa(-1);
    }
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileNewAlbum".into());
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<AthelyezesAllapot>().get_lap(),
        AthelyezesLap::UjMappa,
        "a Fájl > Új album menüpontnak mappa nélkül is meg kell nyitnia a párbeszédet"
    );
    let return_key: SharedString = Key::Return.into();
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: return_key.clone(),
    });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: return_key });

    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while proba.app.global::<HibasavAllapot>().get_szoveg().is_empty() {
        if std::time::Instant::now() > hatarido {
            return Err("a mappa nélküli albummentéshez nem jelent meg hiba".to_owned());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        proba.kezelo.utem(&proba.app);
    }
    assert_eq!(
        proba.app.global::<HibasavAllapot>().get_szoveg().as_str(),
        "Az albumot indexelt képmappába kell menteni."
    );
    assert!(proba.app.get_aktiv_album().is_empty());
    assert_eq!(proba.app.get_albumok().row_count(), sorok_elotte);
    Ok(())
}

#[test]
fn local_empty_album_602_mappa_nelkul_es_indexen_kivuli_mappaba_mentes_hibat_ad(
) -> Result<(), String> {
    let gyorstar = ideiglenes_mappa("mentesi-hiba-profil")?;
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    drop(Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?);
    let mappa = ideiglenes_mappa("mentesi-hiba-mappa")?;
    let mut proba = Proba::uj_gyorstarral(680, gyorstar.to_path_buf())?;
    proba.app.set_albumok(ModelRc::from(std::rc::Rc::clone(
        &proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
    )));
    crate::menusor_felulet::bekot(&proba.app);
    let sorok_elotte = proba.app.get_albumok().row_count();
    uj_album_mentesi_hiba(&mut proba, None, sorok_elotte)?;
    proba
        .app
        .global::<HibasavAllapot>()
        .set_szoveg(Default::default());
    uj_album_mentesi_hiba(&mut proba, Some(mappa.to_path_buf()), sorok_elotte)
}

#[test]
fn local_empty_album_602_app_file_menu_az_indexbe_ment_es_az_inihez_nem_nyul() -> Result<(), String>
{
    let mappa = ideiglenes_mappa("index-mappa")?;
    let gyorstar = ideiglenes_mappa("index-profil")?;
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let index_mappa = pr_scan::Mappa {
        ut: mappa.to_path_buf(),
        nev: "mappa".to_owned(),
        fotok: Vec::new(),
    };
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(std::slice::from_ref(&index_mappa))
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    let ini_ut = mappa.join(".picasa.ini");
    let ini_elotte = std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?;

    let mut proba = Proba::uj_gyorstarral(680, gyorstar.to_path_buf())?;
    proba
        .app
        .set_mappak(ModelRc::new(VecModel::from(vec![MappaElem {
            nev: "mappa".into(),
            db: 1,
            fajta: "folder".into(),
            ut: mappa.to_string_lossy().as_ref().into(),
            ..MappaElem::default()
        }])));
    proba.app.set_aktiv_mappa(0);
    proba.app.set_albumok(ModelRc::from(std::rc::Rc::clone(
        &proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
    )));
    crate::menusor_felulet::bekot(&proba.app);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileNewAlbum".into());
    proba.kezelo.utem(&proba.app);
    rajzol(&proba);
    let return_key: SharedString = Key::Return.into();
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: return_key.clone(),
    });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: return_key });

    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while proba.app.get_aktiv_album().is_empty() {
        if std::time::Instant::now() > hatarido {
            return Err("a menüből készített üres album nem nyílt meg".to_owned());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        proba.kezelo.utem(&proba.app);
    }

    assert_eq!(
        std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?,
        ini_elotte
    );
    let token = proba.app.get_aktiv_album().to_string();
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    let albumok = index
        .album_mappa_adatok(&[index_mappa])
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        albumok[0]
            .albumok
            .iter()
            .map(|album| (album.token.as_str(), album.nev.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("regi", Some("Regi album")),
            (token.as_str(), Some("Névtelen"))
        ]
    );
    assert!(proba.kezelo.allapot.borrow().fotok.is_empty());
    Ok(())
}

#[test]
fn a_fajl_menu_uj_albumja_ures_albumot_ir_az_indexbe() -> Result<(), String> {
    let mappa = ideiglenes_mappa("ui")?;
    let gyorstar = ideiglenes_mappa("ui-index")?;
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let index_mappa = pr_scan::Mappa {
        ut: mappa.to_path_buf(),
        nev: "mappa".to_owned(),
        fotok: Vec::new(),
    };
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(std::slice::from_ref(&index_mappa))
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    let ini_ut = mappa.join(".picasa.ini");
    let ini_elotte = std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?;
    let mut proba = Proba::uj_gyorstarral(680, gyorstar.to_path_buf())?;
    proba
        .app
        .set_mappak(ModelRc::new(VecModel::from(vec![MappaElem {
            nev: "mappa".into(),
            db: 1,
            fajta: "folder".into(),
            ut: mappa.to_string_lossy().as_ref().into(),
            ..MappaElem::default()
        }])));
    proba.app.set_aktiv_mappa(0);
    // az albumok listája is az ablakhoz kötve, ahogy induláskor
    proba.app.set_albumok(ModelRc::from(std::rc::Rc::clone(
        &proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
    )));
    crate::menusor_felulet::bekot(&proba.app);
    proba.ablak.set_size(slint::PhysicalSize::new(1000, 675));
    let elmozdulas = parbeszed_elmozdulas(675);
    // aktív keresés mellett készül az album: megnyitáskor törlődik
    proba.kezelo.keress(&proba.app, "nyár");
    rajzol(&proba);

    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileNewAlbum".into());
    proba.kezelo.utem(&proba.app);
    rajzol(&proba);
    proba.kezelo.utem(&proba.app);
    {
        let mezok = proba.app.global::<UjMappaAllapot>();
        assert_eq!(
            proba.app.global::<AthelyezesAllapot>().get_lap(),
            AthelyezesLap::UjMappa
        );
        assert!(mezok.get_album_mod());
        assert_eq!(mezok.get_nev(), "Névtelen");
        assert!(uj_mappa::datum_iso(&mezok.get_datum()).is_some_and(|iso| !iso.is_empty()));
    }

    kattint(&mut proba, 614.0, 264.0 + elmozdulas);
    assert_eq!(proba.app.global::<UjMappaAllapot>().get_datum(), "");
    proba
        .app
        .global::<UjMappaAllapot>()
        .set_datum("2026. 12. 19.".into());

    kattint(&mut proba, 606.0, 231.0 + elmozdulas);
    let ctrl: SharedString = Key::Control.into();
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    gepel(&mut proba, "a");
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    gepel(&mut proba, "Teszt album");
    kattint(&mut proba, 606.0, 350.0 + elmozdulas);
    gepel(&mut proba, "Budapest");
    kattint(&mut proba, 606.0, 402.0 + elmozdulas);
    gepel(&mut proba, "Proba leiras");
    kattint(&mut proba, 644.0, 472.0 + elmozdulas);

    // #602: az OK után az új album sora is látszik a bal oldalon, a
    // csillagos képek sora után, nulla képpel, és megnyílik üres
    // rácsban, kijelölés nélkül
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while proba.app.get_aktiv_album().is_empty() {
        if std::time::Instant::now() > hatarido {
            return Err("az új album nem nyílt meg".to_owned());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        proba.kezelo.utem(&proba.app);
    }
    rajzol(&proba);
    assert_eq!(
        std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?,
        ini_elotte
    );
    let token = proba.app.get_aktiv_album().to_string();
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    let albumok = index
        .album_mappa_adatok(std::slice::from_ref(&index_mappa))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        albumok[0]
            .albumok
            .iter()
            .map(|album| (album.token.as_str(), album.nev.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("regi", Some("Regi album")),
            (token.as_str(), Some("Teszt album"))
        ]
    );
    let sorok: Vec<(String, i32)> = (0..proba.app.get_albumok().row_count())
        .filter_map(|i| proba.app.get_albumok().row_data(i))
        .map(|elem| (elem.nev.to_string(), elem.db))
        .collect();
    assert_eq!(
        sorok,
        [
            ("Csillagozott képek".to_owned(), 0),
            ("Teszt album".to_owned(), 0)
        ]
    );
    let azonosito = token;
    assert_eq!(proba.app.get_aktiv_album().as_str(), azonosito);
    assert!(proba.kezelo.allapot.borrow().fotok.is_empty());
    assert!(!proba.app.get_van_kijeloles());
    assert_eq!(
        proba.app.global::<KeresoAllapot>().get_szoveg(),
        "",
        "az album megnyitása nem törölte a keresést"
    );

    proba.ablak.set_size(slint::PhysicalSize::new(1000, 680));
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileNewAlbum".into());
    proba.kezelo.utem(&proba.app);
    rajzol(&proba);
    let esc: SharedString = Key::Escape.into();
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: esc.clone() });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: esc });
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<AthelyezesAllapot>().get_lap(),
        AthelyezesLap::Nincs
    );
    assert_eq!(
        std::fs::read(&ini_ut).map_err(|hiba| hiba.to_string())?,
        ini_elotte
    );
    // a Mégse (Esc) a nézetet sem változtatja: ugyanaz az album marad
    // nyitva, és nem kerül új sor a bal oldalra
    assert_eq!(proba.app.get_aktiv_album().as_str(), azonosito);
    assert_eq!(proba.app.get_albumok().row_count(), 2);

    // Üres névvel és üres dátummal is jön létre album: a sor neve
    // "Album <azonosító eleje>", a sor a névvel bíró albumok után áll,
    // és megnyílik. A sor az index újranyitása után is megmarad.
    proba.ablak.set_size(slint::PhysicalSize::new(1000, 685));
    let elmozdulas = parbeszed_elmozdulas(685);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileNewAlbum".into());
    proba.kezelo.utem(&proba.app);
    rajzol(&proba);
    kattint(&mut proba, 606.0, 231.0 + elmozdulas);
    let ctrl: SharedString = Key::Control.into();
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    gepel(&mut proba, "a");
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    let torles: SharedString = Key::Backspace.into();
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: torles });
    assert_eq!(proba.app.global::<UjMappaAllapot>().get_nev(), "");
    kattint(&mut proba, 614.0, 264.0 + elmozdulas);
    assert_eq!(proba.app.global::<UjMappaAllapot>().get_datum(), "");
    kattint(&mut proba, 644.0, 472.0 + elmozdulas);
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while proba.app.get_albumok().row_count() < 3 {
        if std::time::Instant::now() > hatarido {
            return Err("az üres nevű album nem jelent meg".to_owned());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        proba.kezelo.utem(&proba.app);
    }
    let utolso = proba
        .app
        .get_albumok()
        .row_data(2)
        .ok_or("nincs harmadik sor")?;
    assert!(utolso.nev.starts_with("Album "), "{}", utolso.nev);
    assert_eq!(proba.app.get_aktiv_album().as_str(), utolso.token.as_str());
    // Az index újranyitása is látja a sort: üres név és üres dátum mellett sem tűnik el.
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    let albumok = index
        .album_mappa_adatok(&[index_mappa])
        .map_err(|hiba| hiba.to_string())?;
    let azonositok: Vec<_> = albumok[0]
        .albumok
        .iter()
        .map(|album| album.token.as_str())
        .collect();
    assert!(
        azonositok.contains(&utolso.token.as_str()),
        "{azonositok:?}"
    );
    Ok(())
}

#[test]
fn az_uj_album_az_indexbe_ment_ha_az_ini_nem_irhato() -> Result<(), String> {
    // Az üres album az indexbe kerül, ezért az ini útvonalának nem írhatósága nem akadály.
    let mappa = ideiglenes_mappa("hiba")?;
    let gyorstar = ideiglenes_mappa("hiba-index")?;
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    let index_mappa = pr_scan::Mappa {
        ut: mappa.to_path_buf(),
        nev: "mappa".to_owned(),
        fotok: Vec::new(),
    };
    let mut index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(std::slice::from_ref(&index_mappa))
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    std::fs::remove_file(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    std::fs::create_dir(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    let mut proba = Proba::uj_gyorstarral(680, gyorstar.to_path_buf())?;
    proba
        .app
        .set_mappak(ModelRc::new(VecModel::from(vec![MappaElem {
            nev: "mappa".into(),
            db: 1,
            fajta: "folder".into(),
            ut: mappa.to_string_lossy().as_ref().into(),
            ..MappaElem::default()
        }])));
    proba.app.set_aktiv_mappa(0);
    proba.app.set_albumok(ModelRc::from(std::rc::Rc::clone(
        &proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
    )));
    crate::menusor_felulet::bekot(&proba.app);
    rajzol(&proba);
    let sorok_elotte = proba.app.get_albumok().row_count();

    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileNewAlbum".into());
    proba.kezelo.utem(&proba.app);
    rajzol(&proba);
    let return_key: SharedString = Key::Return.into();
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: return_key.clone(),
    });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: return_key });

    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while proba.app.get_aktiv_album().is_empty() {
        if std::time::Instant::now() > hatarido {
            return Err(
                "az ini írhatatlansága mellett sem nyílt meg az indexbe mentett album".to_owned(),
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        proba.kezelo.utem(&proba.app);
    }
    assert_eq!(proba.app.global::<HibasavAllapot>().get_szoveg(), "");
    assert_eq!(proba.app.get_albumok().row_count(), sorok_elotte + 1);
    assert!(mappa.join(".picasa.ini").is_dir());
    let token = proba.app.get_aktiv_album().to_string();
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    let albumok = index
        .album_mappa_adatok(&[index_mappa])
        .map_err(|hiba| hiba.to_string())?;
    assert!(albumok[0].albumok.iter().any(|album| album.token == token));
    Ok(())
}

#[test]
#[cfg(unix)]
fn az_uj_album_ablaka_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let proba = Proba::uj(680)?;
    proba.app.global::<UjMappaAllapot>().set_album_mod(true);
    AthelyezesKezelo::default().uj_mappa_nyitas(
        &proba.app,
        vec![PathBuf::from("/kepek/forras/kep-0.jpg")],
        Some("2026-12-22T10:00:00"),
        "2026-12-22",
    );
    let minta_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-album-tulajdonsagok/album-tulajdonsagok.png",
    )?;
    let minta = image::open(minta_ut)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let meres_mappa = ideiglenes_mappa("album-kepernyokep")?;
    let mut hibak = String::new();
    for magassag in [675_u32, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        proba.ablak.request_redraw();
        slint::platform::update_timers_and_animations();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * magassag as usize];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        let kep = image::RgbImage::from_raw(1000, magassag, nyers).ok_or("hibas puffer")?;
        let dialog_y = ((magassag as f32 - 315.0) / 2.0).round() as i32;
        let eltol = dialog_y - 183;
        for (allapot, x, y, szel, mag) in [
            // a cím és a dátumsor teljes szélességben: a felirat, a mező, a naptárikon és az
            // Automatikus dátum gomb is a mért területben van
            ("uj-album-cim", 209, 186, 200, 22),
            ("uj-album-nev", 212, 218, 569, 26),
            ("uj-album-datum", 212, 252, 569, 26),
            ("uj-album-zene", 212, 286, 569, 46),
            ("uj-album-hely", 212, 338, 569, 26),
            ("uj-album-leiras", 312, 370, 469, 64),
            ("uj-album-ok", 602, 460, 85, 24),
            ("uj-album-megse", 694, 460, 85, 24),
        ] {
            let rust_y = (y as i32 + eltol) as u32;
            let rust_ut = meres_mappa.join(format!("{allapot}-{magassag}-rust.png"));
            let picasapy_ut = meres_mappa.join(format!("{allapot}-{magassag}-picasapy.png"));
            image::imageops::crop_imm(&kep, x, rust_y, szel, mag)
                .to_image()
                .save(&rust_ut)
                .map_err(|hiba| hiba.to_string())?;
            image::imageops::crop_imm(&minta, x, y, szel, mag)
                .to_image()
                .save(&picasapy_ut)
                .map_err(|hiba| hiba.to_string())?;
            let elteres = crate::kepernyokep::png_osszevetese(&rust_ut, &picasapy_ut, 64)?;
            let sor = format!(
                "FELULETHUSEG: {allapot}-{magassag} terulet={x},{rust_y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
                elteres.eltero_pixel, elteres.osszes_pixel
            );
            std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
                .map_err(|h| h.to_string())?;
            if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
                hibak.push_str(&sor);
            }
        }
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak)
    }
}
