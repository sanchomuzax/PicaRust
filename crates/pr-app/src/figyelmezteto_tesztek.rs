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
    let (x, y, szeles, magas) = terulet;
    let pr = p.rajzol();
    let ut = picasapy_referencia_fajl(&format!(
        "picasapy-figyelmeztetes/picasapy-figyelmeztetes-{nev}.png"
    ))?;
    let py = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let resz = |kep: &RgbImage| image::imageops::crop_imm(kep, x, y, szeles, magas).to_image();
    let e = kepek_osszevetese(&resz(&pr), &resz(&py), 64)?;
    let sor = format!(
        "FELULETHUSEG: figyelmeztetes-{nev} terulet={x},{y},{szeles}x{magas} kuszob=64 eltero={}/{}\n",
        e.eltero_pixel, e.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    if e.eltero_arany() >= 0.05 {
        return Err(format!("{nev}: {}/{}", e.eltero_pixel, e.osszes_pixel));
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
        assert_eq!(
            szovegek(p.app.global::<FigyelmeztetoAllapot>().get_sorok())[0],
            "A fájl írásvédett; szerkesztéséhez a PicaRust-nak"
        );
        kep_egyezik(&mut p, "irasvedett", (341, 234, 332, 213))?;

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

#[test]
fn a_lemezhiba_es_a_lancor_ablaka_egyezik_a_picasapyvel_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-lemez")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let ini = album.join(".picasa.ini");
        let hiba = |p: &Proba, faja, szoveg: &str| {
            crate::figyelmezteto_felulet::mentesi_hiba(&p.app, faja, &ini, szoveg);
        };
        hiba(
            &p,
            MentesHibaFaja::Lemez,
            "[Errno 28] No space left on device",
        );
        assert_eq!(ablak(&p), 2);
        kep_egyezik(&mut p, "mentes", (341, 276, 332, 128))?;
        hiba(&p, MentesHibaFaja::Lanc, "A lánc visszautasítva.");
        assert_eq!(ablak(&p), 3);
        kep_egyezik(&mut p, "lanc", (341, 285, 332, 111))?;
        p.billentyu(Key::Escape);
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

        nyit(&mut p);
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
