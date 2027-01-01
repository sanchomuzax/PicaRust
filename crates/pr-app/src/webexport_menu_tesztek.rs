//! A weboldal-export három menüpontja valódi egérkattintással (#991): a menüsoré és a mappasor
//! helyi menüjéé a megfelelő forrással kéri a párbeszédet.

use super::*;
use crate::WebExportAllapot;

type Keresek = Rc<RefCell<Vec<(bool, String)>>>;

/// A párbeszéd megnyitása helyett feljegyzi a kérést.
fn figyel(proba: &Proba) -> Keresek {
    let keresek = Keresek::default();
    let jegyzet = Rc::clone(&keresek);
    proba
        .app
        .global::<WebExportAllapot>()
        .on_nyitas_kerve(move |ftp, forras| jegyzet.borrow_mut().push((ftp, forras.into())));
    keresek
}

#[test]
fn a_mappa_menu_webexport_sora_a_megnyitott_mappat_keri_991() -> Result<(), String> {
    let proba = Proba::uj()?;
    let keresek = figyel(&proba);
    let sorok = proba.menut_nyit(3)?;
    proba.sorra_kattint(&proba.keresd(&sorok, "menuFolderWebExport")?);
    assert_eq!(*keresek.borrow(), [(false, String::new())]);
    assert_eq!(proba.nyitott(), -1, "a menü nyitva maradt");
    Ok(())
}

#[test]
fn a_mappasor_webexport_sora_a_jobb_gombbal_valasztott_mappat_keri_991() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let mappak = helyi.proba.app.get_mappak();
    let mut celzott = mappak.row_data(1).ok_or("hiányzik a második mappa")?;
    celzott.ut = "/kepek/ketto".into();
    mappak.set_row_data(1, celzott);
    let keresek = figyel(&helyi.proba);
    let sorok = helyi.menut_nyit(helyi.mappasor_kozepe(1))?;
    helyi.sorra_kattint(&sorok, "folderMenuExportAsHtml")?;
    assert_eq!(
        *keresek.borrow(),
        [(false, "folder:/kepek/ketto".to_owned())]
    );
    assert!(!helyi.nyitva(), "a helyi menü nyitva maradt");
    Ok(())
}

#[test]
fn az_eszkozok_kiserleti_ftp_sora_kozzetetelt_ker_991() -> Result<(), String> {
    let proba = Proba::uj()?;
    let keresek = figyel(&proba);
    let sorok = proba.menut_nyit(6)?;
    let kiserleti = proba.keresd(&sorok, "menuToolsExperimental")?;
    let alpanel = proba.tetel(kiserleti.panel, kiserleti.sor)?.almenu;
    proba.sorra_kattint(&kiserleti);
    let alsorok = proba.panel_sorai(alpanel);
    proba.sorra_kattint(&proba.keresd(&alsorok, "menuToolsPublishFtp")?);
    // Windowson nincs kulcstár-kötés: a szürke sorra kattintás semmit nem kér
    let vart: &[(bool, String)] = if cfg!(windows) {
        &[]
    } else {
        &[(true, String::new())]
    };
    assert_eq!(keresek.borrow().as_slice(), vart);
    Ok(())
}
