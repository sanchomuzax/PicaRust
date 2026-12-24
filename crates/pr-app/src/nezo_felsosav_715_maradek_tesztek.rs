//! A #715 beolvadás után hátralévő képnéző- és vörösszem-regressziói.

use super::*;

const VOROSSZEM_KERET: image::Rgb<u8> = image::Rgb([0x83, 0xa7, 0xbd]);

fn vorosszem_kezi_regioval(nev: &str) -> Result<FelsosavProba, String> {
    let mut pad = FelsosavProba::uj(nev)?;
    if let Some(munkas) = &pad.proba.kezelo.szerkeszto_munkas {
        munkas.modell_beallitasa(pad._alap.0.join("nincs-ilyen-modell.onnx"));
    }
    pad.proba.kattint(221.0, 152.0);
    pad.proba.varj("a Vörösszem eszköz megnyitása", |proba| {
        proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    pad.proba.huz(564.0, 203.0, 640.0, 317.0);
    pad.proba.varj("a kézi kijelölés megjelenése", |proba| {
        proba
            .app
            .global::<crate::VorosszemAllapot>()
            .get_regiok()
            .row_count()
            == 1
    })?;
    Ok(pad)
}

fn keretpontok(kep: &image::RgbImage) -> Vec<(u32, u32)> {
    kep.enumerate_pixels()
        .filter_map(|(x, y, pixel)| (*pixel == VOROSSZEM_KERET).then_some((x, y)))
        .collect()
}

#[test]
fn videon_a_vorosszem_reteg_rejtett_es_az_escape_a_nezot_zarja_be() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-vorosszem-video")?;
        let lathato_keret = keretpontok(&pad.proba.rajzol());
        assert!(
            !lathato_keret.is_empty(),
            "a próbában látható keretpontot kell találnunk"
        );
        pad.proba.kezelo.allapot.borrow_mut().fotok[1].ut =
            pad._alap.0.join("keptar/2024-nyar/video.mp4");
        pad.kovetkezo(1)?;
        assert!(
            pad.proba.app.get_nezo_aktualis_video(),
            "a próbafájl videóként nyílt meg"
        );
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
            "redeye",
            "lapozáskor nyitva maradt eszköz"
        );
        assert!(!pad.proba.app.get_szerkeszto_allapot().szerkesztheto);

        // A régi képről itt még megmaradt keret a videón sem rajzolódhat ki.
        let regiok = Rc::new(slint::VecModel::from(vec![crate::VorosszemRegio {
            x: 0.25,
            y: 0.25,
            szel: 0.25,
            mag: 0.25,
        }]));
        pad.proba
            .app
            .global::<crate::VorosszemAllapot>()
            .set_regiok(regiok.into());
        slint::platform::update_timers_and_animations();
        // A videóhoz tartozó nem szerkeszthető UI-állapotban a régi kép keretmodellje sem rajzolódhat ki.
        let kep = pad.proba.rajzol();
        assert!(
            keretpontok(&kep).is_empty(),
            "a vörösszem keret nem maradhat látható videón"
        );

        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "videón az első Escape a nézőt zárja be, nem csak az inaktív eszközt"
        );
        Ok(())
    })
}

#[test]
fn kulso_fajlvaltozas_utan_azonnal_eltunnek_a_regi_vorosszem_keretek() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-vorosszem-kulso-valtozas")?;
        assert_eq!(
            pad.proba
                .app
                .global::<crate::VorosszemAllapot>()
                .get_regiok()
                .row_count(),
            1
        );
        let mut fotok = pad.fotok.clone();
        fotok[0].mtime_ns = fotok[0].mtime_ns.wrapping_add(1);
        let modositott_ut = fotok[0].ut.clone();
        let album = pad._alap.0.join("keptar/2024-nyar");
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok {
                modosult_kepek: vec![modositott_ut],
                ..pr_scan::Valtozasok::default()
            },
            vec![crate::tipusok::Mappa {
                ut: album,
                nev: "2024-nyar".to_owned(),
                fotok,
            }],
        );
        assert_eq!(
            pad.proba
                .app
                .global::<crate::VorosszemAllapot>()
                .get_regiok()
                .row_count(),
            0,
            "az újratöltés kezdésekor a régi keretek UI-állapota is ürüljön"
        );
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
            "redeye"
        );
        assert!(!pad.proba.app.get_szerkeszto_allapot().szerkesztheto);
        Ok(())
    })
}

#[test]
fn olvashatatlan_kepen_a_vorosszem_nem_fogja_az_escape_billentyut_betoltes_utan(
) -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-vorosszem-olvashatatlan")?;
        let foto = pad.fotok[1].clone();
        std::fs::write(&foto.ut, b"nem dekodolhato kep").map_err(|hiba| hiba.to_string())?;
        pad.kovetkezo(1)?;
        let megnyitas_sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();
        pad.proba.kezelo.egy_eredmeny(
            &pad.proba.app,
            crate::munkasok::Eredmeny::Nagy {
                id: 1,
                megnyitas_sorszam,
                foto,
                kep: None,
                lanc: String::new(),
                crop: None,
                filters_hiba: None,
                forgatas: 0,
                figyelmeztetes: None,
                eredeti: None,
            },
        );
        assert!(!pad.proba.app.get_szerkeszto_allapot().szerkesztheto);
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
            "redeye"
        );
        assert_eq!(
            pad.proba
                .app
                .global::<crate::VorosszemAllapot>()
                .get_regiok()
                .row_count(),
            0,
            "az olvashatatlan kép betöltése után sem térhet vissza az előző kézi kijelölés"
        );
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "az olvashatatlan kép betöltése után az Escape a nézőt zárja be"
        );
        Ok(())
    })
}

#[test]
fn a_filmszalag_elcsuszasakor_a_koppintas_elvesz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-filmszalag-eltolas")?;
        for vart in 1..=3 {
            pad.kovetkezo(vart)?;
        }
        // A sor bal szélső cellája még az első kép. Lapozás után ez már kicsúszik a sorból.
        let pos = slint::LogicalPosition::new(547.0, 52.0);
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved { position: pos });
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerPressed {
                position: pos,
                button: slint::platform::PointerEventButton::Left,
            });
        pad.proba.jobb_nyil();
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(4));
        pad.proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::PointerReleased {
                position: pos,
                button: slint::platform::PointerEventButton::Left,
            });
        // A futó PicasaPy mérése: a lenyomás közben elcsúszott sorban a felengedés
        // semmit nem nyit meg, a lapozással elért kép marad.
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(4));
        // A következő, nyugodt koppintás már a kurzor alatti képet nyitja meg.
        pad.proba.kattint(547.0, 52.0);
        pad.proba.varj("a nyugodt koppintás", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })
    })
}
