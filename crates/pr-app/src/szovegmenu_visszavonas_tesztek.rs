//! A szövegmezők jobb gombos menüjében a Visszavonás állapotának tesztjei (#530):
//! teljes visszavonás (menüből és Ctrl+Z-vel is), részleges visszavonás és új gépelés
//! mindkét mezőn (keresőmező és a Picasa-adatátvétel mappamezője).

use slint::ComponentHandle;

use super::{Szoveg, ATVETEL_MEZO, KERESO_MEZO};
use crate::felulet_generalt::KeresoAllapot;
use crate::ures_allapot::tesztek::vagolap_ir;

/// A mappamező szövegének bal széle (a mező x=357-nél kezdődik, benne a szöveg 5 px-re): a
/// kattintás a szöveg elejére viszi a kurzort.
const ATVETEL_MEZO_ELEJE: (f32, f32) = (363.0, 216.0);

#[test]
fn osszes_szerkesztes_visszavonasa_utan_a_visszavonas_szurke_menubol_es_ctrl_z_vel_is(
) -> Result<(), String> {
    // keresőmező: menüből visszavonva
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.valaszt(KERESO_MEZO, "Visszavonás")?;
    assert_eq!(szoveg.kereso_szoveg(), "");
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(
        szoveg.tiltott("Visszavonás")?,
        "keresőmezőn menüs teljes visszavonás után a Visszavonás nem szürke"
    );
    // szürke Visszavonásra kattintás nem csinál semmit és a menü nyitva marad
    szoveg.proba.sorra_kattint(&szoveg.sor("Visszavonás")?);
    assert!(szoveg.nyitva());
    assert_eq!(szoveg.kereso_szoveg(), "");
    szoveg.billentyu("Esc")?;

    // keresőmező: Ctrl+Z-vel visszavonva
    szoveg.kereso_kitoltese("korte");
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "");
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(
        szoveg.tiltott("Visszavonás")?,
        "keresőmezőn Ctrl+Z teljes visszavonás után a Visszavonás nem szürke"
    );
    szoveg.billentyu("Esc")?;

    // átvételi mappamező: menüből visszavonva
    szoveg.atvetelt_megnyit("/minta/mappa");
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.ir("x");
    szoveg.valaszt(ATVETEL_MEZO, "Visszavonás")?;
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappa");
    szoveg.menut_nyit(ATVETEL_MEZO)?;
    assert!(
        szoveg.tiltott("Visszavonás")?,
        "átvételi mezőn menüs teljes visszavonás után a Visszavonás nem szürke"
    );
    szoveg.proba.sorra_kattint(&szoveg.sor("Visszavonás")?);
    assert!(szoveg.nyitva());
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappa");
    szoveg.billentyu("Esc")?;

    // átvételi mappamező: Ctrl+Z-vel visszavonva
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.ir("y");
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappa");
    szoveg.menut_nyit(ATVETEL_MEZO)?;
    assert!(
        szoveg.tiltott("Visszavonás")?,
        "átvételi mezőn Ctrl+Z teljes visszavonás után a Visszavonás nem szürke"
    );
    Ok(())
}

#[test]
fn reszleges_visszavonas_utan_elerheto_marad_uj_gepeles_utan_ujra_elerheto() -> Result<(), String> {
    // keresőmező: két külön szerkesztés (gépelés, majd beillesztés)
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    vagolap_ir(Some("fa"));
    szoveg.valaszt(KERESO_MEZO, "Beillesztés")?;
    assert_eq!(szoveg.kereso_szoveg(), "almafa");

    // részleges visszavonás menüből: a beillesztés visszavonva, a gépelés még marad
    szoveg.valaszt(KERESO_MEZO, "Visszavonás")?;
    assert_eq!(szoveg.kereso_szoveg(), "alma");
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(
        !szoveg.tiltott("Visszavonás")?,
        "keresőmezőn részleges visszavonás után a Visszavonás szürke lett"
    );
    szoveg.billentyu("Esc")?;

    // második visszavonás Ctrl+Z-vel: minden szerkesztés visszavonva -> szürke
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "");
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(
        szoveg.tiltott("Visszavonás")?,
        "keresőmezőn a második visszavonás után a Visszavonás nem szürke"
    );
    szoveg.billentyu("Esc")?;

    // új gépelés után újra elérhető, és kurzormozgatással bontott második lépés is működik
    szoveg.kereso_kitoltese("szilva");
    szoveg.billentyu("Home")?;
    szoveg.ir("kek ");
    assert_eq!(szoveg.kereso_szoveg(), "kek szilva");
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(
        !szoveg.tiltott("Visszavonás")?,
        "keresőmezőn új gépelés után a Visszavonás nem lett újra elérhető"
    );
    szoveg.billentyu("Esc")?;
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "szilva");
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(!szoveg.tiltott("Visszavonás")?);
    szoveg.billentyu("Esc")?;
    szoveg.valaszt(KERESO_MEZO, "Visszavonás")?;
    assert_eq!(szoveg.kereso_szoveg(), "");
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(szoveg.tiltott("Visszavonás")?);
    szoveg.billentyu("Esc")?;

    // átvételi mappamező: két külön szerkesztés (gépelés, majd beillesztés)
    szoveg.atvetelt_megnyit("/minta/mappa");
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.ir("a");
    vagolap_ir(Some("b"));
    szoveg.valaszt(ATVETEL_MEZO, "Beillesztés")?;
    assert_eq!(
        szoveg.proba.app.get_picasa_source_folder(),
        "/minta/mappaab"
    );

    // részleges visszavonás Ctrl+Z-vel
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappaa");
    szoveg.menut_nyit(ATVETEL_MEZO)?;
    assert!(
        !szoveg.tiltott("Visszavonás")?,
        "átvételi mezőn részleges visszavonás után a Visszavonás szürke lett"
    );
    szoveg.billentyu("Esc")?;

    // második visszavonás menüből: visszajut az alapra -> szürke
    szoveg.valaszt(ATVETEL_MEZO, "Visszavonás")?;
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappa");
    szoveg.menut_nyit(ATVETEL_MEZO)?;
    assert!(
        szoveg.tiltott("Visszavonás")?,
        "átvételi mezőn a második visszavonás után a Visszavonás nem szürke"
    );
    szoveg.billentyu("Esc")?;

    // új gépelés után újra elérhető és vissza is vonható
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.ir("z");
    szoveg.menut_nyit(ATVETEL_MEZO)?;
    assert!(
        !szoveg.tiltott("Visszavonás")?,
        "átvételi mezőn új gépelés után a Visszavonás nem lett újra elérhető"
    );
    szoveg.billentyu("Esc")?;
    szoveg.valaszt(ATVETEL_MEZO, "Visszavonás")?;
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappa");
    szoveg.menut_nyit(ATVETEL_MEZO)?;
    assert!(szoveg.tiltott("Visszavonás")?);
    Ok(())
}

#[test]
fn az_elso_visszavonas_a_szerkesztes_elotti_kurzorhelyre_all_vissza() -> Result<(), String> {
    // keresőmező: programból kitöltve, a kurzor Home-mal az elejére téve
    let szoveg = Szoveg::uj()?;
    szoveg
        .proba
        .app
        .global::<KeresoAllapot>()
        .set_szoveg("alma".into());
    szoveg.proba.rajz();
    szoveg.bal_kattint(KERESO_MEZO);
    szoveg.billentyu("Home")?;
    szoveg.ir("x");
    assert_eq!(szoveg.kereso_szoveg(), "xalma");
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "alma");
    szoveg.ir("y");
    assert_eq!(
        szoveg.kereso_szoveg(),
        "yalma",
        "a keresőmező kurzora nem a szerkesztés előtti helyre állt vissza"
    );

    // átvételi mappamező: a kurzor egérkattintással a szöveg elejére téve, visszavonás menüből
    szoveg.atvetelt_megnyit("/minta/mappa");
    szoveg.bal_kattint(ATVETEL_MEZO_ELEJE);
    szoveg.ir("x");
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "x/minta/mappa");
    szoveg.valaszt(ATVETEL_MEZO, "Visszavonás")?;
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappa");
    szoveg.ir("y");
    assert_eq!(
        szoveg.proba.app.get_picasa_source_folder(),
        "y/minta/mappa",
        "az átvételi mező kurzora nem a szerkesztés előtti helyre állt vissza"
    );
    Ok(())
}

#[test]
fn egerrel_athelyezett_kurzor_utan_a_gepeles_kulon_lepes() -> Result<(), String> {
    let szoveg = Szoveg::atvetel_nyitva("/minta/mappa")?;
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.ir("a");
    szoveg.bal_kattint(ATVETEL_MEZO_ELEJE);
    szoveg.ir("b");
    assert_eq!(
        szoveg.proba.app.get_picasa_source_folder(),
        "b/minta/mappaa"
    );
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappaa");
    Ok(())
}

#[test]
fn ures_veremnel_a_tovabbi_ctrl_z_semmit_nem_valtoztat() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.billentyu("Ctrl+Z")?;
    szoveg.kereses.borrow_mut().clear();
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "");
    assert!(
        szoveg.kereses_jelzesei().is_empty(),
        "üres veremnél is jelzett a keresésnek"
    );
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(szoveg.tiltott("Visszavonás")?);
    szoveg.billentyu("Esc")?;

    szoveg.atvetelt_megnyit("/minta/mappa");
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.billentyu("Home")?;
    szoveg.ir("x");
    szoveg.billentyu("Ctrl+Z")?;
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "/minta/mappa");
    // a kurzor sem mozdult
    szoveg.ir("y");
    assert_eq!(szoveg.proba.app.get_picasa_source_folder(), "y/minta/mappa");
    Ok(())
}
