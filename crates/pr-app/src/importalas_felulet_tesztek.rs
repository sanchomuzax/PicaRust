//! Az importálás panel felületi és végrehajtási próbái (#629).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};

use crate::felulet::felulet_indulo::InduloAllapot;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::ImportalasAllapot;
use crate::importalas::{Elnevezes, Forras, MasolasUtan, Meghajto};
use crate::mappalista_nezet::TaroltErtek;
use crate::menusor_felulet::{tetel_parancsa, Parancs};
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;
use crate::racsmodell::Allapot;
use crate::MenuAllapot;

pub(super) type Eredmeny = Result<(), String>;

pub(super) struct IdeiglenesMappa(pub(super) PathBuf);

impl IdeiglenesMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let egyedi = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let gyoker = std::env::temp_dir().join(format!("picarust-imp-{nev}-{egyedi}"));
        fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
        // a könyvtár a feloldott utakat adja; a Windows ideiglenes mappája lehet rövid nevű
        Ok(Self(feloldott_utvonal(&gyoker)))
    }
}

impl Drop for IdeiglenesMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn ment_jpg(ut: &Path, szel: u32, mag: u32, szin: [u8; 3]) -> Eredmeny {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
    }
    let kep = RgbImage::from_pixel(szel, mag, Rgb(szin));
    kep.save(ut).map_err(|e| e.to_string())
}

pub(super) fn varj(proba: &mut Proba, mit: &str, feltetel: impl Fn(&Proba) -> bool) -> Eredmeny {
    let veg = Instant::now() + Duration::from_secs(20);
    while !feltetel(proba) {
        if Instant::now() > veg {
            return Err(format!("időtúllépés: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(15));
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
    Ok(())
}

pub(super) fn kattint(proba: &mut Proba, x: f32, y: f32) {
    let hely = LogicalPosition::new(x, y);
    proba
        .ablak
        .dispatch_event(WindowEvent::PointerMoved { position: hely });
    proba.ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Left,
    });
    proba.ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: PointerEventButton::Left,
    });
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
}

pub(super) fn billentyu(proba: &mut Proba, szoveg: impl Into<slint::SharedString>, ctrl: bool) {
    let szoveg = szoveg.into();
    let ctrl_key: slint::SharedString = Key::Control.into();
    if ctrl {
        proba.ablak.dispatch_event(WindowEvent::KeyPressed {
            text: ctrl_key.clone(),
        });
    }
    proba.ablak.dispatch_event(WindowEvent::KeyPressed {
        text: szoveg.clone(),
    });
    proba
        .ablak
        .dispatch_event(WindowEvent::KeyReleased { text: szoveg });
    if ctrl {
        proba
            .ablak
            .dispatch_event(WindowEvent::KeyReleased { text: ctrl_key });
    }
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
}

pub(super) fn fajl_rendszer_proba(
    nev: &str,
) -> Result<(IdeiglenesMappa, PathBuf, PathBuf, Proba), String> {
    let tar = IdeiglenesMappa::uj(nev)?;
    let keptar = tar.0.join("keptar");
    let gyorstar = tar.0.join("gyorstar");
    fs::create_dir_all(&keptar).map_err(|e| e.to_string())?;
    fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
    ment_jpg(
        &keptar.join("Album1").join("dup1.jpg"),
        240,
        180,
        [40, 100, 170],
    )?;

    let mut proba = Proba::uj(800)?;
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&keptar), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    proba.kezelo.importalas.teszthez_beallit(
        keptar.clone(),
        Some(gyorstar.clone()),
        None,
        None,
        None,
        Some(Arc::new(Vec::new)),
    );
    Ok((tar, keptar, gyorstar, proba))
}

#[test]
fn a_fajl_menu_importalas_parancsa_bekotott() {
    assert_eq!(
        tetel_parancsa("menuFileImportFrom"),
        Some(Parancs::Importalas)
    );
}

#[test]
fn az_eszkoztar_gomb_a_menupont_es_ctrl_m_megnyitja_esc_es_megse_bezarja() -> Eredmeny {
    let (_tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("nyitas-zaras")?;
    // a gombok helye az 1013 képpont széles ablakra szól (`geometria.txt`)
    proba.ablak.set_size(slint::PhysicalSize::new(1013, 800));
    assert!(!proba.app.global::<ImportalasAllapot>().get_nyitva());

    // Eszköztár Importálás gomb: x=6..117, y=38..60
    kattint(&mut proba, 61.0, 49.0);
    assert!(proba.app.global::<ImportalasAllapot>().get_nyitva());
    assert_eq!(
        proba
            .app
            .global::<ImportalasAllapot>()
            .get_forras_utvonal()
            .as_str(),
        "(nincs kiválasztva)"
    );

    // Escape bezárja
    billentyu(&mut proba, Key::Escape, false);
    assert!(!proba.app.global::<ImportalasAllapot>().get_nyitva());

    // Fájl menü sora (menuFileImportFrom) megnyitja
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valasztva("menuFileImportFrom".into());
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
    assert!(proba.app.global::<ImportalasAllapot>().get_nyitva());

    // A kirajzolt Bezárás gomb (üres panelen 938,652 65x29) bezárja a panelt
    kattint(&mut proba, 970.0, 666.0);
    assert!(!proba.app.global::<ImportalasAllapot>().get_nyitva());

    // A Ctrl+M a könyvtárnézetben nyitja meg; a nézőben nem él (`Hatokor::Racs`).
    proba.app.set_nezo_nyitva(true);
    billentyu(&mut proba, "m", true);
    assert!(!proba.app.global::<ImportalasAllapot>().get_nyitva());

    proba.app.set_nezo_nyitva(false);
    billentyu(&mut proba, "m", true);
    assert!(proba.app.global::<ImportalasAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn forras_beolvasas_belyegkepek_lapozas_es_kizaras_valodi_fajlokon() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("beolvasas")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::copy(
        keptar.join("Album1").join("dup1.jpg"),
        forras.join("dup1.jpg"),
    )
    .or_else(|_| {
        fs::create_dir_all(&forras)?;
        fs::copy(
            keptar.join("Album1").join("dup1.jpg"),
            forras.join("dup1.jpg"),
        )
    })
    .map_err(|e| e.to_string())?;
    ment_jpg(&forras.join("uj1.jpg"), 240, 180, [190, 45, 45])?;
    ment_jpg(&forras.join("uj2.jpg"), 180, 240, [45, 160, 65])?;
    fs::write(forras.join("jegyzet.txt"), b"idegen").map_err(|e| e.to_string())?;

    let forras_val = forras.clone();
    let cel_val = cel.clone();
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        Some(Arc::new(move |_, _| Ok(Some(forras_val.clone())))),
        None,
        Some(Arc::new(move |_, _| Ok(Some(cel_val.clone())))),
        Some(Arc::new(Vec::new)),
    );

    // a gombok helye az 1013 képpont széles ablakra szól (`geometria.txt`)
    proba.ablak.set_size(slint::PhysicalSize::new(1013, 800));
    kattint(&mut proba, 61.0, 49.0);
    varj(&mut proba, "importalas nyitas betoltve", |p| {
        p.app.global::<ImportalasAllapot>().get_nyitva()
    })?;
    // a forrás "Tallózás…" gombja (929,99 74x29), majd a menü "Mappa…" sora
    kattint(&mut proba, 966.0, 113.0);
    kattint(&mut proba, 939.0, 142.0);
    varj(&mut proba, "forras beolvasva belyegkepekkel", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_beolvasas_fut()
            && g.get_talalt_db() == 3
            && g.get_van_nagy_kep()
            && g.get_kepek().row_data(0).is_some_and(|e| e.van_belyeg)
    })?;

    let imp = proba.app.global::<ImportalasAllapot>();
    assert_eq!(imp.get_masodpeldany_db(), 1);
    assert_eq!(imp.get_bevont_db(), 2);
    assert_eq!(imp.get_aktualis_index(), 0);

    // Lapozás a kirajzolt › (979,275 24x29) és ‹ (947,275 24x29) gombbal
    kattint(&mut proba, 991.0, 289.0);
    assert_eq!(
        proba.app.global::<ImportalasAllapot>().get_aktualis_index(),
        1
    );
    kattint(&mut proba, 959.0, 289.0);
    assert_eq!(
        proba.app.global::<ImportalasAllapot>().get_aktualis_index(),
        0
    );

    // Összes bevonása (126,275 116x29) / Összes kizárása (10,275 108x29)
    kattint(&mut proba, 184.0, 289.0);
    assert_eq!(proba.app.global::<ImportalasAllapot>().get_bevont_db(), 3);
    kattint(&mut proba, 64.0, 289.0);
    assert_eq!(proba.app.global::<ImportalasAllapot>().get_bevont_db(), 0);
    Ok(())
}

#[test]
fn valodi_import_all_es_selected_masol_atmeretez_es_frissiti_a_konyvtarat() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("import-vegrehajt")?;
    // paraméter nélküli indítás: az import utáni újraolvasás a mentett figyelt mappákat tölti
    proba.kezelo.csak_gyoker = false;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    fs::copy(
        keptar.join("Album1").join("dup1.jpg"),
        forras.join("dup1.jpg"),
    )
    .map_err(|e| e.to_string())?;
    ment_jpg(&forras.join("uj1.jpg"), 1200, 900, [190, 45, 45])?;
    ment_jpg(&forras.join("uj2.jpg"), 240, 320, [45, 160, 65])?;

    kattint(&mut proba, 61.0, 49.0);
    varj(&mut proba, "panel kesz", |p| {
        p.app.global::<ImportalasAllapot>().get_nyitva()
    })?;
    varj(&mut proba, "beállítások betöltve", |p| {
        p.kezelo.importalas.teszthez_beallitas_betoltve()
    })?;
    // A betöltés befejezése után állítjuk be a forrást és a célt.
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(forras.to_string_lossy().into_owned()),
        Some(&cel.to_string_lossy()),
    );
    varj(&mut proba, "forras beolvasva", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_beolvasas_fut() && g.get_talalt_db() == 3
    })?;

    let imp = proba.app.global::<ImportalasAllapot>();
    imp.invoke_kezi_mappanev_valtozott("Nyaralas".into());
    // uj1.jpg csillagozasa es forgatasa (index 1 vagy 2 nevsorban: dup1, uj1, uj2)
    let uj1_ut = forras.join("uj1.jpg").to_string_lossy().into_owned();
    imp.invoke_kep_csillag_valtva(uj1_ut.clone().into());
    imp.invoke_kep_forgatva(uj1_ut.clone().into(), 1);
    assert!(proba
        .app
        .global::<ImportalasAllapot>()
        .get_all_engedelyezett());

    imp.invoke_import_osszes_kerve();
    varj(&mut proba, "import all kesz", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_importalas_fut() && g.get_utolso_masolt() == 2
    })?;

    let nyaralas = cel.join("Nyaralas");
    assert!(nyaralas.join("uj1.jpg").is_file());
    assert!(nyaralas.join("uj2.jpg").is_file());
    assert!(
        !nyaralas.join("dup1.jpg").exists(),
        "duplikátum nem másolódhat"
    );

    let ini = fs::read_to_string(nyaralas.join(".picasa.ini")).map_err(|e| e.to_string())?;
    assert!(ini.contains("[uj1.jpg]"));
    assert!(ini.contains("star=yes"));
    assert!(ini.contains("rotate=rotate(1)"));

    let watched =
        fs::read_to_string(gyorstar.join("watchedfolders.txt")).map_err(|e| e.to_string())?;
    assert!(watched.contains(&*cel.to_string_lossy()));

    // A mappapanel es a racs is frissult a celmappa kepeivel
    varj(&mut proba, "nyaralas megjelenik az oldalsavban", |p| {
        let lista = p.app.get_mappak();
        (0..lista.row_count()).any(|i| lista.row_data(i).is_some_and(|m| m.nev == "Nyaralas"))
            && p.kezelo
                .allapot
                .borrow()
                .fotok
                .iter()
                .any(|f| f.ut == nyaralas.join("uj1.jpg"))
    })?;

    // Masodik menet: atmeretezes=800 (index 4), csak uj1 kijelolese es Import Selected -> uj1-1.jpg
    let imp = proba.app.global::<ImportalasAllapot>();
    imp.invoke_meret_valasztva(4);
    let uj1_idx = (0..imp.get_kepek().row_count())
        .find(|&i| {
            imp.get_kepek()
                .row_data(i)
                .is_some_and(|k| k.utvonal.as_str() == uj1_ut)
        })
        .ok_or("uj1 nem található")?;
    imp.invoke_kep_kattintva(uj1_idx as i32, false);
    assert!(proba
        .app
        .global::<ImportalasAllapot>()
        .get_selected_engedelyezett());
    imp.invoke_import_kijeloltek_kerve();
    varj(&mut proba, "import selected kesz", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_importalas_fut() && g.get_utolso_masolt() == 1
    })?;

    let utkozott = nyaralas.join("uj1-1.jpg");
    assert!(
        utkozott.is_file(),
        "ütköző fájlnévnek uj1-1.jpg kell legyen"
    );
    let meretezett = image::open(&utkozott).map_err(|e| e.to_string())?;
    assert_eq!((meretezett.width(), meretezett.height()), (800, 600));
    Ok(())
}

#[test]
fn kartyatorles_megerosites_modell_felirattal_es_tenyleges_torlessel() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("kartyatorles")?;
    let kartya = tar.0.join("kartya");
    let nem_dcim = tar.0.join("pendrive");
    let cel = tar.0.join("cel");
    fs::create_dir_all(kartya.join("DCIM")).map_err(|e| e.to_string())?;
    fs::create_dir_all(&nem_dcim).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    ment_jpg(&kartya.join("DCIM").join("a.jpg"), 200, 150, [20, 120, 200])?;
    fs::write(kartya.join("DCIM").join("jegyzet.txt"), b"x").map_err(|e| e.to_string())?;

    let meghajtok = vec![
        Meghajto::uj(&nem_dcim.to_string_lossy(), "Pendrive", false),
        Meghajto::uj(&kartya.to_string_lossy(), "Kamera", true),
    ];
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        None,
        None,
        None,
        Some(Arc::new(move || meghajtok.clone())),
    );
    kattint(&mut proba, 61.0, 49.0);
    varj(&mut proba, "meghajtok betoltve", |p| {
        p.app
            .global::<ImportalasAllapot>()
            .get_meghajto_feliratok()
            .row_count()
            == 2
    })?;

    // DCIM nélküli meghajtó nem törölhető.
    proba
        .app
        .global::<ImportalasAllapot>()
        .invoke_forras_meghajto_valasztva(0);
    assert!(!proba
        .app
        .global::<ImportalasAllapot>()
        .get_forras_torolheto());

    // DCIM-mel rendelkező meghajtó törölhető.
    proba
        .app
        .global::<ImportalasAllapot>()
        .invoke_forras_meghajto_valasztva(1);
    varj(&mut proba, "dcim forras beolvasva", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_beolvasas_fut() && g.get_talalt_db() == 1
    })?;
    assert!(proba
        .app
        .global::<ImportalasAllapot>()
        .get_forras_torolheto());

    proba
        .kezelo
        .importalas
        .teszthez_celt_beallit(&proba.app, &cel.to_string_lossy());
    {
        let imp = proba.app.global::<ImportalasAllapot>();
        imp.invoke_kezi_mappanev_valtozott("Kartya".into());
        // A „minden törlése” figyelmeztetése a program saját nevét írja (#625).
        imp.invoke_masolas_utan_valtva(2);
        imp.invoke_import_osszes_kerve();
        assert!(imp.get_megerosites_nyitva());
        let uzenet = imp.get_megerosites_uzenet();
        assert!(
            uzenet.contains("PicaRust") && !uzenet.contains("PicasaPy"),
            "{uzenet}"
        );
        imp.invoke_megerosites_megse();
        imp.invoke_masolas_utan_valtva(1); // MasoltakTorlese
        imp.invoke_import_osszes_kerve();
        assert!(imp.get_megerosites_nyitva());
        // a megerősítés a PicasaPy paneljének címét és igen-gombját mutatja
        assert_eq!(imp.get_megerosites_cim().as_str(), "Importálás forrásból");
        assert_eq!(
            imp.get_megerosites_igen().as_str(),
            "Importált fájlok eltávolítása"
        );
        assert!(!imp.get_importalas_fut());
    }
    // Az igen-gombra kattintva (a 440x210-es ablak az 1000x800-as ablak közepén, a gomb jobb
    // széle a "Mégse" előtt x=620-nál, y=468..493) másol és törli a forrást
    kattint(&mut proba, 560.0, 480.0);
    assert!(
        !proba
            .app
            .global::<ImportalasAllapot>()
            .get_megerosites_nyitva(),
        "az igen-gomb nem fogadta el a megerősítést"
    );
    varj(&mut proba, "kartyatorleses import kesz", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_importalas_fut() && g.get_utolso_masolt() == 1
    })?;
    assert!(cel.join("Kartya").join("a.jpg").is_file());
    assert!(!kartya.join("DCIM").join("a.jpg").exists());

    Ok(())
}

/// A feliratok a futó felületről olvasva a PicasaPy QML-paneljének magyar szövegei
/// (`ImportSourcePickerPanel.qml`, `ImportSourceDestinationPanel.qml`, `picasapy_hu.ts`).
#[test]
fn a_panel_feliratai_a_feluleten_a_picasapy_paneljet_kovetik() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("feliratok")?;
    let forras = tar.0.join("forras");
    ment_jpg(&forras.join("uj1.jpg"), 240, 180, [190, 45, 45])?;
    proba
        .app
        .global::<ImportalasAllapot>()
        .invoke_nyitas_kerve();
    varj(&mut proba, "beállítások betöltve", |p| {
        p.kezelo.importalas.teszthez_beallitas_betoltve()
    })?;
    let imp = proba.app.global::<ImportalasAllapot>();
    // forrás és cél nélkül mindkét útvonal helyén a PicasaPy szövege áll
    assert_eq!(imp.get_forras_utvonal().as_str(), "(nincs kiválasztva)");
    assert_eq!(
        imp.get_ures_forras_felirat().as_str(),
        "Nincs kép vagy videó ebben a mappában."
    );
    assert_eq!(imp.get_bezaras_felirat().as_str(), "Bezárás");
    assert_eq!(
        imp.get_kijeloltek_felirat().as_str(),
        "Kijelöltek importálása (0)"
    );

    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(forras.to_string_lossy().into_owned()),
        None,
    );
    varj(&mut proba, "forras beolvasva", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_beolvasas_fut() && g.get_talalt_db() == 1
    })?;
    let imp = proba.app.global::<ImportalasAllapot>();
    imp.invoke_kep_kattintva(0, false);
    // a darabszám a gomb feliratában él, ahogy a PicasaPy gombján
    assert_eq!(
        proba
            .app
            .global::<ImportalasAllapot>()
            .get_kijeloltek_felirat()
            .as_str(),
        "Kijelöltek importálása (1)"
    );
    Ok(())
}

fn szoveges(ertek: &str) -> TaroltErtek {
    TaroltErtek::Szoveg(ertek.to_owned())
}

/// Megnyitáskor a cél az alapértelmezett helyre áll vissza, a már nem létező korábbi célmappa
/// pedig kimarad a listából (PicasaPy `open()`, `recentDestinations`).
#[test]
fn megnyitaskor_a_cel_az_alapertelmezett_es_a_nem_letezo_korabbi_cel_kimarad() -> Eredmeny {
    let (tar, _keptar, gyorstar, mut proba) = fajl_rendszer_proba("cel-visszaall")?;
    let alap = tar.0.join("alap");
    let regi = tar.0.join("regi");
    let eltunt = tar.0.join("eltunt");
    fs::create_dir_all(&alap).map_err(|e| e.to_string())?;
    fs::create_dir_all(&regi).map_err(|e| e.to_string())?;
    let szovegkent = |ut: &Path| ut.to_string_lossy().into_owned();
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[
            ("import/defaultdestination", szoveges(&szovegkent(&alap))),
            (
                "import/recentdestinations",
                szoveges(&crate::importalas_felulet_beallitas::lista_kodol(&[
                    szovegkent(&regi),
                    szovegkent(&eltunt),
                ])),
            ),
        ],
    )?;
    let nyit = |proba: &mut Proba| -> Eredmeny {
        proba
            .app
            .global::<ImportalasAllapot>()
            .invoke_nyitas_kerve();
        varj(proba, "beállítások betöltve", |p| {
            p.kezelo.importalas.teszthez_beallitas_betoltve()
        })
    };

    nyit(&mut proba)?;
    let imp = proba.app.global::<ImportalasAllapot>();
    assert_eq!(imp.get_cel_utvonal().as_str(), szovegkent(&alap));
    let lista: Vec<String> = imp.get_elozmeny_celok().iter().map(String::from).collect();
    assert_eq!(lista, [szovegkent(&regi), szovegkent(&alap)]);

    // a felhasználó másik célt választ, bezár, újranyit: a cél újra az alapértelmezett
    imp.invoke_cel_elozmeny_valasztva(0);
    assert_eq!(
        proba
            .app
            .global::<ImportalasAllapot>()
            .get_cel_utvonal()
            .as_str(),
        szovegkent(&regi)
    );
    proba
        .app
        .global::<ImportalasAllapot>()
        .invoke_bezaras_kerve();
    nyit(&mut proba)?;
    assert_eq!(
        proba
            .app
            .global::<ImportalasAllapot>()
            .get_cel_utvonal()
            .as_str(),
        szovegkent(&alap)
    );
    Ok(())
}

/// A háttérből később megérkező mentett beállítás nem írja felül, amit a felhasználó a betöltés
/// alatt választott: sem az elnevezést, sem a másolás utáni módot, sem a kizárást. Érintetlen
/// megnyitásnál a mentett érték érvényes.
#[test]
fn a_kesobb_erkezo_mentett_beallitas_nem_irja_felul_a_kozben_valasztottat() -> Eredmeny {
    let (_tar, _keptar, gyorstar, mut proba) = fajl_rendszer_proba("kesoi-beallitas")?;
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[
            ("import/namingmode", szoveges(Elnevezes::Datum.azonosito())),
            (
                "import/aftercopying",
                szoveges(MasolasUtan::MasoltTorlese.azonosito()),
            ),
            ("import/autoexclude", TaroltErtek::Logikai(true)),
        ],
    )?;

    // a megnyitás és a választások között nem fut ütem: a mentett értékek ezután érkeznek meg
    let imp = proba.app.global::<ImportalasAllapot>();
    imp.invoke_nyitas_kerve();
    imp.invoke_elnevezes_valtva(2);
    imp.invoke_masolas_utan_valtva(2);
    imp.invoke_masodpeldany_valtva(false);
    varj(&mut proba, "beállítások betöltve", |p| {
        p.kezelo.importalas.teszthez_beallitas_betoltve()
    })?;
    assert_eq!(
        proba.kezelo.importalas.teszthez_valasztasok(),
        (Elnevezes::Ma, MasolasUtan::MindTorlese)
    );
    let imp = proba.app.global::<ImportalasAllapot>();
    assert_eq!(imp.get_elnevezes_mod(), 2);
    assert!(!imp.get_masodpeldany_kizarva());

    // érintetlen újranyitásnál a mentett értékek állnak be
    imp.invoke_bezaras_kerve();
    imp.invoke_nyitas_kerve();
    varj(&mut proba, "beállítások újra betöltve", |p| {
        p.kezelo.importalas.teszthez_beallitas_betoltve()
    })?;
    assert_eq!(
        proba.kezelo.importalas.teszthez_valasztasok(),
        (Elnevezes::Datum, MasolasUtan::MasoltTorlese)
    );
    assert!(proba
        .app
        .global::<ImportalasAllapot>()
        .get_masodpeldany_kizarva());
    Ok(())
}

/// A panel Slint-feliratai a program saját nevét írják (#625).
#[test]
fn az_importalas_slint_feliratai_nem_a_picasapy_nevet_irjak() {
    for (nev, forras) in [
        ("importalas.slint", include_str!("../ui/importalas.slint")),
        (
            "importalas_elemek.slint",
            include_str!("../ui/importalas_elemek.slint"),
        ),
        (
            "importalas_popup.slint",
            include_str!("../ui/importalas_popup.slint"),
        ),
    ] {
        for sor in forras.lines() {
            let kod = sor.split_once("//").map_or(sor, |(kod, _)| kod);
            assert!(!kod.contains("PicasaPy"), "{nev}: {sor}");
        }
    }
}
