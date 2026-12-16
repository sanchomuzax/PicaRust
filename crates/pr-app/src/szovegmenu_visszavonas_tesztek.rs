//! A szövegmezők jobb gombos menüjében a Visszavonás állapotának tesztjei (#530):
//! teljes visszavonás (menüből és Ctrl+Z-vel is), részleges visszavonás és új gépelés
//! mindkét mezőn (keresőmező és a Picasa-adatátvétel mappamezője).

use super::{Szoveg, ATVETEL_MEZO, KERESO_MEZO};
use crate::ures_allapot::tesztek::vagolap_ir;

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
