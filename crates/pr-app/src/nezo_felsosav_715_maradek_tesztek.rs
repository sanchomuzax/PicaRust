//! A #715 beolvadás után hátralévő képnéző- és vörösszem-regressziói.

use super::*;

#[path = "nezo_felsosav_715_felulet_tesztek.rs"]
mod felulet;

#[path = "nezo_felsosav_902_tesztek.rs"]
mod szoveg_enter_902;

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

fn mutato(pad: &FelsosavProba, x: f32, lenyomva: bool) {
    let position = slint::LogicalPosition::new(x, 52.0);
    let button = slint::platform::PointerEventButton::Left;
    let ablak = pad.proba.app.window();
    ablak.dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
    ablak.dispatch_event(if lenyomva {
        slint::platform::WindowEvent::PointerPressed { position, button }
    } else {
        slint::platform::WindowEvent::PointerReleased { position, button }
    });
}

fn nezett_ut(pad: &FelsosavProba) -> Option<std::path::PathBuf> {
    let allapot = pad.proba.kezelo.allapot.borrow();
    allapot
        .nezett
        .and_then(|id| allapot.fotok.get(id))
        .map(|foto| foto.ut.clone())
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

#[test]
fn nyitott_vorosszemnel_az_elso_escape_a_nezot_zarja_be_es_nem_ment() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-vorosszem-esc")?;
        let ini = pad._alap.0.join("keptar/2024-nyar/.picasa.ini");
        assert!(pad.proba.app.get_szerkeszto_allapot().szerkesztheto);

        // A futó PicasaPy-ban mérve (referencia/picasapy-vorosszem-esc-715).
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "betöltött képen is a nézőt zárja be az első Escape"
        );
        assert_eq!(pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz, "");
        assert!(
            !std::fs::read_to_string(ini)
                .unwrap_or_default()
                .contains("redeye="),
            "a nem alkalmazott kijelölés nem kerülhet az inibe"
        );
        Ok(())
    })
}

#[test]
fn az_escape_a_kep_betoltese_kozben_is_a_nezot_zarja_be() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-vorosszem-esc-betoltes")?;
        // Lapozás ütem nélkül: a nagy kép még nem érkezett meg, amikor az Escape jön.
        let ablak = pad.proba.app.window();
        let text = slint::SharedString::from(slint::platform::Key::RightArrow);
        ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        assert!(!pad.proba.app.get_szerkeszto_allapot().szerkesztheto);

        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(!pad.proba.app.get_nezo_nyitva());
        Ok(())
    })
}

#[test]
fn korabbi_kep_torlese_a_lenyomas_alatt_is_a_lenyomott_kepet_nyitja_meg() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-filmszalag-torles")?;
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        // A 671 px-es cella a következő kép (a 3. fotó).
        mutato(&pad, 671.0, true);
        let torolt = pad.fotok[0].ut.clone();
        pad.proba
            .kezelo
            .torles_kesz(&pad.proba.app, std::slice::from_ref(&torolt));
        let _ = pad.proba.rajzol();
        mutato(&pad, 671.0, false);
        assert_eq!(
            nezett_ut(&pad),
            Some(pad.fotok[3].ut.clone()),
            "a sorszámok elcsúsztak, a lenyomott kép mégis nyíljon meg"
        );
        Ok(())
    })
}

#[test]
fn a_nezett_kep_torlese_a_lenyomas_alatt_nem_nyit_meg_masik_kepet() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-filmszalag-nezett-torles")?;
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        mutato(&pad, 671.0, true);
        let torolt = pad.fotok[2].ut.clone();
        pad.proba
            .kezelo
            .torles_kesz(&pad.proba.app, std::slice::from_ref(&torolt));
        let _ = pad.proba.rajzol();
        // A törölt kép helyére a 3. fotó lép, és a kurzor alatti cellában ugyanazzal a
        // sorszámmal a 4. fotó áll: azt nem nyithatja meg a koppintás.
        assert_eq!(nezett_ut(&pad), Some(pad.fotok[3].ut.clone()));
        assert_eq!(pad.cella_idk()[4], 3);
        mutato(&pad, 671.0, false);
        assert_eq!(nezett_ut(&pad), Some(pad.fotok[3].ut.clone()));
        Ok(())
    })
}

#[test]
fn kulso_fajlvaltozas_utan_a_vorosszem_az_uj_kepen_ujraindul() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-vorosszem-ujraindul")?;
        let mut fotok = pad.fotok.clone();
        image::RgbImage::from_pixel(640, 480, image::Rgb([20, 160, 30]))
            .save(&fotok[0].ut)
            .map_err(|hiba| hiba.to_string())?;
        fotok[0].meret = std::fs::metadata(&fotok[0].ut)
            .map_err(|hiba| hiba.to_string())?
            .len();
        fotok[0].mtime_ns = fotok[0].mtime_ns.wrapping_add(1);
        let valtozott = fotok[0].ut.clone();
        let album = pad._alap.0.join("keptar/2024-nyar");
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok {
                modosult_kepek: vec![valtozott],
                ..pr_scan::Valtozasok::default()
            },
            vec![crate::tipusok::Mappa {
                ut: album,
                nev: "2024-nyar".to_owned(),
                fotok,
            }],
        );
        pad.proba
            .varj("a Vörösszem újraindulása az új képen", |proba| {
                let g = proba.app.global::<crate::VorosszemAllapot>();
                proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
                    && proba.app.get_szerkeszto_allapot().szerkesztheto
                    && proba.app.get_nezo_kep().size().width == 640
                    && g.get_talalt() >= 0
                    && g.get_regiok().row_count() == 0
            })?;
        // Az újraindult eszköz az új képen ugyanúgy fogad kézi kijelölést.
        pad.proba.huz(564.0, 203.0, 640.0, 317.0);
        pad.proba.varj("a kézi kijelölés az új képen", |proba| {
            proba
                .app
                .global::<crate::VorosszemAllapot>()
                .get_regiok()
                .row_count()
                == 1
        })
    })
}

/// A nézőben a videó képkockája látszik, de nincs mit szerkeszteni rajta: a Vörösszem réteg
/// nem rajzolódik, az Escape a nézőt zárja be (a PicasaPy videón elrejti a panelt és a réteget).
fn video_nem_szerkesztheto(pad: &mut FelsosavProba) -> Result<(), String> {
    assert!(pad.proba.app.get_nezo_aktualis_video());
    assert!(
        !pad.proba.app.get_szerkeszto_allapot().szerkesztheto,
        "a videó képkockája nem szerkeszthető forrás"
    );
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
    assert!(
        keretpontok(&pad.proba.rajzol()).is_empty(),
        "a videón nem látszhat vörösszem keret"
    );
    pad.proba.billentyu(slint::platform::Key::Escape);
    assert!(!pad.proba.app.get_nezo_nyitva());
    Ok(())
}

/// A következő kép videó, és a háttér az első képkockáját adja; így a próba ffmpeg nélkül is fut.
fn videokocka_erkezik(pad: &mut FelsosavProba) -> Result<(), String> {
    pad.proba.kezelo.allapot.borrow_mut().fotok[1].ut =
        pad._alap.0.join("keptar/2024-nyar/kocka.mp4");
    pad.kovetkezo(1)?;
    let megnyitas_sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();
    let foto = pad.proba.kezelo.allapot.borrow().fotok[1].clone();
    let kocka = image::RgbImage::from_pixel(320, 240, image::Rgb([120, 60, 40]));
    pad.proba.kezelo.egy_eredmeny(
        &pad.proba.app,
        crate::munkasok::Eredmeny::Nagy {
            id: 1,
            megnyitas_sorszam,
            foto,
            kep: Some(Pixelek {
                szel: 320,
                mag: 240,
                rgb: kocka.clone().into_raw(),
            }),
            lanc: String::new(),
            crop: None,
            filters_hiba: None,
            forgatas: 0,
            figyelmeztetes: None,
            eredeti: Some(std::sync::Arc::new(kocka).into()),
        },
    );
    assert_eq!(pad.proba.app.get_nezo_kep().size().width, 320);
    Ok(())
}

fn eszkoz_csempe_kattint(pad: &mut FelsosavProba, eszkoz: &str) -> Result<(), String> {
    if eszkoz == "text" {
        pad.proba
            .app
            .global::<crate::SzovegCsempe>()
            .set_elerheto(true);
    }
    let menumagassag = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
    let (x, y) = match eszkoz {
        "crop" => (59.0, menumagassag + 46.0 + 45.0 + 32.0),
        "retouch" => (59.0, menumagassag + 46.0 + 45.0 + 128.0 + 32.0),
        "text" => (140.0, 263.0),
        _ => return Err(format!("ismeretlen próbabeli eszköz: {eszkoz}")),
    };
    pad.proba.kattint(x, y);
    pad.proba.varj(
        &format!("a {eszkoz} eszköz valódi csempekattintásra megnyílik"),
        |proba| proba.app.get_szerkeszto_allapot().aktiv_eszkoz == eszkoz,
    )
}

/// A háttér későn érkező bélyegképei és a félbehagyott áttűnések után nyugvó képet ad: egy
/// másodpercig egyetlen képpont sem változhat.
fn nyugvo_rajz(pad: &mut FelsosavProba) -> Result<image::RgbImage, String> {
    // ebben a próbában nem fut bélyegképszál, ezért a háttérmunka fénycsíkja sosem állna meg: a
    // rögzített 0 helyzetben a csík a sávon kívül van (#967)
    pad.proba
        .app
        .global::<crate::felulet_generalt::KeptalcaAllapot>()
        .set_hatter_hullam(0.0);
    let nyugalom = std::time::Duration::from_secs(1);
    let utolso = std::cell::RefCell::new((pad.proba.rajzol(), std::time::Instant::now()));
    pad.proba.varj("a kép megnyugszik", |proba| {
        let most = proba.rajzol();
        let mut utolso = utolso.borrow_mut();
        if utolso.0 != most {
            *utolso = (most, std::time::Instant::now());
        }
        utolso.1.elapsed() >= nyugalom
    })?;
    Ok(utolso.into_inner().0)
}

fn video_mod_kepek(eszkoz: &'static str) -> Result<(image::RgbImage, image::RgbImage), String> {
    let mut pad = FelsosavProba::uj(&format!("715-video-reteg-{eszkoz}"))?;
    videokocka_erkezik(&mut pad)?;
    pad.proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(500.0, 300.0),
        });
    let alap = nyugvo_rajz(&mut pad)?;
    pad.proba.billentyu(slint::platform::Key::LeftArrow);
    pad.proba.varj("visszalépés az állóképre", |proba| {
        proba.kezelo.allapot.borrow().nezett == Some(0)
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    eszkoz_csempe_kattint(&mut pad, eszkoz)?;
    videokocka_erkezik(&mut pad)?;
    assert!(pad.proba.app.get_nezo_aktualis_video());
    assert_eq!(pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz, eszkoz);
    pad.proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(500.0, 300.0),
        });
    // az eszköz rétege tartósan látszana; ami csak átmenetileg tér el, az nem hiba
    let _ = pad
        .proba
        .varj("a kép visszaáll", |proba| proba.rajzol() == alap);
    let aktiv = pad.proba.rajzol();
    Ok((alap, aktiv))
}

fn eltero_keppontok(a: &image::RgbImage, b: &image::RgbImage) -> usize {
    assert_eq!(a.dimensions(), b.dimensions());
    a.pixels().zip(b.pixels()).filter(|(x, y)| x != y).count()
}

#[test]
fn videon_nyitott_vagassal_nem_fogja_az_egeres_kijelolest() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-video-vagas-eger")?;
        eszkoz_csempe_kattint(&mut pad, "crop")?;
        videokocka_erkezik(&mut pad)?;
        pad.proba.huz(480.0, 300.0, 620.0, 420.0);
        assert!(
            !pad.proba.app.global::<crate::VagasAllapot>().get_sel_van(),
            "videón a rejtett Vágás réteg nem vehet fel kijelölést"
        );
        Ok(())
    })
}

#[test]
fn videon_nyitott_retusnal_nem_latszik_az_ecsetkurzor() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let (alap, aktiv) = video_mod_kepek("retouch")?;
        assert_eq!(
            eltero_keppontok(&alap, &aktiv),
            0,
            "videón a Retusálás ecsetkurzora nem rajzolódhat ki"
        );
        Ok(())
    })
}

#[test]
fn videon_nyitott_szoveggel_nem_latszik_a_panel_vagy_a_reteg() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let (alap, aktiv) = video_mod_kepek("text")?;
        assert_eq!(
            eltero_keppontok(&alap, &aktiv),
            0,
            "videón a Szöveg panel és réteg nem rajzolódhat ki"
        );
        Ok(())
    })
}

#[test]
fn videon_nyitott_vagassal_az_enter_lapoz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-video-vagas-enter")?;
        eszkoz_csempe_kattint(&mut pad, "crop")?;
        videokocka_erkezik(&mut pad)?;
        assert!(pad.proba.app.get_nezo_aktualis_video());
        assert_eq!(pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");

        pad.proba.billentyu(slint::platform::Key::Return);
        pad.proba.varj(
            "az Enter továbblép a következő képre videón",
            |proba| proba.kezelo.allapot.borrow().nezett == Some(2),
        )
    })
}

#[test]
fn retusnal_fuggo_folt_nelkul_az_escape_a_nezot_zarja_be() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-retus-esc")?;
        eszkoz_csempe_kattint(&mut pad, "retouch")?;
        assert!(!pad.proba.app.get_szerkeszto_allapot().retouch_cel_van);
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "függő folt nélkül az Escape a nézőt zárja be"
        );
        Ok(())
    })
}

#[test]
fn szovegeszkoznel_az_escape_a_nezot_zarja_be() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-szoveg-esc")?;
        eszkoz_csempe_kattint(&mut pad, "text")?;
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "a szövegeszköznél az Escape a nézőt zárja be"
        );
        Ok(())
    })
}

/// A PicasaPy a beviteli mezőben lévő fókusznál nem zár be semmit az Esc-re
/// (`PhotoViewerKeyboard.qml`, `textEntryHasFocus`), a beírt felirat megmarad (#715).
#[test]
fn szovegmezoben_gepeles_kozben_az_escape_nem_zar_be_semmit() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-szoveg-esc-gepeles")?;
        eszkoz_csempe_kattint(&mut pad, "text")?;
        pad.proba.kattint(600.0, 300.0);
        // a fókuszkérés a Slint következő ütemében érvényesül
        pad.idofuttatas(std::time::Duration::from_millis(50));
        super::super::szoveg_751::gepel(&mut pad.proba, "Abc");
        let tartalom = |pad: &FelsosavProba| {
            pad.proba
                .app
                .global::<crate::SzovegAllapot>()
                .get_tartalom()
                .to_string()
        };
        assert_eq!(
            tartalom(&pad),
            "Abc",
            "a kattintás a mezőnek adja a fókuszt"
        );

        for kor in 1..=2 {
            pad.proba.billentyu(slint::platform::Key::Escape);
            assert!(
                pad.proba.app.get_nezo_nyitva(),
                "{kor}. Esc: gépelés közben a néző nyitva marad"
            );
            assert_eq!(
                pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
                "text",
                "{kor}. Esc: az eszköz nyitva marad"
            );
            assert_eq!(tartalom(&pad), "Abc", "{kor}. Esc: a felirat megmarad");
        }

        // A Mégse bezárja az eszközt; a rejtett mező ezután nem nyelheti el az Esc-et.
        pad.proba.kattint(192.0, 486.0);
        pad.proba
            .varj("a Mégse bezárja a Szöveg eszközt", |proba| {
                proba.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
            })?;
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "bezárt eszköznél az Esc a nézőt zárja be"
        );
        Ok(())
    })
}

/// Elhelyezett felirat nélkül az Enter a következő képre lép, az eszköz nyitva marad
/// (`handleReturnPressed`, #715).
#[test]
fn szovegeszkoznel_elhelyezes_nelkul_az_enter_lapoz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-szoveg-enter")?;
        eszkoz_csempe_kattint(&mut pad, "text")?;
        pad.proba.billentyu(slint::platform::Key::Return);
        pad.proba.varj("az Enter a következő képre lép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
        })?;
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
            "text",
            "a Szöveg eszköz nyitva marad"
        );
        Ok(())
    })
}

/// Gépelés után videóra lapozva a mező elrejtődik: a rejtett mező nem tarthatja meg sem a
/// nyilakat, sem az Esc-et.
/// Szándékos eltérés: a PicasaPy-ban a rejtett mező elnyeli őket (`meres.txt`, `video_esc`).
#[test]
fn videon_a_rejtett_szovegmezo_nem_nyeli_el_a_billentyuket() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-video-szoveg-esc")?;
        eszkoz_csempe_kattint(&mut pad, "text")?;
        pad.proba.kattint(600.0, 300.0);
        pad.idofuttatas(std::time::Duration::from_millis(50));
        super::super::szoveg_751::gepel(&mut pad.proba, "Abc");
        videokocka_erkezik(&mut pad)?;
        assert!(pad.proba.app.get_nezo_aktualis_video());
        pad.idofuttatas(std::time::Duration::from_millis(50));
        pad.proba.billentyu(slint::platform::Key::LeftArrow);
        pad.proba.varj("a nyíl videóról is visszalapoz", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(0)
                && proba.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        assert_eq!(
            pad.proba
                .app
                .global::<crate::SzovegAllapot>()
                .get_tartalom(),
            "",
            "a be nem fejezett felirat a videón át visszalapozva sem marad meg"
        );
        videokocka_erkezik(&mut pad)?;
        pad.idofuttatas(std::time::Duration::from_millis(50));
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "videón az Esc a nézőt zárja be"
        );
        Ok(())
    })
}

#[test]
fn a_video_kepkockajanak_megerkezese_nem_teszi_szerkeszthetove_a_videot() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-vorosszem-videokocka")?;
        videokocka_erkezik(&mut pad)?;
        video_nem_szerkesztheto(&mut pad)
    })
}

#[test]
fn valodi_videon_a_vorosszem_reteg_nem_latszik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-vorosszem-valodi-video")?;
        let video = pad._alap.0.join("keptar/2024-nyar/valodi.mp4");
        let statusz = std::process::Command::new("ffmpeg")
            .args(["-loglevel", "error", "-y", "-f", "lavfi", "-i"])
            .arg("color=c=0x804020:size=328x246:duration=1")
            .args(["-pix_fmt", "yuv420p", "-c:v", "mpeg4"])
            .arg(&video)
            .status();
        match statusz {
            Ok(statusz) => assert!(statusz.success(), "az ffmpeg tesztvideó készítése elbukott"),
            // A GitHub futtatóin nincs ffmpeg: ott a képkocka sem érkezne meg, a viselkedést
            // a képkockát közvetlenül beadó próba védi.
            Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(hiba) => return Err(hiba.to_string()),
        }
        pad.proba.kezelo.allapot.borrow_mut().fotok[1].ut = video;
        pad.kovetkezo(1)?;
        pad.proba.varj("a videó első képkockája", |proba| {
            proba.app.get_nezo_kep().size().width == 328
        })?;
        // egy később érkező háttéreredmény sem teheti szerkeszthetővé
        pad.idofuttatas(std::time::Duration::from_millis(300));
        video_nem_szerkesztheto(&mut pad)
    })
}

/// A videónak nincs szerkeszthető forrása, de a nyitott néző a külső elforgatását is követi.
#[test]
fn a_nezett_video_kulso_elforgatasa_latszik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = vorosszem_kezi_regioval("715-video-forgatas")?;
        videokocka_erkezik(&mut pad)?;
        assert_eq!(pad.proba.app.get_nezo_forgatas(), 0);
        std::fs::write(
            pad._alap.0.join("keptar/2024-nyar/.picasa.ini"),
            "[kocka.mp4]\nrotate=rotate(1)\n",
        )
        .map_err(|hiba| hiba.to_string())?;
        pad.proba.varj("az elforgatott videó", |proba| {
            proba.app.get_nezo_forgatas() == 1
        })
    })
}
