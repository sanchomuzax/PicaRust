//! A Szöveg eszköz valódi felületi próbája (#597): panelnyitás kattintással,
//! gépelés a képre élő előnézettel, stílusgombok képhatása, Alkalmaz ini-
//! írása, újranyitás, Mégse és törlés.

use super::*;
use slint::Model as _;

#[test]
fn szoveg_eszkoz_panel_gepeles_stilus_alkalmaz_es_ujranyitas() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("597-szoveg")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    std::fs::write(&ini, "[kep-0.png]\ncaption=Nyári kirándulás\n").map_err(|h| h.to_string())?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        let _ = p.rajzol();
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella / 2.0, 306.0);
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.app.global::<crate::SzovegCsempe>().set_elerheto(true);
        p.kattint(140.0, 263.0);
        p.varj("szöveg panel", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
        })?;
        let panel_kep = p.rajzol();
        // A felületmérés a repóban lévő PicasaPy-referenciaképből jön.
        let referencia = image::open(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("referencia/picasapy-szovegpanel/picasapy-szovegpanel-magas.png"),
        )
        .map_err(|h| h.to_string())?
        .into_rgb8();
        let mut eltero = 0usize;
        for yy in 120..120 + 412 {
            for xx in 10..10 + 260 {
                let a = panel_kep.get_pixel(xx, yy).0;
                let b = referencia.get_pixel(xx, yy).0;
                if a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 64) {
                    eltero += 1;
                }
            }
        }
        let _ = std::io::Write::write_all(
            &mut std::io::stdout(),
            format!(
                "FELULETHUSEG: szoveg-panel terulet=10,120,260x412 kuszob=64 eltero={eltero}/107120\n"
            )
            .as_bytes(),
        );
        assert!(eltero * 100 <= 107120 * 5, "eltérés 5% felett: {eltero}");
        if let Ok(ut) = std::env::var("PICARUST_SZOVEG_KEP") {
            panel_kep.save(ut).map_err(|h| h.to_string())?;
        }
        let feher = |kep: &RgbImage, x: u32, y: u32, sz: u32, m: u32| {
            (y..y + m)
                .flat_map(|yy| (x..x + sz).map(move |xx| (xx, yy)))
                .filter(|&(xx, yy)| kep.get_pixel(xx, yy).0.iter().all(|&v| v > 200))
                .count()
        };
        p.kattint(496.0, 438.0);
        for karakter in "Nyaralás".chars() {
            let jel = slint::SharedString::from(karakter.to_string());
            p.app
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text: jel.clone() });
            p.app
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text: jel });
        }
        p.kezelo.utem(&p.app);
        let gepelt = feher(&p.rajzol(), 496, 425, 130, 30);
        assert!(gepelt > 40, "gépelés közben látszódjon a felirat: {gepelt}");
        // A panel a (10, 120) pontban áll (menüsorral), a gombok közepe
        // innen számolva: stílus y=231, igazítás y=263.
        let mut elozo = p.rajzol();
        for (nev, x, y, igazitas) in [
            ("félkövér", 191.0, 231.0, None),
            ("dőlt", 214.0, 231.0, None),
            ("aláhúzott", 237.0, 231.0, None),
            ("középre", 224.0, 263.0, Some(1)),
            ("jobbra", 256.0, 263.0, Some(2)),
            ("balra", 192.0, 263.0, Some(0)),
        ] {
            p.kattint(x, y);
            let kep = p.rajzol();
            let eltero = (420..460)
                .flat_map(|yy| (340..660).map(move |xx| (xx, yy)))
                .filter(|&(xx, yy)| kep.get_pixel(xx, yy) != elozo.get_pixel(xx, yy))
                .count();
            match igazitas {
                // az egysoros feliratot az igazítás nem mozdítja el (#843), csak a gomb vált
                Some(vart) => {
                    let a = p.app.global::<crate::SzovegAllapot>();
                    assert_eq!(a.get_igazitas(), vart, "{nev}");
                    assert_eq!(eltero, 0, "{nev}: a felirat nem mozdulhat");
                }
                None => assert!(eltero > 10, "{nev} képhatása: {eltero}"),
            }
            elozo = kep;
        }
        {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            assert!(globalis.get_felkover() && globalis.get_dolt() && globalis.get_alahuzott());
            assert_eq!(globalis.get_igazitas(), 0);
        }
        // Betűtípus-legördülő: nyitás, majd az Open Sans sor választása.
        let open_sans_idx = {
            let nevek = p.app.global::<crate::SzovegAllapot>().get_betutipusok();
            (0..nevek.row_count())
                .find(|&i| nevek.row_data(i).is_some_and(|s| s.as_str() == "Open Sans"))
                .unwrap_or(1)
        };
        p.kattint(175.0, 200.0);
        let darab = p
            .app
            .global::<crate::SzovegAllapot>()
            .get_betutipusok()
            .row_count();
        // a lista 12 sort mutat; lejjebb görgetve a vége megáll az utolsó soron
        let gorgetett = open_sans_idx
            .saturating_sub(5)
            .min(darab.saturating_sub(12));
        if gorgetett > 0 {
            p.app.window().dispatch_event(WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(175.0, 250.0),
                delta_x: 0.0,
                delta_y: -(gorgetett as f32) * 20.0,
            });
        }
        p.kattint(175.0, 223.0 + (open_sans_idx - gorgetett) as f32 * 20.0);
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_betutipus()
                .as_str(),
            "Open Sans"
        );
        let betus = p.rajzol();
        let eltero = (420..460)
            .flat_map(|yy| (340..660).map(move |xx| (xx, yy)))
            .filter(|&(xx, yy)| betus.get_pixel(xx, yy) != elozo.get_pixel(xx, yy))
            .count();
        assert!(eltero > 10, "betűtípus képhatása: {eltero}");
        // Méret-legördülő: a 36-os sor választása.
        p.kattint(104.0, 231.0);
        p.kattint(104.0, 454.0);
        assert_eq!(p.app.global::<crate::SzovegAllapot>().get_meret(), 36);
        p.kattint(88.0, 486.0);
        p.varj("ini mentés", |_p| {
            std::fs::read_to_string(&ini)
                .map(|s| {
                    s.contains("text=1;")
                        && s.contains("Nyaralás;Open Sans;")
                        && s.contains(",0.100000,")
                        && s.contains(",700,")
                        && s.contains("49161;;")
                        && s.contains("textactive=1")
                })
                .unwrap_or(false)
        })?;
        assert!(p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty());
        // a mentett ini miatt a program újratöltheti a képet: a felirat utána is ott van
        p.varj("alkalmazás után a felirat a nézőben marad", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && feher(&p.rajzol(), 340, 400, 320, 80) > 40
        })?;
        p.kattint(140.0, 263.0);
        p.varj("újra nyitva", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
        })?;
        let ujra = feher(&p.rajzol(), 340, 400, 320, 80);
        assert!(ujra > 40, "újranyitáskor a mentett felirat látszik: {ujra}");
        p.kattint(600.0, 438.0);
        p.kattint(192.0, 486.0);
        p.varj("mégse", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })?;
        let ini_szoveg = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        assert!(ini_szoveg.contains("Nyaralás"), "{ini_szoveg}");
        p.kattint(140.0, 263.0);
        p.varj("harmadszor", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
        })?;
        p.kattint(140.0, 520.0);
        p.kattint(88.0, 486.0);
        p.varj("törlés mentése", |_p| {
            std::fs::read_to_string(&ini)
                .map(|s| !s.contains("text=") && !s.contains("textactive"))
                .unwrap_or(false)
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

fn gepel(p: &mut Proba, szoveg: &str) {
    for karakter in szoveg.chars() {
        let jel = slint::SharedString::from(karakter.to_string());
        p.app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: jel.clone() });
        p.app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: jel });
    }
    p.kezelo.utem(&p.app);
}

fn billentyu(p: &mut Proba, billentyu: Key) {
    p.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: billentyu.into(),
    });
    p.app.window().dispatch_event(WindowEvent::KeyReleased {
        text: billentyu.into(),
    });
    p.kezelo.utem(&p.app);
}

fn panelt_nyit(p: &mut Proba) -> Result<(), String> {
    p.app.global::<crate::SzovegCsempe>().set_elerheto(true);
    p.kattint(140.0, 263.0);
    p.varj("szöveg panel", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
    })
}

#[test]
fn szoveg_tobb_blokk_megmarad_es_a_megse_mindent_elvet() -> Result<(), String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("597-tobb-blokk")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    let mut masodik = SzovegBlokk::uj("Második".to_owned(), 0.5, 0.3);
    masodik.betutipus = "Arial".to_owned();
    masodik.jelzok |= 0x4000;
    let mut elso = SzovegBlokk::uj("Első".to_owned(), 0.3, 0.6);
    elso.betutipus = "Arial".to_owned();
    let blokkok = vec![elso, masodik];
    std::fs::write(
        &ini,
        format!(
            "[kep-0.png]\ncaption=Nyári kirándulás\nismeretlen=marad\nfilters=regi-lanc\ntext={}\ntextactive=1\n",
            sorosit(&blokkok)
        ),
    )
    .map_err(|h| h.to_string())?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        let _ = p.rajzol();
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella / 2.0, 306.0);
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        panelt_nyit(&mut p)?;
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert_eq!(globalis.get_tartalom().as_str(), "Első");
        assert_eq!(globalis.get_betutipus().as_str(), "Arial");
        assert_eq!(globalis.get_blokkok().row_count(), 1);
        // Nyitáskor a mező kap fókuszt: gépelés kattintás nélkül is megy,
        // a nyíl nem lapoz.
        gepel(&mut p, "Fókusz");
        assert!(p
            .app
            .global::<crate::SzovegAllapot>()
            .get_tartalom()
            .contains("Fókusz"));
        billentyu(&mut p, Key::RightArrow);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(), "text");
        p.kattint(192.0, 486.0);
        // Érintetlen betűtípusnév Alkalmaz után is Arial marad, és csak
        // a text/textactive kulcs változik.
        panelt_nyit(&mut p)?;
        p.kattint(88.0, 486.0);
        p.varj("arial megmarad", |_p| {
            std::fs::read_to_string(&ini)
                .map(|s| {
                    s.contains("Első;Arial;")
                        && s.contains("filters=regi-lanc")
                        && s.contains("ismeretlen=marad")
                })
                .unwrap_or(false)
        })?;
        panelt_nyit(&mut p)?;
        // Új helyre kattintva új blokk készül, a régiek megmaradnak.
        p.kattint(600.0, 300.0);
        gepel(&mut p, "Új");
        p.kattint(88.0, 486.0);
        p.varj("három blokk mentése", |_p| {
            std::fs::read_to_string(&ini)
                .map(|s| {
                    s.contains("text=3;")
                        && s.contains("Első")
                        && s.contains("Második;Arial;")
                        && s.contains("Új")
                        && s.contains("ismeretlen=marad")
                        && s.contains("caption=Nyári kirándulás")
                })
                .unwrap_or(false)
        })?;
        let mentett_ini = std::fs::read(&ini).map_err(|h| h.to_string())?;
        // Törlés után Mégse: az ini bájtra azonos marad.
        panelt_nyit(&mut p)?;
        p.kattint(140.0, 520.0);
        p.kattint(192.0, 486.0);
        p.varj("mégse", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })?;
        assert_eq!(std::fs::read(&ini).map_err(|h| h.to_string())?, mentett_ini);
        // Gépelés közben az Esc nem zár be semmit (PicasaPy, #715); a Mégse vet el mindent.
        panelt_nyit(&mut p)?;
        p.kattint(600.0, 300.0);
        gepel(&mut p, "Eldobott");
        billentyu(&mut p, Key::Escape);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(), "text");
        assert!(p.app.get_nezo_nyitva(), "a néző nyitva marad");
        assert!(p
            .app
            .global::<crate::SzovegAllapot>()
            .get_tartalom()
            .contains("Eldobott"));
        p.kattint(192.0, 486.0);
        p.varj("mégse", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })?;
        assert_eq!(std::fs::read(&ini).map_err(|h| h.to_string())?, mentett_ini);
        // Csupa szóközre az Alkalmaz tiltott és nem ír. A hely üres: mentett
        // feliratra kattintva a kijelölése jönne, nem új felirat.
        panelt_nyit(&mut p)?;
        p.kattint(700.0, 420.0);
        // az üres képrész a beírt szöveget viszi magával, ezt előbb törölni kell
        for _ in 0..p
            .app
            .global::<crate::SzovegAllapot>()
            .get_tartalom()
            .chars()
            .count()
        {
            billentyu(&mut p, Key::Backspace);
        }
        gepel(&mut p, "   ");
        assert!(!p.app.global::<crate::SzovegAllapot>().get_alkalmazhato());
        p.kattint(88.0, 486.0);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(), "text");
        p.kattint(192.0, 486.0);
        assert_eq!(std::fs::read(&ini).map_err(|h| h.to_string())?, mentett_ini);
        // A képaláírás átvétele nem üres piszkozatnál rákérdez, Igennel átvesz.
        panelt_nyit(&mut p)?;
        p.kattint(140.0, 170.0);
        assert!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_felirat_kerdes_nyitva(),
            "nem üres piszkozatnál feliratátvételi kérdés nyíljon"
        );
        p.kattint(518.0, 383.0);
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Nyári kirándulás"
        );
        p.kattint(192.0, 486.0);
        assert_eq!(std::fs::read(&ini).map_err(|h| h.to_string())?, mentett_ini);
        // Összes törlése után kattintás, gépelés és feliratátvétel sem
        // hozza vissza a régi blokkokat; Alkalmaz után csak az új marad.
        // Máshová kattintva a begépelt szöveg átköltözik, nem tűnik el.
        panelt_nyit(&mut p)?;
        p.kattint(140.0, 520.0);
        p.kattint(600.0, 300.0);
        gepel(&mut p, "Csak");
        p.kattint(500.0, 350.0);
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Csak"
        );
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_blokkok()
                .row_count(),
            0
        );
        p.kattint(88.0, 486.0);
        p.varj("csak az uj blokk", |_p| {
            std::fs::read_to_string(&ini)
                .map(|s| {
                    s.contains("text=1;")
                        && s.contains("Csak")
                        && !s.contains("Első")
                        && !s.contains("Második")
                        && s.contains("filters=regi-lanc")
                        && s.contains("caption=Nyári kirándulás")
                })
                .unwrap_or(false)
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn szoveg_kepvaltaskor_nem_szivarog_at_masik_kepre() -> Result<(), String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("597-kepvaltas")?;
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let mut fotok = Vec::new();
    let mut inik = Vec::new();
    for (mappa, tartalom) in [("egy", "A-blokk"), ("ketto", "B-blokk")] {
        let album = alap.0.join(mappa);
        let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
        let ini = album.join(".picasa.ini");
        std::fs::write(
            &ini,
            format!(
                "[kep.png]\ntext={}\ntextactive=1\n",
                sorosit(&[SzovegBlokk::uj(tartalom.to_owned(), 0.3, 0.6)])
            ),
        )
        .map_err(|h| h.to_string())?;
        fotok.push(foto);
        inik.push(ini);
    }
    let eredeti_inik: Vec<Vec<u8>> = inik
        .iter()
        .map(|ini| std::fs::read(ini).map_err(|h| h.to_string()))
        .collect::<Result<_, _>>()?;
    let album = alap.0.join("egy");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &fotok)?;
        let _ = p.rajzol();
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella / 2.0, 306.0);
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        panelt_nyit(&mut p)?;
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "A-blokk"
        );
        p.kattint(600.0, 300.0);
        gepel(&mut p, "Piszkozat");
        // Lapozás a másik, azonos nevű képre: a piszkozat eldobódik, az eszköz a PicasaPy
        // szerint nyitva marad az új kép feliratával (`onCurrentIndexChanged`, #715).
        p.app.invoke_nezo_lapozas(1);
        p.kezelo.utem(&p.app);
        p.varj("másik kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.app.global::<crate::SzovegAllapot>().get_tartalom() == "B-blokk"
        })?;
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(), "text");
        // a kijelölt B-blokk a mezőben áll, A-blokk nem szivárog át
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert_eq!(globalis.get_blokkok().row_count(), 0);
        // A mező az új képen is fókuszt kap (`PhotoViewerTextInput.qml`, `onVisibleChanged`),
        // ezért az Esc itt sem zár be semmit.
        slint::platform::update_timers_and_animations();
        let _ = p.rajzol();
        billentyu(&mut p, Key::Escape);
        assert!(
            p.app.get_nezo_nyitva(),
            "a fókuszált mező mellett a néző nyitva marad"
        );
        p.kattint(192.0, 486.0);
        for (ini, eredeti) in inik.iter().zip(&eredeti_inik) {
            assert_eq!(&std::fs::read(ini).map_err(|h| h.to_string())?, eredeti);
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn szoveg_csak_korvonal_a_korvonal_szinevel_es_alahuzassal_latszik() -> Result<(), String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("597-korvonal")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    // Csak körvonal piros színnel, aláhúzva, mentett vastagsággal.
    let mut blokk = SzovegBlokk::uj("Korvonal".to_owned(), 0.3, 0.6);
    blokk.meret = 36.0 / 360.0;
    blokk.korvonal_argb = 0xffff_0000;
    blokk.korvonal_vastagsag = 0.5;
    blokk.elrendezes = 1;
    blokk.jelzok |= 0x1;
    std::fs::write(
        &ini,
        format!("[kep-0.png]\ntext={}\ntextactive=1\n", sorosit(&[blokk])),
    )
    .map_err(|h| h.to_string())?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        let _ = p.rajzol();
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella / 2.0, 306.0);
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        // Piros képpontok és a legsűrűbb piros sor (az aláhúzás vonala).
        let piros = |kep: &RgbImage| {
            let mut osszes = 0;
            let mut sor_max = 0;
            for yy in 400..540 {
                let sor = (460..700)
                    .filter(|&xx| {
                        let px = kep.get_pixel(xx, yy).0;
                        px[0] > 200 && px[1] < 80 && px[2] < 80
                    })
                    .count();
                osszes += sor;
                sor_max = sor_max.max(sor);
            }
            (osszes, sor_max)
        };
        let (mentett, mentett_sor) = piros(&p.rajzol());
        assert!(mentett > 200, "mentett blokk körvonal színe: {mentett}");
        assert!(mentett_sor > 60, "mentett blokk aláhúzása: {mentett_sor}");
        panelt_nyit(&mut p)?;
        let (piszkozat, piszkozat_sor) = piros(&p.rajzol());
        assert!(piszkozat > 200, "piszkozat körvonal színe: {piszkozat}");
        assert!(piszkozat_sor > 60, "piszkozat aláhúzása: {piszkozat_sor}");
        // A vastagság csúszkája a #751 óta aktív: jobb szélre kattintva megnő az érték.
        p.kattint(250.0, 412.0);
        let ertek = p
            .app
            .global::<crate::SzovegAllapot>()
            .get_korvonal_vastagsag();
        assert!(
            ertek > 0.85,
            "a vastagság csúszkának reagálnia kell: {ertek}"
        );
        p.kattint(88.0, 486.0);
        p.varj("alkalmazás", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
        })?;
        let ini_szoveg = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        assert!(
            ini_szoveg.contains("0.92"),
            "mentett vastagság: {ini_szoveg}"
        );
        let (ujra, ujra_sor) = piros(&p.rajzol());
        assert!(ujra > 200, "alkalmazás után körvonal színe: {ujra}");
        assert!(ujra_sor > 60, "alkalmazás után aláhúzás: {ujra_sor}");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[cfg(target_os = "linux")]
#[test]
fn szoveg_ini_hibanal_az_elozo_felirat_nem_marad() -> Result<(), String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("597-ini-hiba")?;
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let egy = alap.0.join("egy");
    let foto1 = foto_iras(&egy.join("kep.png"), &minta, ImageFormat::Png)?;
    std::fs::write(
        egy.join(".picasa.ini"),
        format!(
            "[kep.png]\ncaption=Első felirat\ntext={}\ntextactive=1\n",
            sorosit(&[SzovegBlokk::uj("A-blokk".to_owned(), 0.3, 0.6)])
        ),
    )
    .map_err(|h| h.to_string())?;
    let ketto = alap.0.join("ketto");
    let foto2 = foto_iras(&ketto.join("kep.png"), &minta, ImageFormat::Png)?;
    // Olvashatatlan ini rendszergazdának is: a folyamat memóriájának eleje nem olvasható.
    std::os::unix::fs::symlink("/proc/self/mem", ketto.join(".picasa.ini"))
        .map_err(|h| h.to_string())?;
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&egy, &[foto1, foto2])?;
        let _ = p.rajzol();
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella / 2.0, 306.0);
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        panelt_nyit(&mut p)?;
        {
            let globalis = p.app.global::<crate::SzovegAllapot>();
            assert_eq!(globalis.get_tartalom().as_str(), "A-blokk");
            assert!(globalis.get_felirat_van());
        }
        p.app.invoke_nezo_lapozas(1);
        p.kezelo.utem(&p.app);
        p.varj("ini hiba", |p| {
            p.app.global::<crate::SzovegAllapot>().get_hibas()
        })?;
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert_eq!(globalis.get_blokkok().row_count(), 0);
        assert!(!globalis.get_felirat_van());
        assert!(!globalis.get_alkalmazhato());
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn szoveg_felirat_kattintassal_kijelolheto_es_huzassal_mozgathato() -> Result<(), String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk, SzovegErtek};
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("725-kijeloles")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_pixel(720, 500, Rgb([40, 80, 120]));
    let foto = foto_iras(&album.join("kep-0.png"), &minta, ImageFormat::Png)?;
    let mut masodik = SzovegBlokk::uj("Második".to_owned(), 0.5, 0.3);
    masodik.meret = 48.0 / 360.0;
    let mut elso = SzovegBlokk::uj("Első".to_owned(), 0.3, 0.6);
    elso.meret = 48.0 / 360.0;
    std::fs::write(
        &ini,
        format!(
            "[kep-0.png]\ntext={}\ntextactive=1\n",
            sorosit(&[elso, masodik])
        ),
    )
    .map_err(|h| h.to_string())?;
    let eredeti_ini = std::fs::read(&ini).map_err(|h| h.to_string())?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        let _ = p.rajzol();
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella / 2.0, 306.0);
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        panelt_nyit(&mut p)?;
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Első"
        );
        // A felső, fehér felirat képpontjaira kattintva a második blokk
        // lesz a kijelölt, nem új felirat készül.
        let kep = p.rajzol();
        let felso = kep
            .enumerate_pixels()
            .filter(|(x, y, szin)| *x > 300 && *y < 340 && szin.0 == [255, 255, 255])
            .map(|(x, y, _)| (x as f32, y as f32))
            .fold((0.0f32, 0.0f32, 0.0f32), |(sx, sy, n), (x, y)| {
                (sx + x, sy + y, n + 1.0)
            });
        assert!(felso.2 > 20.0, "a második felirat fehér képpontjai");
        let (cx, cy) = (felso.0 / felso.2, felso.1 / felso.2);
        p.kattint(cx, cy);
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert_eq!(globalis.get_tartalom().as_str(), "Második");
        assert!((globalis.get_x() - 0.5).abs() < 0.01);
        assert!((globalis.get_y() - 0.3).abs() < 0.01);
        // A keret felső sávjából indulva húzva mozgatható, több egymás utáni
        // mozgás eseménnyel: a teljes elmozdulás jár, nem a fele.
        // A Mégse a mozgatást is visszavonja.
        let kep = p.rajzol();
        let keret: Vec<(f32, f32)> = kep
            .enumerate_pixels()
            .filter(|(_, _, szin)| szin.0 == [74, 144, 226])
            .map(|(x, y, _)| (x as f32, y as f32))
            .collect();
        assert!(!keret.is_empty(), "a kijelölt felirat kerete látszik");
        let felso_y = keret.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        let sav_x = keret
            .iter()
            .filter(|p| p.1 == felso_y)
            .map(|p| p.0)
            .sum::<f32>()
            / keret.iter().filter(|p| p.1 == felso_y).count() as f32;
        let w = p.app.window();
        let kezdo = LogicalPosition::new(sav_x, felso_y + 2.0);
        w.dispatch_event(WindowEvent::PointerMoved { position: kezdo });
        w.dispatch_event(WindowEvent::PointerPressed {
            position: kezdo,
            button: PointerEventButton::Left,
        });
        for lepes in [10.0f32, 20.0, 30.0, 40.0] {
            w.dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(sav_x + lepes, felso_y + 2.0 + lepes),
            });
            p.kezelo.utem(&p.app);
        }
        w.dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(sav_x + 40.0, felso_y + 42.0),
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
        let mozgatott = p.app.global::<crate::SzovegAllapot>();
        assert!(
            mozgatott.get_x() > 0.55 && mozgatott.get_x() < 0.59,
            "40 képpont húzás teljes elmozdulást ad: {}",
            mozgatott.get_x()
        );
        assert!(mozgatott.get_y() > 0.35);
        p.kattint(192.0, 486.0);
        assert_eq!(std::fs::read(&ini).map_err(|h| h.to_string())?, eredeti_ini);
        // Újra kijelölve és húzva az Alkalmaz az új helyzetet menti,
        // a másik blokk változatlan marad.
        panelt_nyit(&mut p)?;
        let kep = p.rajzol();
        let felso = kep
            .enumerate_pixels()
            .filter(|(x, y, szin)| *x > 300 && *y < 340 && szin.0 == [255, 255, 255])
            .map(|(x, y, _)| (x as f32, y as f32))
            .fold((0.0f32, 0.0f32, 0.0f32), |(sx, sy, n), (x, y)| {
                (sx + x, sy + y, n + 1.0)
            });
        let (cx, cy) = (felso.0 / felso.2, felso.1 / felso.2);
        p.kattint(cx, cy);
        assert_eq!(
            p.app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .as_str(),
            "Második"
        );
        let kep = p.rajzol();
        let keret: Vec<(f32, f32)> = kep
            .enumerate_pixels()
            .filter(|(_, _, szin)| szin.0 == [74, 144, 226])
            .map(|(x, y, _)| (x as f32, y as f32))
            .collect();
        let felso_y = keret.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        let sav_x = keret
            .iter()
            .filter(|p| p.1 == felso_y)
            .map(|p| p.0)
            .sum::<f32>()
            / keret.iter().filter(|p| p.1 == felso_y).count() as f32;
        p.huz(sav_x, felso_y + 2.0, sav_x + 60.0, felso_y + 42.0);
        p.kattint(88.0, 486.0);
        p.varj("mozgatás mentése", |_p| {
            std::fs::read_to_string(&ini)
                .map(|s| {
                    let ertek = s
                        .lines()
                        .find_map(|sor| sor.strip_prefix("text="))
                        .unwrap_or("");
                    match SzovegErtek::ertelmez(ertek) {
                        SzovegErtek::Blokkok(blokkok) => {
                            blokkok.len() == 2
                                && (blokkok[0].x - 0.3).abs() < 0.001
                                && blokkok[1].x > 0.55
                                && blokkok[1].y > 0.35
                        }
                        SzovegErtek::Hibas(_) => false,
                    }
                })
                .unwrap_or(false)
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
