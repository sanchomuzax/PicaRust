//! A #546 záró kör kilépési és gyors lapozási regressziós próbái.

use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use pr_scan::Valtozasok;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};

use super::{foto_iras, kovetkezo, Proba, VARAKOZAS};
use crate::felulet::{oldalsav_felulet, racs_felulet};
use crate::munkasok::{Eredmeny, Mappa};
use crate::MenuAllapot;

#[test]
fn tdd546_0_1_0_lapozasnal_a_kesoi_elso_valasz_ervenytelen() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-lapozasi-sorszam")?;
    let album = alap.0.join("album");
    let f0 = foto_iras(
        &album.join("kep-0.png"),
        &RgbImage::from_pixel(40, 30, Rgb([180, 60, 40])),
        ImageFormat::Png,
    )?;
    let f1 = foto_iras(
        &album.join("kep-1.png"),
        &RgbImage::from_pixel(40, 30, Rgb([40, 60, 180])),
        ImageFormat::Png,
    )?;
    let album_klon = album.clone();

    std::thread::spawn(move || -> Result<(), String> {
        let p = Proba::uj(&album_klon, &[f0.clone(), f1])?;
        let mut regi_sorszam = 0;
        for id in [0, 1, 0] {
            let sorszam = p.kezelo.allapot.borrow_mut().nagy_kep_sorszam_novel();
            if regi_sorszam == 0 {
                regi_sorszam = sorszam;
            }
            p.kezelo.allapot.borrow_mut().nezett = Some(id);
            p.kezelo.szerkeszto.borrow_mut().betoltes_kezdese(id);
        }
        assert_ne!(
            p.kezelo.allapot.borrow().nagy_kep_sorszam(),
            regi_sorszam,
            "a próba valóban az első 0-s megnyitás után legyen"
        );

        let regi_kep = RgbImage::from_pixel(40, 30, Rgb([250, 10, 10]));
        let eredmeny = Eredmeny::Nagy {
            id: 0,
            megnyitas_sorszam: regi_sorszam,
            foto: f0,
            kep: Some(regi_kep.clone().into()),
            lanc: "autocolor=1;".to_owned(),
            crop: Some("rect64(1000200030004000)".to_owned()),
            filters_hiba: None,
            forgatas: 0,
            figyelmeztetes: None,
            eredeti: Some(Arc::new(regi_kep).into()),
        };
        let _ = crate::felulet::nezo_felulet::feldolgoz_eredmenyt(
            &p.app,
            &p.kezelo.allapot,
            &p.kezelo.szerkeszto,
            p.kezelo.szerkeszto_munkas.as_ref(),
            eredmeny,
        );

        assert_eq!(
            p.kezelo.szerkeszto.borrow().lanc(),
            "",
            "az első 0-s kérés régi lánca ne írja felül a második 0-s megnyitást"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_0_1_0_ujranyitas_a_sorban_allo_mentes_lancat_es_cropjat_lassa() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-lapozasi-mentes")?;
    let album = alap.0.join("album");
    let f0 = foto_iras(
        &album.join("kep-0.png"),
        &RgbImage::from_pixel(40, 30, Rgb([180, 60, 40])),
        ImageFormat::Png,
    )?;
    let f1 = foto_iras(
        &album.join("kep-1.png"),
        &RgbImage::from_pixel(40, 30, Rgb([40, 60, 180])),
        ImageFormat::Png,
    )?;
    let album_klon = album.clone();

    std::thread::spawn(move || -> Result<(), String> {
        let p = Proba::uj(&album_klon, &[f0.clone(), f1])?;
        let ini = album_klon.join(".picasa.ini");
        std::fs::write(
            &ini,
            "[kep-0.png]\nfilters=autolight=1;\ncrop=rect64(1000200030004000)\n",
        )
        .map_err(|h| h.to_string())?;
        let munkas = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("hiányzó szerkesztő munkás")?;
        let (felold_ki, felold_be) = mpsc::channel();
        let (elert_ki, elert_be) = mpsc::channel();
        munkas.teszt_mentes_kaput_beallit(felold_be, elert_ki);
        let lanc = "autocolor=1;".to_owned();
        let crop = Some("rect64(5000600070008000)".to_owned());
        let mentes_sorszam = p.kezelo.allapot.borrow_mut().szerkesztes_mentese_kerve(
            &f0.ut,
            lanc.clone(),
            crop.clone(),
        );
        munkas.mentes(0, &f0, mentes_sorszam, lanc, crop);
        elert_be
            .recv_timeout(Duration::from_secs(5))
            .map_err(|h| format!("a mentőszál nem ért a tesztkapuhoz: {h}"))?;

        for id in [0, 1] {
            let mut allapot = p.kezelo.allapot.borrow_mut();
            allapot.nezett = Some(id);
            allapot.nagy_kep_sorszam_novel();
        }
        assert!(racs_felulet::kep_megnyitasa(
            &p.app,
            &p.kezelo.allapot,
            0,
            p.kezelo.eredmeny_kuldo(),
        ));
        // a kameraadat és a felirat megelőzheti a képet
        let betoltes = kovetkezo(&p, "a képbetöltés", |e| {
            !matches!(
                e,
                Eredmeny::KameraAdat { .. } | Eredmeny::SzovegBetoltes { .. }
            )
        })?;
        let _ = felold_ki.send(());
        let mentes = kovetkezo(&p, "a felszabadított mentés", |e| {
            matches!(e, Eredmeny::SzerkesztoMentes { .. })
        })?;
        assert!(
            matches!(
                mentes,
                Eredmeny::SzerkesztoMentes {
                    eredmeny: Ok(()),
                    ..
                }
            ),
            "a tesztmentés sikeres legyen"
        );

        let Eredmeny::Nagy { lanc, crop, .. } = betoltes else {
            return Err("a teszt nem nagy kép eredményt kapott".to_owned());
        };
        assert_eq!(
            lanc, "autocolor=1;",
            "az újranyitás a mentés utáni láncot olvassa"
        );
        assert_eq!(
            crop.as_deref(),
            Some("rect64(5000600070008000)"),
            "az újranyitás a mentés utáni crop értéket olvassa"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// #664, lelet 1.2: ha az első kilépési kör elhasználta az olvasatlan-törlés keretét, a két kör
/// között induló szerkesztőmentés (#610) a második körben akkor is lefut.
#[test]
fn a_masodik_kilepesi_kor_friss_kerettel_varja_a_szerkeszto_menteset_664() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("664-kilepes-masodik-kor")?;
    let album = alap.0.join("album");
    let foto = foto_iras(
        &album.join("kep.png"),
        &RgbImage::from_pixel(40, 30, Rgb([180, 60, 40])),
        ImageFormat::Png,
    )?;
    let album_klon = album.clone();
    let index_ut = alap.0.join(crate::munkasok::INDEX_FAJL);

    std::thread::spawn(move || -> Result<(), String> {
        let p = Proba::uj(&album_klon, std::slice::from_ref(&foto))?;
        let munkas = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("hiányzó szerkesztő munkás")?;
        let (ki, _be) = mpsc::channel();
        let varakozas = crate::olvasatlan_torles::OlvasatlanTorlo::uj(index_ut, ki).varakozas();
        // az első kör elhasználta az olvasatlan-törlés keretét
        varakozas.kozos_kilepesi_hatar(Instant::now());
        let (felold_ki, felold_be) = mpsc::channel();
        let (elert_ki, elert_be) = mpsc::channel();
        munkas.teszt_mentes_kaput_beallit(felold_be, elert_ki);
        let lanc = "autocolor=1;".to_owned();
        let mentes_sorszam =
            p.kezelo
                .allapot
                .borrow_mut()
                .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), None);
        munkas.mentes(0, &foto, mentes_sorszam, lanc, None);
        elert_be
            .recv_timeout(Duration::from_secs(5))
            .map_err(|h| format!("a mentőszál nem ért a tesztkapuhoz: {h}"))?;
        let feloldo = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(650));
            let _ = felold_ki.send(());
        });

        oldalsav_felulet::varj_kilepeskor(None, Some(&varakozas), Some(munkas));
        let maradt = munkas.varj_kilepeskor(Duration::ZERO);
        feloldo
            .join()
            .map_err(|_| "a kaput feloldó szál pánikolt")?;

        assert_eq!(
            maradt, None,
            "a második kör nem várta meg a szerkesztő mentését"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_azonnali_bezaras_megvarja_a_szerkeszto_menteset() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-kilepes-bezaras")?;
    let album = alap.0.join("album");
    let foto = foto_iras(
        &album.join("kep.png"),
        &RgbImage::from_pixel(40, 30, Rgb([180, 60, 40])),
        ImageFormat::Png,
    )?;
    let album_klon = album.clone();

    std::thread::spawn(move || -> Result<(), String> {
        let p = Proba::uj(&album_klon, std::slice::from_ref(&foto))?;
        let munkas = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("hiányzó szerkesztő munkás")?;
        let (felold_ki, felold_be) = mpsc::channel();
        let (elert_ki, elert_be) = mpsc::channel();
        munkas.teszt_mentes_kaput_beallit(felold_be, elert_ki);
        let lanc = "autocolor=1;".to_owned();
        let mentes_sorszam =
            p.kezelo
                .allapot
                .borrow_mut()
                .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), None);
        munkas.mentes(0, &foto, mentes_sorszam, lanc, None);
        elert_be
            .recv_timeout(Duration::from_secs(5))
            .map_err(|h| format!("a mentőszál nem ért a tesztkapuhoz: {h}"))?;
        let feloldo = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(650));
            let _ = felold_ki.send(());
        });

        let kezdet = Instant::now();
        p.app.window().dispatch_event(WindowEvent::CloseRequested);
        let eltelt = kezdet.elapsed();
        feloldo
            .join()
            .map_err(|_| "a mentőszál feloldója pánikolt")?;
        let ini =
            std::fs::read_to_string(album_klon.join(".picasa.ini")).map_err(|h| h.to_string())?;
        assert!(
            eltelt >= Duration::from_millis(600),
            "az ablak bezárása nem várta meg a függő szerkesztőmentést: {eltelt:?}"
        );
        assert!(
            ini.contains("filters=autocolor=1;"),
            "az ini tartalmazza a láncot"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_kilepes_menu_megvarja_a_szerkeszto_menteset() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-kilepes-menu")?;
    let album = alap.0.join("album");
    let foto = foto_iras(
        &album.join("kep.png"),
        &RgbImage::from_pixel(40, 30, Rgb([180, 60, 40])),
        ImageFormat::Png,
    )?;
    let album_klon = album.clone();

    std::thread::spawn(move || -> Result<(), String> {
        let p = Proba::uj(&album_klon, std::slice::from_ref(&foto))?;
        let munkas = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("hiányzó szerkesztő munkás")?;
        let (felold_ki, felold_be) = mpsc::channel();
        let (elert_ki, elert_be) = mpsc::channel();
        munkas.teszt_mentes_kaput_beallit(felold_be, elert_ki);
        let lanc = "autocolor=1;".to_owned();
        let mentes_sorszam =
            p.kezelo
                .allapot
                .borrow_mut()
                .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), None);
        munkas.mentes(0, &foto, mentes_sorszam, lanc, None);
        elert_be
            .recv_timeout(Duration::from_secs(5))
            .map_err(|h| format!("a mentőszál nem ért a tesztkapuhoz: {h}"))?;
        let feloldo = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(650));
            let _ = felold_ki.send(());
        });
        let (kilepo_iro, kilepo_torles) = p.kezelo.oldalsav_kezelo.borrow().kilepo_varakozasok();

        let kezdet = Instant::now();
        oldalsav_felulet::esemenyhurokkal_kilepes(
            || {
                p.app
                    .global::<MenuAllapot>()
                    .invoke_valaszt("menuFileExit".into());
                Ok(())
            },
            kilepo_iro.as_deref(),
            kilepo_torles.as_ref(),
            Some(munkas),
        )
        .map_err(|h| h.to_string())?;
        let eltelt = kezdet.elapsed();
        feloldo
            .join()
            .map_err(|_| "a mentőszál feloldója pánikolt")?;
        let ini =
            std::fs::read_to_string(album_klon.join(".picasa.ini")).map_err(|h| h.to_string())?;
        assert!(
            eltelt >= Duration::from_millis(600),
            "a Kilépés menüpont nem várta meg a függő szerkesztőmentést: {eltelt:?}"
        );
        assert!(
            ini.contains("filters=autocolor=1;"),
            "az ini tartalmazza a láncot"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_deritofeny_huzas_kozben_a_nagy_kep_koveti_a_csuszkat() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-deritofeny-folyamatos")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let minta = RgbImage::from_fn(160, 120, |x, y| {
        Rgb([((x * 3 + 20) % 120) as u8, ((y * 5 + 30) % 120) as u8, 40])
    });
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("nagy kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        let alap_kep = image::imageops::crop_imm(&p.rajzol(), 280, 75, 720, 500).to_image();

        let munkas = p
            .kezelo
            .szerkeszto_munkas
            .clone()
            .ok_or("hiányzó szerkesztő munkás")?;
        let (felold1_ki, felold1_be) = mpsc::channel();
        let (elert1_ki, elert1_be) = mpsc::channel();
        munkas.teszt_render_kaput_beallit(felold1_be, elert1_ki);

        let p1 = LogicalPosition::new(145.0, 350.0);
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: p1 });
        p.app.window().dispatch_event(WindowEvent::PointerPressed {
            position: p1,
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
        elert1_be
            .recv_timeout(VARAKOZAS)
            .map_err(|h| format!("az első előnézet nem ért a kapuhoz: {h}"))?;

        let (felold2_ki, felold2_be) = mpsc::channel();
        let (elert2_ki, elert2_be) = mpsc::channel();
        munkas.teszt_render_kaput_beallit(felold2_be, elert2_ki);
        let p2 = LogicalPosition::new(185.0, 350.0);
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: p2 });
        p.kezelo.utem(&p.app);
        elert2_be
            .recv_timeout(VARAKOZAS)
            .map_err(|h| format!("a második előnézet nem ért a kapuhoz: {h}"))?;
        let _ = felold1_ki.send(());

        p.varj(
            "húzás közben az első előnézet frissíti a nagy képet",
            |p| image::imageops::crop_imm(&p.rajzol(), 280, 75, 720, 500).to_image() != alap_kep,
        )?;

        let _ = felold2_ki.send(());
        p.app.window().dispatch_event(WindowEvent::PointerReleased {
            position: p2,
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
        p.varj("csúszka elengedése után az ini mentődik", |_| {
            std::fs::read_to_string(&ini)
                .map(|s| s.contains("filters=fill=1,"))
                .unwrap_or(false)
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_mappavaltozas_utan_a_nyitott_nezo_szerkesztheto_es_jo_szakaszba_ir() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-valtozas-utan")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let b_foto = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([100, 120, 160])),
        ImageFormat::Png,
    )?;
    let c_foto = foto_iras(
        &album.join("c.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 140, 90])),
        ImageFormat::Png,
    )?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[b_foto.clone(), c_foto.clone()])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("nagy kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;

        p.kattint(59.0, 216.0); // Jó napom van
        p.varj("első javítás mentve", |p| {
            p.app.get_szerkeszto_allapot().utolso_gyorsjavitas == "enhance"
                && std::fs::read_to_string(&ini)
                    .map(|s| s.contains("[b.png]") && s.contains("filters=enhance=1;"))
                    .unwrap_or(false)
        })?;

        let a_foto = foto_iras(
            &album.join("a.png"),
            &RgbImage::from_pixel(80, 60, Rgb([190, 80, 70])),
            ImageFormat::Png,
        )?;
        let lanc_elotte = p.kezelo.szerkeszto.borrow().lanc().to_owned();
        let verzio_elotte = p.kezelo.szerkeszto.borrow().verzio();
        let vissza_elotte = p.kezelo.szerkeszto.borrow().visszavonas_felirat();
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            Valtozasok {
                uj_kepek: vec![a_foto.ut.clone()],
                ..Valtozasok::default()
            },
            vec![Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![a_foto, b_foto, c_foto],
            }],
        );
        assert_eq!(p.kezelo.allapot.borrow().nezett, Some(1));
        assert_eq!(p.kezelo.szerkeszto.borrow().lanc(), lanc_elotte);
        assert_eq!(p.kezelo.szerkeszto.borrow().verzio(), verzio_elotte);
        assert_eq!(
            p.kezelo.szerkeszto.borrow().visszavonas_felirat(),
            vissza_elotte
        );

        p.kattint(221.0, 216.0); // Automatikus szín
        p.varj("változás után következő csempe hat", |p| {
            p.app.get_szerkeszto_allapot().utolso_gyorsjavitas == "autocolor"
                && std::fs::read_to_string(&ini)
                    .map(|s| s.contains("[b.png]") && s.contains("filters=enhance=1;autocolor=1;"))
                    .unwrap_or(false)
        })?;

        p.kattint(73.0, 385.0); // Visszavonás
        p.varj("változás után visszavonás hat", |p| {
            p.app.get_szerkeszto_allapot().utolso_gyorsjavitas == "enhance"
                && std::fs::read_to_string(&ini)
                    .map(|s| {
                        s.contains("filters=enhance=1;\r\n") || s.contains("filters=enhance=1;\n")
                    })
                    .unwrap_or(false)
        })?;
        let mentett = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        assert!(mentett.contains("[b.png]"));
        assert!(!mentett.contains("[a.png]"));
        assert!(!mentett.contains("[c.png]"));
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_nagy_kep_betoltes_kozbeni_mappavaltozas_utan_panel_hasznalhato() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-valtozas-betoltes")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let b_foto = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([100, 120, 160])),
        ImageFormat::Png,
    )?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, std::slice::from_ref(&b_foto))?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        assert!(p.app.get_nezo_nyitva());
        assert!(!p.app.get_szerkeszto_allapot().szerkesztheto);

        let a_foto = foto_iras(
            &album.join("a.png"),
            &RgbImage::from_pixel(80, 60, Rgb([190, 80, 70])),
            ImageFormat::Png,
        )?;
        let b_modosult = foto_iras(
            &b_foto.ut,
            &RgbImage::from_pixel(83, 61, Rgb([140, 90, 110])),
            ImageFormat::Png,
        )?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            Valtozasok {
                uj_kepek: vec![a_foto.ut.clone()],
                modosult_kepek: vec![b_modosult.ut.clone()],
                ..Valtozasok::default()
            },
            vec![Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![a_foto, b_modosult],
            }],
        );
        assert_eq!(p.kezelo.allapot.borrow().nezett, Some(1));

        p.varj("mappaváltozás közbeni nagy kép betöltődik", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;

        p.kattint(221.0, 216.0); // Automatikus szín
        p.varj("panel használható a betöltés után", |p| {
            p.app.get_szerkeszto_allapot().utolso_gyorsjavitas == "autocolor"
                && std::fs::read_to_string(&ini)
                    .map(|s| s.contains("[b.png]") && s.contains("filters=autocolor=1;"))
                    .unwrap_or(false)
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_torolt_nezett_kep_utan_nem_viszi_at_a_lancot_a_kovetkezo_fotora() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-torolt-nezo")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let regi = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let uj = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[regi.clone(), uj.clone()])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("régi kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.kattint(221.0, 216.0); // Automatikus szín
        p.varj("régi kép szerkesztése mentve", |_| {
            std::fs::read_to_string(&ini)
                .is_ok_and(|s| s.contains("[a.png]") && s.contains("filters=autocolor=1;"))
        })?;

        std::fs::remove_file(&regi.ut).map_err(|h| h.to_string())?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            Valtozasok {
                megszunt_kepek: vec![regi.ut],
                ..Valtozasok::default()
            },
            vec![Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![uj],
            }],
        );
        assert_eq!(p.kezelo.allapot.borrow().nezett, Some(0));
        assert!(
            !p.app.get_szerkeszto_allapot().szerkesztheto,
            "új nagy kép eredményéig a régi editor legyen letiltva"
        );

        // A kattintás még az új nagy kép eredményének feldolgozása előtt történik.
        p.kattint(59.0, 216.0); // Jó napom van
        p.varj("az új kép betöltődik saját lánccal", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.kezelo.szerkeszto.borrow().lanc().is_empty()
        })?;
        assert!(std::fs::read_to_string(&ini)
            .map_err(|h| h.to_string())?
            .contains("[a.png]"));

        p.kattint(221.0, 216.0); // Automatikus szín a következő képre
        p.varj("az új kép saját filters kulcsa mentődik", |_| {
            crate::szerkeszto::filters_olvasasa(&ini, "b.png").is_ok_and(|s| s == "autocolor=1;")
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_hibas_kovetkezo_kepnel_letiltva_marad_a_szerkeszto() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-hibas-kovetkezo")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let regi = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let mut uj = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;
    // másik fotó: azonos mérettel és idővel átnevezésnek számítana (#718)
    uj.mtime_ns += 1;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, std::slice::from_ref(&regi))?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("régi kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.kattint(221.0, 216.0); // Automatikus szín
        p.varj("régi kép szerkesztése mentve", |_| {
            std::fs::read_to_string(&ini).is_ok_and(|s| s.contains("filters=autocolor=1;"))
        })?;

        std::fs::remove_file(&regi.ut).map_err(|h| h.to_string())?;
        std::fs::write(&uj.ut, b"nem dekodolhato kep").map_err(|h| h.to_string())?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            Valtozasok {
                megszunt_kepek: vec![regi.ut],
                uj_kepek: vec![uj.ut.clone()],
                ..Valtozasok::default()
            },
            vec![Mappa {
                ut: album.clone(),
                nev: "album".to_owned(),
                fotok: vec![uj.clone()],
            }],
        );
        assert!(!p.app.get_szerkeszto_allapot().szerkesztheto);

        let hatarido = Instant::now() + VARAKOZAS;
        loop {
            let maradek = hatarido.saturating_duration_since(Instant::now());
            if maradek.is_zero() {
                return Err("a hibás kép háttéreredménye nem érkezett meg".to_owned());
            }
            let eredmeny = p
                .kezelo
                .be
                .recv_timeout(maradek)
                .map_err(|h| h.to_string())?;
            let uj_kep = matches!(&eredmeny, Eredmeny::Nagy { foto, .. } if foto.ut == uj.ut);
            p.kezelo.egy_eredmeny(&p.app, eredmeny);
            if uj_kep {
                break;
            }
        }
        assert!(!p.app.get_szerkeszto_allapot().szerkesztheto);
        p.kattint(59.0, 216.0); // Jó napom van, a letiltott csempére
        assert!(p
            .kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(&uj.ut)
            .is_none());
        assert!(!std::fs::read_to_string(&ini)
            .map_err(|h| h.to_string())?
            .contains("[b.png]"));
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_szerkeszto_esemeny_azonos_sorszamnal_is_foto_utat_ellenoriz() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-foto-ut-ellenorzes")?;
    let album = alap.0.join("album");
    let regi = foto_iras(
        &album.join("a.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;
    let uj = foto_iras(
        &album.join("b.png"),
        &RgbImage::from_pixel(80, 60, Rgb([60, 100, 140])),
        ImageFormat::Png,
    )?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, std::slice::from_ref(&regi))?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("régi kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.kezelo.allapot.borrow_mut().fotok[0] = uj.clone();

        p.kattint(59.0, 216.0); // Jó napom van
        assert_eq!(p.kezelo.szerkeszto.borrow().lanc(), "");
        assert!(p
            .kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(&uj.ut)
            .is_none());
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn tdd546_kep_torlesekor_kiurul_a_szerkeszto() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("546-kiurites")?;
    let album = alap.0.join("album");
    let foto = foto_iras(
        &album.join("kep.png"),
        &RgbImage::from_pixel(80, 60, Rgb([120, 80, 60])),
        ImageFormat::Png,
    )?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("nagy kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.kezelo.valtozasok_erkeztek(
            &p.app,
            Valtozasok {
                megszunt_kepek: vec![foto.ut],
                ..Valtozasok::default()
            },
            Vec::new(),
        );
        assert_eq!(p.kezelo.szerkeszto.borrow().kep_id(), None);
        assert!(!p.app.get_szerkeszto_allapot().szerkesztheto);
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
