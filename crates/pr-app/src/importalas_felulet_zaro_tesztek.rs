//! Az importálás panel #685 jegyének maradék pontjai: parancssori gyökér, haladás, a figyelt
//! mappák mentési hibája, az importált kép a rácsban, buboréksúgók, a leírás tördelése és a
//! bélyegrács görgetősávja. Valódi egéreseménnyel, a kirajzolt képből olvasva.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use image::RgbImage;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};

use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::ImportalasAllapot;
use crate::importalas::{Forras, Meghajto};
use crate::importalas_felulet_munkas::ImportMunkaEsemeny;
use crate::MenuAllapot;

use super::lelet_tesztek::{gepel, megnyit};
use super::tesztek::{billentyu, fajl_rendszer_proba, kattint, ment_jpg, varj, Eredmeny};

pub(super) const SZELES: u32 = 1013;
pub(super) const MAGAS: u32 = 800;
pub(super) const IMPORT_GOMB: (f32, f32) = (61.0, 49.0);
pub(super) const OSSZES_IMPORTALASA: (f32, f32) = (692.0, 670.0);
const BEZARAS: (f32, f32) = (970.0, 670.0);
pub(super) const PIROS: [u8; 3] = [190, 45, 45];

pub(super) fn imp(proba: &Proba) -> ImportalasAllapot<'_> {
    proba.app.global::<ImportalasAllapot>()
}

pub(super) fn rajzol(proba: &mut Proba, szel: u32, mag: u32) -> Result<RgbImage, String> {
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); (szel * mag) as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel as usize);
    });
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(szel, mag, nyers).ok_or_else(|| "rossz képméret".to_owned())
}

/// Megnyitja a panelt, és a megadott forrással és céllal kitölti, a fájlok számát megvárva.
pub(super) fn megnyit_forrassal(proba: &mut Proba, forras: &Path, cel: &Path, db: i32) -> Eredmeny {
    proba
        .ablak
        .set_size(slint::PhysicalSize::new(SZELES, MAGAS));
    kattint(proba, IMPORT_GOMB.0, IMPORT_GOMB.1);
    varj(proba, "a panel beállításai", |p| {
        p.kezelo.importalas.teszthez_beallitas_betoltve()
    })?;
    proba.kezelo.importalas.teszthez_forrast_beallit(
        &proba.app,
        Forras::Mappa(forras.to_string_lossy().into_owned()),
        Some(&cel.to_string_lossy()),
    );
    varj(proba, "a forrás beolvasva", |p| {
        !imp(p).get_beolvasas_fut() && imp(p).get_talalt_db() == db
    })?;
    imp(proba).invoke_kezi_mappanev_valtozott("Nyaralas".into());
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
    Ok(())
}

pub(super) fn mutato(proba: &Proba, x: f32, y: f32) {
    proba.ablak.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
    slint::platform::update_timers_and_animations();
}

pub(super) fn mappanevek(proba: &Proba) -> Vec<String> {
    let mappak = proba.app.get_mappak();
    (0..mappak.row_count())
        .filter_map(|i| mappak.row_data(i))
        .map(|m| m.nev.to_string())
        .collect()
}

/// Parancssori gyökérrel induló programnál az importált célmappa is megjelenik a nézetben, míg
/// a korábban mentett idegen figyelt mappák kizárva maradnak (PicasaPy mérés, #777).
#[test]
fn parancssori_gyokerrel_az_importalas_utani_ujraolvasas_csak_a_megadott_mappat_tolti_685(
) -> Eredmeny {
    // a próbakörnyezet parancssori gyökérrel indul (`csak_gyoker`)
    let (tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("parancssori-gyoker")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    let masik = tar.0.join("masik");
    ment_jpg(&forras.join("uj.jpg"), 240, 180, PIROS)?;
    ment_jpg(&masik.join("idegen.jpg"), 240, 180, [45, 160, 65])?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[masik.to_string_lossy().into_owned()]),
    )
    .map_err(|e| e.to_string())?;

    let elotte = mappanevek(&proba);
    assert!(
        !elotte.iter().any(|n| n == "masik" || n == "Nyaralas"),
        "az importálás előtti mappalista váratlan mappát tartalmaz: {elotte:?}"
    );
    megnyit_forrassal(&mut proba, &forras, &cel, 1)?;
    kattint(&mut proba, OSSZES_IMPORTALASA.0, OSSZES_IMPORTALASA.1);
    varj(&mut proba, "az importálás és újraolvasás kész", |p| {
        !imp(p).get_importalas_fut()
            && imp(p).get_utolso_masolt() == 1
            && mappanevek(p).iter().any(|n| n == "Nyaralas")
    })?;

    let nevek = mappanevek(&proba);
    assert!(
        nevek.iter().any(|n| n == "Album1") && nevek.iter().any(|n| n == "Nyaralas"),
        "a parancssori gyökér vagy az importált mappa hiányzik: {nevek:?}"
    );
    assert!(
        !nevek.iter().any(|n| n == "masik"),
        "a korábban mentett idegen figyelt mappa bejött: {nevek:?}"
    );
    let fotok: Vec<_> = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .map(|f| f.ut.clone())
        .collect();
    assert!(
        fotok
            .iter()
            .any(|ut| ut == &cel.join("Nyaralas").join("uj.jpg")),
        "az importált kép nem jelent meg a nézetben: {fotok:?}"
    );
    assert!(
        !fotok.iter().any(|ut| ut.starts_with(&masik)),
        "az idegen mappa képe is bekerült: {fotok:?}"
    );
    let _ = keptar;
    Ok(())
}

/// Importálás közben a haladás számlálói és felirata fájlonként frissülnek. A próba a munkaszál
/// eseményeit egyenként veszi át, így a köztes állapotokat is látja.
#[test]
fn importalas_kozben_a_haladas_fajlonkent_frissul_685() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("haladas")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    for (nev, szin) in [
        ("uj1.jpg", PIROS),
        ("uj2.jpg", [45, 160, 65]),
        ("uj3.jpg", [9, 9, 99]),
    ] {
        ment_jpg(&forras.join(nev), 240, 180, szin)?;
    }
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    megnyit_forrassal(&mut proba, &forras, &cel, 3)?;

    let hely = LogicalPosition::new(OSSZES_IMPORTALASA.0, OSSZES_IMPORTALASA.1);
    for esemeny in [
        WindowEvent::PointerMoved { position: hely },
        WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Left,
        },
        WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Left,
        },
    ] {
        proba.ablak.dispatch_event(esemeny);
    }
    assert!(imp(&proba).get_importalas_fut(), "az import nem indult el");

    let mut latott = Vec::new();
    loop {
        let esemeny = proba
            .kezelo
            .importalas
            .belso
            .borrow()
            .be
            .recv_timeout(Duration::from_secs(20))
            .map_err(|e| format!("nem jött importesemény: {e}"))?;
        let halad = matches!(esemeny, ImportMunkaEsemeny::ImportHalad { .. });
        let vege = matches!(esemeny, ImportMunkaEsemeny::ImportKesz { .. });
        proba
            .kezelo
            .importalas
            .belso
            .borrow_mut()
            .esemenyt_kezel(esemeny);
        proba.kezelo.importalas.belso.borrow().tukroz(&proba.app);
        if halad {
            let a = imp(&proba);
            latott.push((
                a.get_kesz_db(),
                a.get_osszes_db(),
                a.get_haladas_szoveg().to_string(),
            ));
        }
        if vege {
            break;
        }
    }
    assert_eq!(
        latott.iter().map(|(k, o, _)| (*k, *o)).collect::<Vec<_>>(),
        [(1, 3), (2, 3), (3, 3)]
    );
    for (kesz, _, szoveg) in &latott {
        assert!(
            szoveg.starts_with(&format!("{kesz} / 3 importálva")),
            "{szoveg}"
        );
    }
    Ok(())
}

/// Ha a figyelt mappák listája nem írható, a másolás megmarad, a hiba pedig a panelen látszik.
#[test]
fn a_figyelt_mappak_mentesi_hibaja_latszik_es_a_masolas_megmarad_685() -> Eredmeny {
    let (tar, _keptar, gyorstar, mut proba) = fajl_rendszer_proba("mentesi-hiba")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    ment_jpg(&forras.join("uj1.jpg"), 240, 180, PIROS)?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    megnyit_forrassal(&mut proba, &forras, &cel, 1)?;
    // mappa a fájl helyén: a mentés olvasása is, írása is hibázik
    let lista = gyorstar.join("watchedfolders.txt");
    let _ = fs::remove_file(&lista);
    fs::create_dir_all(&lista).map_err(|e| e.to_string())?;

    kattint(&mut proba, OSSZES_IMPORTALASA.0, OSSZES_IMPORTALASA.1);
    varj(&mut proba, "az importálás kész", |p| {
        !imp(p).get_importalas_fut() && imp(p).get_utolso_masolt() == 1
    })?;
    assert!(imp(&proba).get_van_hiba(), "a mentési hiba nem látszik");
    assert!(!imp(&proba).get_hiba_szoveg().is_empty());
    assert!(cel.join("Nyaralas").join("uj1.jpg").is_file());
    Ok(())
}

/// Az importált kép a panel bezárása után kirajzolódik a könyvtár rácsában.
#[test]
fn az_importalt_kep_a_racsban_kirajzolodik_685() -> Eredmeny {
    let (tar, _keptar, gyorstar, mut proba) = fajl_rendszer_proba("racsrajz")?;
    // a mentett figyelt mappák szerint olvas újra, mint a paraméter nélküli indítás
    proba.kezelo.csak_gyoker = false;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    ment_jpg(&forras.join("uj1.jpg"), 800, 600, PIROS)?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &proba.kezelo.munkak,
        proba.kezelo.eredmeny_kuldo(),
        &gyorstar,
    );
    megnyit_forrassal(&mut proba, &forras, &cel, 1)?;
    kattint(&mut proba, OSSZES_IMPORTALASA.0, OSSZES_IMPORTALASA.1);
    varj(&mut proba, "az importált mappa a könyvtárban", |p| {
        !imp(p).get_importalas_fut() && mappanevek(p).iter().any(|n| n == "Nyaralas")
    })?;
    kattint(&mut proba, BEZARAS.0, BEZARAS.1);
    assert!(!imp(&proba).get_nyitva(), "a panel nem zárult be");

    let veg = Instant::now() + Duration::from_secs(20);
    loop {
        let kep = rajzol(&mut proba, SZELES, MAGAS)?;
        let piros = (250..1000)
            .flat_map(|x| (70..640).map(move |y| (x, y)))
            .filter(|(x, y)| {
                let p = kep.get_pixel(*x, *y).0;
                p.iter().zip(PIROS).all(|(a, b)| a.abs_diff(b) <= 25)
            })
            .count();
        if piros > 200 {
            return Ok(());
        }
        if Instant::now() > veg {
            return Err(format!(
                "az importált kép nem rajzolódott ki (piros: {piros})"
            ));
        }
        std::thread::sleep(Duration::from_millis(30));
        proba.kezelo.utem(&proba.app);
    }
}

/// A buboréksúgó krém hátterének befoglalója egy sávban.
fn sugo_dobozai(kep: &RgbImage, fent: u32, lent: u32) -> Option<(u32, u32, u32, u32)> {
    let mut doboz: Option<(u32, u32, u32, u32)> = None;
    for y in fent..lent {
        for x in 0..kep.width() {
            if kep.get_pixel(x, y).0 == [0xf4, 0xf1, 0xe5] {
                let (b, f, j, l) = doboz.unwrap_or((x, y, x, y));
                doboz = Some((b.min(x), f.min(y), j.max(x), l.max(y)));
            }
        }
    }
    doboz
}

/// A Feltöltés (letiltva is), az Opciók és a két lapozógomb 600 ms után buboréksúgót nyit a gomb
/// fölött, a panelen belül; az egér elvitelekor eltűnik.
#[test]
fn a_feltoltes_opciok_es_lapozo_gombok_buboreksugoja_megjelenik_685() -> Eredmeny {
    let (tar, keptar, _gyorstar, mut proba) = fajl_rendszer_proba("buborek")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    fs::copy(
        keptar.join("Album1").join("dup1.jpg"),
        forras.join("dup1.jpg"),
    )
    .map_err(|e| e.to_string())?;
    ment_jpg(&forras.join("uj1.jpg"), 240, 180, PIROS)?;
    ment_jpg(&forras.join("uj2.jpg"), 180, 240, [45, 160, 65])?;
    megnyit_forrassal(&mut proba, &forras, &cel, 3)?;
    // a második képen mindkét lapozógomb él
    kattint(&mut proba, 991.0, 289.0);
    assert_eq!(imp(&proba).get_aktualis_index(), 1);

    for (nev, kozep, teteje, vart_sugo) in [
        (
            "Feltöltés",
            895.0_f32,
            165_u32,
            "Feltöltés a Picasa Webalbumokba…",
        ),
        ("Opciók", 973.0, 165, "Online opciók"),
        ("előző", 959.0, 275, "Az előző fénykép megtekintése"),
        ("következő", 991.0, 275, "A következő fénykép megtekintése"),
    ] {
        mutato(&proba, kozep, teteje as f32 + 14.0);
        // 600 ms késleltetés előtt a buboréksúgó nem jelenhet meg.
        std::thread::sleep(Duration::from_millis(120));
        let koran = rajzol(&mut proba, SZELES, MAGAS)?;
        assert!(
            imp(&proba).get_aktiv_sugo_szoveg().is_empty()
                && sugo_dobozai(&koran, teteje - 28, teteje - 1).is_none(),
            "{nev}: a súgó 600 ms előtt megjelent"
        );

        let veg = Instant::now() + Duration::from_secs(3);
        let kep = loop {
            let akt = rajzol(&mut proba, SZELES, MAGAS)?;
            if imp(&proba).get_aktiv_sugo_szoveg().as_str() == vart_sugo
                && sugo_dobozai(&akt, teteje - 28, teteje - 1).is_some()
            {
                break akt;
            }
            if Instant::now() > veg {
                return Err(format!(
                    "{nev}: határidőn belül nem jelent meg a súgó (aktív: {:?})",
                    imp(&proba).get_aktiv_sugo_szoveg()
                ));
            }
            std::thread::sleep(Duration::from_millis(25));
            proba.kezelo.utem(&proba.app);
        };
        assert_eq!(imp(&proba).get_aktiv_sugo_szoveg().as_str(), vart_sugo);
        let (bal, _, jobb, lent) = sugo_dobozai(&kep, teteje - 28, teteje - 1)
            .ok_or_else(|| format!("{nev}: nincs buboréksúgó"))?;
        assert!(jobb - bal > 60, "{nev}: keskeny súgó {bal}..{jobb}");
        assert!(lent < teteje, "{nev}: a súgó nem a gomb fölött van");
        assert!(jobb < SZELES, "{nev}: a súgó kilóg az ablakból");
        assert!(
            bal as f32 <= kozep && kozep <= jobb as f32,
            "{nev}: a súgó nem a gomb fölött van vízszintesen"
        );

        mutato(&proba, 5.0, 400.0);
        let kep = rajzol(&mut proba, SZELES, MAGAS)?;
        assert!(
            imp(&proba).get_aktiv_sugo_szoveg().is_empty(),
            "{nev}: az aktív súgó szövege nem törlődött"
        );
        assert!(
            sugo_dobozai(&kep, teteje - 28, teteje - 1).is_none(),
            "{nev}: a súgó nem tűnt el"
        );
    }
    Ok(())
}

/// Keskeny ablakban a felső leírás a második sorba tördelődik, nem vágódik le.
#[test]
fn a_felso_leiras_keskeny_ablakban_tordelodik_685() -> Eredmeny {
    let (_tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("tordeles")?;
    let masodik_sor = |kep: &RgbImage| {
        (12..590)
            .flat_map(|x| (92..103).map(move |y| (x, y)))
            .filter(|(x, y)| kep.get_pixel(*x, *y).0[0] < 0xc0)
            .count()
    };
    proba
        .ablak
        .set_size(slint::PhysicalSize::new(SZELES, MAGAS));
    kattint(&mut proba, IMPORT_GOMB.0, IMPORT_GOMB.1);
    assert!(imp(&proba).get_nyitva());
    let szeles = rajzol(&mut proba, SZELES, MAGAS)?;
    assert_eq!(masodik_sor(&szeles), 0, "széles ablakban egy sor a leírás");

    proba.ablak.set_size(slint::PhysicalSize::new(600, MAGAS));
    let keskeny = rajzol(&mut proba, 600, MAGAS)?;
    assert!(
        masodik_sor(&keskeny) > 20,
        "keskeny ablakban nincs második sor"
    );
    Ok(())
}

/// A bélyegrács jobb szélén látható görgetősáv van, ha a képek nem férnek ki, és húzással
/// görget.
#[test]
fn a_belyegkepracs_gorgetosavja_latszik_es_huzhato_685() -> Eredmeny {
    let (tar, keptar, _gyorstar, mut proba) = fajl_rendszer_proba("gorgetosav")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    fs::copy(
        keptar.join("Album1").join("dup1.jpg"),
        forras.join("dup1.jpg"),
    )
    .map_err(|e| e.to_string())?;
    for sorszam in 0..13_u8 {
        ment_jpg(
            &forras.join(format!("uj{sorszam:02}.jpg")),
            240,
            180,
            [10 + sorszam * 15, 80, 120],
        )?;
    }
    megnyit_forrassal(&mut proba, &forras, &cel, 14)?;

    // a rács 14..182 x 316..681; a sáv a jobb szélén 10 képpont
    let sav_x = 177;
    let fogantyu = |kep: &RgbImage, y: u32| {
        let [r, g, b] = kep.get_pixel(sav_x, y).0;
        r == g && g == b && (0xc0..=0xe4).contains(&r)
    };
    let eleje = rajzol(&mut proba, SZELES, MAGAS)?;
    assert!(fogantyu(&eleje, 330), "a fogantyú nem látszik fent");
    assert!(!fogantyu(&eleje, 660), "lent még csak a sín van");

    let pont = |y: f32| LogicalPosition::new(sav_x as f32, y);
    proba.ablak.dispatch_event(WindowEvent::PointerMoved {
        position: pont(330.0),
    });
    proba.ablak.dispatch_event(WindowEvent::PointerPressed {
        position: pont(330.0),
        button: PointerEventButton::Left,
    });
    for y in [420.0, 520.0, 620.0, 675.0] {
        proba
            .ablak
            .dispatch_event(WindowEvent::PointerMoved { position: pont(y) });
        slint::platform::update_timers_and_animations();
    }
    proba.ablak.dispatch_event(WindowEvent::PointerReleased {
        position: pont(675.0),
        button: PointerEventButton::Left,
    });
    let vege = rajzol(&mut proba, SZELES, MAGAS)?;
    assert!(fogantyu(&vege, 660), "a fogantyú nem ment le");
    assert!(!fogantyu(&vege, 330), "fent már csak a sín van");

    // a felső cellában már egy lejjebb lévő kép áll
    kattint(&mut proba, 50.0, 352.0);
    assert!(
        imp(&proba).get_aktualis_index() >= 4,
        "a rács nem gördült: {}",
        imp(&proba).get_aktualis_index()
    );
    Ok(())
}

/// A kézi mappanév mezője egy kétszázszoros forrásnál, az egyetlen, nem másodpéldány képnél.
const KEZI_MEZO: (f32, f32) = (700.0, 405.0);
/// A bezárási kérdés "Kilépés most" gombja.
pub(super) const KILEPES_MOST: (f32, f32) = (542.0, 445.0);

/// Egy kattintás `utem` nélkül: a munkaszál üzenetei nem dolgozódnak fel.
pub(super) fn utem_nelkul_kattint(proba: &mut Proba, (x, y): (f32, f32)) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    for esemeny in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        proba.ablak.dispatch_event(esemeny);
        slint::platform::update_timers_and_animations();
    }
}

/// Egy képes forrás és egy üres cél a `tar` alatt, a panelen kiválasztva.
fn megnyit_egy_keppel(proba: &mut Proba, tar: &Path) -> Eredmeny {
    let forras = tar.join("forras");
    let cel = tar.join("cel");
    ment_jpg(&forras.join("a.jpg"), 240, 180, PIROS)?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    megnyit_forrassal(proba, &forras, &cel, 1)
}

/// Futó import alatt a Fájl > Kilépés ugyanazt a kérdést teszi fel, mint az ablak X gombja, és
/// csak a "Kilépés most" lép ki a programból.
#[test]
fn a_fajl_menu_kilepese_futo_import_alatt_kerdez_lelet685() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("menu-kilepes-import")?;
    let kilepesek = Rc::new(Cell::new(0));
    let szamlalo = Rc::clone(&kilepesek);
    crate::menusor_felulet::bekot_kilepessel(&proba.app, move || szamlalo.set(szamlalo.get() + 1));
    megnyit_egy_keppel(&mut proba, &tar.0)?;
    utem_nelkul_kattint(&mut proba, OSSZES_IMPORTALASA);
    assert!(imp(&proba).get_importalas_fut(), "az import nem indult el");

    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileExit".into());
    slint::platform::update_timers_and_animations();
    assert_eq!(kilepesek.get(), 0, "a menü kérdés nélkül kilépett");
    assert!(
        imp(&proba).get_foablak_bezaras_kerdes(),
        "nincs bezárási kérdés"
    );

    utem_nelkul_kattint(&mut proba, KILEPES_MOST);
    assert_eq!(kilepesek.get(), 1, "a Kilépés most nem lépett ki");
    assert!(!proba.app.window().is_visible());
    Ok(())
}

/// A bezárási kérdés magához veszi a billentyűket: a mögötte álló mappanév mezője nem gépel, az
/// Enter nem indít importot.
#[test]
fn a_bezarasi_kerdes_alatt_a_mappanev_mezo_nem_kap_billentyut_lelet685() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("kerdes-fokusz")?;
    megnyit_egy_keppel(&mut proba, &tar.0)?;
    kattint(&mut proba, KEZI_MEZO.0, KEZI_MEZO.1);
    assert!(
        imp(&proba).get_kezi_mezo_fokuszban(),
        "a mező nem kapott fókuszt"
    );
    let mappanev = imp(&proba).get_kezi_mappanev();

    imp(&proba).set_foablak_bezaras_kerdes(true);
    slint::platform::update_timers_and_animations();
    gepel(&mut proba, "xy");
    assert_eq!(
        imp(&proba).get_kezi_mappanev(),
        mappanev,
        "a gépelés a kérdés mögötti mezőbe jutott"
    );
    billentyu(&mut proba, Key::Return, false);
    assert!(
        !imp(&proba).get_importalas_fut(),
        "az Enter importot indított a kérdés mögött"
    );
    billentyu(&mut proba, Key::Escape, false);
    assert!(!imp(&proba).get_foablak_bezaras_kerdes());
    Ok(())
}

/// A nyitott panel Importálás gombja a meghajtólistát frissíti (PicasaPy `open()`), a beírt
/// mappanév megmarad.
#[test]
fn az_ujranyomas_frissiti_a_meghajtolistat_lelet685() -> Eredmeny {
    let (_tar, keptar, gyorstar, mut proba) = fajl_rendszer_proba("ujranyomas-meghajtok")?;
    let meghajtok = Arc::new(Mutex::new(Vec::<Meghajto>::new()));
    let hivasok = Arc::new(AtomicUsize::new(0));
    let (lista, szamlalo) = (Arc::clone(&meghajtok), Arc::clone(&hivasok));
    proba.kezelo.importalas.teszthez_beallit(
        keptar,
        Some(gyorstar),
        None,
        None,
        None,
        Some(Arc::new(move || {
            let most = lista.lock().map(|l| l.clone()).unwrap_or_default();
            szamlalo.fetch_add(1, Ordering::SeqCst);
            most
        })),
    );
    megnyit(&mut proba)?;
    varj(&mut proba, "az első felderítés", |_| {
        hivasok.load(Ordering::SeqCst) == 1
    })?;
    imp(&proba).invoke_kezi_mappanev_valtozott("Sajat".into());

    // a kártyát a panel megnyitása után dugják be
    meghajtok
        .lock()
        .map_err(|e| e.to_string())?
        .push(Meghajto::uj("/media/KARTYA", "KARTYA", true));
    kattint(&mut proba, IMPORT_GOMB.0, IMPORT_GOMB.1);
    varj(&mut proba, "a frissített meghajtólista", |p| {
        imp(p).get_meghajto_feliratok().row_count() == 1
    })?;
    assert_eq!(imp(&proba).get_kezi_mappanev().as_str(), "Sajat");
    Ok(())
}

/// Forgatáskor a bélyegkép azonnal az új állásba fordul (ahogy a PicasaPy-ban, #777/#798),
/// soha nem villan vissza a régi állásba és nem tűnik el a dekódolás előtt sem.
#[test]
fn masodik_forgatasnal_a_belyegkep_az_elozo_allapotot_mutatja_lelet685() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("forgatas-belyeg")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    super::tesztek_777::kettszin_jpg(&forras.join("a.jpg"), 240, 180)?;
    megnyit_forrassal(&mut proba, &forras, &cel, 1)?;
    let meret = |p: &Proba| {
        imp(p)
            .get_kepek()
            .row_data(0)
            .and_then(|kep| kep.van_belyeg.then(|| kep.belyeg.size()))
    };
    varj(&mut proba, "a forgatatlan bélyegkép", |p| {
        meret(p).is_some_and(|m| m.width > m.height)
    })?;
    let ut = imp(&proba)
        .get_kepek()
        .row_data(0)
        .ok_or("nincs kép a rácsban")?
        .utvonal;

    // Azonnali elfordulás 0 -> 1 -> 2 -> 3 között külön háttérdekódolás és `utem` nélkül is.
    imp(&proba).invoke_kep_forgatva(ut.clone(), 1);
    let elso = meret(&proba).ok_or("az 1. forgatásnál eltűnt a bélyegkép")?;
    assert!(
        elso.height > elso.width,
        "az 1. forgatás után nem álló: {elso:?}"
    );

    imp(&proba).invoke_kep_forgatva(ut.clone(), 1);
    let masodik = meret(&proba).ok_or("a 2. forgatásnál eltűnt a bélyegkép")?;
    assert!(
        masodik.width > masodik.height,
        "a 2. forgatás után nem fekvő: {masodik:?}"
    );

    imp(&proba).invoke_kep_forgatva(ut, 1);
    let harmadik = meret(&proba).ok_or("a 3. forgatásnál eltűnt a bélyegkép")?;
    assert!(
        harmadik.height > harmadik.width,
        "a 3. forgatás után nem álló: {harmadik:?}"
    );
    Ok(())
}
