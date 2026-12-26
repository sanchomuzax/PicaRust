use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use image::{imageops::crop_imm, ImageBuffer, Rgb};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::felulet_indulo::InduloAllapot;
use crate::felulet::racs_tesztek::Proba;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::racsmodell::Allapot;
use crate::{HibasavAllapot, IdobelyegAllapot, MenuAllapot};

type Eredmeny = Result<(), String>;

fn mappa_eltolas_mp() -> i64 {
    1_700_000_000
}

fn felulettel(
    nev: &str,
    magassag: u32,
    fajlok: &[(&str, &str, &[u8])],
) -> Result<(Proba, Tar, PathBuf, PathBuf), String> {
    let tar = Tar::uj(nev)?;
    let lib = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    for (mappa_nev, fajl_nev, tartalom) in fajlok {
        let cel = lib.join(mappa_nev).join(fajl_nev);
        ir(&cel, tartalom)?;
        let ido = UNIX_EPOCH + Duration::from_secs(mappa_eltolas_mp() as u64);
        let _ = fs::File::options()
            .write(true)
            .open(&cel)
            .and_then(|f| f.set_times(fs::FileTimes::new().set_modified(ido)));
    }
    let mut proba = Proba::uj(magassag)?;
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&lib), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    crate::menusor_felulet::bekot(&proba.app);
    utemek(&mut proba, 4);
    Ok((proba, tar, lib, gyorstar))
}

fn utemek(proba: &mut Proba, db: usize) {
    for _ in 0..db {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
}

fn rajzol(proba: &Proba, magassag: u32) -> Vec<slint::Rgb8Pixel> {
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * magassag as usize];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    puffer
}

fn var(proba: &mut Proba, mit: &str, feltetel: impl Fn(&Proba) -> bool) -> Eredmeny {
    let veg = Instant::now() + Duration::from_secs(20);
    while !feltetel(proba) {
        if Instant::now() > veg {
            return Err(format!("időtúllépés: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(20));
        utemek(proba, 1);
    }
    Ok(())
}

fn billentyu(proba: &mut Proba, szoveg: impl Into<SharedString>) {
    let text = szoveg.into();
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
    utemek(proba, 1);
}

fn kattint_ponton(proba: &mut Proba, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    let ablak = proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
    utemek(proba, 2);
}

fn parbeszed_origo(magassag: u32) -> (f32, f32) {
    let dx = ((1000.0_f32 - 540.0) / 2.0).round();
    let dy = ((magassag as f32 - 268.0) / 2.0).round();
    (dx, dy)
}

fn png_osszevet(
    allapot: &str,
    sajat: &[slint::Rgb8Pixel],
    magassag: u32,
    (sx, sy): (u32, u32),
    ref_fajl: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Eredmeny {
    let sajat_img = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_raw(
        1000,
        magassag,
        sajat.iter().flat_map(|p| [p.r, p.g, p.b]).collect(),
    )
    .ok_or("saját kép buffer")?;
    let minta = image::open(picasapy_referencia_fajl(ref_fajl)?)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let elteres = kepek_osszevetese(
        &crop_imm(&sajat_img, sx, sy, szel, mag).to_image(),
        &crop_imm(&minta, x, y, szel, mag).to_image(),
        64,
    )?;
    let sor = format!(
        "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
        return Err(sor);
    }
    Ok(())
}

#[test]
fn a_parbeszed_megnyilik_kijeloles_szerint_nezetekben() -> Eredmeny {
    let jpg1 = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|h| h.to_string())?;
    let jpg2 = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_2.jpg",
    )?)
    .map_err(|h| h.to_string())?;

    let (mut proba, _tar, lib, _gy) = felulettel(
        "nyitas-szabalyok",
        680,
        &[("mappa", "a.jpg", &jpg1), ("mappa", "b.jpg", &jpg2)],
    )?;
    // 1) Mappanézetben kijelölés nélkül az aktív mappa összes képére nyílik.
    assert!(!proba.app.global::<IdobelyegAllapot>().get_nyitva());
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(&mut proba, 2);
    assert!(proba.app.global::<IdobelyegAllapot>().get_nyitva());
    assert_eq!(
        proba.app.global::<IdobelyegAllapot>().get_cim(),
        "Fotó dátumának módosítása - 2 elem."
    );
    proba.app.global::<IdobelyegAllapot>().invoke_megse();
    utemek(&mut proba, 1);
    assert!(!proba.app.global::<IdobelyegAllapot>().get_nyitva());

    // 2) Keresési szűrésben kijelölés nélkül nem nyílik.
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .szurd(Some(std::collections::HashSet::new()));
    utemek(&mut proba, 1);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(&mut proba, 2);
    assert!(!proba.app.global::<IdobelyegAllapot>().get_nyitva());
    proba.kezelo.allapot.borrow_mut().szurd(None);

    // 3) Albumnézetben kijelölés nélkül nem nyílik.
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .albumok
        .albumlista
        .uj_ures_album("teszt_album".to_owned(), Some("Teszt".to_owned()));
    let mut a = proba.kezelo.allapot.borrow_mut();
    let mut ok = proba.kezelo.oldalsav_kezelo.borrow_mut();
    ok.albumok.album_valasztas(
        &proba.app,
        &mut a,
        &mut proba.kezelo.kijeloles,
        &proba.kezelo.modell,
        "teszt_album",
    );
    drop((a, ok));
    utemek(&mut proba, 1);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(&mut proba, 2);
    assert!(!proba.app.global::<IdobelyegAllapot>().get_nyitva());

    // Vissza mappába, üres állapotpróba előtt nézőben nyitás
    let vissza = lib.join("mappa").to_string_lossy().into_owned();
    let mut a = proba.kezelo.allapot.borrow_mut();
    let mut ok = proba.kezelo.oldalsav_kezelo.borrow_mut();
    ok.albumok.vissza_konyvtarba(
        &proba.app,
        &mut a,
        &mut proba.kezelo.kijeloles,
        &proba.kezelo.modell,
    );
    drop((a, ok));
    let id = proba
        .kezelo
        .allapot
        .borrow()
        .mappa_index_ut(&vissza)
        .ok_or("mappa")?;
    proba.kezelo.valassz_mappat(&proba.app, id);
    let _ = proba.kezelo.allapot.borrow_mut().megnyit(1);
    proba.app.set_nezo_nyitva(true);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(&mut proba, 2);
    assert!(proba.app.global::<IdobelyegAllapot>().get_nyitva());
    assert_eq!(
        proba.app.global::<IdobelyegAllapot>().get_cim(),
        "Fotó dátumának módosítása"
    );
    assert_eq!(
        proba.app.global::<IdobelyegAllapot>().get_jelenlegi_datum(),
        "2022-06-01"
    );
    proba.app.global::<IdobelyegAllapot>().invoke_megse();

    // 4) Üres könyvtárban nem nyílik.
    let mut a = proba.kezelo.allapot.borrow_mut();
    a.fotok.clear();
    a.mappak.clear();
    a.szurd(None);
    drop(a);
    proba.app.set_nezo_nyitva(false);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(&mut proba, 2);
    assert!(!proba.app.global::<IdobelyegAllapot>().get_nyitva());
    Ok(())
}

fn kattintas_es_billentyuk_magassagon(magassag: u32) -> Eredmeny {
    let jpg1 = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|h| h.to_string())?;
    let jpg2 = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_2.jpg",
    )?)
    .map_err(|h| h.to_string())?;
    let png = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_3.png",
    )?)
    .map_err(|h| h.to_string())?;

    {
        let (mut proba, _tar, lib, _gy) = felulettel(
            &format!("vezerles-{magassag}"),
            magassag,
            &[
                ("2022-elso", "a.jpg", &jpg1),
                ("2022-elso", "b.png", &png),
                ("2023-masodik", "c.jpg", &jpg2),
            ],
        )?;
        let (dx, dy) = parbeszed_origo(magassag);

        // Jelöljük ki az első két képet (a.jpg, b.png) az első mappából
        proba.kezelo.kijeloles.mappa_valtas();
        proba.kezelo.kijeloles.kattintas(0, false, false, None);
        proba.kezelo.kijeloles.kattintas(1, true, false, None);
        utemek(&mut proba, 1);

        // Valódi menünyitás és kattintás az Eszközök -> Dátum és idő beállítása pontra
        crate::menusor_felulet::nyisd(&proba.app, "menuTools")?;
        utemek(&mut proba, 1);
        proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt("menuToolsAdjustTimestamp".into());
        utemek(&mut proba, 2);
        rajzol(&proba, magassag);

        assert!(
            proba.app.global::<IdobelyegAllapot>().get_nyitva(),
            "magassag={magassag}: ablak nem nyílt meg"
        );
        assert_eq!(
            proba.app.global::<IdobelyegAllapot>().get_cim(),
            "Fotó dátumának módosítása - 2 elem."
        );

        // Tab végiglépked minden fókuszálható elemen
        assert_eq!(proba.app.global::<IdobelyegAllapot>().get_teszt_fokusz(), 0);
        billentyu(&mut proba, Key::Tab);
        assert_eq!(proba.app.global::<IdobelyegAllapot>().get_teszt_fokusz(), 1);
        billentyu(&mut proba, Key::Tab);
        assert_eq!(proba.app.global::<IdobelyegAllapot>().get_teszt_fokusz(), 2);

        // Új dátum gomb valódi kattintás -> naptár nyitása -> Esc csak a naptárt zárja be
        kattint_ponton(&mut proba, dx + 274.0, dy + 130.5);
        assert!(proba.app.global::<IdobelyegAllapot>().get_naptar_nyitva());
        billentyu(&mut proba, Key::Escape);
        assert!(
            !proba.app.global::<IdobelyegAllapot>().get_naptar_nyitva(),
            "az első Esc nem zárta a naptárt"
        );
        assert!(
            proba.app.global::<IdobelyegAllapot>().get_nyitva(),
            "az első Esc bezárta a párbeszédet"
        );

        // Második Esc bezárja a párbeszédet
        billentyu(&mut proba, Key::Escape);
        assert!(!proba.app.global::<IdobelyegAllapot>().get_nyitva());

        // Újranyitás, naptár + idő léptetés, reláció/azonos mód és Enter elfogadás
        proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt("menuToolsAdjustTimestamp".into());
        utemek(&mut proba, 2);
        rajzol(&proba, magassag);

        kattint_ponton(&mut proba, dx + 274.0, dy + 130.5);
        assert!(proba.app.global::<IdobelyegAllapot>().get_naptar_nyitva());
        // Következő hónap (›): 2022 június
        kattint_ponton(&mut proba, dx + 278.0, dy + 84.5);
        assert_eq!(
            proba.app.global::<IdobelyegAllapot>().get_naptar_honap(),
            2022 * 12 + 5
        );
        // Június 15. (2022-06-01 szerda=2 -> 15. nap indexe 16 -> sor 2, oszlop 2)
        kattint_ponton(
            &mut proba,
            dx + 14.0 + 2.0 * 43.7 + 21.0,
            dy + 119.0 + 2.0 * 44.0 + 21.0,
        );
        assert!(!proba.app.global::<IdobelyegAllapot>().get_naptar_nyitva());
        assert_eq!(
            proba.app.global::<IdobelyegAllapot>().get_uj_datum(),
            "2022-06-15"
        );

        // Időmező kattintása + UpArrow (+60 mp -> 14:31:00)
        kattint_ponton(&mut proba, dx + 458.0, dy + 130.5);
        billentyu(&mut proba, Key::UpArrow);
        assert_eq!(
            proba.app.global::<IdobelyegAllapot>().get_uj_ido_szoveg(),
            "14:31:00"
        );

        // Azonos mód kiválasztása valódi kattintással
        kattint_ponton(&mut proba, dx + 40.0, dy + 210.0);
        assert!(!proba.app.global::<IdobelyegAllapot>().get_eltolas_mod());

        // Enterrel elfogadás -> háttérírás -> frissült dátum és megmaradt kijelölés
        billentyu(&mut proba, Key::Return);
        var(&mut proba, "dátumírás befejezése", |p| {
            !p.app.global::<IdobelyegAllapot>().get_halad()
        })?;
        assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[0, 1]);

        let mappa_a = lib.join("2022-elso");
        let kep_a = fs::read(mappa_a.join("a.jpg")).map_err(|h| h.to_string())?;
        assert_eq!(
            pr_meta::olvas(&kep_a).keszitve.as_deref(),
            Some("2022-06-15T14:31:00")
        );
        // PNG fájl érintetlen
        assert_eq!(
            fs::read(mappa_a.join("b.png")).map_err(|h| h.to_string())?,
            png
        );

        // Oldalsáv dátumrendezése is frissült (az indexből jövő rendezési sorokban az új dátum látszik)
        let allapot_adat = proba
            .kezelo
            .allapot
            .borrow()
            .felirat_adatok()
            .get(mappa_a.join("a.jpg").as_os_str())
            .and_then(|a| a.felveteli_ido.clone());
        assert_eq!(allapot_adat.as_deref(), Some("2022-06-15T14:31:00"));

        // Most relatív módban nyitjuk meg `c.jpg`-re, OK gombbal fogadjuk el
        if magassag == 680 {
            proba.kezelo.kijeloles.mappa_valtas();
            proba.kezelo.kijeloles.kattintas(2, false, false, None);
            proba
                .app
                .global::<MenuAllapot>()
                .invoke_valaszt("menuToolsAdjustTimestamp".into());
            utemek(&mut proba, 2);
            rajzol(&proba, magassag);
            assert!(proba.app.global::<IdobelyegAllapot>().get_eltolas_mod());
            kattint_ponton(&mut proba, dx + 516.0, dy + 124.0);
            assert_eq!(
                proba.app.global::<IdobelyegAllapot>().get_uj_ido_szoveg(),
                "08:16:00"
            );
            kattint_ponton(&mut proba, dx + 408.0, dy + 249.5);
            var(&mut proba, "második dátumírás", |p| {
                !p.app.global::<IdobelyegAllapot>().get_halad()
            })?;
            let kep_c = fs::read(lib.join("2023-masodik/c.jpg")).map_err(|h| h.to_string())?;
            assert_eq!(
                pr_meta::olvas(&kep_c).keszitve.as_deref(),
                Some("2022-06-01T08:16:00")
            );
            assert_eq!(proba.kezelo.kijeloles.kijelolt(), &[2]);
        }
    }
    Ok(())
}

#[test]
fn valodi_kattintas_es_billentyuk_675px() -> Eredmeny {
    kattintas_es_billentyuk_magassagon(675)
}

#[test]
fn valodi_kattintas_es_billentyuk_680px() -> Eredmeny {
    kattintas_es_billentyuk_magassagon(680)
}

#[test]
fn valodi_kattintas_es_billentyuk_685px() -> Eredmeny {
    kattintas_es_billentyuk_magassagon(685)
}

#[test]
fn irasvedett_kepnel_hibasav_jelenik_meg_es_a_tobbi_elkeszul() -> Eredmeny {
    let jpg1 = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|h| h.to_string())?;
    let jpg2 = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_2.jpg",
    )?)
    .map_err(|h| h.to_string())?;

    let (mut proba, _tar, lib, _gy) = felulettel(
        "vedett-felulet",
        680,
        &[
            ("mappa", "a_vedett.jpg", &jpg1),
            ("mappa", "b_jo.jpg", &jpg2),
        ],
    )?;
    let vedett = lib.join("mappa/a_vedett.jpg");
    let jo = lib.join("mappa/b_jo.jpg");
    let eredeti_eng = fs::metadata(&vedett)
        .map_err(|h| h.to_string())?
        .permissions();
    let mut eng = eredeti_eng.clone();
    eng.set_readonly(true);
    fs::set_permissions(&vedett, eng).map_err(|h| h.to_string())?;

    proba.kezelo.kijeloles.kattintas(0, false, false, None);
    proba.kezelo.kijeloles.kattintas(1, true, false, None);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(&mut proba, 2);
    rajzol(&proba, 680);

    let (dx, dy) = parbeszed_origo(680);
    kattint_ponton(&mut proba, dx + 516.0, dy + 124.0);
    kattint_ponton(&mut proba, dx + 408.0, dy + 249.5);
    var(&mut proba, "hibás köteg vége", |p| {
        !p.app.global::<IdobelyegAllapot>().get_halad()
    })?;

    assert!(
        !proba.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "a hibasáv nem jelent meg írásvédett fájlnál"
    );
    assert_eq!(fs::read(&vedett).map_err(|h| h.to_string())?, jpg1);
    let jo_meta = pr_meta::olvas(&fs::read(&jo).map_err(|h| h.to_string())?);
    assert_eq!(jo_meta.keszitve.as_deref(), Some("2022-06-01T08:16:00"));

    let _ = fs::set_permissions(&vedett, eredeti_eng);
    Ok(())
}

#[test]
fn a_parbeszed_kepei_a_picasapyval_egyeznek() -> Eredmeny {
    let jpg1 = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|h| h.to_string())?;
    let jpg2 = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_2.jpg",
    )?)
    .map_err(|h| h.to_string())?;

    let (mut proba, _tar, _lib, gyorstar) = felulettel(
        "felulethuseg",
        680,
        &[
            ("album", "a_elso.jpg", &jpg1),
            ("album", "b_masodik.jpg", &jpg2),
        ],
    )?;
    // Bélyegképek betöltése a rácsban is (ne üres szürke csempék legyenek a háttérben)
    rajzol(&proba, 680);
    for _ in 0..8 {
        let mut volt = false;
        while let Some(munka) = proba.kezelo.munkak.kivesz_surgos() {
            volt = true;
            let szerkesztes = crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(&munka.foto.ut);
            let kep = crate::belyeg_szerkesztes::belyegkep_szerkesztve(
                &munka.foto,
                &gyorstar,
                &szerkesztes,
                crate::naplo,
            )
            .ok();
            let _ = proba
                .kezelo
                .eredmeny_kuldo()
                .send(crate::munkasok::Eredmeny::Belyegkep {
                    id: munka.id,
                    foto: munka.foto,
                    kep,
                    szerkesztett: szerkesztes.van_szerkesztese(),
                });
        }
        if !volt {
            break;
        }
        utemek(&mut proba, 2);
        rajzol(&proba, 680);
    }
    proba.kezelo.kijeloles.kattintas(0, false, false, None);
    proba.kezelo.kijeloles.kattintas(1, true, false, None);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    var(&mut proba, "előnézeti bélyegkép betöltése", |p| {
        p.app
            .global::<IdobelyegAllapot>()
            .get_elonezet()
            .size()
            .width
            > 0
    })?;
    utemek(&mut proba, 2);
    let kep_2 = rajzol(&proba, 680);
    png_osszevet(
        "idobelyeg-2elem",
        &kep_2,
        680,
        (230, 206),
        "picasapy-idobelyeg/dialog_2rows.png",
        (230, 206, 540, 268),
    )?;

    // Naptár megnyitása
    let (dx, dy) = parbeszed_origo(680);
    kattint_ponton(&mut proba, dx + 274.0, dy + 130.5);
    let kep_naptar = rajzol(&proba, 680);
    png_osszevet(
        "idobelyeg-naptar-elozo",
        &kep_naptar,
        680,
        (244, 278),
        "picasapy-idobelyeg/dialog_calendar.png",
        (244, 278, 80, 25),
    )?;
    png_osszevet(
        "idobelyeg-naptar-kovetkezo",
        &kep_naptar,
        680,
        (468, 278),
        "picasapy-idobelyeg/dialog_calendar.png",
        (468, 278, 80, 25),
    )?;
    png_osszevet(
        "idobelyeg-naptar-racs",
        &kep_naptar,
        680,
        (244, 307),
        "picasapy-idobelyeg/dialog_calendar.png",
        (244, 307, 304, 281),
    )?;

    // Egy kép címsora
    proba.app.global::<IdobelyegAllapot>().invoke_megse();
    proba.kezelo.kijeloles.mappa_valtas();
    proba.kezelo.kijeloles.kattintas(0, false, false, None);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(&mut proba, 2);
    let kep_1 = rajzol(&proba, 680);
    png_osszevet(
        "idobelyeg-1elem-cimsor",
        &kep_1,
        680,
        (230, 206),
        "picasapy-idobelyeg/dialog_1row.png",
        (230, 206, 540, 29),
    )?;

    // Haladásjelző
    proba.app.global::<IdobelyegAllapot>().invoke_megse();
    proba.app.global::<IdobelyegAllapot>().set_halad(true);
    utemek(&mut proba, 1);
    let kep_halad = rajzol(&proba, 680);
    png_osszevet(
        "idobelyeg-haladas",
        &kep_halad,
        680,
        (340, 300),
        "picasapy-idobelyeg/dialog_progress.png",
        (340, 300, 320, 81),
    )?;
    proba.app.global::<IdobelyegAllapot>().set_halad(false);
    Ok(())
}
