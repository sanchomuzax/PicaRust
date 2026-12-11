use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::felulet_generalt::KeresoAllapot;

#[test]
fn a_szinkereso_valodi_eszközmenü_valasztasa_keresest_indit() -> Result<(), String> {
    let proba = Proba::uj()?;
    let keresesi_szovegek = Rc::new(RefCell::new(Vec::new()));
    let masolat = Rc::clone(&keresesi_szovegek);
    proba
        .app
        .global::<KeresoAllapot>()
        .on_szoveg_valtozott(move |szoveg| masolat.borrow_mut().push(szoveg.to_string()));

    let eszkozok = proba.menut_nyit(6)?;
    let kiserleti = proba.keresd(&eszkozok, "menuToolsExperimental")?;
    let kiserleti_panel = proba.tetel(kiserleti.panel, kiserleti.sor)?.almenu;
    proba.sorra_kattint(&kiserleti);
    let kiserleti_sorok = proba.panel_sorai(kiserleti_panel);
    let keres = proba.keresd(&kiserleti_sorok, "search-for")?;
    let kereso_panel = proba.tetel(keres.panel, keres.sor)?.almenu;
    proba.sorra_kattint(&keres);
    let kereso_sorok = proba.panel_sorai(kereso_panel);
    proba.sorra_kattint(&proba.keresd(&kereso_sorok, "menuToolsSearchRed")?);

    assert_eq!(*keresesi_szovegek.borrow(), ["color:red"]);
    assert_eq!(
        proba.app.global::<KeresoAllapot>().get_szoveg().as_str(),
        "color:red"
    );
    Ok(())
}
