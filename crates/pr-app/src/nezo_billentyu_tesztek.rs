use super::*;
use crate::beallitas_tar::{self, BEALLITAS_FAJL};
use crate::felulet_generalt::{KeresoAllapot, TulajdonsagAllapot};
use crate::munkasok::{Eredmeny, InduloBeallitas};
use crate::EffektAllapot;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TESZT_GYORSTAR_SZAMLALO: AtomicUsize = AtomicUsize::new(0);

#[test]
fn enter_alapertelmezesben_bezarja_a_nezot_es_kijeloli_a_nezett_kepet() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.kep_kattintas(1, &[])?;
        assert_eq!(proba.kijelolt(), [1]);
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));

        proba.billentyu(Key::Return);

        assert!(
            !proba.app.get_nezo_nyitva(),
            "az Enternek be kell zárnia a nézőt"
        );
        assert_eq!(
            proba.kijelolt(),
            [2],
            "a nézett kép legyen kijelölve bezárás után"
        );
    }
    Ok(())
}

#[test]
fn enter_egy_kattintas_kilepesnel_a_kovetkezo_kepre_lep_es_a_vegen_megall() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.app.set_nezo_egy_kattintas_kilepes(true);
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 4));

        proba.billentyu(Key::Return);
        assert!(proba.app.get_nezo_nyitva());
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(5));

        proba.billentyu(Key::Return);
        assert!(proba.app.get_nezo_nyitva());
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(5));
    }
    Ok(())
}

#[test]
fn enter_nyitott_fomenuben_nem_vezerli_a_nezot() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    proba.app.global::<MenuAllapot>().invoke_nyisd(0);

    proba.billentyu(Key::Return);
    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(2));

    proba.app.global::<MenuAllapot>().invoke_zarj();
    proba.billentyu(Key::Return);
    assert!(!proba.app.get_nezo_nyitva());
    Ok(())
}

#[test]
fn enter_a_keresomezobol_nyitott_nezot_bezarja_es_megtartja_a_keresest() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kattint(700.0, 46.5, &[]);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: "x".into() });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: "x".into() });
    assert_eq!(
        proba.app.global::<KeresoAllapot>().get_szoveg(),
        "x",
        "a kattintott keresőmezőnek meg kell kapnia a valódi billentyűt"
    );

    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    slint::platform::update_timers_and_animations();

    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: "y".into() });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: "y".into() });
    assert_eq!(
        proba.app.global::<KeresoAllapot>().get_szoveg(),
        "x",
        "a néző megnyitása után a keresőmező már nem kaphat billentyűt"
    );

    proba.billentyu(Key::Return);

    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(proba.app.global::<KeresoAllapot>().get_szoveg(), "x");
    Ok(())
}

#[test]
fn modositos_enter_nem_zarja_be_es_nem_lapozza_a_nezot() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    assert!(!proba.app.get_nezo_egy_kattintas_kilepes());

    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    let ablak = proba.app.window();
    let modosito_szoveg: SharedString = Key::Control.into();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: modosito_szoveg.clone(),
    });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Return.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Return.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: modosito_szoveg,
    });
    proba.kezelo.utem(&proba.app);

    assert!(
        proba.app.get_nezo_nyitva(),
        "A PicasaPy Ctrl/Alt-mérése szerint Ctrl+Enter mellett nyitva marad a néző"
    );
    assert_eq!(
        proba.kezelo.allapot.borrow().nezett,
        Some(2),
        "A PicasaPy Ctrl/Alt-mérése szerint Ctrl+Enter nem lapoz, a Locate Shortcut kapja"
    );
    Ok(())
}

#[test]
fn shift_meta_enter_lapoz_az_alt_enter_a_tulajdonsagokat_nyitja_a_nezoben() -> Result<(), String> {
    let mut proba = Proba::uj_gyorstarral(680, PathBuf::from(".tmp/905-fiok"))?;
    proba.app.set_nezo_egy_kattintas_kilepes(true);

    // az Alt+Enter az eredeti néző helyi menüje szerint a Tulajdonságok (#905)
    for (modosito, vart) in [(Key::Shift, 3), (Key::Alt, 2), (Key::Meta, 3)] {
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
        let ablak = proba.app.window();
        let modosito_szoveg: SharedString = modosito.into();
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: modosito_szoveg.clone(),
        });
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Return.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Return.into(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: modosito_szoveg,
        });
        proba.kezelo.utem(&proba.app);

        assert!(proba.app.get_nezo_nyitva());
        assert_eq!(
            proba.kezelo.allapot.borrow().nezett,
            Some(vart),
            "{modosito:?}+Enter"
        );
        let panel = proba.app.global::<TulajdonsagAllapot>();
        assert_eq!(panel.get_nyitva(), vart == 2, "{modosito:?}");
        panel.set_nyitva(false);
    }
    Ok(())
}

#[test]
fn enter_kiegyenesitesnel_a_kovetkezo_kepre_lep_a_nezoben() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    let mut szerkeszto = proba.app.get_szerkeszto_allapot();
    szerkeszto.aktiv_eszkoz = "tilt".into();
    proba.app.set_szerkeszto_allapot(szerkeszto);

    proba.billentyu(Key::Return);

    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(3));
    assert!(
        proba.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty(),
        "a PicasaPy kiegyenesítése továbblépés után bezárul"
    );
    Ok(())
}

#[test]
fn enter_parampanelnel_a_kovetkezo_kepre_lep_a_nezoben() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    proba
        .app
        .global::<EffektAllapot>()
        .set_param_panel_nyitva(true);

    proba.billentyu(Key::Return);

    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(3));
    Ok(())
}

#[test]
fn enter_video_alapertelmezesben_a_mappan_belul_kovetkezo_kepre_lep_es_a_vegen_megall(
) -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kezelo.allapot.borrow_mut().fotok[2].ut = "album/2.mp4".into();
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    assert!(proba.app.get_nezo_aktualis_video());

    proba.billentyu(Key::Return);
    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(3));
    assert!(!proba.app.get_nezo_aktualis_video());
    proba.billentyu(Key::Return);
    assert!(
        !proba.app.get_nezo_nyitva(),
        "videóról állóképre lapozás után az Enter már zárja be a nézőt"
    );

    proba.kezelo.allapot.borrow_mut().fotok[5].ut = "album/5.mp4".into();
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 5));
    assert!(proba.app.get_nezo_aktualis_video());
    proba.billentyu(Key::Return);
    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(5));
    Ok(())
}

#[test]
fn a_nezo_nyilai_a_konyvtarban_a_mappahataron_megallnak() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 5));
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(5));
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(4));

        assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(0));
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 7));
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(7));
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(6));

        assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(3));
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(2));
    }
    Ok(())
}

#[test]
fn ini_beallitas_az_indulo_uzeneten_at_engedelyezi_az_enteres_lapozast() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj()?;
    std::fs::write(
        gyorstar.0.join(BEALLITAS_FAJL),
        "view/singleClickExit=true\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let tarolt = beallitas_tar::beolvas(&gyorstar.0);
    assert_eq!(tarolt.single_click_exit.as_deref(), Some("true"));

    let mut proba = Proba::uj(680)?;
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::InduloBeallitas(InduloBeallitas {
            tarolt,
            ..InduloBeallitas::default()
        }),
    );
    assert!(proba.app.get_nezo_egy_kattintas_kilepes());
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));

    proba.billentyu(Key::Return);

    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(3));
    Ok(())
}

struct TesztGyorstar(PathBuf);

impl TesztGyorstar {
    fn uj() -> Result<Self, String> {
        let munkafa = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let sorszam = TESZT_GYORSTAR_SZAMLALO.fetch_add(1, Ordering::SeqCst);
        let ut = munkafa
            .join(".tmp")
            .join(format!("pr-533-enter-{}-{sorszam}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztGyorstar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
