//! Az importálás panel próbái a független lelet nyitott pontjaira (#629): a törlés megerősítése
//! billentyűről, az Alt a kézi mappanév mezőjéből, a fájlok tallózása, a dátum szerinti almappa,
//! a beállítások visszaolvasása, a célválasztó kiindulása és a bezárás.
//!
//! Minden lépés a kirajzolt vezérlőre kattint vagy billentyűt küld. A koordináták az 1013x800-as
//! ablakra szólnak (`referencia/picasapy-importalas/geometria.txt`); a betöltött forrásban mindig
//! van egy másodpéldány, így a sorok a referencia "forras" állapotának helyén állnak.

use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};

use crate::beallitas_tar::BeallitasIro;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::ImportalasAllapot;
use crate::importalas::{Forras, Meghajto};
use crate::MenuAllapot;

use super::lelet_tesztek::{gepel, megnyit};
use super::tesztek::{billentyu, fajl_rendszer_proba, kattint, ment_jpg, varj, Eredmeny};

/// A forrás sorának "Tallózás…" gombja és a lenyíló menü két sora.
const FORRAS_TALLOZAS: (f32, f32) = (966.0, 113.0);
const TALLOZAS_FAJLOK: (f32, f32) = (939.0, 164.0);
/// A "Cserélhető meghajtók" lenyílója (korábbi forrás nélkül 751,103 170x21) és az első sora.
const MEGHAJTOK: (f32, f32) = (836.0, 113.0);
const ELSO_MEGHAJTO: (f32, f32) = (836.0, 138.0);
/// Betöltött forrásnál: a cél "Tallózás…" gombja, a méret lenyílója és a "1600 képpont" sora.
const CEL_TALLOZAS: (f32, f32) = (966.0, 327.0);
const MERET: (f32, f32) = (846.0, 327.0);
const MERET_1600: (f32, f32) = (846.0, 396.0);
const KEZI_MEZO: (f32, f32) = (700.0, 422.0);
const DATUM_RADIO: (f32, f32) = (490.0, 470.0);
const MASOLT_TORLESE_RADIO: (f32, f32) = (490.0, 599.0);
const OSSZES_IMPORTALASA: (f32, f32) = (692.0, 670.0);
/// Üres panelen (forrás nélkül) a sorok lejjebb állnak.
const URES_CEL_TALLOZAS: (f32, f32) = (966.0, 244.0);
const URES_KEZI_MEZO: (f32, f32) = (700.0, 366.0);
const URES_DATUM_RADIO: (f32, f32) = (490.0, 414.0);
const URES_BEZARAS: (f32, f32) = (970.0, 666.0);
/// A megerősítő ablak (440x210, az ablak közepén) "Mégse" gombja.
const MEGEROSITES_MEGSE: (f32, f32) = (674.0, 480.0);

fn ide_kattint(proba: &mut Proba, (x, y): (f32, f32)) {
    kattint(proba, x, y);
}

fn imp(proba: &Proba) -> ImportalasAllapot<'_> {
    proba.app.global::<ImportalasAllapot>()
}

fn alt_billentyu(proba: &mut Proba, betu: &str) {
    let alt: SharedString = Key::Alt.into();
    let betu: SharedString = betu.into();
    for esemeny in [
        WindowEvent::KeyPressed { text: alt.clone() },
        WindowEvent::KeyPressed { text: betu.clone() },
        WindowEvent::KeyReleased { text: betu },
        WindowEvent::KeyReleased { text: alt },
    ] {
        proba.ablak.dispatch_event(esemeny);
    }
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
}

fn masol(honnan: &Path, hova: &Path) -> Eredmeny {
    if let Some(szulo) = hova.parent() {
        fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
    }
    fs::copy(honnan, hova)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn idot_allit(ut: &Path, masodperc: u64) -> Eredmeny {
    fs::File::options()
        .write(true)
        .open(ut)
        .and_then(|fajl| fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(masodperc)))
        .map_err(|e| e.to_string())
}

/// A már nyitott panel Importálás gombja nem tölti újra és nem írja felül a kézzel választott
/// elnevezést és célmappát, ha a felhasználó ismét megnyomja. A próba a beállítások betöltését is
/// megvárja: az újratöltő kód a későn érkező mentett értékekkel írná felül a választást.
#[test]
fn a_nyitott_importpanel_ujranyomasa_megtartja_a_valasztasokat() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("ujranyomas-valasztas")?;
    proba.ablak.set_size(slint::PhysicalSize::new(1013, 800));

    ide_kattint(&mut proba, (61.0, 49.0));
    varj(&mut proba, "az importpanel beállításai", |p| {
        p.kezelo.importalas.teszthez_beallitas_betoltve()
    })?;
    assert!(imp(&proba).get_nyitva());

    ide_kattint(&mut proba, URES_KEZI_MEZO);
    gepel(&mut proba, "Csaladi");
    ide_kattint(&mut proba, URES_DATUM_RADIO);
    let sajat_cel = tar.0.join("sajat-cel").to_string_lossy().into_owned();
    proba
        .kezelo
        .importalas
        .teszthez_celt_beallit(&proba.app, &sajat_cel);
    let elnevezes = imp(&proba).get_elnevezes_mod();
    let mappanev = imp(&proba).get_kezi_mappanev().to_string();

    ide_kattint(&mut proba, (61.0, 49.0));
    varj(&mut proba, "a beállítások az újranyomás után", |p| {
        p.kezelo.importalas.teszthez_beallitas_betoltve()
    })?;
    assert!(imp(&proba).get_nyitva());
    assert_eq!(imp(&proba).get_cel_utvonal().as_str(), sajat_cel);
    assert_eq!(imp(&proba).get_elnevezes_mod(), elnevezes);
    assert_eq!(imp(&proba).get_kezi_mappanev().as_str(), mappanev);
    Ok(())
}

/// Videó és előnézet nélküli RAW is kap bélyegképet. Forgatás közben a nagy kép addig látható,
/// amíg az új forgatású változat elkészül.
#[test]
fn video_es_elonezet_nelkuli_raw_belyegkepet_kap_es_forgataskor_latszik() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("video-raw-belyeg")?;
    let video = tar.0.join("forras/minta.mp4");
    let raw = tar.0.join("forras/minta.nef");
    fs::create_dir_all(video.parent().ok_or("a videó szülőmappája hiányzik")?)
        .map_err(|e| e.to_string())?;
    fs::write(&video, b"video without a frame").map_err(|e| e.to_string())?;
    fs::write(&raw, b"raw without a preview").map_err(|e| e.to_string())?;
    let valasztott = vec![video.clone(), raw.clone()];
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        None,
        Some(Arc::new(move || Ok(valasztott.clone()))),
        None,
        Some(Arc::new(Vec::new)),
    );
    megnyit(&mut proba)?;
    ide_kattint(&mut proba, FORRAS_TALLOZAS);
    ide_kattint(&mut proba, TALLOZAS_FAJLOK);
    varj(&mut proba, "a videó és a RAW beolvasása", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == 2
    })?;
    varj(&mut proba, "a két bélyegkép", |p| {
        let kepek = imp(p).get_kepek();
        kepek.row_count() == 2
            && kepek.row_data(0).is_some_and(|kep| kep.van_belyeg)
            && kepek.row_data(1).is_some_and(|kep| kep.van_belyeg)
    })?;

    varj(&mut proba, "a videó nagy előnézete", |p| {
        imp(p).get_van_nagy_kep()
    })?;
    // Balra forgatás a nagy előnézet tényleges gombján. A két elemnél a rács teteje y=291.
    let hely = slint::LogicalPosition::new(264.0, 312.0);
    proba
        .ablak
        .dispatch_event(WindowEvent::PointerMoved { position: hely });
    proba.ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: slint::platform::PointerEventButton::Left,
    });
    proba.ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: slint::platform::PointerEventButton::Left,
    });
    assert_eq!(
        imp(&proba).get_kepek().row_data(0).map(|kep| kep.forgatas),
        Some(3),
        "a nagy előnézet gombja balra forgatta a kiválasztott képet"
    );
    assert!(
        imp(&proba).get_van_nagy_kep(),
        "a forgatás közben eltűnt az előnézet"
    );
    Ok(())
}

/// A futó import alatt a főablak bezárási kérése megállítja a bezárást és kérdést mutat. Mint a
/// PicasaPy kérdésén, az Enter nem lép ki, az Esc folytat, a kilépés csak a "Kilépés most" gomb.
#[test]
fn a_futo_import_kozbeni_ablakbezaras_megerositest_ker() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("fut-import-bezaras")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    ment_jpg(&forras.join("a.jpg"), 240, 180, [70, 120, 200])?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    megnyit(&mut proba)?;
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(forras.to_string_lossy().into_owned()),
        Some(&cel.to_string_lossy()),
    );
    varj(&mut proba, "a forrás beolvasása", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == 1
    })?;
    // Duplikátum nélküli forrásnál a rádiósort a kihagyott duplikátumsorral feljebb rajzolja.
    ide_kattint(&mut proba, (DATUM_RADIO.0, DATUM_RADIO.1 - 17.0));
    assert_eq!(
        imp(&proba).get_elnevezes_mod(),
        1,
        "a dátum szerinti rádiót választotta"
    );
    assert!(
        imp(&proba).get_all_engedelyezett(),
        "az importgomb nincs engedélyezve"
    );
    // Az események közben nincs `utem`: a munkaszál kész jelzése nem dolgozódik fel, a panel
    // számára az import végig fut.
    let ablak_esemeny = |proba: &mut Proba, esemeny: WindowEvent| {
        proba.ablak.dispatch_event(esemeny);
        slint::platform::update_timers_and_animations();
    };
    let kattintas = |proba: &mut Proba, (x, y): (f32, f32)| {
        let position = slint::LogicalPosition::new(x, y);
        let button = slint::platform::PointerEventButton::Left;
        for esemeny in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            ablak_esemeny(proba, esemeny);
        }
    };
    let leutes = |proba: &mut Proba, gomb: Key| {
        let text: SharedString = gomb.into();
        ablak_esemeny(proba, WindowEvent::KeyPressed { text: text.clone() });
        ablak_esemeny(proba, WindowEvent::KeyReleased { text });
    };
    let bezarast_ker = |proba: &mut Proba| {
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::CloseRequested);
    };
    let kerdes = |proba: &Proba| imp(proba).get_foablak_bezaras_kerdes();

    kattintas(&mut proba, OSSZES_IMPORTALASA);
    assert!(imp(&proba).get_importalas_fut(), "az import nem indult el");

    bezarast_ker(&mut proba);
    assert!(
        proba.app.window().is_visible(),
        "az ablak bezárult kérdés nélkül"
    );
    assert!(
        kerdes(&proba),
        "nem jelent meg a bezárást megerősítő kérdés"
    );
    leutes(&mut proba, Key::Return);
    assert!(proba.app.window().is_visible(), "az Enter kiléptetett");
    assert!(kerdes(&proba), "az Enter eltüntette a kérdést");
    leutes(&mut proba, Key::Escape);
    assert!(proba.app.window().is_visible());
    assert!(!kerdes(&proba), "az Esc nem folytatta a munkát");
    assert!(imp(&proba).get_nyitva(), "az Esc a panelt is bezárta");

    // "Folytatás" és "Kilépés most": a középre tett 332x134-es párbeszéd alsó gombsora
    bezarast_ker(&mut proba);
    kattintas(&mut proba, (631.0, 445.0));
    assert!(!kerdes(&proba), "a Folytatás nem zárta be a kérdést");
    assert!(proba.app.window().is_visible());
    bezarast_ker(&mut proba);
    kattintas(&mut proba, (542.0, 445.0));
    assert!(
        !proba.app.window().is_visible(),
        "a Kilépés most nem lépett ki"
    );
    assert!(!kerdes(&proba));
    Ok(())
}

/// A kézi mappanév mezőjéből Enterrel indított, törléssel járó importálás megerősítő ablaka
/// billentyűről működik (a lelet 1.3 pontja): a gépelés nem jut a mögötte álló mezőbe, az Esc és a
/// "Mégse" elveti, az Enter elfogadja. A lenyomva tartott Enter ismétlése nem fogad el.
#[test]
fn a_kezi_mezobol_inditott_torles_megerositese_billentyurol_mukodik() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("enter-megerosites")?;
    let kartya = tar.0.join("kartya");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    ment_jpg(&kartya.join("DCIM").join("a.jpg"), 200, 150, [20, 120, 200])?;
    masol(
        &keptar.join("Album1").join("dup1.jpg"),
        &kartya.join("DCIM").join("dup1.jpg"),
    )?;
    let meghajto = Meghajto::uj(&kartya.to_string_lossy(), "Kamera", true);
    let cel_val = cel.clone();
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        None,
        None,
        Some(Arc::new(move |_, _| Ok(Some(cel_val.clone())))),
        Some(Arc::new(move || vec![meghajto.clone()])),
    );
    megnyit(&mut proba)?;
    varj(&mut proba, "a meghajtó megjelent", |p| {
        imp(p).get_meghajto_feliratok().row_count() == 1
    })?;

    ide_kattint(&mut proba, MEGHAJTOK);
    assert_eq!(imp(&proba).get_nyitott_menu(), 2, "a meghajtók lenyílója");
    ide_kattint(&mut proba, ELSO_MEGHAJTO);
    varj(&mut proba, "a kártya beolvasva", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == 2
    })?;
    assert!(imp(&proba).get_forras_torolheto());
    assert_eq!(imp(&proba).get_masodpeldany_db(), 1);

    ide_kattint(&mut proba, CEL_TALLOZAS);
    let vart_cel = cel.to_string_lossy().into_owned();
    varj(&mut proba, "a tallózott cél beállt", move |p| {
        imp(p).get_cel_utvonal().as_str() == vart_cel
    })?;
    ide_kattint(&mut proba, MASOLT_TORLESE_RADIO);
    assert_eq!(imp(&proba).get_masolas_utan(), 1);

    ide_kattint(&mut proba, KEZI_MEZO);
    assert!(imp(&proba).get_kezi_mezo_fokuszban());
    gepel(&mut proba, "Kartya");
    billentyu(&mut proba, Key::Return, false);
    assert!(imp(&proba).get_megerosites_nyitva(), "az Enter kérdez");
    assert!(!imp(&proba).get_importalas_fut());

    // a megerősítő ablak alatt a gépelés nem jut a mezőbe
    gepel(&mut proba, "x");
    assert_eq!(imp(&proba).get_kezi_mappanev().as_str(), "Kartya");

    // a lenyomva tartott Enter ismétlése nem erősíti meg a törlést
    proba.ablak.dispatch_event(WindowEvent::KeyPressRepeated {
        text: Key::Return.into(),
    });
    proba.kezelo.utem(&proba.app);
    assert!(imp(&proba).get_megerosites_nyitva());
    assert!(!imp(&proba).get_importalas_fut());

    billentyu(&mut proba, Key::Escape, false);
    assert!(!imp(&proba).get_megerosites_nyitva(), "az Esc elveti");
    assert!(
        imp(&proba).get_nyitva(),
        "az Esc csak a kérdést zárja, a panelt nem"
    );
    assert!(!imp(&proba).get_importalas_fut());

    billentyu(&mut proba, Key::Return, false);
    assert!(imp(&proba).get_megerosites_nyitva());
    ide_kattint(&mut proba, MEGEROSITES_MEGSE);
    assert!(!imp(&proba).get_megerosites_nyitva(), "a Mégse elveti");
    assert!(kartya.join("DCIM").join("a.jpg").is_file());
    assert!(!cel.join("Kartya").exists());

    // a mező fókuszban maradt: az Enter újra kérdez, a második Enter elfogad
    billentyu(&mut proba, Key::Return, false);
    assert!(imp(&proba).get_megerosites_nyitva());
    billentyu(&mut proba, Key::Return, false);
    assert!(!imp(&proba).get_megerosites_nyitva(), "az Enter elfogadja");
    varj(&mut proba, "a törléssel járó importálás kész", |p| {
        !imp(p).get_importalas_fut() && imp(p).get_utolso_masolt() == 1
    })?;
    assert_eq!(imp(&proba).get_utolso_hibas(), 0);
    assert!(cel.join("Kartya").join("a.jpg").is_file());
    assert!(!kartya.join("DCIM").join("a.jpg").exists());
    // a kizárt másodpéldány nem másolódott, ezért a kártyán marad
    assert!(kartya.join("DCIM").join("dup1.jpg").is_file());

    // a beolvasott meghajtó is a korábbi források közé kerül, és új forrásnál eltűnik az eredménysor
    let forrasok = imp(&proba).get_elozmeny_forrasok();
    assert_eq!(forrasok.row_count(), 1);
    assert_eq!(
        forrasok.row_data(0).unwrap_or_default().as_str(),
        kartya.to_string_lossy()
    );
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(kartya.join("DCIM").to_string_lossy().into_owned()),
        None,
    );
    assert_eq!(imp(&proba).get_utolso_masolt(), -1);
    assert_eq!(imp(&proba).get_utolso_hibas(), -1);
    Ok(())
}

/// Az Alt+betű a kézi mappanév mezőjének fókuszából is a menüsort nyitja, és nem ír a mezőbe (a
/// lelet 1.4 pontja). Ugyanez áll, ha a mező fókuszban maradt, de más elnevezési mód miatt le
/// van tiltva.
#[test]
fn az_alt_a_kezi_mezo_fokuszabol_is_a_menusort_nyitja() -> Eredmeny {
    let (_tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("alt-menusor")?;
    megnyit(&mut proba)?;
    let nyitott_menu = |p: &Proba| p.app.global::<MenuAllapot>().get_nyitott();

    ide_kattint(&mut proba, URES_KEZI_MEZO);
    assert!(imp(&proba).get_kezi_mezo_fokuszban());
    gepel(&mut proba, "ab");
    assert_eq!(imp(&proba).get_kezi_mappanev().as_str(), "ab");

    alt_billentyu(&mut proba, "f");
    assert_eq!(nyitott_menu(&proba), 0, "az Alt+F a Fájl menüt nyitja");
    assert_eq!(
        imp(&proba).get_kezi_mappanev().as_str(),
        "ab",
        "az Alt+F a mezőbe írt"
    );
    billentyu(&mut proba, Key::Escape, false);
    assert_eq!(nyitott_menu(&proba), -1);
    assert!(imp(&proba).get_nyitva(), "az Esc csak a menüt zárja");

    // a mező fókuszban marad, de a dátum szerinti elnevezésnél le van tiltva
    ide_kattint(&mut proba, URES_KEZI_MEZO);
    assert!(imp(&proba).get_kezi_mezo_fokuszban());
    ide_kattint(&mut proba, URES_DATUM_RADIO);
    assert_eq!(imp(&proba).get_elnevezes_mod(), 1);
    alt_billentyu(&mut proba, "f");
    assert_eq!(
        nyitott_menu(&proba),
        0,
        "a letiltott mező fókusza elnyelte az Alt+F-et"
    );
    billentyu(&mut proba, Key::Escape, false);
    assert_eq!(nyitott_menu(&proba), -1);
    assert_eq!(imp(&proba).get_kezi_mappanev().as_str(), "ab");
    Ok(())
}

/// Fájlok tallózása és dátum szerinti importálás végig a kirajzolt vezérlőkön (a lelet 3.4
/// pontja): csak a kijelölt fájlok kerülnek be, mindegyik a saját dátumának mappájába; a
/// választott elnevezést, méretet és célt a következő megnyitás a tárból olvassa vissza.
#[test]
fn fajlok_tallozasa_datum_szerinti_importalas_es_a_beallitasok_visszaolvasasa() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("fajlok-datum")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    masol(
        &keptar.join("Album1").join("dup1.jpg"),
        &forras.join("dup1.jpg"),
    )?;
    ment_jpg(&forras.join("uj1.jpg"), 240, 180, [190, 45, 45])?;
    ment_jpg(&forras.join("uj2.jpg"), 180, 240, [45, 160, 65])?;
    ment_jpg(&forras.join("teli.jpg"), 160, 120, [80, 90, 190])?;
    ment_jpg(&forras.join("nyari.jpg"), 160, 120, [90, 180, 100])?;
    ment_jpg(&forras.join("kimarad.jpg"), 200, 200, [90, 90, 200])?;
    // 2020-05-06 és 2021-03-04, déli 12 óra (UTC): a helyi időeltolás a napot nem váltja át
    idot_allit(&forras.join("uj1.jpg"), 1_588_766_400)?;
    idot_allit(&forras.join("uj2.jpg"), 1_614_859_200)?;
    // 22:30 UTC-n az időzóna téli és nyári eltérése eltérő dátummappát ad.
    idot_allit(&forras.join("teli.jpg"), 1_736_980_200)?;
    idot_allit(&forras.join("nyari.jpg"), 1_752_618_600)?;
    let kijelolt = vec![
        forras.join("uj2.jpg"),
        forras.join("nyari.jpg"),
        forras.join("dup1.jpg"),
        forras.join("teli.jpg"),
        forras.join("uj1.jpg"),
    ];
    let cel_val = cel.clone();
    let iro = Rc::new(BeallitasIro::indit(gyorstar.clone()));
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        None,
        Some(Arc::new(move || Ok(kijelolt.clone()))),
        Some(Arc::new(move |_, _| Ok(Some(cel_val.clone())))),
        Some(Arc::new(Vec::new)),
    );
    proba.kezelo.importalas.teszthez_irot_beallit(&iro);
    megnyit(&mut proba)?;

    ide_kattint(&mut proba, FORRAS_TALLOZAS);
    assert_eq!(imp(&proba).get_nyitott_menu(), 3);
    ide_kattint(&mut proba, TALLOZAS_FAJLOK);
    varj(&mut proba, "a kijelölt fájlok beolvasva", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == 5
    })?;
    assert_eq!(imp(&proba).get_masodpeldany_db(), 1);
    assert_eq!(
        imp(&proba).get_forras_utvonal().as_str(),
        format!("{} (+4)", forras.join("uj2.jpg").to_string_lossy())
    );

    ide_kattint(&mut proba, CEL_TALLOZAS);
    let vart_cel = cel.to_string_lossy().into_owned();
    let vart = vart_cel.clone();
    varj(&mut proba, "a tallózott cél beállt", move |p| {
        imp(p).get_cel_utvonal().as_str() == vart
    })?;
    ide_kattint(&mut proba, MERET);
    assert_eq!(imp(&proba).get_nyitott_menu(), 7);
    ide_kattint(&mut proba, MERET_1600);
    assert_eq!(imp(&proba).get_meret_index(), 2);
    ide_kattint(&mut proba, DATUM_RADIO);
    assert_eq!(imp(&proba).get_elnevezes_mod(), 1);
    assert!(imp(&proba).get_all_engedelyezett());

    ide_kattint(&mut proba, OSSZES_IMPORTALASA);
    varj(&mut proba, "a dátum szerinti importálás kész", |p| {
        !imp(p).get_importalas_fut() && imp(p).get_utolso_masolt() == 4
    })?;
    assert_eq!(imp(&proba).get_utolso_hibas(), 0);
    assert!(cel.join("2020-05-06").join("uj1.jpg").is_file());
    assert!(cel.join("2021-03-04").join("uj2.jpg").is_file());
    let helyi_mappanev = |utc_mp: u64| {
        let eltolas = pr_index::helyi_eltolas(utc_mp as i64)
            .map(i64::from)
            .unwrap_or(0);
        let ido = SystemTime::UNIX_EPOCH + Duration::from_secs(utc_mp);
        crate::idorend_kartyak::helyi_most(ido, eltolas)
            .map(|datum| format!("{:04}-{:02}-{:02}", datum.ev(), datum.ho(), datum.nap()))
            .unwrap_or_default()
    };
    assert!(cel
        .join(helyi_mappanev(1_736_980_200))
        .join("teli.jpg")
        .is_file());
    assert!(cel
        .join(helyi_mappanev(1_752_618_600))
        .join("nyari.jpg")
        .is_file());
    let mappak = fs::read_dir(&cel).map_err(|e| e.to_string())?.count();
    assert_eq!(mappak, 4, "csak a fájlok helyi dátummappái jöttek létre");

    // bezárás billentyűről, majd újranyitás: a tárolt választások jönnek vissza
    iro.kivar();
    billentyu(&mut proba, Key::Escape, false);
    assert!(!imp(&proba).get_nyitva());
    megnyit(&mut proba)?;
    assert_eq!(imp(&proba).get_elnevezes_mod(), 1, "a tárolt elnevezés");
    assert_eq!(imp(&proba).get_meret_index(), 2, "a tárolt méretkorlát");
    let korabbi_celok: Vec<String> = imp(&proba)
        .get_elozmeny_celok()
        .iter()
        .map(String::from)
        .collect();
    assert!(korabbi_celok.contains(&vart_cel), "{korabbi_celok:?}");
    Ok(())
}

/// A célmappa-választó az alapértelmezett célmappából indul, akkor is, ha másik cél lett kiválasztva.
#[test]
fn a_celmappa_valaszto_az_alapertelmezett_celmappabol_indul() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("cel-kiindulas")?;
    let alap = tar.0.join("alap-cel");
    let elso = tar.0.join("elso-cel");
    let masodik = tar.0.join("masodik-cel");
    fs::create_dir_all(&alap).map_err(|e| e.to_string())?;
    fs::create_dir_all(&elso).map_err(|e| e.to_string())?;
    fs::create_dir_all(&masodik).map_err(|e| e.to_string())?;
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[(
            crate::importalas_felulet_beallitas::KULCS_ALAP_CEL,
            crate::mappalista_nezet::TaroltErtek::Szoveg(alap.to_string_lossy().into_owned()),
        )],
    )?;
    let kiindulok = Arc::new(Mutex::new(Vec::<String>::new()));
    let (naplo, valasztott) = (Arc::clone(&kiindulok), masodik.clone());
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        None,
        None,
        Some(Arc::new(move |kiindulo: &str, _: &str| {
            naplo
                .lock()
                .map_err(|e| e.to_string())?
                .push(kiindulo.to_owned());
            Ok(Some(valasztott.clone()))
        })),
        Some(Arc::new(Vec::new)),
    );
    megnyit(&mut proba)?;
    let alap_szoveg = alap.to_string_lossy().into_owned();
    let elso_szoveg = elso.to_string_lossy().into_owned();
    let masodik_szoveg = masodik.to_string_lossy().into_owned();
    proba
        .kezelo
        .importalas
        .teszthez_celt_beallit(&proba.app, &elso_szoveg);

    let hivasok = |db: usize| {
        let kiindulok = Arc::clone(&kiindulok);
        move |_: &Proba| kiindulok.lock().is_ok_and(|lista| lista.len() == db)
    };
    ide_kattint(&mut proba, URES_CEL_TALLOZAS);
    varj(&mut proba, "az első tallózás", hivasok(1))?;
    let vart = masodik_szoveg.clone();
    varj(&mut proba, "a tallózott cél beállt", move |p| {
        imp(p).get_cel_utvonal().as_str() == vart
    })?;
    ide_kattint(&mut proba, URES_CEL_TALLOZAS);
    varj(&mut proba, "a második tallózás", hivasok(2))?;

    // Mindkét valódi Tallózás… kattintás az alapértelmezett mappát adja a rendszer-választónak.
    let latott = kiindulok.lock().map_err(|e| e.to_string())?.clone();
    let elvalaszto = std::path::MAIN_SEPARATOR;
    assert_eq!(
        latott,
        [
            format!("{alap_szoveg}{elvalaszto}"),
            format!("{alap_szoveg}{elvalaszto}"),
        ]
    );
    Ok(())
}

/// A panel bezárása nem indít újabb meghajtófelderítést: azt a megnyitás végzi (a lelet 1.8
/// pontja). A "Bezárás" gomb a kirajzolt helyén kattintható.
#[test]
fn a_bezaras_gomb_zar_es_nem_indit_ujabb_meghajtofelderitest() -> Eredmeny {
    let (_tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("bezaras-felderites")?;
    let hivasok = Arc::new(AtomicUsize::new(0));
    let szamlalo = Arc::clone(&hivasok);
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        None,
        None,
        None,
        Some(Arc::new(move || {
            szamlalo.fetch_add(1, Ordering::SeqCst);
            Vec::new()
        })),
    );
    let felderitesek = |db: usize| {
        let hivasok = Arc::clone(&hivasok);
        move |_: &Proba| hivasok.load(Ordering::SeqCst) == db
    };
    megnyit(&mut proba)?;
    varj(&mut proba, "a megnyitás felderítése", felderitesek(1))?;

    ide_kattint(&mut proba, URES_BEZARAS);
    assert!(
        !imp(&proba).get_nyitva(),
        "a Bezárás gomb nem zárta a panelt"
    );
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(15));
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
    assert_eq!(
        hivasok.load(Ordering::SeqCst),
        1,
        "a bezárás újabb meghajtófelderítést indított"
    );

    megnyit(&mut proba)?;
    varj(&mut proba, "az újranyitás felderítése", felderitesek(2))?;
    Ok(())
}

/// Szűrőváltáskor a régi szűrő képei azonnal eltűnnek, és amíg az új beolvasás tart, nem
/// importálhatók; nyitott legördülőnél az Enter nem indít importot a lista mögött.
#[test]
fn szurovaltaskor_urul_az_elonezet_es_nyitott_listanal_az_enter_nem_importal() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("szurovaltas")?;
    let forras = tar.0.join("forras");
    ment_jpg(&forras.join("a.jpg"), 200, 150, [20, 120, 200])?;
    fs::write(forras.join("film.mp4"), b"film").map_err(|e| e.to_string())?;
    megnyit(&mut proba)?;
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(forras.to_string_lossy().into_owned()),
        None,
    );
    varj(&mut proba, "a kép és a film beolvasva", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == 2
    })?;

    // a "Képfájlok" szűrő: az eredmény feldolgozása előtt már üres az előnézet
    imp(&proba).invoke_szuro_valasztva(1);
    assert_eq!(imp(&proba).get_talalt_db(), 0, "a régi előnézet megmaradt");
    assert!(imp(&proba).get_beolvasas_fut());
    varj(&mut proba, "csak a kép maradt", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == 1
    })?;

    ide_kattint(&mut proba, KEZI_MEZO);
    gepel(&mut proba, "Nyaralas");
    for menu in [6, 7] {
        imp(&proba).set_nyitott_menu(menu);
        billentyu(&mut proba, Key::Return, false);
        assert!(
            !imp(&proba).get_importalas_fut() && imp(&proba).get_nyitva(),
            "nyitott listánál az Enter importot indított"
        );
        assert!(!imp(&proba).get_van_hiba());
    }
    Ok(())
}

/// A nyitott törlési kérdés az előző forrásra szólt: ha közben másik forrás érkezik (a tallózó
/// háttérben fut), a kérdés bezárul, és az Enter már nem töröl semmit.
#[test]
fn forrasvaltaskor_a_nyitott_torlesi_kerdes_bezarul() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("kerdes-forrasvaltas")?;
    let kartya = tar.0.join("kartya");
    let masik = tar.0.join("masik");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    ment_jpg(&kartya.join("DCIM").join("a.jpg"), 200, 150, [20, 120, 200])?;
    masol(
        &keptar.join("Album1").join("dup1.jpg"),
        &kartya.join("DCIM").join("dup1.jpg"),
    )?;
    ment_jpg(&masik.join("b.jpg"), 200, 150, [200, 120, 20])?;
    proba
        .kezelo
        .importalas
        .teszthez_beallit(keptar, Some(gyorstar), None, None, None, None);
    megnyit(&mut proba)?;
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Meghajto(Meghajto::uj(&kartya.to_string_lossy(), "Kamera", true)),
        Some(&cel.to_string_lossy()),
    );
    varj(&mut proba, "a kártya beolvasva", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == 2
    })?;
    ide_kattint(&mut proba, MASOLT_TORLESE_RADIO);
    ide_kattint(&mut proba, KEZI_MEZO);
    gepel(&mut proba, "Kartya");
    billentyu(&mut proba, Key::Return, false);
    assert!(imp(&proba).get_megerosites_nyitva(), "a törlés kérdez");

    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(masik.to_string_lossy().into_owned()),
        None,
    );
    assert!(!imp(&proba).get_megerosites_nyitva(), "a kérdés elavult");
    varj(&mut proba, "az új forrás beolvasva", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == 1
    })?;

    assert!(!imp(&proba).get_importalas_fut());
    assert!(kartya.join("DCIM").join("a.jpg").is_file());
    assert!(masik.join("b.jpg").is_file());
    Ok(())
}
