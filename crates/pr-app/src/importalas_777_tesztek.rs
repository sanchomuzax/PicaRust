//! A #777 (és a #778/#798 átnézés) importálási viselkedéstesztjei.

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use image::{Rgb, RgbImage};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model};

use crate::felulet::importalas_felulet::kezelok::esemenyhurokkal_kilepes_importtal;
use crate::MenuAllapot;

use super::tesztek::{billentyu, fajl_rendszer_proba, kattint, ment_jpg, varj, Eredmeny};
use super::zaro_tesztek::{
    imp, megnyit_forrassal, rajzol, utem_nelkul_kattint, KILEPES_MOST, MAGAS, OSSZES_IMPORTALASA,
    PIROS, SZELES,
};

/// Fent piros (`[220, 40, 35]`), lent kék (`[35, 70, 215]`) kétszínű fekvő JPEG.
pub(super) fn kettszin_jpg(ut: &Path, szel: u32, mag: u32) -> Eredmeny {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
    }
    let kep = RgbImage::from_fn(szel, mag, |_, y| {
        if y < mag / 2 {
            Rgb([220, 40, 35])
        } else {
            Rgb([35, 70, 215])
        }
    });
    kep.save(ut).map_err(|e| e.to_string())
}

fn fogantyu_keppont(kep: &RgbImage, x: u32, y: u32) -> bool {
    let [r, g, b] = kep.get_pixel(x, y).0;
    r == g && g == b && (0xc0..=0xe4).contains(&r)
}

fn nagy_kep_felso_piros(kep: &slint::Image) -> Option<bool> {
    let puffer = kep.to_rgb8()?;
    let szel = puffer.width() as usize;
    let mag = puffer.height() as usize;
    let sorok = puffer.as_slice();
    let felso = &sorok[(mag / 4) * szel + szel / 2];
    let also = &sorok[((mag * 3) / 4) * szel + szel / 2];
    Some(u16::from(felso.r) > u16::from(felso.b) + 80 && u16::from(also.b) > u16::from(also.r) + 80)
}

/// A görgetősáv sínjére kattintás közvetlenül a kattintás helyére ugrik (a fogantyú közepét oda
/// igazítja), nem egy oldalt lapoz (PicasaPy `PicasaScrollBar` mérés, #777).
#[test]
fn a_belyegkepracs_gorgetosav_sinjere_kattintas_a_helyere_ugrik_777() -> Eredmeny {
    let (tar, keptar, _gyorstar, mut proba) = fajl_rendszer_proba("gorgetosav-ugras")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    fs::copy(
        keptar.join("Album1").join("dup1.jpg"),
        forras.join("dup1.jpg"),
    )
    .map_err(|e| e.to_string())?;
    for sorszam in 0..25_u8 {
        ment_jpg(
            &forras.join(format!("uj{sorszam:02}.jpg")),
            240,
            180,
            [10 + sorszam * 8, 80, 120],
        )?;
    }
    megnyit_forrassal(&mut proba, &forras, &cel, 26)?;

    let sav_x = 177.0_f32;
    // A rács teteje ~316 px, alja ~681 px; a sín aljára (y=655) kattintva a fogantyú az aljára ugrik,
    // még ha a lapozós kód egy lapnál lejjebb még csak a közepén tartana is.
    let eleje = rajzol(&mut proba, SZELES, MAGAS)?;
    assert!(fogantyu_keppont(&eleje, sav_x as u32, 330));
    assert!(!fogantyu_keppont(&eleje, sav_x as u32, 655));

    kattint(&mut proba, sav_x, 655.0);
    let lent = rajzol(&mut proba, SZELES, MAGAS)?;
    assert!(
        fogantyu_keppont(&lent, sav_x as u32, 655),
        "a sínre kattintás nem ugrott közvetlenül a kattintás helyére"
    );
    assert!(!fogantyu_keppont(&lent, sav_x as u32, 330));

    // Második kattintás ugyanarra a helyre nem mozdítja el tovább.
    kattint(&mut proba, sav_x, 655.0);
    let ujra = rajzol(&mut proba, SZELES, MAGAS)?;
    assert!(fogantyu_keppont(&ujra, sav_x as u32, 655));

    // Visszaugrás a sín tetejére (y=330).
    kattint(&mut proba, sav_x, 330.0);
    let fent = rajzol(&mut proba, SZELES, MAGAS)?;
    assert!(
        fogantyu_keppont(&fent, sav_x as u32, 330),
        "a sín tetejére kattintás nem ugrott vissza a tetejére"
    );
    assert!(!fogantyu_keppont(&fent, sav_x as u32, 655));
    Ok(())
}

/// Két fekvő kép: az első elforgatása azonnal elfordítja a bélyeg- és nagy képet, előre és
/// vissza lapozás után a nagy előnézet látszik és forgatáskor sem üres vagy elavult (#798/#777).
#[test]
fn forgatas_elore_vissza_lapozas_es_ujabb_forgatas_nagy_elonezete_777() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("forgatas-lapozas")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    kettszin_jpg(&forras.join("a.jpg"), 240, 180)?;
    kettszin_jpg(&forras.join("b.jpg"), 240, 180)?;
    megnyit_forrassal(&mut proba, &forras, &cel, 2)?;
    varj(&mut proba, "mindkét bélyegkép és a nagy kép", |p| {
        let g = imp(p);
        let kepek = g.get_kepek();
        g.get_van_nagy_kep()
            && kepek.row_count() == 2
            && kepek.row_data(0).is_some_and(|k| k.van_belyeg)
            && kepek.row_data(1).is_some_and(|k| k.van_belyeg)
    })?;

    let a_ut = imp(&proba)
        .get_kepek()
        .row_data(0)
        .ok_or("hiányzó első kép")?
        .utvonal;

    // 1. forgatás (+1): azonnal álló (portrait) mind a rácsban, mind a nagy előnézetben.
    imp(&proba).invoke_kep_forgatva(a_ut.clone(), 1);
    assert!(imp(&proba).get_van_nagy_kep());
    let n1 = imp(&proba).get_nagy_kep().size();
    assert!(
        n1.height > n1.width,
        "a nagy kép nem fordult azonnal állóba: {n1:?}"
    );

    // Előre lapozás b.jpg-re, majd vissza a.jpg-re `utem` nélkül is.
    imp(&proba).invoke_lapozas(1);
    assert_eq!(imp(&proba).get_aktualis_index(), 1);
    assert!(imp(&proba).get_van_nagy_kep());
    let nb = imp(&proba).get_nagy_kep().size();
    assert!(nb.width > nb.height, "a második kép nem fekvő: {nb:?}");

    imp(&proba).invoke_lapozas(-1);
    assert_eq!(imp(&proba).get_aktualis_index(), 0);
    assert!(
        imp(&proba).get_van_nagy_kep(),
        "visszalapozáskor üres a nagy előnézet"
    );
    let nv = imp(&proba).get_nagy_kep().size();
    assert!(
        nv.height > nv.width,
        "visszalapozáskor nem maradt álló: {nv:?}"
    );

    // Újabb forgatás (+1 -> 180°): azonnal 180°-os fekvő (alul piros, felül kék), nem tűnik el.
    imp(&proba).invoke_kep_forgatva(a_ut, 1);
    assert!(
        imp(&proba).get_van_nagy_kep(),
        "a második forgatásnál üres lett a nagy előnézet"
    );
    let n2 = imp(&proba).get_nagy_kep();
    let n2_meret = n2.size();
    assert!(
        n2_meret.width > n2_meret.height,
        "180°-nál nem fekvő: {n2_meret:?}"
    );
    assert_eq!(
        nagy_kep_felso_piros(&n2),
        Some(false),
        "180°-nál nem fordult fejjel lefelé a nagy előnézet"
    );
    Ok(())
}

/// Visszalapozás után a félbehagyott kép újra lekérődik, és nem az előző kép látszik a neve alatt.
#[test]
fn oda_vissza_lapozas_utan_a_masik_kep_a_sajat_kepet_mutatja_777() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("oda-vissza-lapozas")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    ment_jpg(&forras.join("a.jpg"), 640, 480, PIROS)?;
    ment_jpg(&forras.join("b.jpg"), 640, 480, [30, 170, 60])?;
    megnyit_forrassal(&mut proba, &forras, &cel, 2)?;
    let nagy = |p: &crate::felulet::racs_tesztek::Proba| imp(p).get_nagy_kep().size().width > 144;
    varj(&mut proba, "az első kép nagy előnézete", nagy)?;

    imp(&proba).invoke_lapozas(1);
    imp(&proba).invoke_lapozas(-1);
    // a második kép kész dekódolása közben érkezik meg, és eldobódik
    let veg = std::time::Instant::now() + std::time::Duration::from_millis(600);
    varj(&mut proba, "a félbehagyott dekódolás", |_| {
        std::time::Instant::now() > veg
    })?;
    imp(&proba).invoke_lapozas(1);
    varj(&mut proba, "a második kép saját nagy előnézete", |p| {
        nagy(p)
            && imp(p).get_nagy_kep().to_rgb8().is_some_and(|k| {
                let kozep = k.as_slice()[k.as_slice().len() / 2];
                kozep.g > kozep.r + 60
            })
    })
}

/// Ha a forgatás megelőzi az első bélyegkép megérkezését, a lapozás után sem maradhat üres a
/// nagy előnézet, és a kért forgatással kell megjelennie (#798/#777).
#[test]
fn belyegkep_elotti_forgatas_lapozas_utan_sem_ures_nagy_elonezet_777() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("korai-forgatas")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    kettszin_jpg(&forras.join("a.jpg"), 240, 180)?;
    kettszin_jpg(&forras.join("b.jpg"), 240, 180)?;
    megnyit_forrassal(&mut proba, &forras, &cel, 2)?;

    let a_ut = imp(&proba)
        .get_kepek()
        .row_data(0)
        .ok_or("hiányzó első kép")?
        .utvonal;
    assert!(
        !imp(&proba)
            .get_kepek()
            .row_data(0)
            .is_some_and(|k| k.van_belyeg),
        "a teszt előfeltétele, hogy a forgatás megelőzze az első bélyegképet"
    );
    // Forgatás az első képkocka elkészülte előtt, majd előre-vissza lapozás.
    imp(&proba).invoke_kep_forgatva(a_ut, 1);
    imp(&proba).invoke_lapozas(1);
    imp(&proba).invoke_lapozas(-1);

    varj(
        &mut proba,
        "az elforgatott nagy előnézet lapozás után",
        |p| {
            let g = imp(p);
            let meret = g.get_nagy_kep().size();
            g.get_van_nagy_kep() && meret.height > meret.width
        },
    )?;
    Ok(())
}

/// A "Kilépés most" futó importnál bevárja az épp futó import befejeződését (akkor is, ha
/// egy nagyobb fájl másolása meghaladja a 2 másodperces beállításmentési keretet), így a
/// csillag, a forgatás és a figyelt mappa kiíródik, `.import-*.resz` nem marad hátra (PicasaPy
/// `wait_for_all_background_workers` 30s mérés, #777). A próba elbukik, ha az import már a
/// bezárási kérés előtt véget ért.
#[test]
fn kilepes_most_bevarja_a_futo_importot_es_kiirja_az_init_777() -> Eredmeny {
    let (tar, _keptar, gyorstar, mut proba) = fajl_rendszer_proba("kilepes-most-bevar")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    for i in 0..25_u8 {
        ment_jpg(
            &forras.join(format!("k{i:02}.jpg")),
            900,
            600,
            [40 + i * 8, 90, 150],
        )?;
    }
    megnyit_forrassal(&mut proba, &forras, &cel, 25)?;
    let elso_ut = imp(&proba)
        .get_kepek()
        .row_data(0)
        .ok_or("hiányzó kép")?
        .utvonal;
    imp(&proba).invoke_kep_csillag_valtva(elso_ut.clone());
    imp(&proba).invoke_kep_forgatva(elso_ut, 1);
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);

    let (ki_iro, ki_torles) = proba.kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();
    crate::menusor_felulet::bekot_kilepessel(&proba.app, || {});

    // A k01.jpg átmeneti `.import-*.resz` fájlja 2,3 másodpercre nyitva marad átnevezés előtt,
    // így a 1,95 mp-es beállítási kereten túl is meg kell várni a fájl végét (#777).
    let (resz_ki, resz_be) = mpsc::channel();
    proba
        .kezelo
        .importalas
        .teszthez_masolas_horgot_beallit(Some(Arc::new(move |ut| {
            if ut.file_name().is_some_and(|n| n == "k01.jpg") {
                let _ = resz_ki.send(());
                std::thread::sleep(Duration::from_millis(2300));
            }
        })));

    // Import indítása, majd azonnali Fájl > Kilépés -> "Kilépés most" és kilépési kör.
    utem_nelkul_kattint(&mut proba, OSSZES_IMPORTALASA);
    assert!(imp(&proba).get_importalas_fut(), "az import nem indult el");
    resz_be
        .recv_timeout(Duration::from_secs(20))
        .map_err(|e| format!("a k01.jpg .resz szakasza nem indult el: {e}"))?;
    assert!(
        cel.join("Nyaralas").join("k00.jpg").is_file(),
        "az első kép nem készült el"
    );

    let import_varas = proba.kezelo.importalas.kilepo_varakozas();
    assert_eq!(
        import_varas.varj_kilepeskor(Duration::ZERO),
        Some(false),
        "az import már a bezárási kérés előtt véget ért"
    );

    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileExit".into());
    slint::platform::update_timers_and_animations();
    assert!(
        imp(&proba).get_foablak_bezaras_kerdes(),
        "a kilépési kérdés nem jelent meg futó importnál"
    );
    utem_nelkul_kattint(&mut proba, KILEPES_MOST);
    assert_eq!(
        import_varas.varj_kilepeskor(Duration::ZERO),
        Some(false),
        "az import már a Kilépés most megnyomása előtt véget ért"
    );
    assert!(
        !cel.join("Nyaralas").join(".picasa.ini").is_file(),
        "a .picasa.ini már a kilépési várakozás előtt létrejött"
    );

    esemenyhurokkal_kilepes_importtal(
        || Ok(()),
        ki_iro.as_deref(),
        ki_torles.as_ref(),
        None,
        Some(&import_varas),
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(
        import_varas.varj_kilepeskor(Duration::ZERO),
        None,
        "a kilépési kör nem várta meg a futó fájl befejeződését"
    );

    let cel_almappa = cel.join("Nyaralas");
    assert!(
        cel_almappa.join("k01.jpg").is_file(),
        "a futó k01.jpg másolása nem fejeződött be"
    );
    let maradek_resz: Vec<_> = fs::read_dir(&cel_almappa)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with(".import-"))
        .collect();
    assert!(
        maradek_resz.is_empty(),
        "félbemaradt .import-*.resz: {maradek_resz:?}"
    );

    let ini_ut = cel_almappa.join(".picasa.ini");
    let ini = fs::read_to_string(&ini_ut).map_err(|e| format!("{}: {e}", ini_ut.display()))?;
    assert!(
        ini.contains("star=yes"),
        "hiányzó star=yes az ini-ben: {ini}"
    );
    assert!(
        ini.contains("rotate=rotate(1)"),
        "hiányzó rotate=rotate(1) az ini-ben: {ini}"
    );

    let figyelt =
        fs::read_to_string(gyorstar.join("watchedfolders.txt")).map_err(|e| e.to_string())?;
    let feloldott_cel = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&cel);
    assert!(
        figyelt.contains(&*cel.to_string_lossy())
            || figyelt.contains(&*feloldott_cel.to_string_lossy()),
        "hiányzó figyelt mappa a watchedfolders.txt-ből: {figyelt}"
    );
    Ok(())
}

/// Az importálás rácsában a beágyazott előnézetes RAW és (elérhető dekóderrel) a videó is
/// valódi bélyegképpel jelenik meg, nem szürke helykitöltővel (#777).
#[test]
fn a_video_es_a_raw_belyegkepe_a_racsban_megjelenik_777() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("video-raw-racs")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&forras).map_err(|e| e.to_string())?;
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;

    // 0. cella: beágyazott kék JPEG előnézettel rendelkező RAW fájl.
    let mut kek_jpg = Vec::new();
    image::DynamicImage::ImageRgb8(RgbImage::from_pixel(240, 180, Rgb([30, 80, 220])))
        .write_to(
            &mut std::io::Cursor::new(&mut kek_jpg),
            image::ImageFormat::Jpeg,
        )
        .map_err(|e| e.to_string())?;
    let mut raw_tarolo = b"CR2-RAW-PRELUDE".to_vec();
    raw_tarolo.extend_from_slice(&kek_jpg);
    fs::write(forras.join("foto.cr2"), &raw_tarolo).map_err(|e| e.to_string())?;

    // 1. cella: piros képkockájú videó (`ffmpeg`-gel, ha elérhető a gépen).
    let kocka = tar.0.join("kocka.png");
    RgbImage::from_pixel(240, 180, Rgb([220, 40, 35]))
        .save(&kocka)
        .map_err(|e| e.to_string())?;
    let video = forras.join("klip.mp4");
    let van_video_dekoder = match std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-loop", "1", "-i"])
        .arg(&kocka)
        .args(["-t", "0.2", "-pix_fmt", "yuv420p"])
        .arg(&video)
        .status()
    {
        Ok(statusz) if statusz.success() => true,
        Ok(statusz) => return Err(format!("a próbavideó nem készült el: {statusz}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::write(&video, b"nincs dekoder").map_err(|e| e.to_string())?;
            false
        }
        Err(e) => return Err(e.to_string()),
    };

    megnyit_forrassal(&mut proba, &forras, &cel, 2)?;
    varj(&mut proba, "RAW és videó bélyegkép a rácsban", |p| {
        let kepek = imp(p).get_kepek();
        kepek.row_count() == 2
            && kepek.row_data(0).is_some_and(|k| k.van_belyeg)
            && kepek.row_data(1).is_some_and(|k| k.van_belyeg)
    })?;

    for magas in [MAGAS - 5, MAGAS, MAGAS + 5] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(SZELES, magas));
        let kep = rajzol(&mut proba, SZELES, magas)?;
        let raw_px = kep.get_pixel(36, 331).0;
        assert!(
            raw_px[2] > 170 && raw_px[0] < 70,
            "a RAW bélyegkép nem jelent meg a rácsban (magasság {magas}): {raw_px:?}"
        );
        let video_px = kep.get_pixel(116, 331).0;
        if van_video_dekoder {
            assert!(
                video_px[0] > 170 && video_px[2] < 70,
                "a videó bélyegkép nem jelent meg a rácsban (magasság {magas}): {video_px:?}"
            );
        } else {
            assert_eq!(
                video_px,
                [232, 232, 232],
                "dekóder nélküli videó helyén nem a helykitöltő látszik: {video_px:?}"
            );
        }
    }
    Ok(())
}

/// Nyitott importpanelnél, még nem importált képekkel az ablak X gombja és a Fájl > Kilépés is
/// felteszi a "A PicaRust bezárása előtt importálja a képeket?" kérdést (PicasaPy mérés, #777).
#[test]
fn kilepes_elotti_import_kerdes_es_kilepes_777() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("bezaras-elott-kilep")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    ment_jpg(&forras.join("a.jpg"), 240, 180, PIROS)?;
    megnyit_forrassal(&mut proba, &forras, &cel, 1)?;

    let kilepesek = Rc::new(Cell::new(0usize));
    let szamlalo = Rc::clone(&kilepesek);
    crate::menusor_felulet::bekot_kilepessel(&proba.app, move || szamlalo.set(szamlalo.get() + 1));

    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuFileExit".into());
    slint::platform::update_timers_and_animations();
    assert_eq!(kilepesek.get(), 0);
    assert!(imp(&proba).get_bezaras_elotti_kerdes());

    // Esc bezárja a kérdést, a panel nyitva marad.
    billentyu(&mut proba, Key::Escape, false);
    assert!(!imp(&proba).get_bezaras_elotti_kerdes());
    assert!(imp(&proba).get_nyitva());

    // Újbóli X gombnál is megjelenik a kérdés, majd "Kilépés" -> bezár és kilép import nélkül.
    proba.ablak.dispatch_event(WindowEvent::CloseRequested);
    slint::platform::update_timers_and_animations();
    assert!(imp(&proba).get_bezaras_elotti_kerdes());
    imp(&proba).invoke_bezaras_elotti_kilepes();
    assert!(!imp(&proba).get_bezaras_elotti_kerdes());
    assert!(!imp(&proba).get_nyitva());
    assert_eq!(kilepesek.get(), 1);
    assert!(!cel.join("Nyaralas").exists());
    Ok(())
}

/// Az "Importálja a képeket?" párbeszéd "Képek importálása" gombja előbb végrehajtja az
/// importálást, majd automatikusan bezárja a panelt és kilép (PicasaPy mérés, #777).
#[test]
fn kilepes_elotti_import_kerdes_es_importalas_777() -> Eredmeny {
    let (tar, _keptar, _gyorstar, mut proba) = fajl_rendszer_proba("bezaras-elott-imp")?;
    let forras = tar.0.join("forras");
    let cel = tar.0.join("cel");
    fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
    for (i, nev) in ["a.jpg", "b.jpg", "c.jpg"].iter().enumerate() {
        ment_jpg(&forras.join(nev), 240, 180, [40 + i as u8 * 60, 180, 90])?;
    }
    megnyit_forrassal(&mut proba, &forras, &cel, 3)?;
    // két kijelölt kép mellett is minden képet át kell másolnia
    imp(&proba).invoke_kep_kattintva(0, false);
    imp(&proba).invoke_kep_kattintva(1, true);
    assert_eq!(
        imp(&proba)
            .get_kepek()
            .iter()
            .filter(|k| k.kijelolt)
            .count(),
        2
    );
    let kilepesek = Rc::new(Cell::new(0usize));
    let szamlalo = Rc::clone(&kilepesek);
    crate::menusor_felulet::bekot_kilepessel(&proba.app, move || szamlalo.set(szamlalo.get() + 1));

    proba.ablak.dispatch_event(WindowEvent::CloseRequested);
    slint::platform::update_timers_and_animations();
    assert!(imp(&proba).get_bezaras_elotti_kerdes());
    imp(&proba).invoke_bezaras_elotti_importalas();
    assert!(!imp(&proba).get_bezaras_elotti_kerdes());
    varj(&mut proba, "import után automatikus kilépés", |_| {
        kilepesek.get() == 1
    })?;
    assert!(!imp(&proba).get_nyitva());
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        assert!(cel.join("Nyaralas").join(nev).is_file(), "hiányzik: {nev}");
    }
    Ok(())
}
