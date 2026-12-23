//! A hatókör lenyíló listájának záródása (#630): a mellé kattintás nem jut el a mögötte levő gombhoz.

use super::*;

#[test]
fn a_nyitott_hatokorlista_melle_kattintas_csak_a_listat_zarja() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("listazaras")?;
    let (mut proba, _lib, _gyorstar) = betolt_keptar(680, &alap, None)?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    varj_a_keresesre(&mut proba)?;
    let (x, y) = hely(&proba).hatokor();
    proba.kattint(x, y, &[]);
    rajzol(&proba);

    kattints_a_bezarasra(&mut proba);
    rajzol(&proba);
    let nyitva = |proba: &Proba| proba.app.global::<DuplikatumAllapot>().get_nyitva();
    assert!(
        nyitva(&proba),
        "a lista melletti kattintás a Bezárás gombra hatott"
    );

    // a lista már zárva: ugyanaz a kattintás most a gombé
    kattints_a_bezarasra(&mut proba);
    rajzol(&proba);
    assert!(
        !nyitva(&proba),
        "a lista a mellé kattintás után is nyitva maradt"
    );
    Ok(())
}

/// A PicasaPy lenyíló listája bárhová kattintva zárul: a címsorra és a panelen kívüli
/// sötétített részre is (a #660 L2 lelete).
#[test]
fn a_nyitott_hatokorlista_a_cimsorra_es_a_sotetitett_reszre_kattintva_is_zarul_660(
) -> Result<(), String> {
    let alap = TesztKonyvtar::uj("cimsorzaras")?;
    let (mut proba, _lib, _gyorstar) = betolt_keptar(680, &alap, None)?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    varj_a_keresesre(&mut proba)?;
    let helyek = [
        ("a címsor", hely(&proba).cimsor()),
        ("a sötétített rész", hely(&proba).panelen_kivul()),
    ];
    for (mi, (x, y)) in helyek {
        let (hx, hy) = hely(&proba).hatokor();
        proba.kattint(hx, hy, &[]);
        rajzol(&proba);
        let allapot = proba.app.global::<DuplikatumAllapot>();
        assert!(allapot.get_hatokor_lenyitva(), "a lista nem nyílt ki");

        proba.kattint(x, y, &[]);
        rajzol(&proba);
        let allapot = proba.app.global::<DuplikatumAllapot>();
        assert!(!allapot.get_hatokor_lenyitva(), "{mi} kattintása nem zárt");
        assert!(
            allapot.get_nyitva(),
            "{mi} kattintása a párbeszédet zárta be"
        );
    }
    Ok(())
}

/// A PicasaPy lenyíló listája Esc-re zárul, a párbeszéd pedig nyitva marad.
#[test]
fn a_nyitott_hatokorlista_esc_re_bezarul_675_680_685() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("esc")?;
    let (mut proba, _lib, _gyorstar) = betolt_keptar(680, &alap, None)?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    varj_a_keresesre(&mut proba)?;
    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        rajzol(&proba);

        let (x, y) = hely(&proba).hatokor();
        proba.kattint(x, y, &[]);
        rajzol(&proba);
        assert!(
            proba
                .app
                .global::<DuplikatumAllapot>()
                .get_hatokor_lenyitva(),
            "a hatókörlista nem nyílt ki {magassag} px magasságnál"
        );
        proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed {
                text: slint::platform::Key::Escape.into(),
            });
        proba
            .app
            .window()
            .dispatch_event(slint::platform::WindowEvent::KeyReleased {
                text: slint::platform::Key::Escape.into(),
            });
        proba.kezelo.utem(&proba.app);
        rajzol(&proba);

        assert!(
            !proba
                .app
                .global::<DuplikatumAllapot>()
                .get_hatokor_lenyitva(),
            "az Esc nem zárta be a hatókörlistát {magassag} px magasságnál"
        );
        assert!(
            proba.app.global::<DuplikatumAllapot>().get_nyitva(),
            "az Esc bezárta a párbeszédet {magassag} px magasságnál"
        );
        proba
            .app
            .global::<DuplikatumAllapot>()
            .set_hiba_szoveg("a keresés gomb kattintása nem jutott el".into());
        kattints_a_keresesre(&mut proba);
        assert!(
            proba
                .app
                .global::<DuplikatumAllapot>()
                .get_hiba_szoveg()
                .as_str()
                != "a keresés gomb kattintása nem jutott el",
            "az Esc után a keresés gomb kattintása nem indított új keresést {magassag} px magasságnál"
        );
        varj_a_keresesre(&mut proba)?;
    }
    Ok(())
}
