//! A #546 záró kör kilépési és gyors lapozási regressziós próbái.

use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::WindowEvent;
use slint::ComponentHandle;

use super::{foto_iras, Proba};
use crate::felulet::{oldalsav_felulet, racs_felulet};
use crate::munkasok::Eredmeny;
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
            eredeti: Some(Arc::new(regi_kep).into()),
        };
        let _ = crate::felulet::nezo_felulet::feldolgoz_eredmenyt(
            &p.app,
            &p.kezelo.allapot,
            &p.kezelo.szerkeszto,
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
        let betoltes = p
            .kezelo
            .be
            .recv_timeout(Duration::from_secs(5))
            .map_err(|h| format!("a képbetöltés nem érkezett meg: {h}"))?;
        let _ = felold_ki.send(());
        let mentes = p
            .kezelo
            .be
            .recv_timeout(Duration::from_secs(5))
            .map_err(|h| format!("a felszabadított mentés nem érkezett meg: {h}"))?;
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
