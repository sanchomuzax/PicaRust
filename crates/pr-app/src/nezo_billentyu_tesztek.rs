use super::*;
use crate::beallitas_tar::{self, BEALLITAS_FAJL};
use crate::felulet_generalt::KeresoAllapot;
use crate::munkasok::{Eredmeny, InduloBeallitas};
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
    proba.app.global::<KeresoAllapot>().set_szoveg("x".into());
    proba.kattint(700.0, 46.5, &[]);
    assert_eq!(proba.app.global::<KeresoAllapot>().get_szoveg(), "x");
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    slint::platform::update_timers_and_animations();

    proba.billentyu(Key::Return);

    assert!(!proba.app.get_nezo_nyitva());
    assert_eq!(proba.app.global::<KeresoAllapot>().get_szoveg(), "x");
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
