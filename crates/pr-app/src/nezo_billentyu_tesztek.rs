use super::*;
use crate::felulet_generalt::KeresoAllapot;

#[test]
fn enter_alapertelmezesben_bezarja_a_nezot_es_megtartja_a_nezett_kep_kijeloleset(
) -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.kep_kattintas(2, &[])?;
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));

        proba.billentyu(Key::Return);

        assert!(!proba.app.get_nezo_nyitva(), "az Enternek be kell zárnia a nézőt");
        assert_eq!(proba.kijelolt(), [2]);
    }
    Ok(())
}

#[test]
fn enter_egy_kattintas_kilepesnel_a_kovetkezo_kepre_lep_es_a_vegen_megall(
) -> Result<(), String> {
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
fn enter_fokuszalt_keresomezoben_nem_vezerli_a_nezot() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kattint(700.0, 46.5, &[]);
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));

    let szoveg = SharedString::from("x");
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: szoveg.clone() });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: szoveg });
    proba.kezelo.utem(&proba.app);
    assert_eq!(proba.app.global::<KeresoAllapot>().get_szoveg(), "x");

    proba.billentyu(Key::Return);

    assert!(proba.app.get_nezo_nyitva());
    assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(2));
    Ok(())
}

#[test]
fn a_nezo_nyilai_konyvtarban_mappan_belul_albumnezetben_mappak_kozott_lepnek(
) -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.app.set_aktiv_album("album".into());

        assert!(proba.kezelo.nyiss_nezot(&proba.app, 5));
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(6));
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(5));

        assert!(proba.kezelo.nyiss_nezot(&proba.app, 0));
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(0));
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 7));
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(7));

        proba.app.set_aktiv_album("".into());
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(3));
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(2));

        assert!(proba.kezelo.nyiss_nezot(&proba.app, 5));
        proba.billentyu(Key::RightArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(5));
        assert!(proba.kezelo.nyiss_nezot(&proba.app, 6));
        proba.billentyu(Key::LeftArrow);
        assert_eq!(proba.kezelo.allapot.borrow().nezett, Some(6));
    }
    Ok(())
}
