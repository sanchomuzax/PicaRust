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
