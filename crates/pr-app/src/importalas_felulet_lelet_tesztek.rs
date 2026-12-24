//! Az importálás panel felületi próbái az ellenőri lelet pontjaira (#629): üres forrás,
//! gyorsbillentyűk a panel mögött, kijelölésjel és rácsgörgetés, a korábbi források, valamint egy
//! végig a kirajzolt gombokon át vitt importálás.
//!
//! A koordináták az 1013x800-as ablakra szólnak (`referencia/picasapy-importalas/geometria.txt`).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model, PhysicalSize};

use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::ImportalasAllapot;
use crate::importalas::Forras;
use crate::AthelyezesAllapot;

use super::tesztek::{billentyu, fajl_rendszer_proba, kattint, ment_jpg, varj, Eredmeny};

const SZEL: u32 = 1013;
const MAG: u32 = 800;
/// A kijelölt és az aktuális bélyegkép keretszíne (PicasaPy `Theme.selectionBlue`).
const KIJELOLO_KEK: [u8; 3] = [0x83, 0xa7, 0xbd];
/// A bélyegképrács helye betöltött forrásnál: bal, felső, szélesség, magasság.
const RACS: (u32, u32, u32, u32) = (14, 316, 168, 365);
/// A válogatósor "‹" (947,275 24x29) és "›" (979,275 24x29) gombjának közepe.
const ELOZO: (f32, f32) = (959.0, 289.0);
const KOVETKEZO: (f32, f32) = (991.0, 289.0);

fn rajzol(proba: &mut Proba) -> Result<image::RgbImage, String> {
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); (SZEL * MAG) as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, SZEL as usize);
    });
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::RgbImage::from_raw(SZEL, MAG, nyers).ok_or_else(|| "rossz képméret".to_owned())
}

/// A terület képpontjai közül azok száma, amelyekre a feltétel igaz.
fn szamol(
    kep: &image::RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
    feltetel: impl Fn([u8; 3]) -> bool,
) -> usize {
    (y..y + mag)
        .flat_map(|sor| (x..x + szel).map(move |oszlop| (oszlop, sor)))
        .filter(|&(oszlop, sor)| feltetel(kep.get_pixel(oszlop, sor).0))
        .count()
}

pub(super) fn megnyit(proba: &mut Proba) -> Eredmeny {
    proba.ablak.set_size(PhysicalSize::new(SZEL, MAG));
    // az eszköztár Importálás gombja: x=6..117, y=38..60
    kattint(proba, 61.0, 49.0);
    varj(
        proba,
        "a panel megnyílt, a beállítások betöltve",
        |p| {
            p.app.global::<ImportalasAllapot>().get_nyitva()
                && p.kezelo.importalas.teszthez_beallitas_betoltve()
        },
    )
}

fn forrast_ad(proba: &mut Proba, forras: &Path, vart_db: i32) -> Eredmeny {
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(forras.to_string_lossy().into_owned()),
        None,
    );
    varj(proba, "a forrás beolvasva", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_beolvasas_fut() && (g.get_van_hiba() || g.get_talalt_db() == vart_db)
    })
}

/// Az üres és a csak idegen fájlt tartalmazó forrásmappánál az üres állapot szövege látszik, nem
/// a piros hiba (a lelet 1.2 pontja).
#[test]
fn ures_es_idegen_fajlos_forrasnal_az_ures_allapot_szovege_latszik() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("ures-forras")?;
    let ures = tar.0.join("ures");
    fs::create_dir_all(&ures).map_err(|e| e.to_string())?;
    let idegen = tar.0.join("idegen");
    fs::create_dir_all(&idegen).map_err(|e| e.to_string())?;
    fs::write(idegen.join("jegyzet.txt"), b"nem kep").map_err(|e| e.to_string())?;
    megnyit(&mut proba)?;

    for mappa in [&ures, &idegen] {
        forrast_ad(&mut proba, mappa, 0)?;
        let g = proba.app.global::<ImportalasAllapot>();
        assert!(
            !g.get_van_hiba(),
            "{}: hiba látszik: {}",
            mappa.display(),
            g.get_hiba_szoveg()
        );
        // az üres állapot sorának feltétele az `importalas.slint`-ben
        assert!(g.get_van_forras() && g.get_talalt_db() == 0 && !g.get_beolvasas_fut());
        assert_eq!(
            g.get_ures_forras_felirat().as_str(),
            "Nincs kép vagy videó ebben a mappában."
        );
        // a kirajzolt panelen nincs a hiba piros szövege
        let kep = rajzol(&mut proba)?;
        let piros = szamol(&kep, (10, 190, 440, 120), |[r, g, b]| {
            r > 180 && g < 110 && b < 110
        });
        assert_eq!(piros, 0, "{}: piros hibaszöveg látszik", mappa.display());
    }
    Ok(())
}

/// A hibás forrás nem kerül a korábbi források közé, a sikeresen beolvasott igen (a lelet 1.6
/// pontja, PicasaPy `_apply_scan`).
#[test]
fn csak_a_sikeresen_beolvasott_forras_kerul_a_korabbi_forrasok_koze() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("korabbi-forras")?;
    let jo = tar.0.join("jo");
    ment_jpg(&jo.join("uj1.jpg"), 240, 180, [190, 45, 45])?;
    megnyit(&mut proba)?;

    forrast_ad(&mut proba, &tar.0.join("nincs-ilyen"), -1)?;
    let g = proba.app.global::<ImportalasAllapot>();
    assert!(g.get_van_hiba(), "a hiányzó forrásmappa hibát ad");
    assert_eq!(
        g.get_elozmeny_forrasok().row_count(),
        0,
        "a hibás forrás bekerült a korábbi források közé"
    );

    forrast_ad(&mut proba, &jo, 1)?;
    let g = proba.app.global::<ImportalasAllapot>();
    assert!(!g.get_van_hiba(), "{}", g.get_hiba_szoveg());
    let korabbiak: Vec<String> = g
        .get_elozmeny_forrasok()
        .iter()
        .map(|ut| ut.to_string())
        .collect();
    assert_eq!(korabbiak, vec![jo.to_string_lossy().into_owned()]);
    Ok(())
}

/// Nyitott importpanel mögött a könyvtár gyorsbillentyűi nem élnek: a `Ctrl+A` nem jelöl ki, a
/// `Delete` nem kérdez törlésre (a lelet 1.7 pontja).
#[test]
fn nyitott_panel_mogott_a_ctrl_a_es_a_delete_nem_hat_a_konyvtarra() -> Eredmeny {
    let (_tar, keptar, _gyorstar, mut proba) = fajl_rendszer_proba("gyorsbillentyu")?;
    let kep = keptar.join("Album1").join("dup1.jpg");
    megnyit(&mut proba)?;

    billentyu(&mut proba, "a", true);
    assert!(
        proba.kezelo.allapot.borrow().kijelolt_utak().is_empty(),
        "a Ctrl+A a panel mögött kijelölte a könyvtár képeit"
    );

    // a panel nélkül a Ctrl+A kijelöl: enélkül a fenti állítás semmit sem bizonyítana
    billentyu(&mut proba, Key::Escape, false);
    assert!(!proba.app.global::<ImportalasAllapot>().get_nyitva());
    billentyu(&mut proba, "a", true);
    assert_eq!(
        proba.kezelo.allapot.borrow().kijelolt_utak(),
        vec![kep.clone()]
    );

    megnyit(&mut proba)?;
    billentyu(&mut proba, Key::Delete, false);
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(15));
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
    assert!(
        !proba.app.global::<AthelyezesAllapot>().get_nyitva(),
        "a Delete a panel mögött megnyitotta a törlés megerősítését"
    );
    assert!(kep.is_file());
    assert!(proba.app.global::<ImportalasAllapot>().get_nyitva());
    Ok(())
}

/// Tizenhárom képes forrás: az első (0. sorszámú) a könyvtárban már meglévő kép másodpéldánya,
/// így a panel sorai a referenciakép elrendezését adják. A rács egyszerre négy sort mutat, a
/// hetedik sor csak görgetve látszik.
fn sokkepes_forras(tar: &Path, keptar: &Path) -> Result<std::path::PathBuf, String> {
    let forras = tar.join("sok");
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;
    fs::copy(
        keptar.join("Album1").join("dup1.jpg"),
        forras.join("dup1.jpg"),
    )
    .map_err(|e| e.to_string())?;
    for sorszam in 0..12u8 {
        ment_jpg(
            &forras.join(format!("kep{sorszam:02}.jpg")),
            240,
            180,
            [190, 45 + sorszam * 5, 45],
        )?;
    }
    Ok(forras)
}

/// A kijelölt bélyegkép bal felső sarkában zöld pipa áll (a lelet 1.4 pontja, PicasaPy
/// `importSourceSelectedMark`); a kijelölés megszűntével eltűnik.
#[test]
fn a_kijelolt_belyegkepen_zold_pipa_latszik() -> Eredmeny {
    let (tar, keptar, _gyorstar, mut proba) = fajl_rendszer_proba("zold-pipa")?;
    let forras = sokkepes_forras(&tar.0, &keptar)?;
    megnyit(&mut proba)?;
    forrast_ad(&mut proba, &forras, 13)?;
    varj(&mut proba, "a második bélyegkép elkészült", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        g.get_kepek()
            .row_data(1)
            .is_some_and(|elem| elem.van_belyeg)
    })?;
    // a pipa helye a második bélyegkép (az első új kép) keretének bal felső sarka
    let (bal, fent) = (RACS.0 + 76, RACS.1);
    let sarok = (bal + 2, fent + 2, 16, 16);
    let zold = |kep: &image::RgbImage| {
        szamol(kep, sarok, |[r, g, b]| {
            g > 110 && u32::from(g) > u32::from(r) + 40 && u32::from(g) > u32::from(b) + 60
        })
    };

    let elotte = rajzol(&mut proba)?;
    assert_eq!(zold(&elotte), 0, "kijelölés nélkül nincs pipa");

    // kattintás a bélyegkép közepére
    kattint(&mut proba, (bal + 36) as f32, (fent + 40) as f32);
    let g = proba.app.global::<ImportalasAllapot>();
    assert!(g.get_kepek().row_data(1).is_some_and(|elem| elem.kijelolt));
    let kijelolve = rajzol(&mut proba)?;
    assert!(
        zold(&kijelolve) >= 12,
        "a kijelölt bélyegképen nincs zöld pipa ({} zöld képpont)",
        zold(&kijelolve)
    );

    kattint(&mut proba, (bal + 36) as f32, (fent + 40) as f32);
    let utana = rajzol(&mut proba)?;
    assert_eq!(zold(&utana), 0, "a kijelölés megszűnt, a pipa maradt");
    Ok(())
}

/// Lapozáskor a bélyegképrács odagördül az aktuális képhez (a lelet 1.4 pontja, PicasaPy
/// `positionViewAtIndex(index, GridView.Contain)`).
#[test]
fn lapozaskor_a_belyegkepracs_az_aktualis_kephez_gordul() -> Eredmeny {
    let (tar, keptar, _gyorstar, mut proba) = fajl_rendszer_proba("racs-gordul")?;
    let forras = sokkepes_forras(&tar.0, &keptar)?;
    megnyit(&mut proba)?;
    forrast_ad(&mut proba, &forras, 13)?;
    // a 2 képpontos, 72x72-es kijelölőkeret képpontjai: 72*72 - 68*68 = 560
    let keret = |kep: &image::RgbImage| szamol(kep, RACS, |szin| szin == KIJELOLO_KEK);

    // a 0. kép kizárt másodpéldány (halvány), ezért a mérés az 1. képtől indul
    kattint(&mut proba, KOVETKEZO.0, KOVETKEZO.1);
    assert_eq!(
        proba.app.global::<ImportalasAllapot>().get_aktualis_index(),
        1,
        "a › gomb nem lapozott"
    );
    let kezdet = rajzol(&mut proba)?;
    assert!(
        keret(&kezdet) >= 540,
        "az első új kép kerete: {}",
        keret(&kezdet)
    );

    for _ in 0..11 {
        kattint(&mut proba, KOVETKEZO.0, KOVETKEZO.1);
    }
    assert_eq!(
        proba.app.global::<ImportalasAllapot>().get_aktualis_index(),
        12
    );
    let vegen = rajzol(&mut proba)?;
    assert!(
        keret(&vegen) >= 540,
        "az utolsó kép kerete nem látszik teljesen a rácsban: {} képpont",
        keret(&vegen)
    );

    for _ in 0..11 {
        kattint(&mut proba, ELOZO.0, ELOZO.1);
    }
    assert_eq!(
        proba.app.global::<ImportalasAllapot>().get_aktualis_index(),
        1,
        "a ‹ gomb nem lapozott vissza"
    );
    let vissza = rajzol(&mut proba)?;
    assert!(
        keret(&vissza) >= 540,
        "visszalapozva az első új kép kerete nem látszik: {} képpont",
        keret(&vissza)
    );
    Ok(())
}

pub(super) fn gepel(proba: &mut Proba, szoveg: &str) {
    for jel in szoveg.chars() {
        let text: slint::SharedString = jel.to_string().into();
        proba
            .ablak
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        proba
            .ablak
            .dispatch_event(WindowEvent::KeyReleased { text });
    }
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
}

/// Importálás végig a kirajzolt gombokon át (a lelet 3.2 pontja): eszköztár gombja, a forrás
/// "Tallózás…" gombja és a "Mappa…" menüsora, a cél "Tallózás…" gombja, a kézi mappanév mezője
/// billentyűzetről, "Az összes importálása", végül a könyvtár rácsa.
#[test]
fn importalas_vegig_a_kirajzolt_gombokon_at_a_racsig() -> Eredmeny {
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("vegig-gombokon")?;
    // paraméter nélküli indítás: az import utáni újraolvasás a mentett figyelt mappákat tölti
    proba.kezelo.csak_gyoker = false;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    // a könyvtárban már meglévő kép másodpéldánya kimarad az importból
    fs::copy(
        keptar.join("Album1").join("dup1.jpg"),
        forras.join("dup1.jpg"),
    )
    .map_err(|e| e.to_string())?;
    ment_jpg(&forras.join("uj1.jpg"), 240, 180, [190, 45, 45])?;
    ment_jpg(&forras.join("uj2.jpg"), 180, 240, [45, 160, 65])?;
    let (forras_val, cel_val) = (forras.clone(), cel.clone());
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        Some(Arc::new(move |_, _| Ok(Some(forras_val.clone())))),
        None,
        Some(Arc::new(move |_, _| Ok(Some(cel_val.clone())))),
        Some(Arc::new(Vec::new)),
    );
    megnyit(&mut proba)?;

    // a forrás "Tallózás…" gombja (929,99 74x29) menüt nyit, annak első sora a "Mappa…"
    kattint(&mut proba, 966.0, 113.0);
    assert_eq!(
        proba.app.global::<ImportalasAllapot>().get_nyitott_menu(),
        3,
        "a forrás Tallózás gombja nem nyitotta meg a menüt"
    );
    kattint(&mut proba, 939.0, 142.0);
    varj(&mut proba, "a tallózott forrás beolvasva", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_beolvasas_fut() && g.get_talalt_db() == 3
    })?;
    assert_eq!(
        proba
            .app
            .global::<ImportalasAllapot>()
            .get_forras_utvonal()
            .as_str(),
        forras.to_string_lossy()
    );

    // a cél "Tallózás…" gombja betöltött forrásnál: 929,313 74x29
    kattint(&mut proba, 966.0, 327.0);
    let vart_cel = cel.to_string_lossy().into_owned();
    varj(&mut proba, "a tallózott cél beállt", move |p| {
        p.app
            .global::<ImportalasAllapot>()
            .get_cel_utvonal()
            .as_str()
            == vart_cel
    })?;

    // a kézi mappanév mezője (497,410 506x25): kattintás, majd gépelés
    kattint(&mut proba, 700.0, 422.0);
    assert!(
        proba
            .app
            .global::<ImportalasAllapot>()
            .get_kezi_mezo_fokuszban(),
        "a kézi mappanév mezője nem kapott fókuszt"
    );
    gepel(&mut proba, "Nyaralas");
    assert_eq!(
        proba
            .app
            .global::<ImportalasAllapot>()
            .get_kezi_mappanev()
            .as_str(),
        "Nyaralas"
    );

    // "Az összes importálása" (621,656 143x29)
    assert!(proba
        .app
        .global::<ImportalasAllapot>()
        .get_all_engedelyezett());
    kattint(&mut proba, 692.0, 670.0);
    varj(&mut proba, "az importálás kész", |p| {
        let g = p.app.global::<ImportalasAllapot>();
        !g.get_importalas_fut() && g.get_utolso_masolt() == 2
    })?;
    assert_eq!(
        proba.app.global::<ImportalasAllapot>().get_utolso_hibas(),
        0
    );
    let nyaralas = cel.join("Nyaralas");
    assert!(nyaralas.join("uj1.jpg").is_file() && nyaralas.join("uj2.jpg").is_file());
    assert!(!nyaralas.join("dup1.jpg").exists());

    // a mappa és a képei megjelennek a könyvtárban
    varj(&mut proba, "az importált mappa a könyvtárban", |p| {
        let mappak = p.app.get_mappak();
        (0..mappak.row_count()).any(|i| mappak.row_data(i).is_some_and(|m| m.nev == "Nyaralas"))
            && p.kezelo
                .allapot
                .borrow()
                .fotok
                .iter()
                .any(|foto| foto.ut == nyaralas.join("uj1.jpg"))
    })
}
