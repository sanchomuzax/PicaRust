//! Minden megadott kép törlése a gyorsnézőben, és a Szerkesztés mappái (#932).

use super::*;

/// A mappában a nem kért `b.jpg` és `d.jpg` is ott áll.
fn ket_megadott_keppel(hely: &Hely) -> Result<Proba, String> {
    std::fs::copy(hely.kepek.join("a.jpg"), hely.kepek.join("d.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    tobb_keppel(hely, &["a.jpg", "c.jpg"])
}

fn nem_lep_idegen_kepre(nev: &str, torlesek: &[&str]) -> Result<(), String> {
    let hely = hely(nev)?;
    let mut proba = ket_megadott_keppel(&hely)?;
    for kep in torlesek {
        torol(&mut proba, &hely.kepek.join(kep))?;
    }
    let utolso = torlesek.last().ok_or("nincs törlés")?;
    assert_eq!(nezett_ut(&proba), None, "nem kért kép lett a nézett");
    let cim = proba.app.get_nezo_cim();
    assert!(cim.ends_with(utolso), "a nagy kép nem maradt kint: {cim}");
    let gyors = proba.app.global::<GyorsNezoAllapot>();
    assert!(!gyors.get_elozo_van() && !gyors.get_kovetkezo_van());
    lapozo_kattint(&mut proba, 1);
    lapozo_kattint(&mut proba, -1);
    assert_eq!(nezett_ut(&proba), None, "a lapozás nem kért képre vitt");
    Ok(())
}

#[test]
fn az_osszes_megadott_kep_torlese_utan_nem_kert_kep_nem_jelenik_meg() -> Result<(), String> {
    nem_lep_idegen_kepre("932-mind-torolve", &["a.jpg", "c.jpg"])
}

/// Az utoljára törölt kép előtt és után is áll nem kért kép.
#[test]
fn forditott_sorrendu_torles_utan_sem_jelenik_meg_nem_kert_kep() -> Result<(), String> {
    nem_lep_idegen_kepre("932-mind-torolve-forditva", &["c.jpg", "a.jpg"])
}

#[test]
fn a_szerkesztes_csak_a_nezett_kep_mappajat_veszi_a_konyvtarba() -> Result<(), String> {
    let hely = hely("932-szerkesztes-egy-mappa")?;
    let masik = hely.home.join("masik");
    std::fs::create_dir_all(&masik).map_err(|hiba| hiba.to_string())?;
    std::fs::copy(hely.kepek.join("a.jpg"), masik.join("m.jpg")).map_err(|h| h.to_string())?;
    let kep = hely.kepek.join("a.jpg");
    let mut proba = inditas_kepekkel(&hely, vec![kep.clone(), masik.join("m.jpg")])?;
    utemben_varj(&mut proba, "a gyorsnéző megnyílása", |p| {
        p.app.get_nezo_nyitva()
    })?;
    let gomb = kozep(800, 351.0, 744.0, 119.0, 19.0);
    proba.kattint(gomb.0, gomb.1, &[]);
    utemben_varj(&mut proba, "a kép kijelölése", |p| {
        kijelolt_utak(p) == [kep.clone()]
    })?;
    let bent = mappak(&proba);
    assert!(bent.contains(&hely.kepek), "{bent:?}");
    assert!(!bent.contains(&masik), "{bent:?}");
    Ok(())
}
