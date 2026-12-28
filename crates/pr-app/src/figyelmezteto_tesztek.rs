//! A képszerkesztő figyelmeztető ablakainak próbái (#931): valódi kattintás, a PicasaPy-ban mért
//! billentyűk, és kép a PicasaPy képeivel (referencia/picasapy-figyelmeztetes).

use slint::Model;

use super::*;
use crate::mentesi_ellenorzes::MentesHibaFaja;
use crate::FigyelmeztetoAllapot;

/// A PicasaPy-mérés ablakmérete.
const SZELES: u32 = 1013;

/// A próba saját szálon fut (a Slint platformja szálanként egy).
fn kulon_szalon(proba: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    std::thread::spawn(proba)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

fn kep_iras(ut: &Path) -> Result<Foto, String> {
    foto_iras(
        ut,
        &RgbImage::from_pixel(64, 48, Rgb([100, 120, 160])),
        ImageFormat::Jpeg,
    )
}

/// Megnyitott, betöltött néző a PicasaPy-mérés ablakméretével.
fn nezo(album: &Path, foto: &Foto) -> Result<Proba, String> {
    let mut p = Proba::uj(album, std::slice::from_ref(foto))?;
    p.ablak.set_size(PhysicalSize::new(SZELES, 680));
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("betöltve", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    Ok(p)
}

fn ablak(p: &Proba) -> i32 {
    p.app.global::<FigyelmeztetoAllapot>().get_ablak()
}

fn szovegek(lista: slint::ModelRc<slint::SharedString>) -> Vec<String> {
    lista.iter().map(|sor| sor.to_string()).collect()
}

/// A párbeszéd területe a PicaRust és a PicasaPy képén.
fn kep_egyezik(p: &mut Proba, nev: &str, terulet: (u32, u32, u32, u32)) -> Result<(), String> {
    kep_egyezik_kuszobbel(p, nev, "", terulet, 0.05)
}

/// Mint a `kep_egyezik`, egy elem területére, saját küszöbbel: az ablak 5%-ába egy hiányzó elem
/// is beleférne.
fn kep_egyezik_kuszobbel(
    p: &mut Proba,
    nev: &str,
    elem: &str,
    terulet: (u32, u32, u32, u32),
    kuszob: f64,
) -> Result<(), String> {
    let (x, y, szeles, magas) = terulet;
    let pr = p.rajzol();
    let ut = picasapy_referencia_fajl(&format!(
        "picasapy-figyelmeztetes/picasapy-figyelmeztetes-{nev}.png"
    ))?;
    let py = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let resz = |kep: &RgbImage| image::imageops::crop_imm(kep, x, y, szeles, magas).to_image();
    let e = kepek_osszevetese(&resz(&pr), &resz(&py), 64)?;
    let sor = format!(
        "FELULETHUSEG: figyelmeztetes-{nev}{elem} terulet={x},{y},{szeles}x{magas} kuszob=64 eltero={}/{}\n",
        e.eltero_pixel, e.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    if e.eltero_arany() >= kuszob {
        return Err(format!(
            "{nev}{elem}: {}/{}",
            e.eltero_pixel, e.osszes_pixel
        ));
    }
    Ok(())
}

#[test]
fn irasvedett_mappanal_az_irasvedett_ablak_nyilik_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-irasvedett")?;
    let album = alap.0.join("album");
    let elrejtve = alap.0.join("elrejtve");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        // Nem írható mappa minden rendszeren és rendszergazdaként is: a mappa nincs a helyén
        // (PicasaPy `is_folder_writable`).
        std::fs::rename(&album, &elrejtve).map_err(|h| h.to_string())?;
        p.kattint(221.0, 216.0); // Automatikus szín
        p.varj("írásvédett ablak", |p| ablak(p) == 1)?;
        assert_eq!(p.app.global::<HibasavAllapot>().get_szoveg(), "");
        assert!(!elrejtve.join(".picasa.ini").exists(), "nem írhatott");
        assert!(
            !album.exists(),
            "a program nem hozhatta létre újra a mappát"
        );
        assert_eq!(
            szovegek(p.app.global::<FigyelmeztetoAllapot>().get_sorok())[0],
            "A fájl írásvédett; szerkesztéséhez a PicaRust-nak"
        );
        kep_egyezik(&mut p, "irasvedett", (341, 234, 332, 213))?;
        let igen = *p.rajzol().get_pixel(506, 416);
        assert!(
            igen[1] > igen[0].saturating_add(8),
            "a letiltott Igen halványzöld: {igen:?}"
        );
        kep_egyezik_kuszobbel(&mut p, "irasvedett", "-jelolo", (373, 377, 128, 17), 0.10)?;

        // a letiltott Igen nem csinál semmit
        p.kattint(525.0, 426.0);
        assert_eq!(ablak(&p), 1);
        // Tab: jelölő; szóköz: bejelöli
        let ures = *p.rajzol().get_pixel(356, 384);
        p.billentyu(Key::Tab);
        p.billentyu(Key::Space);
        assert_ne!(*p.rajzol().get_pixel(356, 384), ures, "a jelölő bejelölve");
        // Tab: Nem, Tab: Mégse; a Mégsén az Enter nem tesz semmit
        p.billentyu(Key::Tab);
        p.billentyu(Key::Tab);
        p.billentyu(Key::Return);
        assert_eq!(ablak(&p), 1);
        // körbe: jelölő, Nem; a Nemen az Enter bezár
        p.billentyu(Key::Tab);
        p.billentyu(Key::Tab);
        p.billentyu(Key::Return);
        assert_eq!(ablak(&p), 0);

        let ini = elrejtve.join(".picasa.ini");
        let ujra = |p: &mut Proba| {
            crate::figyelmezteto_felulet::mentesi_hiba(
                &p.app,
                MentesHibaFaja::Irasvedett,
                &ini,
                "",
            );
            // a programban az eseményhurok fut a kettő között
            slint::platform::update_timers_and_animations();
            let _ = p.rajzol();
            assert_eq!(ablak(p), 1);
        };
        ujra(&mut p);
        p.billentyu(Key::Escape);
        assert_eq!(ablak(&p), 0, "Esc");
        // a fókuszt elvivő esemény után sem jut billentyű a nézőhöz
        ujra(&mut p);
        let kepalairas = p.app.global::<crate::KepalairasAllapot>();
        kepalairas.set_fokusz_kerelem(kepalairas.get_fokusz_kerelem() + 1);
        let _ = p.rajzol();
        p.billentyu(Key::Escape);
        assert_eq!(ablak(&p), 0, "Esc a fókusz elvesztése után");
        assert!(p.app.get_nezo_nyitva(), "az Esc a nézőt zárta be");
        ujra(&mut p);
        p.kattint(100.0, 100.0);
        assert_eq!(ablak(&p), 0, "kattintás a párbeszéden kívül");
        ujra(&mut p);
        p.kattint(578.0, 426.0);
        assert_eq!(ablak(&p), 0, "Nem");
        ujra(&mut p);
        p.kattint(638.0, 426.0);
        assert_eq!(ablak(&p), 0, "Mégse");
        Ok(())
    })
}

/// Valódi kattintás egy mentési hiba ablakán: a letiltott Igen nem tesz semmit, a jelölő
/// bejelöl, a Nem, a Mégse és a párbeszéden kívüli kattintás bezár.
fn kattintasok(
    p: &mut Proba,
    hiba: &impl Fn(&Proba, MentesHibaFaja, &str),
    faja: MentesHibaFaja,
    gomb_y: f32,
    jelolo: (u32, u32),
) {
    let ujra = |p: &mut Proba| {
        hiba(p, faja, "próba");
        slint::platform::update_timers_and_animations();
        let _ = p.rajzol();
        assert_ne!(ablak(p), 0);
    };
    ujra(p);
    p.kattint(525.0, gomb_y);
    assert_ne!(ablak(p), 0, "a letiltott Igen bezárta");
    let ures = *p.rajzol().get_pixel(jelolo.0, jelolo.1);
    p.kattint(jelolo.0 as f32 - 3.0, jelolo.1 as f32);
    assert_ne!(*p.rajzol().get_pixel(jelolo.0, jelolo.1), ures, "a jelölő");
    p.kattint(578.0, gomb_y);
    assert_eq!(ablak(p), 0, "Nem");
    ujra(p);
    p.kattint(638.0, gomb_y);
    assert_eq!(ablak(p), 0, "Mégse");
    ujra(p);
    p.kattint(100.0, 100.0);
    assert_eq!(ablak(p), 0, "kattintás a párbeszéden kívül");
}

#[test]
fn a_lemezhiba_es_a_lancor_ablaka_egyezik_a_picasapyvel_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-lemez")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        // a PicasaPy-mérés állandó útja: a képen az út tördelése is mért
        let ini = Path::new("/kepek/nyaralas/2026-08-balaton/.picasa.ini");
        let hiba = |p: &Proba, faja, szoveg: &str| {
            crate::figyelmezteto_felulet::mentesi_hiba(&p.app, faja, ini, szoveg);
        };
        hiba(
            &p,
            MentesHibaFaja::Lemez,
            "[Errno 28] No space left on device",
        );
        assert_eq!(ablak(&p), 2);
        kep_egyezik(&mut p, "mentes", (341, 268, 332, 145))?;
        // a rövid hibaszöveg két sor: 341,276, 332x128; a lánc ablaka: 341,284, 332x111 (mérve)
        kattintasok(&mut p, &hiba, MentesHibaFaja::Lemez, 383.0, (356, 342));
        hiba(&p, MentesHibaFaja::Lanc, "A lánc visszautasítva.");
        assert_eq!(ablak(&p), 3);
        kep_egyezik(&mut p, "lanc", (341, 284, 332, 111))?;
        let kep = p.rajzol();
        assert_eq!(
            *kep.get_pixel(500, 284),
            Rgb([205, 205, 205]),
            "felső keret"
        );
        assert_ne!(*kep.get_pixel(500, 283), Rgb([205, 205, 205]));
        p.billentyu(Key::Escape);
        kattintasok(&mut p, &hiba, MentesHibaFaja::Lanc, 374.0, (356, 332));
        // minden más hiba a hibasávon marad
        hiba(&p, MentesHibaFaja::Egyeb, "valami más");
        assert_eq!(ablak(&p), 0);
        assert!(p
            .app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .ends_with("valami más"));
        Ok(())
    })
}

#[test]
fn a_lancor_elutasitasa_nem_ir_es_ablakot_nyit_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-lanc")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let munkas = p.kezelo.szerkeszto_munkas.as_ref().ok_or("nincs munkás")?;
        munkas.mentes(0, &foto, 1, "Nincsilyen=1;".to_owned(), None);
        p.varj("láncőr ablaka", |p| ablak(p) == 3)?;
        assert!(!album.join(".picasa.ini").exists(), "nem írhatott");
        assert_eq!(p.app.global::<HibasavAllapot>().get_szoveg(), "");
        let sorok = szovegek(p.app.global::<FigyelmeztetoAllapot>().get_sorok());
        assert!(
            sorok[0].starts_with("A szerkesztés nem menthető"),
            "{sorok:?}"
        );
        Ok(())
    })
}

#[test]
fn a_kulso_felulirast_eszreveszi_es_visszaallitja_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-felulirva")?;
    let album = alap.0.join("album");
    let gyorstar = alap.0.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let foto = kep_iras(&album.join("kep-2.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        crate::figyelmezteto_felulet::bekot(&p.app, &p.kezelo.allapot, &gyorstar);
        let munkas = p.kezelo.szerkeszto_munkas.as_ref().ok_or("nincs munkás")?;
        munkas.naplo_beallitasa(&gyorstar);
        let ini = album.join(".picasa.ini");
        let naplo = gyorstar.join("edit-journal.json");
        let naploban = |lanc: &str| std::fs::read_to_string(&naplo).is_ok_and(|s| s.contains(lanc));
        // Egy Picasa-írás a saját rekordjából: a `filters=` nincs benne.
        let felulir = || std::fs::write(&ini, "[kep-2.jpg]\r\nrotate=rotate(0)\r\n");
        let nezetvaltas = |p: &mut Proba| {
            let mappa = if p.app.get_aktiv_mappa() == 0 { -1 } else { 0 };
            p.app.set_aktiv_mappa(mappa);
        };

        p.kattint(221.0, 216.0); // Automatikus szín
        p.varj("naplóban", |_| naploban("autocolor=1;"))?;
        // csak az ini változik, a nézet marad: a naplószál magától veszi észre
        felulir().map_err(|h| h.to_string())?;
        p.varj("felülírás ablaka", |p| ablak(p) == 4)?;
        assert_eq!(
            szovegek(p.app.global::<FigyelmeztetoAllapot>().get_nevek()),
            ["• kep-2.jpg"]
        );
        kep_egyezik(&mut p, "felulirva", (247, 223, 520, 194))?;
        p.billentyu(Key::Return);
        assert_eq!(ablak(&p), 4, "az Enter nem tesz semmit");
        // a közben jött mentési hiba bezárása után a felülírás ablaka visszatér
        let lemez = MentesHibaFaja::Lemez;
        crate::figyelmezteto_felulet::mentesi_hiba(&p.app, lemez, &ini, "tele a lemez");
        let hatarido = Instant::now() + Duration::from_millis(500);
        p.varj("várakozás", |_| Instant::now() > hatarido)?;
        assert_eq!(ablak(&p), 2);
        p.billentyu(Key::Escape);
        p.varj("a felülírás ablaka újra", |p| ablak(p) == 4)?;
        p.billentyu(Key::Escape);
        assert_eq!(ablak(&p), 0);
        // ugyanarra a veszteségre nem szól újra
        nezetvaltas(&mut p);
        let hatarido = Instant::now() + Duration::from_millis(800);
        p.varj("várakozás", |_| Instant::now() > hatarido)?;
        assert_eq!(ablak(&p), 0);

        // új mentés, új veszteség: a gomb visszaírja
        p.kattint(59.0, 216.0); // Jó napom van
        p.varj("naplóban", |_| naploban("enhance=1;"))?;
        felulir().map_err(|h| h.to_string())?;
        nezetvaltas(&mut p);
        p.varj("felülírás ablaka", |p| ablak(p) == 4)?;
        p.kattint(594.0, 398.0); // Szerkesztések visszaállítása
        assert_eq!(ablak(&p), 0);
        p.varj("visszaírva", |_| {
            std::fs::read_to_string(&ini)
                .is_ok_and(|s| s.lines().any(|sor| sor == "filters=autocolor=1;enhance=1;"))
        })?;
        // nyitott párbeszéd fölé nem nyílik, csak a bezárása után
        p.app.global::<VagasAllapot>().set_parbeszed(2);
        felulir().map_err(|h| h.to_string())?;
        nezetvaltas(&mut p);
        let hatarido = Instant::now() + Duration::from_millis(1500);
        p.varj("várakozás", |_| Instant::now() > hatarido)?;
        assert_eq!(ablak(&p), 0, "a képarány törlésének kérdése fölé nyílt");
        p.app.global::<VagasAllapot>().set_parbeszed(0);
        // a másik billentyű: Tab a Bezárásra, szóköz bezár
        p.varj("felülírás ablaka", |p| ablak(p) == 4)?;
        p.billentyu(Key::Tab);
        p.billentyu(Key::Space);
        assert_eq!(ablak(&p), 0);
        Ok(())
    })
}

#[test]
fn a_keparany_torlesenek_kerdese_a_picasapy_billentyui_szerint_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-torles")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let torolt = Rc::new(RefCell::new(0));
        let szamlalo = Rc::clone(&torolt);
        p.app
            .global::<VagasAllapot>()
            .on_egyeni_torol(move |_, _| *szamlalo.borrow_mut() += 1);
        let nyit = |p: &mut Proba| {
            p.app.global::<VagasAllapot>().set_parbeszed(2);
            let _ = p.rajzol();
            slint::platform::update_timers_and_animations();
        };
        let nyitva = |p: &Proba| p.app.global::<VagasAllapot>().get_parbeszed();

        // nyitáskor a párbeszédé a fókusz: az Enter nem töröl és nem zár (PicasaPy)
        nyit(&mut p);
        p.billentyu(Key::Return);
        assert_eq!((nyitva(&p), *torolt.borrow()), (2, 0), "Enter nyitáskor");
        p.billentyu(Key::Escape);
        assert_eq!(nyitva(&p), 0, "Esc");
        nyit(&mut p);
        p.kattint(100.0, 100.0);
        assert_eq!(nyitva(&p), 0, "kattintás a párbeszéden kívül");
        // Tab: jelölő, Tab: Igen; az Enter elfogad
        nyit(&mut p);
        p.billentyu(Key::Tab);
        p.billentyu(Key::Tab);
        p.billentyu(Key::Return);
        assert_eq!(*torolt.borrow(), 1, "Igen");
        p.app.global::<VagasAllapot>().set_parbeszed(0);
        let _ = p.rajzol();
        // Shift+Tab: Mégse, még egy: Nem; az Enter elutasít
        nyit(&mut p);
        p.billentyu(Key::Backtab);
        p.billentyu(Key::Backtab);
        p.billentyu(Key::Return);
        assert_eq!(nyitva(&p), 0, "Nem");
        assert_eq!(*torolt.borrow(), 1);
        Ok(())
    })
}

#[test]
fn a_sok_felulirt_kep_listaja_gorgetheto_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-sok")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let globalis = p.app.global::<FigyelmeztetoAllapot>();
        let nevek: Vec<slint::SharedString> = (1..=20)
            .map(|i| format!("• kep-{i:02}.jpg").into())
            .collect();
        globalis.set_nevek(slint::ModelRc::new(slint::VecModel::from(nevek)));
        globalis.set_ablak(4);
        let _ = p.rajzol();
        let elotte = p.rajzol();
        // a lista az ablak közepén van; a görgő lefelé viszi
        p.ablak
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(400.0, 320.0),
                delta_x: 0.0,
                delta_y: -120.0,
            });
        let utana = p.rajzol();
        let lista = |kep: &RgbImage| image::imageops::crop_imm(kep, 253, 240, 480, 160).to_image();
        let e = kepek_osszevetese(&lista(&elotte), &lista(&utana), 64)?;
        assert!(
            e.eltero_pixel > 200,
            "a lista nem görgethető: {}",
            e.eltero_pixel
        );
        Ok(())
    })
}

/// A láncőr valódi, hosszú üzenete a futó PicasaPy sorai szerint (`picasapy-figyelmeztetes-lanc-hosszu.png`).
const HOSSZU_SOROK: [&str; 11] = [
    "A szerkesztés nem menthető ([kep.jpg]): olyan lépés",
    "került a szerkesztési sorba, amelyet az eredeti Picasa",
    "nem tud feldolgozni. A Picasa az ilyen lépésnél megáll,",
    "ezért nála az utána következő szerkesztések sem",
    "futnának le - a kép egészen máshogy nézne ki, mint itt.",
    "Ezért a mentést visszautasítottuk: a kép korábbi, működő",
    "szerkesztése érintetlen maradt.",
    "  • 1. lépés ('Nincsilyen=1'): ismeretlen szűrőnév - a(z)",
    "'Nincsilyen' nevű szerkesztést az eredeti Picasa nem",
    "ismeri (nincs a kanonikus szűrőnév-táblában)",
    "(Technikai részlet: filters='Nincsilyen=1;')",
];

#[test]
fn a_hosszu_lancor_uzenet_a_picasapy_sorai_szerint_torik_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-hosszu")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let uzenet = pr_render::lanc_or::visszautasitas("", "Nincsilyen=1;", "kep.jpg")
            .ok_or("nincs üzenet")?;
        let ini = album.join(".picasa.ini");
        crate::figyelmezteto_felulet::mentesi_hiba(&p.app, MentesHibaFaja::Lanc, &ini, &uzenet);
        assert_eq!(
            szovegek(p.app.global::<FigyelmeztetoAllapot>().get_sorok()),
            HOSSZU_SOROK
        );
        kep_egyezik(&mut p, "lanc-hosszu", (341, 200, 332, 281))
    })
}

#[test]
fn a_tenyleges_irasi_hiba_a_lemezhiba_ablakat_nyitja_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-iras")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    let ini = album.join(".picasa.ini");
    let tartalom = "[kep.jpg]\r\nstar=yes\r\n";
    std::fs::write(&ini, tartalom).map_err(|h| h.to_string())?;
    // a biztonsági másolat helyén mappa áll: az olvasás sikerül, az írás nem
    let masolat = album.join(".picasa.ini.bak").join("foglalt");
    std::fs::create_dir_all(&masolat).map_err(|h| h.to_string())?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let munkas = p.kezelo.szerkeszto_munkas.as_ref().ok_or("nincs munkás")?;
        munkas.mentes(0, &foto, 1, "autocolor=1;".to_owned(), None);
        p.varj("lemezhiba ablaka", |p| ablak(p) == 2)?;
        let sorok = szovegek(p.app.global::<FigyelmeztetoAllapot>().get_sorok());
        assert_eq!(
            sorok[0],
            "Lemezhiba történt. A lemez megtelt, vagy csak olvasható."
        );
        assert!(sorok[1..].join(" ").contains("os error"), "{sorok:?}");
        assert_eq!(p.app.global::<HibasavAllapot>().get_szoveg(), "");
        let utana = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        assert_eq!(utana, tartalom, "az ini nem változott");
        Ok(())
    })
}

#[test]
fn a_mentesi_hiba_ablaka_a_vagas_kerdese_felett_van_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-felett")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let kerdes = |p: &Proba| p.app.global::<VagasAllapot>().get_parbeszed();
        let leptet = |p: &mut Proba| {
            slint::platform::update_timers_and_animations();
            let _ = p.rajzol();
        };
        p.app.global::<VagasAllapot>().set_parbeszed(2);
        leptet(&mut p);
        let ini = album.join(".picasa.ini");
        crate::figyelmezteto_felulet::mentesi_hiba(&p.app, MentesHibaFaja::Lemez, &ini, "tele");
        leptet(&mut p);
        p.kattint(578.0, 383.0); // a figyelmeztetés Nem gombja
        assert_eq!(ablak(&p), 0, "a figyelmeztetés van felül");
        assert_eq!(kerdes(&p), 2, "a takart kérdés nem kapott kattintást");
        leptet(&mut p);
        p.billentyu(Key::Escape);
        assert_eq!(kerdes(&p), 0, "a takart kérdés visszakapta a billentyűket");
        Ok(())
    })
}

#[test]
fn a_felulirasi_ablak_gombjai_fokusza_es_a_tobbi_parbeszed_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-gombok")?;
    let album = alap.0.join("album");
    let gyorstar = alap.0.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        crate::figyelmezteto_felulet::bekot(&p.app, &p.kezelo.allapot, &gyorstar);
        let ini = album.join(".picasa.ini");
        let naplo = gyorstar.join("edit-journal.json");
        // a naplóban a saját lánc, az ini-ben nincs: minden új lánc új veszteség
        let veszit = |p: &mut Proba, lanc: &str| -> Result<(), String> {
            let mentve = "2026-01-01T00:00:00+00:00";
            pr_index::szerkesztes_naplo::rogzit(&naplo, &foto.ut, lanc, mentve)
                .map_err(|h| h.to_string())?;
            std::fs::write(&ini, "[kep.jpg]\r\nstar=yes\r\n").map_err(|h| h.to_string())?;
            let mappa = if p.app.get_aktiv_mappa() == 0 { -1 } else { 0 };
            p.app.set_aktiv_mappa(mappa);
            Ok(())
        };
        let nyilik = |p: &mut Proba| p.varj("felülírás ablaka", |p| ablak(p) == 4);
        let visszairva = |p: &mut Proba| {
            p.varj("visszaírva", |_| {
                std::fs::read_to_string(&ini).is_ok_and(|s| s.contains("filters=bw=1;"))
            })
        };

        veszit(&mut p, "bw=1;")?;
        nyilik(&mut p)?;
        p.billentyu(Key::Space); // a fókusz a Visszaállításon indul
        assert_eq!(ablak(&p), 0);
        visszairva(&mut p)?;

        veszit(&mut p, "bw=1;")?;
        nyilik(&mut p)?;
        p.kattint(721.0, 398.0); // Bezárás
        assert_eq!(ablak(&p), 0, "Bezárás");

        veszit(&mut p, "sepia=1;")?;
        nyilik(&mut p)?;
        p.kattint(100.0, 100.0);
        assert_eq!(ablak(&p), 0, "kattintás a párbeszéden kívül");

        // a fókuszt elvivő esemény után a felülírás ablaka is visszakapja a billentyűket
        veszit(&mut p, "warm=1;")?;
        nyilik(&mut p)?;
        let kepalairas = p.app.global::<crate::KepalairasAllapot>();
        kepalairas.set_fokusz_kerelem(kepalairas.get_fokusz_kerelem() + 1);
        slint::platform::update_timers_and_animations();
        p.billentyu(Key::Tab); // ezt még a háttér kapja
        slint::platform::update_timers_and_animations();
        p.billentyu(Key::Tab);
        p.billentyu(Key::Space);
        assert_eq!(ablak(&p), 0, "Tab és szóköz a fókusz elvesztése után");

        // más modális ablak fölé nem nyílik
        let beallitasok = |p: &Proba, nyitva| {
            p.app
                .global::<crate::felulet_generalt::BeallitasokAllapot>()
                .set_nyitva(nyitva)
        };
        let duplikatum = |p: &Proba, nyitva| {
            p.app
                .global::<crate::felulet_generalt::DuplikatumAllapot>()
                .set_nyitva(nyitva)
        };
        type Nyito<'a> = &'a dyn Fn(&Proba, bool);
        let parbeszedek: [(Nyito, &str); 2] =
            [(&beallitasok, "grain2=1;"), (&duplikatum, "tint=1;")];
        for (nyit, lanc) in parbeszedek {
            nyit(&p, true);
            veszit(&mut p, lanc)?;
            let hatarido = Instant::now() + Duration::from_millis(1500);
            p.varj("várakozás", |_| Instant::now() > hatarido)?;
            assert_eq!(ablak(&p), 0, "másik párbeszéd fölé nyílt");
            nyit(&p, false);
            nyilik(&mut p)?;
            p.billentyu(Key::Escape);
            assert_eq!(ablak(&p), 0);
        }
        Ok(())
    })
}

#[test]
fn a_racsbol_kiszurt_kep_felulirasa_nem_ugrik_fel_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-kiszurt")?;
    let album = alap.0.join("album");
    let gyorstar = alap.0.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let fotok = [
        kep_iras(&album.join("a.jpg"))?,
        kep_iras(&album.join("b.jpg"))?,
    ];
    kulon_szalon(move || {
        let mut p = Proba::uj(&album, &fotok)?;
        let naplo = gyorstar.join("edit-journal.json");
        let mentve = "2026-01-01T00:00:00+00:00";
        pr_index::szerkesztes_naplo::rogzit(&naplo, &fotok[1].ut, "bw=1;", mentve)
            .map_err(|h| h.to_string())?;
        let csak_a = std::collections::HashSet::from([fotok[0].ut.clone()]);
        p.kezelo.allapot.borrow_mut().szurd(Some(csak_a));
        crate::figyelmezteto_felulet::bekot(&p.app, &p.kezelo.allapot, &gyorstar);
        let hatarido = Instant::now() + Duration::from_millis(1500);
        p.varj("várakozás", |_| Instant::now() > hatarido)?;
        assert_eq!(ablak(&p), 0, "a kiszűrt kép nincs a nézetben");
        p.kezelo.allapot.borrow_mut().szurd(None);
        p.varj("felülírás ablaka", |p| ablak(p) == 4)?;
        assert_eq!(
            szovegek(p.app.global::<FigyelmeztetoAllapot>().get_nevek()),
            ["• b.jpg"]
        );
        Ok(())
    })
}

#[test]
fn a_gorgo_a_parbeszed_mogott_nem_gorgeti_a_racsot_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-gorgo")?;
    let album = alap.0.join("album");
    let elso = kep_iras(&album.join("kep-00.jpg"))?;
    let fotok: Vec<Foto> = (0..60)
        .map(|i| Foto {
            ut: album.join(format!("kep-{i:02}.jpg")),
            ..elso.clone()
        })
        .collect();
    kulon_szalon(move || {
        let mut p = Proba::uj(&album, &fotok)?;
        p.ablak.set_size(PhysicalSize::new(SZELES, 680));
        let _ = p.rajzol();
        let gorget = |p: &mut Proba, x, y| {
            p.ablak
                .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                    position: slint::LogicalPosition::new(x, y),
                    delta_x: 0.0,
                    delta_y: -120.0,
                });
            slint::platform::update_timers_and_animations();
            let _ = p.rajzol();
            p.app.get_gorgetes()
        };
        let figyelmeztetes = |p: &mut Proba, ablak| {
            p.app.global::<FigyelmeztetoAllapot>().set_ablak(ablak);
            let _ = p.rajzol();
        };
        for szam in [2, 4] {
            figyelmeztetes(&mut p, szam);
            assert_eq!(gorget(&mut p, 950.0, 150.0), 0.0, "{szam}. ablak mellett");
            assert_eq!(gorget(&mut p, 500.0, 330.0), 0.0, "{szam}. ablak fölött");
        }
        figyelmeztetes(&mut p, 0);
        p.app.global::<VagasAllapot>().set_parbeszed(2);
        let _ = p.rajzol();
        assert_eq!(
            gorget(&mut p, 950.0, 150.0),
            0.0,
            "a törlés kérdése mellett"
        );
        p.app.global::<VagasAllapot>().set_parbeszed(0);
        let _ = p.rajzol();
        // ellenpróba: párbeszéd nélkül ugyanez a görgő görget
        assert!(gorget(&mut p, 950.0, 150.0) < 0.0, "a rács nem görgethető");
        Ok(())
    })
}

#[test]
fn az_elonezeti_hiba_a_mentesi_hiba_ablakat_nyitja_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-elonezet")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    // a mentett lánc számolása a megnyitáskor összeomlik, ahogy a PicasaPy előnézete
    std::fs::write(
        album.join(".picasa.ini"),
        "[kep.jpg]\r\nfilters=teszt-osszeomlas=1;\r\n",
    )
    .map_err(|h| h.to_string())?;
    kulon_szalon(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        p.ablak.set_size(PhysicalSize::new(SZELES, 680));
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("az előnézeti hiba ablaka", |p| ablak(p) == 2)?;
        let sorok = szovegek(p.app.global::<FigyelmeztetoAllapot>().get_sorok());
        assert_eq!(
            sorok[0], "Lemezhiba történt. A lemez megtelt, vagy csak olvasható.",
            "{sorok:?}"
        );
        assert!(
            sorok[1..].join(" ").contains("váratlanul leállt"),
            "{sorok:?}"
        );
        assert_eq!(p.app.global::<HibasavAllapot>().get_szoveg(), "");
        p.billentyu(Key::Escape);
        assert_eq!(ablak(&p), 0, "Esc");

        // a szerkesztés közben leállt előnézet is ablakot nyit, nem hibasávot
        let verzio = p.kezelo.szerkeszto.borrow_mut().render_verzio_novelese();
        let eredmeny = Eredmeny::SzerkesztoKep {
            id: 0,
            verzio,
            kep: Err(crate::szerkeszto_tar::OSSZEOMLOTT.to_owned()),
            figyelmeztetes: None,
            hisztogram: None,
        };
        let _ = crate::felulet::nezo_felulet::feldolgoz_eredmenyt(
            &p.app,
            &p.kezelo.allapot,
            &p.kezelo.szerkeszto,
            None,
            eredmeny,
        );
        assert_eq!(ablak(&p), 2, "a leállt előnézet ablaka");
        assert_eq!(p.app.global::<HibasavAllapot>().get_szoveg(), "");
        p.kattint(100.0, 100.0);
        assert_eq!(ablak(&p), 0, "kattintás a párbeszéden kívül");
        Ok(())
    })
}

#[test]
fn az_ini_olvasasi_hiba_a_mentesi_hiba_ablakat_nyitja_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-ini")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    let kep2 = RgbImage::from_pixel(80, 48, Rgb([160, 120, 100]));
    let foto2 = foto_iras(&album.join("kep2.jpg"), &kep2, ImageFormat::Jpeg)?;
    // az ini helyén mappa áll: az olvasás hibázik, mint a hálózati ini esetében
    std::fs::create_dir_all(album.join(".picasa.ini")).map_err(|h| h.to_string())?;
    kulon_szalon(move || {
        let mut p = Proba::uj(&album, &[foto, foto2])?;
        p.ablak.set_size(PhysicalSize::new(SZELES, 680));
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("az ini olvasási hibájának ablaka", |p| ablak(p) == 2)?;
        let sorok = szovegek(p.app.global::<FigyelmeztetoAllapot>().get_sorok());
        assert_eq!(
            sorok[0], "Lemezhiba történt. A lemez megtelt, vagy csak olvasható.",
            "{sorok:?}"
        );
        assert_eq!(p.app.global::<HibasavAllapot>().get_szoveg(), "");
        p.billentyu(Key::Escape);
        assert_eq!(ablak(&p), 0, "Esc");
        p.kezelo.nyiss_nezot(&p.app, 1); // lapozás ugyanabban a mappában (#931)
        p.kezelo.varj_nagy_kepre(&p.app, Duration::from_secs(30))?;
        assert_eq!(ablak(&p), 0, "mappánként egyszer elég");
        Ok(())
    })
}

/// Írható mappában a csak olvasható kép szerkesztése figyelmeztetés nélkül mentődik, ahogy
/// az eredeti Picasa és a PicasaPy menti.
#[test]
fn az_irasvedett_kepfajl_szerkesztese_irhato_mappaban_mentodik_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-kepfajl")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let mut jogok = std::fs::metadata(&foto.ut)
            .map_err(|h| h.to_string())?
            .permissions();
        jogok.set_readonly(true);
        std::fs::set_permissions(&foto.ut, jogok).map_err(|h| h.to_string())?;
        p.kattint(221.0, 216.0); // Automatikus szín
        p.varj("a szerkesztés mentődik", |_| {
            std::fs::read_to_string(album.join(".picasa.ini"))
                .is_ok_and(|ini| ini.contains("filters="))
        })?;
        assert_eq!(ablak(&p), 0, "nincs figyelmeztetés");
        assert_eq!(p.app.global::<HibasavAllapot>().get_szoveg(), "");
        Ok(())
    })
}
