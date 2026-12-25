//! A #751 javítókörének próbái: kikapcsolt felirat, forgatott blokk kattintása,
//! kívülről átírt ini, Esc a színválasztónál, a kép szélén vágás, látszó kurzor
//! és a PicasaPy szerinti kijelölés és keret (felülethűség).

use super::szoveg_751::{gepel, nagy_kepet_nyit, panelt_nyit};
use super::*;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk, SzovegErtek};
use slint::Model as _;

const ALKALMAZ: (f32, f32) = (88.0, 486.0);

fn utem(p: &mut Proba) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
}

fn blokk(tartalom: &str, x: f64, y: f64, meret: f64) -> SzovegBlokk {
    let mut blokk = SzovegBlokk::uj(tartalom.to_owned(), x, y);
    blokk.meret = meret / 360.0;
    blokk
}

fn ini_iras(ini: &Path, blokkok: &[SzovegBlokk], aktiv: u8) -> Result<(), String> {
    std::fs::write(
        ini,
        format!("[kep.png]\ntext={}\ntextactive={aktiv}\n", sorosit(blokkok)),
    )
    .map_err(|h| h.to_string())
}

fn ini_tartalmak(ini: &Path) -> Vec<String> {
    let Ok(szoveg) = std::fs::read_to_string(ini) else {
        return Vec::new();
    };
    let ertek = szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix("text="))
        .unwrap_or_default();
    match SzovegErtek::ertelmez(ertek) {
        SzovegErtek::Blokkok(blokkok) => blokkok.into_iter().map(|b| b.tartalom).collect(),
        SzovegErtek::Hibas(_) => Vec::new(),
    }
}

fn tartalom(p: &Proba) -> String {
    p.app
        .global::<crate::SzovegAllapot>()
        .get_tartalom()
        .to_string()
}

/// Egy képes próbamappa 720x500-as egyszínű fotóval.
fn proba_album(
    nev: &str,
    blokkok: &[SzovegBlokk],
    aktiv: u8,
) -> Result<
    (
        crate::kepernyokep::racs_tesztek::TesztMappa,
        std::path::PathBuf,
        Foto,
    ),
    String,
> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    if !blokkok.is_empty() {
        ini_iras(&album.join(".picasa.ini"), blokkok, aktiv)?;
    }
    Ok((alap, album, foto))
}

fn szalon(proba: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    std::thread::spawn(proba)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd751_kikapcsolt_felirat_elso_blokkja_szerkesztheto_es_felulirodik() -> Result<(), String> {
    let blokkok = [
        blokk("Rejtett0", 0.2, 0.2, 24.0),
        blokk("Rejtett1", 0.4, 0.7, 24.0),
    ];
    let (_alap, album, foto) = proba_album("751-kikapcsolt", &blokkok, 0)?;
    let ini = album.join(".picasa.ini");
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        utem(&mut p);
        {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            assert_eq!(globalis.get_tartalom().as_str(), "Rejtett0");
            assert!(globalis.get_van_hely() && globalis.get_kijelolt());
            // a kikapcsolt többi blokk a panelnél sem listázódik (PicasaPy)
            assert_eq!(globalis.get_blokkok().row_count(), 0);
        }
        // kék kijelölő keret sincs, mert a listában nincs blokk (mért PicasaPy)
        assert!(p.rajzol().pixels().all(|kp| kp.0 != [74, 144, 226]));
        gepel(&mut p, "Z");
        let szerkesztett = tartalom(&p);
        assert!(szerkesztett.contains('Z') && szerkesztett.contains("Rejtett0"));
        p.kattint(ALKALMAZ.0, ALKALMAZ.1);
        p.varj("alkalmazás", |p| {
            !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
                && p.app
                    .global::<crate::SzovegAllapot>()
                    .get_blokkok()
                    .row_count()
                    == 2
        })?;
        assert_eq!(
            ini_tartalmak(&ini),
            vec![szerkesztett, "Rejtett1".to_owned()],
            "a 0. blokkot írja felül, nem fűz hozzá újat"
        );
        let irt = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        assert!(irt.contains("textactive=1"), "{irt}");
        Ok(())
    })
}

#[test]
fn tdd751_felirat_atvetele_elhelyezes_elott_nem_ad_helyet() -> Result<(), String> {
    let (_alap, album, foto) = proba_album("751-felirat-hely", &[], 0)?;
    let ini = album.join(".picasa.ini");
    std::fs::write(&ini, "[kep.png]\ncaption=Atvett felirat\n").map_err(|h| h.to_string())?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        p.kattint(140.0, 170.0);
        {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            assert_eq!(globalis.get_tartalom().as_str(), "Atvett felirat");
            assert!(!globalis.get_van_hely(), "az átvétel kattintásra vár");
            assert!(!globalis.get_alkalmazhato(), "hely nélkül nem alkalmazható");
        }
        p.kattint(850.0, 370.0);
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert!(globalis.get_van_hely());
        assert_eq!(globalis.get_tartalom().as_str(), "Atvett felirat");
        Ok(())
    })
}

#[test]
fn tdd751_megerosito_igen_utan_sem_keletkezik_hely() -> Result<(), String> {
    let (_alap, album, foto) = proba_album("751-megerosito-hely", &[], 0)?;
    let ini = album.join(".picasa.ini");
    std::fs::write(&ini, "[kep.png]\ncaption=Atvett felirat\n").map_err(|h| h.to_string())?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        // az első átvétel kérdés nélkül, a második már kérdez
        p.kattint(140.0, 170.0);
        utem(&mut p);
        std::thread::sleep(std::time::Duration::from_millis(550));
        p.kattint(140.0, 170.0);
        utem(&mut p);
        let kerdez = |p: &Proba| {
            p.app
                .global::<crate::SzovegAllapot>()
                .get_felirat_kerdes_nyitva()
        };
        assert!(kerdez(&p), "a nem üres piszkozatnál kérdez");
        p.kattint(518.0, 383.0);
        utem(&mut p);
        assert!(!kerdez(&p), "az Igen bezárja a kérdést");
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert_eq!(globalis.get_tartalom().as_str(), "Atvett felirat");
        assert!(!globalis.get_van_hely(), "az Igen sem ad helyet");
        assert!(!globalis.get_alkalmazhato(), "hely nélkül nem alkalmazható");
        Ok(())
    })
}

#[test]
fn tdd751_ures_kepre_kattintva_a_kijelolt_felirat_uj_helyre_kerul() -> Result<(), String> {
    let mut regi = blokk("Atvitt szoveg", 0.2, 0.2, 24.0);
    regi.kitolto_argb = 0xffff_ffff;
    let (_alap, album, foto) = proba_album("751-atvitel", &[regi], 1)?;
    let ini = album.join(".picasa.ini");
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        assert_eq!(tartalom(&p), "Atvitt szoveg");
        p.kattint(900.0, 400.0);
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert_eq!(
            tartalom(&p),
            "Atvitt szoveg",
            "az üres képre kattintás megőrzi a piszkozatot"
        );
        assert!(
            !globalis.get_kijelolt(),
            "az új hely már nem a régi blokk kijelölése"
        );
        p.kattint(ALKALMAZ.0, ALKALMAZ.1);
        p.varj("áthelyezett szöveg mentése", |p| {
            !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
        })?;
        let tartalom = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        let ertek = tartalom
            .lines()
            .find_map(|sor| sor.strip_prefix("text="))
            .ok_or("text kulcs")?;
        let SzovegErtek::Blokkok(blokkok) = SzovegErtek::ertelmez(ertek) else {
            return Err("a mentett felirat értelmezhető".to_owned());
        };
        assert_eq!(blokkok.len(), 2, "a PicasaPy új helyre másolja a blokkot");
        assert_eq!(blokkok[0].tartalom, "Atvitt szoveg");
        assert_eq!(blokkok[1].tartalom, "Atvitt szoveg");
        assert!(blokkok[1].x > 0.8 && blokkok[1].y > 0.6);
        Ok(())
    })
}

#[test]
fn tdd751_forgatott_kijelolt_blokk_betuire_kattintva_a_szoveg_megmarad() -> Result<(), String> {
    let mut forgatott = blokk("Forgatott szoveg", 0.3, 0.2, 36.0);
    forgatott.forgatas = 0.6;
    let (_alap, album, foto) = proba_album("751-forgatott", &[forgatott], 1)?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        utem(&mut p);
        let kep = p.rajzol();
        let (x, y) = kep
            .enumerate_pixels()
            .filter(|(x, y, szin)| {
                (320..960).contains(x) && (95..500).contains(y) && szin.0 == [255, 255, 255]
            })
            .map(|(x, y, _)| (x, y))
            .max_by_key(|&(_, y)| y)
            .ok_or("a forgatott felirat fehér képpontjai")?;
        assert!(
            y > 320,
            "a forgatott szöveg a beviteli mező alá nyúlik: {y}"
        );
        p.kattint(x as f32, y as f32);
        utem(&mut p);
        assert_eq!(tartalom(&p), "Forgatott szoveg", "kattintás: ({x}, {y})");
        assert!(p.app.global::<crate::SzovegAllapot>().get_kijelolt());
        Ok(())
    })
}

/// A megnyitott kép fájlfigyelős újratöltése.
fn ujratolt(p: &mut Proba, album: &Path, foto: &Foto) {
    let mut modosult = foto.clone();
    modosult.mtime_ns += 1;
    let mappa = crate::munkasok::Mappa {
        ut: album.to_path_buf(),
        nev: "album".to_owned(),
        fotok: vec![modosult],
    };
    let valtozasok = pr_scan::Valtozasok {
        modosult_kepek: vec![foto.ut.clone()],
        ..pr_scan::Valtozasok::default()
    };
    p.kezelo.egy_eredmeny(
        &p.app,
        Eredmeny::Valtozasok {
            valtozasok,
            mappak: vec![mappa],
        },
    );
}

/// Kijelölt, átírt „Elso” blokk mellett az ini kívülről a `kulso` listára
/// változik; `ujratoltessel` a fájlfigyelő is szól. Az Alkalmaz utáni tartalmak
/// és a beírt piszkozat tér vissza.
fn kivulrol_atirva(
    nev: &str,
    kulso: Vec<SzovegBlokk>,
    ujratoltessel: bool,
) -> Result<(Vec<String>, String), String> {
    let blokkok = [
        blokk("Elso", 0.2, 0.2, 24.0),
        blokk("Masodik", 0.4, 0.7, 24.0),
    ];
    let (_alap, album, foto) = proba_album(nev, &blokkok, 1)?;
    let ini = album.join(".picasa.ini");
    let (ki, be) = mpsc::channel();
    szalon(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        utem(&mut p);
        gepel(&mut p, "X");
        let piszkozat = tartalom(&p);
        ini_iras(&ini, &kulso, 1)?;
        if ujratoltessel {
            ujratolt(&mut p, &album, &foto);
            p.varj("a kért blokkok betöltése", |p| {
                let blokkok = p.app.global::<crate::SzovegAllapot>().get_blokkok();
                (0..blokkok.row_count()).any(|i| {
                    blokkok
                        .row_data(i)
                        .is_some_and(|b| b.tartalom == "Harmadik")
                })
            })?;
            utem(&mut p);
        }
        p.kattint(ALKALMAZ.0, ALKALMAZ.1);
        let keresett = piszkozat.clone();
        p.varj("alkalmazás", |_p| ini_tartalmak(&ini).contains(&keresett))?;
        ki.send((ini_tartalmak(&ini), piszkozat))
            .map_err(|h| h.to_string())
    })?;
    be.recv().map_err(|h| h.to_string())
}

#[test]
fn tdd751_kivulrol_kicserelt_blokk_utan_a_kijeloles_megszunik() -> Result<(), String> {
    let kulso = vec![
        blokk("Harmadik", 0.6, 0.2, 24.0),
        blokk("Masodik", 0.4, 0.7, 24.0),
    ];
    let (tartalmak, piszkozat) = kivulrol_atirva("751-kulso-csere", kulso, true)?;
    assert_eq!(
        tartalmak,
        vec!["Harmadik".to_owned(), "Masodik".to_owned(), piszkozat],
        "a kívülről került blokk nem íródhat felül"
    );
    Ok(())
}

#[test]
fn tdd751_ujratoltes_nelkul_sem_ir_felul_masik_blokkot() -> Result<(), String> {
    let kulso = vec![
        blokk("Harmadik", 0.6, 0.2, 24.0),
        blokk("Masodik", 0.4, 0.7, 24.0),
    ];
    let (tartalmak, piszkozat) = kivulrol_atirva("751-kulso-nemszol", kulso, false)?;
    assert_eq!(
        tartalmak,
        vec!["Harmadik".to_owned(), "Masodik".to_owned(), piszkozat]
    );
    Ok(())
}

#[test]
fn tdd751_ele_szurt_blokk_utan_a_kijeloles_a_sajat_blokkjat_koveti() -> Result<(), String> {
    let kulso = vec![
        blokk("Harmadik", 0.6, 0.2, 24.0),
        blokk("Elso", 0.2, 0.2, 24.0),
        blokk("Masodik", 0.4, 0.7, 24.0),
    ];
    let (tartalmak, piszkozat) = kivulrol_atirva("751-kulso-ele", kulso, true)?;
    assert_eq!(
        tartalmak,
        vec!["Harmadik".to_owned(), piszkozat, "Masodik".to_owned()]
    );
    Ok(())
}

#[test]
fn tdd751_esc_a_nyitott_szinvalasztot_zarja_be() -> Result<(), String> {
    let (_alap, album, foto) = proba_album("751-esc-valaszto", &[], 0)?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        p.kattint(460.0, 220.0);
        utem(&mut p);
        gepel(&mut p, "Abc");
        p.kattint(91.0, 311.0);
        let nyitva = |p: &Proba| {
            p.app
                .global::<crate::SzovegAllapot>()
                .get_szinvalaszto_nyitva()
        };
        assert_eq!(nyitva(&p), 1, "a színkerék megnyitja a választót");
        let esc = |p: &mut Proba| {
            let jel = slint::SharedString::from(Key::Escape);
            let w = p.app.window();
            w.dispatch_event(WindowEvent::KeyPressed { text: jel.clone() });
            w.dispatch_event(WindowEvent::KeyReleased { text: jel });
            utem(p);
        };
        esc(&mut p);
        assert_eq!(nyitva(&p), 0, "az Esc a választót zárja be");
        assert_eq!(
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "text",
            "az eszköz nyitva marad"
        );
        assert_eq!(tartalom(&p), "Abc");
        // A választó zárása után a fókusz a mezőé: a második Esc már semmit nem zár be,
        // ahogy a futó PicasaPy-ban mérve (#715).
        esc(&mut p);
        assert!(p.app.get_nezo_nyitva(), "a néző nyitva marad");
        assert_eq!(
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "text",
            "az eszköz nyitva marad"
        );
        assert_eq!(tartalom(&p), "Abc");
        Ok(())
    })
}

#[test]
fn tdd751_a_mentett_felirat_levagodik_a_szerkesztett_kilog() -> Result<(), String> {
    let hosszu = "WWWWWWWWWWWWWWWW";
    let blokkok = [blokk("Elso", 0.1, 0.2, 24.0), blokk(hosszu, 0.7, 0.5, 48.0)];
    let (_alap, album, foto) = proba_album("751-vagas", &blokkok, 1)?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        utem(&mut p);
        // a festett kép jobb széle x=969; a PicasaPy a mentett feliratot a
        // képbe égeti, így az ott levágódik
        let feher = |kep: &RgbImage, x0: u32, x1: u32| {
            (300..420)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| kep.get_pixel(x, y).0 == [255, 255, 255])
                .count()
        };
        let nezo = p.rajzol();
        assert!(feher(&nezo, 780, 965) > 50, "a felirat a képen látszik");
        assert_eq!(feher(&nezo, 970, 1000), 0, "a nézőben a képszélen vágódik");
        panelt_nyit(&mut p)?;
        utem(&mut p);
        let eszkoz = p.rajzol();
        assert_eq!(tartalom(&p), "Elso");
        assert_eq!(
            feher(&eszkoz, 970, 1000),
            0,
            "a nem szerkesztett felirat a panel mellett is levágódik"
        );
        p.kattint(975.0, 345.0);
        utem(&mut p);
        assert_eq!(tartalom(&p), hosszu, "a kilógó rész kattintással kijelöl");
        assert!(p.app.global::<crate::SzovegAllapot>().get_kijelolt());
        utem(&mut p);
        let kijelolve = p.rajzol();
        assert!(
            feher(&kijelolve, 970, 1000) > 0,
            "a szerkesztett felirat nem vágódik le"
        );
        // a képen kívüli betűhatárra kattintva pontosan oda kerül a kurzor
        let (bal, szel, mag) = (321.0_f32, 648.0_f32, 405.0_f32);
        let hely = p.app.global::<crate::SzovegAllapot>().get_x();
        let eleje = bal + 0.7 * szel;
        let szelesseg = |jelek: usize| {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            globalis
                .invoke_szoveg_render(
                    "W".repeat(jelek).into(),
                    globalis.get_betutipus(),
                    (48.0 * mag / 360.0).round(),
                    false,
                    false,
                    false,
                    0,
                    globalis.get_kitolto(),
                    globalis.get_korvonal(),
                    0.0,
                    false,
                    1.0,
                    0.0,
                    globalis.get_betu_verzio(),
                    -1,
                    -1,
                )
                .doboz_szel
        };
        let k = (1..16)
            .find(|&k| eleje + szelesseg(k) > 978.0)
            .ok_or("nincs képen kívüli betűhatár")?;
        let cel = eleje + szelesseg(k);
        std::thread::sleep(std::time::Duration::from_millis(550));
        p.kattint(cel, 345.0);
        utem(&mut p);
        gepel(&mut p, "X");
        let vart = format!("{}X{}", "W".repeat(k), "W".repeat(16 - k));
        assert_eq!(tartalom(&p), vart, "a kurzor a {k}. betű után ({cel})");
        assert_eq!(p.app.global::<crate::SzovegAllapot>().get_x(), hely);
        Ok(())
    })
}

#[test]
fn tdd751_a_szovegkurzor_latszik_az_elhelyezett_uj_szovegnel() -> Result<(), String> {
    let (_alap, album, foto) = proba_album("751-kurzor", &[], 0)?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        p.kattint(450.0, 250.0);
        utem(&mut p);
        let feher = |kep: &RgbImage| {
            (248..268)
                .flat_map(|y| (447..458).map(move |x| (x, y)))
                .filter(|&(x, y)| kep.get_pixel(x, y).0.iter().all(|&v| v > 180))
                .count()
        };
        let ures = feher(&p.rajzol());
        assert!(
            ures >= 8,
            "a kurzor az üres új szövegnél is látszik: {ures}"
        );
        // gépelés után a kurzor a szöveg végére kerül
        gepel(&mut p, "iiiiiiii");
        utem(&mut p);
        let kep = p.rajzol();
        let jobb = (248..268)
            .flat_map(|y| (447..520).map(move |x| (x, y)))
            .filter(|&(x, y)| kep.get_pixel(x, y).0.iter().all(|&v| v > 180))
            .map(|(x, _)| x)
            .max()
            .unwrap_or(0);
        let globalis = p.app.global::<crate::SzovegAllapot>();
        let szoveg = globalis.invoke_szoveg_render(
            "iiiiiiii".into(),
            "Liberation Sans".into(),
            (12.0f32 * 456.0 / 360.0).round(),
            false,
            false,
            false,
            0,
            globalis.get_kitolto(),
            globalis.get_korvonal(),
            0.0,
            false,
            1.0,
            0.0,
            0,
            -1,
            -1,
        );
        let vege = 450.0 + szoveg.doboz_szel;
        assert!(
            (jobb as f32 - vege).abs() <= 2.0,
            "a kurzor a szöveg végén: {jobb} vs {vege}"
        );
        Ok(())
    })
}

#[test]
fn tdd751_a_kattintas_helyere_kerul_a_stilizalt_forgatott_tobbsoros_kurzor() -> Result<(), String> {
    let mut felirat = blokk("ABCDEFGHIJ\nKLMNOPQRST", 0.2, 0.3, 36.0);
    felirat.stilus_beallitasa(true, true, false, 0, false);
    felirat.forgatas = std::f64::consts::FRAC_PI_2;
    let (_alap, album, foto) = proba_album("751-kattintott-kurzor", &[felirat.clone()], 1)?;

    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;

        utem(&mut p);
        let kirajzolt = p.rajzol();
        let mut hatar: Option<(u32, u32, u32, u32)> = None;
        for (x, y, szin) in kirajzolt.enumerate_pixels() {
            if x > 280 && szin.0 == [40, 80, 120] {
                let (a, b, c, d) = hatar.unwrap_or((x, y, x, y));
                hatar = Some((a.min(x), b.min(y), c.max(x), d.max(y)));
            }
        }
        let (bal, felso, jobb, also) = hatar.ok_or("nincs a kirajzolt kép a nézőben")?;
        let kep_szel = f64::from(jobb - bal + 1);
        let kep_mag = f64::from(also - felso + 1);
        let betu_px = (felirat.meret * kep_mag).round().max(1.0);
        let (doboz_szel, doboz_mag) = {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            let rajz = globalis.invoke_szoveg_render(
                felirat.tartalom.clone().into(),
                felirat.betutipus.clone().into(),
                betu_px as f32,
                felirat.felkover(),
                felirat.dolt(),
                false,
                0,
                globalis.get_kitolto(),
                globalis.get_korvonal(),
                0.0,
                false,
                1.0,
                0.0,
                0,
                -1,
                -1,
            );
            (f64::from(rajz.doboz_szel), f64::from(rajz.doboz_mag))
        };
        // a doboz a bal felső sarka körül fordul: negyedfordulattal attól balra áll (#843)
        let kozep_x = f64::from(bal) + felirat.x * kep_szel - doboz_mag / 2.0;
        let kozep_y = f64::from(felso) + felirat.y * kep_mag + doboz_szel / 2.0;
        let elotag = {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            let rajz = globalis.invoke_szoveg_render(
                "KLMNO".into(),
                felirat.betutipus.clone().into(),
                betu_px as f32,
                felirat.felkover(),
                felirat.dolt(),
                false,
                0,
                globalis.get_kitolto(),
                globalis.get_korvonal(),
                0.0,
                false,
                1.0,
                0.0,
                0,
                -1,
                -1,
            );
            f64::from(rajz.doboz_szel)
        };
        // a második sor ötödik betűje után: a sor közepe balra esik
        let kattintas_x = kozep_x - doboz_mag / 4.0;
        let kattintas_y = kozep_y - doboz_szel / 2.0 + elotag;
        p.kattint(kattintas_x as f32, kattintas_y as f32);
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert!(
            (f64::from(globalis.get_x()) - felirat.x).abs() < 0.0001
                && (f64::from(globalis.get_y()) - felirat.y).abs() < 0.0001,
            "a szövegmezőn belüli kattintás ne indítson új elhelyezést: {},{}",
            globalis.get_x(),
            globalis.get_y()
        );
        gepel(&mut p, "X");

        assert_eq!(
            tartalom(&p),
            "ABCDEFGHIJ\nKLMNOXPQRST",
            "a kurzor a kattintott helyre kerül"
        );
        Ok(())
    })
}

#[test]
fn tdd751_a_kep_folotti_kijeloles_es_keret_a_picasapy_szerint() -> Result<(), String> {
    let (_alap, album, foto) = proba_album("751-keret", &[blokk("Felirat", 0.3, 0.3, 48.0)], 1)?;
    let referencia = image::open(picasapy_referencia_fajl(
        "picasapy-szovegkep/picasapy-szovegkep.png",
    )?)
    .map_err(|h| h.to_string())?
    .into_rgb8();
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        // a PicasaPy ablaka 1013 széles
        p.ablak.set_size(PhysicalSize::new(1013, 680));
        utem(&mut p);
        panelt_nyit(&mut p)?;
        utem(&mut p);
        let kep = p.rajzol();
        let mut rosszak = Vec::new();
        for (nev, x, y, sz, m) in [
            ("keret-bal", 483, 216, 14, 90),
            ("keret-jobb", 704, 216, 14, 90),
            ("keret-felso", 505, 194, 190, 14),
            ("keret-also", 505, 313, 190, 14),
            ("kijeloles-bal", 507, 224, 6, 72),
            ("felirat-eleje", 514, 236, 20, 50),
        ] {
            let ossz = (sz * m) as usize;
            let eltero = (y..y + m)
                .flat_map(|yy| (x..x + sz).map(move |xx| (xx, yy)))
                .filter(|&(xx, yy)| {
                    let a = kep.get_pixel(xx, yy).0;
                    let b = referencia.get_pixel(xx, yy).0;
                    a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 64)
                })
                .count();
            let sor = format!(
                "FELULETHUSEG: szoveg-{nev} terulet={x},{y},{sz}x{m} kuszob=64 eltero={eltero}/{ossz}\n"
            );
            std::io::stdout()
                .write_all(sor.as_bytes())
                .map_err(|h| h.to_string())?;
            if eltero * 100 > ossz * 5 {
                rosszak.push(format!("{nev} {eltero}/{ossz}"));
            }
        }
        assert!(rosszak.is_empty(), "eltérés 5% felett: {rosszak:?}");
        Ok(())
    })
}

#[test]
fn tdd751_a_szinkockak_a_latott_szint_adjak() -> Result<(), String> {
    let (_alap, album, foto) = proba_album("751-kockak", &[], 1)?;
    szalon(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        for (oszlopok, korvonal) in [(18, false), (151, true)] {
            for index in 0..8_u32 {
                let (x, y) = (oszlopok + index % 4 * 19, 310 + index / 4 * 19);
                let latott = p.rajzol().get_pixel(x, y).0;
                p.kattint(x as f32, y as f32);
                p.kezelo.utem(&p.app);
                let globalis = p.app.global::<crate::SzovegAllapot>();
                let kapott = if korvonal {
                    globalis.get_korvonal()
                } else {
                    globalis.get_kitolto()
                };
                assert_eq!(
                    [kapott.red(), kapott.green(), kapott.blue()],
                    latott,
                    "{index}. kocka, körvonal: {korvonal}"
                );
            }
        }
        Ok(())
    })
}
