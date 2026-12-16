//! A Rejtett képek menü valódi egérkattintásos próbái.

use super::probapad::Proba;

#[test]
fn a_rejtett_kepek_menu_tenyleges_kattintasa_a_kezelohoz_kerul() -> Result<(), String> {
    let proba = Proba::uj()?;
    let sorok = proba.menut_nyit(2)?;
    let sor = proba.keresd(&sorok, "menuViewHidden")?;
    let tetel = proba.tetel(sor.panel, sor.sor)?;
    assert!(!tetel.tiltott, "a menüpont még nem hajtható végre");

    proba.sorra_kattint(&sor);
    assert_eq!(
        proba.nezet_valasztasok.borrow().as_slice(),
        ["menuViewHidden"],
        "a valódi kattintás nem jutott el a rejtett nézet kezelőjéhez"
    );
    Ok(())
}
