//! A néző és a szerkesztőpanel 1115-ös PicasaPy-próbái: Focal Pixelate Shift+kattintás és
//! Megfordítás (#3515), bal nyíl nyomva tartása (#4563), kikapcsolt egykattintásos kilépésnél
//! dupla kattintás (#4449), modális elhomályosító réteg (#2480) és vágásjavaslat kattintás (#5935).

use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString};

use super::*;
use crate::effekt_katalogus;
use crate::felulet_generalt::{EffektAllapot, MenuAllapot, NezoNagyitasAllapot};
use crate::kepernyokep::racs_tesztek::TesztMappa;

fn kepet_ir(ut: &Path, szel: u32, mag: u32) -> Result<Foto, String> {
    let kep = RgbImage::from_fn(szel, mag, |x, y| {
        if x < szel / 2 && y < mag / 2 {
            Rgb([220, 40, 40])
        } else {
            Rgb([(40 + x % 150) as u8, (60 + y % 150) as u8, 180])
        }
    });
    super::foto_iras(ut, &kep, ImageFormat::Png)
}

#[test]
fn a_focal_pixelate_shift_kattintasra_panelt_nyit_es_a_megforditas_kepre_hat_3515_1115(
) -> Result<(), String> {
    let alap = TesztMappa::uj("focal-pixelate-1115")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let foto = kepet_ir(&mappa.join("a.png"), 240, 180)?;

    let (ful_szam, csempe_idx) = (2..=5)
        .find_map(|ful| {
            effekt_katalogus::ful_csempei(ful)
                .iter()
                .position(|c| {
                    c.alap.kulcs == "picnikfocalpixelate"
                        || c.shift
                            .as_ref()
                            .is_some_and(|s| s.kulcs == "picnikfocalpixelate")
                })
                .map(|i| (ful, i))
        })
        .ok_or("hiányzik a picnikfocalpixelate a katalógusból")?;

    let (lanc_ki, alap_kep, forditott_kep) = std::thread::spawn(move || -> Result<_, String> {
        let mut p = VagasProba::uj_merettel(&mappa, &[foto], 1000, 800)?;
        if !p.kezelo.nyiss_nezot(&p.app, 0) {
            return Err("a kép nem nyílt meg".to_owned());
        }
        p.varj("kép betöltése", |p| {
            p.kezelo.szerkeszto.borrow().eredeti().is_some()
        })?;

        let menumag = p.app.global::<MenuAllapot>().get_magassag();
        let kattint = |p: &mut VagasProba, x: f32, y: f32| {
            let w = p.app.window();
            let position = LogicalPosition::new(x, y);
            w.dispatch_event(WindowEvent::PointerMoved { position });
            w.dispatch_event(WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            });
            w.dispatch_event(WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            });
            p.kezelo.utem(&p.app);
        };

        // Fülváltás valódi egérkattintással.
        let ful_x = 26.0 + 46.0 * (ful_szam as f32);
        let ful_y = menumag + 68.0;
        kattint(&mut p, ful_x, ful_y);
        p.varj("effekt csempék betöltése", |p| {
            p.app.global::<EffektAllapot>().get_csempek().row_count() > csempe_idx
        })?;

        // Valódi Shift+kattintás a csempére megnyitja a paraméterpanelt az öt magyar vezérlővel.
        let csempe_x = 3.0 + 5.0 + ((csempe_idx % 3) as f32) * 88.0 + 43.0;
        let csempe_y = menumag + 81.0 + 10.0 + ((csempe_idx / 3) as f32) * 92.0 + 45.0;
        let shift_kulcs = SharedString::from(Key::Shift);
        p.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: shift_kulcs.clone(),
        });
        kattint(&mut p, csempe_x, csempe_y);
        p.app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: shift_kulcs });
        p.kezelo.utem(&p.app);
        assert!(
            p.app.global::<EffektAllapot>().get_param_panel_nyitva(),
            "valódi Shift+kattintás nem nyitott panelt"
        );
        assert_eq!(
            p.app
                .global::<EffektAllapot>()
                .get_param_panel_kulcs()
                .as_str(),
            "picnikfocalpixelate"
        );

        let params = p.app.global::<EffektAllapot>().get_parameterek();
        let feliratok: Vec<String> = (0..params.row_count())
            .filter_map(|i| params.row_data(i).map(|a| a.felirat.to_string()))
            .collect();
        for vart in ["Hatás", "Sugár", "Élkeménység", "Fokozat", "Megfordítás"] {
            assert!(
                feliratok.iter().any(|f| f == vart),
                "hiányzó felirat a paraméternél: {vart} ({feliratok:?})"
            );
        }
        let rev_idx = feliratok
            .iter()
            .position(|f| f == "Megfordítás")
            .ok_or("hiányzik a Megfordítás paraméter")?;

        let varj_render = |p: &mut VagasProba| {
            p.varj("effekt render", |p| {
                p.kezelo.szerkeszto.borrow().render_kesz()
            })
        };
        varj_render(&mut p)?;
        let normal_kep = p
            .app
            .get_nezo_kep()
            .to_rgb8()
            .ok_or("nincs renderelt kép")?
            .as_bytes()
            .to_vec();

        // A Megfordítás jelölő valódi kattintása módosítja a láncot (`...,1;`) és a renderelt képet is.
        let mut y_eltolas = 0.0_f32;
        for i in 0..rev_idx {
            let sor = params.row_data(i).ok_or("hiányzó paraméter sor")?;
            y_eltolas += match sor.fajta.as_str() {
                "csuszka" => 52.0,
                "jelolo" => 28.0,
                "szin" => 110.0,
                _ => 0.0,
            };
        }
        let jelolo_y = menumag + 81.0 + 10.0 + 37.0 + y_eltolas + 10.0;
        kattint(&mut p, 17.0, jelolo_y);
        assert!(
            p.app
                .global::<EffektAllapot>()
                .get_parameterek()
                .row_data(rev_idx)
                .is_some_and(|a| a.jelolo),
            "valódi kattintásra a Megfordítás jelölő nem kapcsolt be"
        );
        varj_render(&mut p)?;
        let lanc = p
            .kezelo
            .szerkeszto
            .borrow()
            .effekt_piszkozat_lanc()
            .unwrap_or_default();
        let forditott = p
            .app
            .get_nezo_kep()
            .to_rgb8()
            .ok_or("nincs fordított renderelt kép")?
            .as_bytes()
            .to_vec();
        p.app.global::<EffektAllapot>().invoke_param_alkalmaz();
        Ok((lanc, normal_kep, forditott))
    })
    .join()
    .map_err(|_| "szálhiba".to_owned())??;

    assert!(
        lanc_ki.contains("PicnikFocalPixelate=1,") && lanc_ki.ends_with(",1;"),
        "a Megfordítás nem 1-re állt a láncon: {lanc_ki}"
    );
    assert_ne!(
        alap_kep, forditott_kep,
        "a Megfordítás jelölő nem változtatta meg a renderelt képet"
    );
    Ok(())
}

#[test]
fn a_bal_nyil_nyomva_tartasa_ismetelten_visszalapoz_es_megall_4563_1115() -> Result<(), String> {
    let alap = TesztMappa::uj("bal-nyil-tartas-1115")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let mut fotok = Vec::new();
    for i in 0..5 {
        fotok.push(kepet_ir(&mappa.join(format!("k{i}.png")), 64, 48)?);
    }

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = VagasProba::uj_merettel(&mappa, &fotok, 1000, 680)?;
        if !p.kezelo.nyiss_nezot(&p.app, 4) {
            return Err("az 5. kép nem nyílt meg".to_owned());
        }
        slint::platform::update_timers_and_animations();
        let menumag = p.app.global::<MenuAllapot>().get_magassag();
        // `navigacio-x` 1000 px-nél 410 px, az előző gomb x=navigacio-x+88, mérete 29x29 (`nezo_felsosav.slint`).
        let pont = LogicalPosition::new(410.0 + 88.0 + 14.5, menumag + 8.0 + 14.5);
        let ablak = p.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position: pont });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: pont,
            button: PointerEventButton::Left,
        });
        assert_eq!(
            p.kezelo.allapot.borrow().nezett,
            Some(3),
            "lenyomásra azonnal 1-et lép"
        );

        let hatarido = Instant::now() + Duration::from_secs(10);
        while p.kezelo.allapot.borrow().nezett.unwrap_or(4) > 2 && Instant::now() < hatarido {
            std::thread::sleep(Duration::from_millis(50));
            slint::platform::update_timers_and_animations();
            p.kezelo.utem(&p.app);
        }
        // A felengedés még lépkedés közben állítja le az ismétlést: a nézett kép marad.
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: pont,
            button: PointerEventButton::Left,
        });
        let felengedve = p.kezelo.allapot.borrow().nezett.unwrap_or(4);
        assert!(
            (1..=2).contains(&felengedve),
            "a bal nyíl nyomva tartása nem ismételt: {felengedve}"
        );
        for _ in 0..16 {
            std::thread::sleep(Duration::from_millis(50));
            slint::platform::update_timers_and_animations();
            p.kezelo.utem(&p.app);
        }
        assert_eq!(
            p.kezelo.allapot.borrow().nezett,
            Some(felengedve),
            "felengedés után a nyíl tovább lépkedett"
        );
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: pont,
            button: PointerEventButton::Left,
        });
        // A könyvtár elejére (0) érve a nyíl megáll és nem lép túl.
        let eleje = Instant::now() + Duration::from_secs(5);
        while p.kezelo.allapot.borrow().nezett != Some(0) && Instant::now() < eleje {
            std::thread::sleep(Duration::from_millis(50));
            slint::platform::update_timers_and_animations();
            p.kezelo.utem(&p.app);
        }
        assert_eq!(p.kezelo.allapot.borrow().nezett, Some(0));
        std::thread::sleep(Duration::from_millis(300));
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        assert_eq!(p.kezelo.allapot.borrow().nezett, Some(0));
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: pont,
            button: PointerEventButton::Left,
        });
        Ok(())
    })
    .join()
    .map_err(|_| "szálhiba".to_owned())?
}

#[test]
fn kikapcsolt_egy_kattintas_kilepesnel_a_dupla_kattintas_illeszt_4449_1115() -> Result<(), String> {
    let alap = TesztMappa::uj("single-click-exit-1115")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let foto = kepet_ir(&mappa.join("a.png"), 2400, 1600)?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = VagasProba::uj_merettel(&mappa, &[foto], 1000, 680)?;
        p.app.set_nezo_egy_kattintas_kilepes(false);
        if !p.kezelo.nyiss_nezot(&p.app, 0) {
            return Err("a kép nem nyílt meg".to_owned());
        }
        p.varj("kép betöltése", |p| {
            p.kezelo.szerkeszto.borrow().eredeti().is_some()
        })?;
        for _ in 0..2 {
            slint::platform::update_timers_and_animations();
            let _ = p.rajzol();
        }
        p.app.global::<NezoNagyitasAllapot>().set_ertek(2.0);
        slint::platform::update_timers_and_animations();
        let _ = p.rajzol();
        assert!((p.app.global::<NezoNagyitasAllapot>().get_ertek() - 2.0).abs() < 0.05);

        let menumag = p.app.global::<MenuAllapot>().get_magassag();
        let pont = LogicalPosition::new(
            294.0 + p.app.get_nezo_kepterulet_szel() / 2.0,
            menumag + 60.0 + p.app.get_nezo_kepterulet_mag() / 2.0,
        );
        let ablak = p.app.window();
        for _ in 0..2 {
            ablak.dispatch_event(WindowEvent::PointerMoved { position: pont });
            ablak.dispatch_event(WindowEvent::PointerPressed {
                position: pont,
                button: PointerEventButton::Left,
            });
            ablak.dispatch_event(WindowEvent::PointerReleased {
                position: pont,
                button: PointerEventButton::Left,
            });
        }
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        assert!(
            p.app.get_nezo_nyitva(),
            "a dupla kattintás nem zárhatja be a nézőt"
        );
        assert!(
            p.app.global::<NezoNagyitasAllapot>().get_ertek() < 1.5,
            "dupla kattintásra a nagyítás nem illesztett: {}",
            p.app.global::<NezoNagyitasAllapot>().get_ertek()
        );
        Ok(())
    })
    .join()
    .map_err(|_| "szálhiba".to_owned())?
}

/// Görgő a kép fölött a megadott ponton, `ctrl` mellett nagyít, anélkül lapoz.
fn gorget(p: &mut super::VagasProba, pos: LogicalPosition, ctrl: bool, delta_y: f32) {
    let ablak = p.app.window();
    let ctrl_jel = SharedString::from(Key::Control);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: pos });
    if ctrl {
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: ctrl_jel.clone(),
        });
    }
    ablak.dispatch_event(WindowEvent::PointerScrolled {
        position: pos,
        delta_x: 0.0,
        delta_y,
    });
    if ctrl {
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl_jel });
    }
    slint::platform::update_timers_and_animations();
    p.kezelo.utem(&p.app);
}

/// Bal gombos húzás a kép fölött: vágás közben új kijelölést rajzol.
fn huzas(p: &mut super::VagasProba, honnan: LogicalPosition, hova: LogicalPosition) {
    let ablak = p.app.window();
    let button = PointerEventButton::Left;
    ablak.dispatch_event(WindowEvent::PointerMoved { position: honnan });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: honnan,
        button,
    });
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hova });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hova,
        button,
    });
    slint::platform::update_timers_and_animations();
    p.kezelo.utem(&p.app);
}

fn vagast_nyit(p: &mut super::VagasProba) -> Result<(), String> {
    p.varj("kép betöltése", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;
    p.app.invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
    p.varj("a vágás megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })
}

#[test]
fn a_vagas_parbeszed_elhomalyosito_retege_lathato_es_elnyeli_az_esemenyt_2480_1115(
) -> Result<(), String> {
    let alap = TesztMappa::uj("homalyosito-2480-1115")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let fotok = [
        kepet_ir(&mappa.join("a.png"), 2400, 1600)?,
        kepet_ir(&mappa.join("b.png"), 2400, 1600)?,
    ];

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = VagasProba::uj_merettel(&mappa, &fotok, 1000, 680)?;
        if !p.kezelo.nyiss_nezot(&p.app, 0) {
            return Err("a kép nem nyílt meg".to_owned());
        }
        vagast_nyit(&mut p)?;
        let menumag = p.app.global::<MenuAllapot>().get_magassag();
        let (szel, mag) = (
            p.app.get_nezo_kepterulet_szel(),
            p.app.get_nezo_kepterulet_mag(),
        );
        // a képen, a középre tett párbeszéd mellett
        let honnan = LogicalPosition::new(294.0 + szel * 0.85, menumag + 60.0 + mag * 0.15);
        let hova = LogicalPosition::new(294.0 + szel * 0.95, menumag + 60.0 + mag * 0.3);
        let nezett = |p: &super::VagasProba| p.kezelo.allapot.borrow().nezett;
        let nagyitas = |p: &super::VagasProba| p.app.global::<NezoNagyitasAllapot>().get_ertek();

        // Ellenpróba párbeszéd nélkül: ugyanott a görgő lapoz, a Ctrl+görgő nagyít, a húzás kijelöl.
        gorget(&mut p, honnan, false, -60.0);
        assert_eq!(nezett(&p), Some(1), "a görgő párbeszéd nélkül sem lapoz");
        gorget(&mut p, honnan, false, 60.0);
        assert_eq!(nezett(&p), Some(0));
        vagast_nyit(&mut p)?;
        gorget(&mut p, honnan, true, 120.0);
        assert!(
            nagyitas(&p) > 0.0,
            "a Ctrl+görgő párbeszéd nélkül sem nagyít"
        );
        p.app.global::<NezoNagyitasAllapot>().invoke_illeszt();
        let _ = p.rajzol();
        huzas(&mut p, honnan, hova);
        assert!(
            p.app.global::<VagasAllapot>().get_sel_van(),
            "a húzás párbeszéd nélkül sem jelöl ki"
        );
        p.app.global::<VagasAllapot>().invoke_torol_kijelolest();
        assert!(!p.app.global::<VagasAllapot>().get_sel_van());
        let sima = p.rajzol();

        // Egyéni arány felvétele párbeszéd: a teljes ablakos elhomályosító réteg megjelenik.
        p.app.global::<VagasAllapot>().set_parbeszed(1);
        let modallal = p.rajzol();
        assert_ne!(
            sima.get_pixel(50, 150).0,
            modallal.get_pixel(50, 150).0,
            "a bal oldali háttér nem halványult el a párbeszéd alatt"
        );

        // Ugyanazok az események a réteg alatt nem jutnak át: nincs lapozás, nagyítás, kijelölés.
        gorget(&mut p, honnan, true, 120.0);
        assert_eq!(nagyitas(&p), 0.0, "a Ctrl+görgő átjutott a rétegen");
        huzas(&mut p, honnan, hova);
        assert!(
            !p.app.global::<VagasAllapot>().get_sel_van(),
            "a húzás átjutott a rétegen"
        );
        gorget(&mut p, honnan, false, -60.0);
        assert_eq!(nezett(&p), Some(0), "a görgő átjutott a rétegen");
        assert_eq!(p.app.global::<VagasAllapot>().get_parbeszed(), 1);
        assert!(p.app.get_nezo_nyitva());
        // Az Esc a párbeszédet zárja, a néző és a vágás nyitva marad.
        let ablak = p.app.window();
        let esc: SharedString = Key::Escape.into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: esc.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: esc });
        p.kezelo.utem(&p.app);
        assert_eq!(p.app.global::<VagasAllapot>().get_parbeszed(), 0);
        assert!(p.app.get_nezo_nyitva());
        Ok(())
    })
    .join()
    .map_err(|_| "szálhiba".to_owned())?
}

#[test]
fn a_vagasjavaslat_kattintasa_betolti_a_kijelolest_5935_1115() -> Result<(), String> {
    let alap = TesztMappa::uj("vagas-javaslat-kattintas-1115")?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    let foto = kepet_ir(&mappa.join("a.png"), 320, 240)?;

    std::thread::spawn(move || -> Result<(), String> {
        let mut p = VagasProba::uj_merettel(&mappa, &[foto], 1000, 680)?;
        if !p.kezelo.nyiss_nezot(&p.app, 0) {
            return Err("a kép nem nyílt meg".to_owned());
        }
        p.varj("nagy kép", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        // Vágás csempe (19..99, 120..184) ugyanúgy nyitja a panelt és indítja a javaslatokat.
        p.kattint(59.0, 152.0);
        p.varj("javaslatok érkezése", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                && p.app.global::<VagasAllapot>().get_javaslatok().row_count() >= 3
        })?;

        let menumag = p.app.global::<MenuAllapot>().get_magassag();
        for magassag in [675_u32, 680, 685] {
            p.ablak.set_size(PhysicalSize::new(1000, magassag));
            p.app.global::<VagasAllapot>().invoke_torol_kijelolest();
            // A `szerkeszto_vagas_hu_tesztek.rs` mért téglalapja szerint a 3 javaslat
            // x=10, y=248 (MenuAllapot.magassag + 219), 83/82/83 x 71 méretű (`szerkeszto.slint:759`).
            let y_kozep = menumag + 219.0 + 35.0;
            for (idx, tile_x) in [51.0_f32, 140.0, 228.0].into_iter().enumerate() {
                let pos = LogicalPosition::new(tile_x, y_kozep);
                let ablak = p.app.window();
                ablak.dispatch_event(WindowEvent::PointerMoved { position: pos });
                ablak.dispatch_event(WindowEvent::PointerPressed {
                    position: pos,
                    button: PointerEventButton::Left,
                });
                ablak.dispatch_event(WindowEvent::PointerReleased {
                    position: pos,
                    button: PointerEventButton::Left,
                });
                p.kezelo.utem(&p.app);
                let v = p.app.global::<VagasAllapot>();
                let jav = v.get_javaslatok().row_data(idx).ok_or("hiányzó javaslat")?;
                assert!(
                    v.get_sel_van(),
                    "{idx}. javaslat ({magassag}px) nem jelölt ki"
                );
                assert!((v.get_sel_bal() - jav.bal).abs() < 1e-4);
                assert!((v.get_sel_felso() - jav.felso).abs() < 1e-4);
                assert!((v.get_sel_szel() - jav.szelesseg).abs() < 1e-4);
                assert!((v.get_sel_mag() - jav.magassag).abs() < 1e-4);
            }
        }
        Ok(())
    })
    .join()
    .map_err(|_| "szálhiba".to_owned())?
}
