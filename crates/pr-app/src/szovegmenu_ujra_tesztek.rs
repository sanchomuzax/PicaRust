//! Az Újra tesztjei (#530): a saját visszavonási verem a Slint belső listáját váltotta ki, ezért
//! az Újra is onnan jön. Valódi billentyűesemények mindkét mezőn (keresőmező és a
//! Picasa-adatátvétel mappamezője).

use slint::ComponentHandle;

use super::{Szoveg, ATVETEL_MEZO, KERESO_MEZO};
use crate::felulet_generalt::KeresoAllapot;
use crate::ures_allapot::tesztek::vagolap_ir;

/// Az Újra billentyűje, ugyanaz, mint a Slint `TextInput`-jában.
const UJRA: &str = if cfg!(target_os = "windows") {
    "Ctrl+Y"
} else {
    "Ctrl+Shift+Z"
};

fn mappa(szoveg: &Szoveg) -> String {
    szoveg.proba.app.get_picasa_source_folder().into()
}

#[test]
fn gepeles_visszavonas_ujra_a_keresomezon() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "");
    szoveg.kereses.borrow_mut().clear();

    szoveg.billentyu(UJRA)?;
    assert_eq!(
        szoveg.kereso_szoveg(),
        "alma",
        "az Újra nem hozta vissza a szöveget"
    );
    assert_eq!(
        szoveg.kereses_jelzesei(),
        ["alma"],
        "az Újra nem jelzett a keresésnek"
    );
    szoveg.menut_nyit(KERESO_MEZO)?;
    assert!(
        !szoveg.tiltott("Visszavonás")?,
        "az Újra után a Visszavonás szürke maradt"
    );
    szoveg.billentyu("Esc")?;

    // a kurzor is visszaállt: a következő betű a végére kerül
    szoveg.ir("!");
    assert_eq!(szoveg.kereso_szoveg(), "alma!");
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "alma");
    Ok(())
}

#[test]
fn tobb_lepes_ujra_sorrendben_majd_a_verem_kiurul() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    vagolap_ir(Some("fa"));
    szoveg.valaszt(KERESO_MEZO, "Beillesztés")?;

    szoveg.valaszt(KERESO_MEZO, "Visszavonás")?;
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "");

    szoveg.billentyu(UJRA)?;
    assert_eq!(szoveg.kereso_szoveg(), "alma");
    szoveg.billentyu(UJRA)?;
    assert_eq!(szoveg.kereso_szoveg(), "almafa");

    szoveg.kereses.borrow_mut().clear();
    szoveg.billentyu(UJRA)?;
    assert_eq!(szoveg.kereso_szoveg(), "almafa");
    assert!(
        szoveg.kereses_jelzesei().is_empty(),
        "üres Újra-veremnél is jelzett a keresésnek"
    );
    Ok(())
}

#[test]
fn az_ujra_a_szoveget_es_a_kurzort_is_visszaallitja_az_atveteli_mezon() -> Result<(), String> {
    let szoveg = Szoveg::atvetel_nyitva("/minta/mappa")?;
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.billentyu("Home")?;
    szoveg.ir("z");
    szoveg.billentyu("Ctrl+Z")?;
    assert_eq!(mappa(&szoveg), "/minta/mappa");

    szoveg.billentyu(UJRA)?;
    assert_eq!(
        mappa(&szoveg),
        "z/minta/mappa",
        "az Újra nem hozta vissza a szöveget"
    );
    szoveg.menut_nyit(ATVETEL_MEZO)?;
    assert!(
        !szoveg.tiltott("Visszavonás")?,
        "az Újra után a Visszavonás szürke maradt"
    );
    szoveg.billentyu("Esc")?;

    // a kurzor a visszahozott betű után áll, nem az elején és nem a végén
    szoveg.ir("w");
    assert_eq!(mappa(&szoveg), "zw/minta/mappa");
    Ok(())
}

#[test]
fn uj_gepeles_utan_az_ujra_nem_tesz_semmit_egyik_mezon_sem() -> Result<(), String> {
    // keresőmező: részleges visszavonás, majd új gépelés
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    vagolap_ir(Some("fa"));
    szoveg.valaszt(KERESO_MEZO, "Beillesztés")?;
    szoveg.billentyu("Ctrl+Z")?;
    szoveg.ir("k");
    szoveg.kereses.borrow_mut().clear();
    szoveg.billentyu(UJRA)?;
    assert_eq!(szoveg.kereso_szoveg(), "almak");
    assert!(szoveg.kereses_jelzesei().is_empty());

    // átvételi mappamező: ugyanez
    szoveg.atvetelt_megnyit("/minta/mappa");
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.ir("a");
    vagolap_ir(Some("b"));
    szoveg.valaszt(ATVETEL_MEZO, "Beillesztés")?;
    szoveg.billentyu("Ctrl+Z")?;
    szoveg.ir("c");
    szoveg.billentyu(UJRA)?;
    assert_eq!(mappa(&szoveg), "/minta/mappaac");
    Ok(())
}

#[test]
fn programbol_irt_szoveg_utan_az_ujra_nem_tesz_semmit() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.billentyu("Ctrl+Z")?;
    szoveg
        .proba
        .app
        .global::<KeresoAllapot>()
        .set_szoveg("korte".into());
    szoveg.proba.rajz();
    szoveg.billentyu(UJRA)?;
    assert_eq!(szoveg.kereso_szoveg(), "korte");

    szoveg.atvetelt_megnyit("/minta/mappa");
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.ir("x");
    szoveg.billentyu("Ctrl+Z")?;
    szoveg
        .proba
        .app
        .set_picasa_source_folder("/minta/masik".into());
    szoveg.proba.rajz();
    szoveg.billentyu(UJRA)?;
    assert_eq!(mappa(&szoveg), "/minta/masik");
    Ok(())
}

/// A Slint a Ctrl+Alt+Z-t is Visszavonásnak veszi: ha eljutna a belső listájáig, az a saját
/// visszavonás utáni, rövidebb szövegen összeomlana. Windowson a Ctrl+Alt az AltGr, ott ez az ág
/// nem létezik.
#[cfg(not(target_os = "windows"))]
#[test]
fn ctrl_alt_z_sem_jut_el_a_slint_belso_listajaig() -> Result<(), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese("alma");
    szoveg.billentyu("Ctrl+Z")?;
    szoveg.billentyu("Ctrl+Alt+Z")?;
    assert_eq!(szoveg.kereso_szoveg(), "");

    szoveg.atvetelt_megnyit("/minta/mappa");
    szoveg.bal_kattint(ATVETEL_MEZO);
    szoveg.ir("xyz");
    szoveg.billentyu("Ctrl+Z")?;
    szoveg.billentyu("Ctrl+Alt+Z")?;
    assert_eq!(mappa(&szoveg), "/minta/mappa");
    Ok(())
}
