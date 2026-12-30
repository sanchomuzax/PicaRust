use std::fs;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::felulet_indulo::InduloAllapot;
use crate::felulet::racs_tesztek::Proba;
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::racsmodell::Allapot;
use crate::{HibasavAllapot, IdobelyegAllapot, MenuAllapot};

#[path = "idobelyeg_felulet_tesztek_iras.rs"]
mod iras;
#[path = "idobelyeg_felulet_tesztek_kep.rs"]
mod kep;
#[path = "idobelyeg_felulet_tesztek_kiindulas.rs"]
mod kiindulas;
#[path = "idobelyeg_felulet_tesztek_kulso.rs"]
mod kulso;
#[path = "idobelyeg_felulet_tesztek_maradek.rs"]
mod maradek;
#[path = "idobelyeg_felulet_tesztek_mezo.rs"]
mod mezo;

type Eredmeny = Result<(), String>;
/// A két JPEG és a PNG mintakép tartalma.
type Bemenetek = (Vec<u8>, Vec<u8>, Vec<u8>);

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
    let szokoz = text == " ";
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
    if szokoz {
        crate::ures_allapot::tesztek::ProbaOra::megallit().leptet(Duration::from_millis(2));
    }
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

fn bemenetek() -> Result<Bemenetek, String> {
    let olvas = |nev: &str| {
        fs::read(picasapy_referencia_fajl(&format!(
            "picasapy-idobelyeg/{nev}"
        ))?)
        .map_err(|h| h.to_string())
    };
    Ok((
        olvas("bemenet_1.jpg")?,
        olvas("bemenet_2.jpg")?,
        olvas("bemenet_3.png")?,
    ))
}

fn nyit(proba: &mut Proba) {
    // a lezárt ablak példánya csak rajzoláskor szűnik meg; enélkül a régi éledne újra
    rajzol(proba, 680);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(proba, 2);
    rajzol(proba, 680);
}

fn kijelol(proba: &mut Proba, sorok: &[usize]) {
    proba.kezelo.kijeloles.mappa_valtas();
    for (i, &sor) in sorok.iter().enumerate() {
        proba.kezelo.kijeloles.kattintas(sor, i > 0, false, None);
    }
}

fn allapot<'a>(proba: &'a Proba) -> IdobelyegAllapot<'a> {
    proba.app.global::<IdobelyegAllapot>()
}

/// Shift+Tab, ahogy egy billentyűzet küldi: lenyomott Shift mellett Tab.
fn shift_tab(proba: &mut Proba) {
    let shift: SharedString = Key::Shift.into();
    proba.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: shift.clone(),
    });
    billentyu(proba, Key::Tab);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: shift });
}

/// A tesztpadon nem futnak a háttérmunkások: elkészíti a kért bélyegképeket és lezártnak jelöli az
/// arckeresést, hogy az állapotsor és a rács a kész állapotot mutassa.
fn hattermunka_lezarasa(proba: &mut Proba, gyorstar: &std::path::Path) {
    for _ in 0..50 {
        while proba.kezelo.munkak.hossz() > 0 {
            let munka = proba.kezelo.munkak.kivesz();
            let szerkesztes = crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(&munka.foto.ut);
            let kep = crate::belyeg_szerkesztes::belyegkep_szerkesztve(
                &munka.foto,
                gyorstar,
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
        utemek(proba, 2);
        rajzol(proba, 680);
        if proba.kezelo.munkak.hossz() == 0 && !proba.kezelo.allapot.borrow().belyegkepre_var() {
            break;
        }
    }
    let arc = &proba.kezelo.arc_szamlalo;
    arc.kesz
        .store(arc.osszes.load(Ordering::SeqCst), Ordering::SeqCst);
    for masodperc in [5, 10] {
        proba
            .kezelo
            .allapotsor_utem(&proba.app, Instant::now() + Duration::from_secs(masodperc));
    }
}

fn var_iras_vegere(proba: &mut Proba) -> Eredmeny {
    var(proba, "dátumírás befejezése", |p| {
        !allapot(p).get_halad()
    })
}

fn felveteli_ido(proba: &Proba, ut: &std::path::Path) -> Option<String> {
    proba
        .kezelo
        .allapot
        .borrow()
        .felirat_adatok()
        .get(ut.as_os_str())
        .and_then(|a| a.felveteli_ido.clone())
}

#[test]
fn a_parbeszed_megnyilik_kijeloles_szerint_nezetekben() -> Eredmeny {
    let (jpg1, jpg2, _) = bemenetek()?;
    let ini = b"[.album:teszt-album]\nname=Teszt\ntoken=teszt-album\n\
                [a.jpg]\nalbums=teszt-album\n";

    let (mut proba, _tar, lib, _gy) = felulettel(
        "nyitas-szabalyok",
        680,
        &[
            ("mappa", "a.jpg", &jpg1),
            ("mappa", "b.jpg", &jpg2),
            ("mappa", ".picasa.ini", ini),
        ],
    )?;
    // 1) Mappanézetben kijelölés nélkül az aktív mappa összes képére nyílik.
    assert!(!allapot(&proba).get_nyitva());
    nyit(&mut proba);
    assert!(allapot(&proba).get_nyitva());
    assert_eq!(
        allapot(&proba).get_cim(),
        "Fotó dátumának módosítása - 2 elem."
    );
    allapot(&proba).invoke_megse();
    utemek(&mut proba, 1);

    // 2) Keresési szűrésben kijelölés nélkül akkor sem nyílik, ha van látható találat.
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .szurd(Some(std::collections::HashSet::from([lib
            .join("mappa")
            .join("a.jpg")])));
    utemek(&mut proba, 1);
    assert!(proba.kezelo.allapot.borrow().szurt());
    assert!(proba.kezelo.allapot.borrow().foto_helye(0).is_some());
    nyit(&mut proba);
    assert!(!allapot(&proba).get_nyitva(), "keresésben megnyílt");
    proba.kezelo.allapot.borrow_mut().szurd(None);

    // 3) Albumnézetben (képpel) kijelölés nélkül nem nyílik.
    let mut a = proba.kezelo.allapot.borrow_mut();
    let mut ok = proba.kezelo.oldalsav_kezelo.borrow_mut();
    ok.albumok.album_valasztas(
        &proba.app,
        &mut a,
        &mut proba.kezelo.kijeloles,
        &proba.kezelo.modell,
        "teszt-album",
    );
    assert!(ok.albumok.aktiv_e(), "az album nem lett aktív");
    assert!(
        (0..a.fotok.len()).any(|id| a.foto_helye(id).is_some()),
        "az albumban nincs látható kép"
    );
    drop((a, ok));
    utemek(&mut proba, 1);
    nyit(&mut proba);
    assert!(!allapot(&proba).get_nyitva(), "albumnézetben megnyílt");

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
    let (jpg1, jpg2, png) = bemenetek()?;

    {
        let (mut proba, _tar, lib, _gy) = felulettel(
            &format!("vezerles-{magassag}"),
            magassag,
            &[
                // a mappa dátuma újabb a c.jpg felvételénél (2022.06.01.), így a PicasaPy
                // dátum szerinti rendezésében is ez a mappa az első (#1112)
                (
                    "2022-elso",
                    ".picasa.ini",
                    b"[Picasa]\r\ndate=44757.000000\r\n",
                ),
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

        // Valódi kattintás az Eszközök menüre, majd a menüpontra
        proba.menupont_kattintas("menuTools", "menuToolsAdjustTimestamp")?;
        utemek(&mut proba, 2);
        rajzol(&proba, magassag);

        assert!(
            proba.app.global::<IdobelyegAllapot>().get_nyitva(),
            "az ablak nem nyílt meg ({magassag} képpont magasan)"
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

        // Újranyitás, naptár + idő léptetés, azonos mód; az Enter nem fogad el, az OK igen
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

        // Enter a PicasaPy szerint semmit nem ír; az OK gombra kattintás igen
        billentyu(&mut proba, Key::Return);
        assert!(
            allapot(&proba).get_nyitva(),
            "az Enter elfogadta a párbeszédet"
        );
        kattint_ponton(&mut proba, dx + 408.0, dy + 249.5);
        var_iras_vegere(&mut proba)?;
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
            let kep_c =
                fs::read(lib.join("2023-masodik").join("c.jpg")).map_err(|h| h.to_string())?;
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

/// L10, L13-L15, L22: a fókusz hatását nézi, nem a számlálót.
#[test]
fn a_billentyuk_a_picasapyt_kovetik_valodi_fokusszal() -> Eredmeny {
    let (jpg1, _, _) = bemenetek()?;
    let (mut proba, _tar, lib, _gy) = felulettel("billentyuk", 680, &[("mappa", "a.jpg", &jpg1)])?;
    let kep = lib.join("mappa").join("a.jpg");

    // kezdő fókusz az OK-n: a szóköz elfogad; az Enter előtte semmit nem tesz
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    billentyu(&mut proba, Key::Return);
    assert!(allapot(&proba).get_nyitva(), "Enter az OK-n elfogadott");
    billentyu(&mut proba, " ");
    assert!(!allapot(&proba).get_nyitva(), "a kezdő fókusz nem az OK");
    var_iras_vegere(&mut proba)?;

    // Tab: Mégse; az Enter nem ír, a szóköz bezár írás nélkül
    let elotte = fs::read(&kep).map_err(|h| h.to_string())?;
    nyit(&mut proba);
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, Key::Return);
    assert!(
        allapot(&proba).get_nyitva(),
        "Enter a Mégse gombon elfogadott"
    );
    billentyu(&mut proba, " ");
    assert!(!allapot(&proba).get_nyitva());
    assert!(!allapot(&proba).get_halad());
    assert_eq!(fs::read(&kep).map_err(|h| h.to_string())?, elotte);

    // Tab Tab: dátumgomb (szóköz nyitja a naptárt, Esc után ide tér vissza a fókusz)
    nyit(&mut proba);
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, Key::Tab);
    for _ in 0..2 {
        billentyu(&mut proba, " ");
        assert!(allapot(&proba).get_naptar_nyitva());
        billentyu(&mut proba, Key::Escape);
        assert!(!allapot(&proba).get_naptar_nyitva());
        assert!(allapot(&proba).get_nyitva());
    }
    // időmező: a fel és a le nyíl léptet
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, Key::UpArrow);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:31:00");
    billentyu(&mut proba, Key::DownArrow);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:30:00");
    // Tabbal ki lehet lépni a mezőből: a második rádiógomb, majd Shift+Tab az elsőre
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, " ");
    assert!(
        !allapot(&proba).get_eltolas_mod(),
        "az 5. megálló nem az azonos mód"
    );
    shift_tab(&mut proba);
    billentyu(&mut proba, " ");
    assert!(
        allapot(&proba).get_eltolas_mod(),
        "Shift+Tab nem lépett vissza"
    );
    billentyu(&mut proba, Key::Backtab);
    billentyu(&mut proba, Key::UpArrow);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:31:00");
    billentyu(&mut proba, Key::Escape);
    assert!(!allapot(&proba).get_nyitva());
    Ok(())
}

/// L10, L12: a kívülre kattintás bezár, a naptár a PicasaPy `Popup`-ja szerint viselkedik.
#[test]
fn a_kivulre_kattintas_es_a_naptar_a_picasapyt_koveti() -> Eredmeny {
    let (jpg1, _, _) = bemenetek()?;
    let (mut proba, _tar, lib, _gy) = felulettel("kivulre", 680, &[("mappa", "a.jpg", &jpg1)])?;
    let (dx, dy) = parbeszed_origo(680);
    let datumgomb = (dx + 274.0, dy + 130.5);
    kijelol(&mut proba, &[0]);

    nyit(&mut proba);
    kattint_ponton(&mut proba, 5.0, 675.0);
    assert!(
        !allapot(&proba).get_nyitva(),
        "a kívülre kattintás nem zárt be"
    );
    assert!(!allapot(&proba).get_halad());

    nyit(&mut proba);
    kattint_ponton(&mut proba, datumgomb.0, datumgomb.1);
    kattint_ponton(&mut proba, datumgomb.0, datumgomb.1);
    rajzol(&proba, 680);
    assert!(allapot(&proba).get_naptar_nyitva(), "a dátumgomb becsukta");
    // a naptár alsó sorai a párbeszéd alá lógnak: 2022. május 30. (6. sor, hétfő)
    kattint_ponton(&mut proba, dx + 35.0, dy + 119.0 + 5.0 * 44.0 + 21.0);
    assert!(
        allapot(&proba).get_nyitva(),
        "a naptár napja bezárta az ablakot"
    );
    assert_eq!(allapot(&proba).get_uj_datum(), "2022-05-30");

    // a léptetőre kattintás bezárja a naptárt, és léptet is
    kattint_ponton(&mut proba, datumgomb.0, datumgomb.1);
    rajzol(&proba, 680);
    kattint_ponton(&mut proba, dx + 516.0, dy + 124.0);
    assert!(!allapot(&proba).get_naptar_nyitva());
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:31:00");

    // nyitott naptárnál a párbeszéden kívül: minden bezár, írás nélkül
    kattint_ponton(&mut proba, datumgomb.0, datumgomb.1);
    rajzol(&proba, 680);
    kattint_ponton(&mut proba, 995.0, 5.0);
    assert!(!allapot(&proba).get_nyitva());
    assert!(!allapot(&proba).get_naptar_nyitva());
    assert_eq!(
        fs::read(lib.join("mappa").join("a.jpg")).map_err(|h| h.to_string())?,
        jpg1
    );

    // L23: a Mégse gomb valódi kattintással
    nyit(&mut proba);
    kattint_ponton(&mut proba, dx + 494.0, dy + 249.5);
    assert!(!allapot(&proba).get_nyitva());
    assert!(!allapot(&proba).get_halad());
    Ok(())
}

/// L5: hibás időszövegnél a korábbi érvényes érték marad (PicasaPy `valueFromText`).
#[test]
fn a_hibas_idoszoveg_a_korabbi_erteket_hagyja() -> Eredmeny {
    let (jpg1, _, _) = bemenetek()?;
    let (mut proba, _tar, lib, _gy) = felulettel("hibas-ido", 680, &[("mappa", "a.jpg", &jpg1)])?;
    let (dx, dy) = parbeszed_origo(680);
    let kep = lib.join("mappa").join("a.jpg");
    let beir = |proba: &mut Proba, szoveg: &str| {
        billentyu(proba, Key::End);
        for _ in 0..10 {
            billentyu(proba, Key::Backspace);
        }
        for jel in szoveg.chars() {
            billentyu(proba, jel.to_string());
        }
    };
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    kattint_ponton(&mut proba, dx + 458.0, dy + 130.5);

    // hibás szöveg és Enter: a mező a korábbi értéket mutatja, a párbeszéd nyitva marad
    beir(&mut proba, "12:3");
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "12:3");
    billentyu(&mut proba, Key::Return);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:30:00");
    assert!(allapot(&proba).get_nyitva());

    // érvényes szöveg a mező elhagyásakor rögzül
    beir(&mut proba, "11:22:33");
    billentyu(&mut proba, Key::Tab);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "11:22:33");

    // hibás szöveg és OK: a rögzített érték íródik ki, hibajelzés nélkül
    shift_tab(&mut proba);
    beir(&mut proba, "25:9");
    kattint_ponton(&mut proba, dx + 408.0, dy + 249.5);
    var_iras_vegere(&mut proba)?;
    assert!(proba.app.global::<HibasavAllapot>().get_szoveg().is_empty());
    assert_eq!(
        felveteli_ido(&proba, &kep).as_deref(),
        Some("2022-05-10T11:22:33")
    );
    Ok(())
}
