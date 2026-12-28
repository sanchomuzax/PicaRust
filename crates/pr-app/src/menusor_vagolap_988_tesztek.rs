//! A fájl- és szövegvágólap parancsai a menüsor parancselosztójába jutnak (#988).

use crate::menusor_felulet::{tetel_parancsa, Parancs};
use crate::{AthelyezesAllapot, HelyiMenuAllapot, MappaElem, NezoFilmszalagCella};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn a_988_fajl_es_szoveg_vagolap_azonositokhoz_van_parancs() {
    for azonosito in [
        "menuEditCopy",
        "menuEditCut",
        "menuEditPaste",
        "menuEditCopyText",
        "menuEditPasteText",
        "contextMenuCopyFullPath",
        "viewerMenuCopyFullPath",
    ] {
        assert_eq!(
            tetel_parancsa(azonosito),
            Some(Parancs::FajlVagolap(azonosito)),
            "a menüazonosítóhoz nem a saját parancsa tartozik"
        );
    }
}

fn kattint_menuparancs(proba: &super::Proba, azonosito: &str) -> Result<(), String> {
    let sorok = proba.menut_nyit(1)?;
    let sor = proba.keresd(&sorok, azonosito)?;
    assert!(
        !proba.tetel(sor.panel, sor.sor)?.tiltott,
        "{azonosito} letiltott"
    );
    proba.sorra_kattint(&sor);
    Ok(())
}

fn kattint_helyi_menuparancs(
    proba: &super::Proba,
    azonosito: &str,
    nezo: bool,
) -> Result<(), String> {
    let helyi = proba.app.global::<HelyiMenuAllapot>();
    if nezo {
        helyi.invoke_nezo_kerve(500.0, 400.0);
    } else {
        helyi.set_kijelolt_db(1);
        helyi.set_elso_kijelolt(0);
        helyi.invoke_kep_kerve(0, true, 500.0, 400.0);
    }
    proba.rajz();
    let sorok = proba.panel_sorai(helyi.get_panel());
    let sor = proba.keresd(&sorok, azonosito)?;
    assert!(
        !proba.tetel(sor.panel, sor.sor)?.tiltott,
        "{azonosito} letiltott"
    );
    proba.sorra_kattint(&sor);
    Ok(())
}

const FOTO: &str = "/forras/egy.jpg";

/// Két mappa, a forrásban egy kép; a kijelölést a próba állítja.
fn felallit(app: &crate::AppWindow) {
    app.set_mappak(ModelRc::new(VecModel::from(vec![
        MappaElem {
            nev: "forrás".into(),
            ut: "/forras".into(),
            db: 1,
            fajta: "folder".into(),
            ..MappaElem::default()
        },
        MappaElem {
            nev: "cél".into(),
            ut: "/cel".into(),
            db: 1,
            fajta: "folder".into(),
            ..MappaElem::default()
        },
    ])));
    app.set_aktiv_mappa(1);
    app.global::<AthelyezesAllapot>()
        .set_foto_utak(ModelRc::new(VecModel::from(vec![FOTO.into()])));
}

/// A háttérben beolvasott vágólap a már kirajzolt, nyitott menü Beillesztés sorát engedélyezi.
#[test]
fn a_nyitott_menu_a_hatterben_olvasott_vagolap_utan_helyben_frissul() -> Result<(), String> {
    let proba = super::Proba::uj()?;
    felallit(&proba.app);
    let sorok = proba.menut_nyit(1)?;
    let sor = proba.keresd(&sorok, "menuEditPaste")?;
    assert!(proba.tetel(sor.panel, sor.sor)?.tiltott);
    let panelek = || proba.app.global::<crate::MenuAllapot>().get_panelek();
    let elotte = panelek();

    proba
        .app
        .global::<AthelyezesAllapot>()
        .set_fajl_vagolap_utak(ModelRc::new(VecModel::from(vec![FOTO.into()])));
    crate::menusor_felulet::frissits(&proba.app);
    proba.rajz();

    assert!(elotte == panelek(), "a nyitott menü modellje lecserélődött");
    assert!(!proba.tetel(sor.panel, sor.sor)?.tiltott);
    proba.sorra_kattint(&sor);
    Ok(())
}

#[test]
fn a_teljes_ut_helyi_pontja_nem_kijelolt_kepen_is_el() -> Result<(), String> {
    let proba = super::Proba::uj()?;
    // a jobb kattintás kijelölése csak a következő ütemben érvényesül, a menü azonnal épül
    felallit(&proba.app);

    kattint_helyi_menuparancs(&proba, "contextMenuCopyFullPath", false)?;

    assert_eq!(
        proba
            .app
            .global::<AthelyezesAllapot>()
            .get_utvonal_vagolap_szoveg()
            .as_str(),
        FOTO
    );
    Ok(())
}

#[test]
fn a_nezo_muveletei_a_filmszalag_utjat_hasznaljak_elavult_sorszamnal() -> Result<(), String> {
    let proba = super::Proba::uj()?;
    let app = &proba.app;
    let felulet = app.global::<AthelyezesAllapot>();
    let latott = "/forras/latott.jpg";
    // A látott kép korábbi sorszáma egy törlés után már a másik képre mutat.
    felallit(app);
    felulet.set_foto_utak(ModelRc::new(VecModel::from(vec![
        "/forras/utani.jpg".into(),
        "/forras/rossz.jpg".into(),
    ])));
    app.set_nezo_filmszalag(ModelRc::new(VecModel::from(vec![NezoFilmszalagCella {
        id: 1,
        ut: latott.into(),
        van: true,
        aktualis: true,
        ..NezoFilmszalagCella::default()
    }])));
    app.set_nezo_nyitva(true);

    kattint_menuparancs(&proba, "menuEditCopy")?;
    let masolt = felulet.get_fajl_vagolap_utak().row_data(0);

    kattint_helyi_menuparancs(&proba, "viewerMenuCopyFullPath", true)?;
    let utvonal = felulet.get_utvonal_vagolap_szoveg().to_string();
    assert_eq!(
        masolt.as_deref(),
        Some(latott),
        "a Másolás a látott képet teszi a fájl-vágólapra"
    );
    assert_eq!(
        utvonal, latott,
        "a Teljes elérési út a látott kép útját adja"
    );
    Ok(())
}

#[test]
fn az_eger_es_a_gyorsbillentyu_valodi_vagolap_kerelemmel_ter_vissza() -> Result<(), String> {
    let proba = super::Proba::uj()?;
    let app = &proba.app;
    let felulet = app.global::<AthelyezesAllapot>();
    let foto = FOTO;
    felallit(app);
    app.set_van_kijeloles(true);
    app.set_van_foto_kijeloles(true);
    felulet.set_kijelolt_utak(ModelRc::new(VecModel::from(vec![foto.into()])));
    felulet.set_kijelolt_szoveg_van(true);
    let kerelmek = Rc::new(RefCell::new(Vec::new()));
    let naplo = Rc::clone(&kerelmek);
    felulet.on_fajlmuvelet_kert(move |kod| naplo.borrow_mut().push(kod));

    kattint_menuparancs(&proba, "menuEditCopy")?;
    let masolt = felulet
        .get_fajl_vagolap_utak()
        .row_data(0)
        .ok_or("a Másolás nem tett képet a vágólapra")?;
    assert_eq!(masolt.as_str(), foto);
    assert!(!felulet.get_fajl_vagolap_vagas());
    // a billentyű hatása csak üres vágólapról indulva látszik
    felulet.set_fajl_vagolap_utak(Default::default());
    proba.billentyuzik("Ctrl+C")?;
    assert_eq!(
        felulet.get_fajl_vagolap_utak().row_data(0),
        Some(foto.into())
    );
    assert!(!felulet.get_fajl_vagolap_vagas());

    kattint_menuparancs(&proba, "menuEditCut")?;
    assert!(felulet.get_fajl_vagolap_vagas());
    felulet.set_fajl_vagolap_utak(Default::default());
    felulet.set_fajl_vagolap_vagas(false);
    proba.billentyuzik("Ctrl+X")?;
    assert_eq!(
        felulet.get_fajl_vagolap_utak().row_data(0),
        Some(foto.into())
    );
    assert!(felulet.get_fajl_vagolap_vagas());

    proba.billentyuzik("Ctrl+V")?;
    kattint_menuparancs(&proba, "menuEditPaste")?;
    kattint_menuparancs(&proba, "menuEditCopyText")?;
    kattint_menuparancs(&proba, "menuEditPasteText")?;
    felulet.set_szoveg_vagolap("megőrzendő szövegréteg-vágólap".into());
    felulet.set_szoveg_vagolap_van(true);
    kattint_helyi_menuparancs(&proba, "contextMenuCopyFullPath", false)?;
    assert_eq!(
        felulet.get_szoveg_vagolap().as_str(),
        "megőrzendő szövegréteg-vágólap"
    );
    assert_eq!(felulet.get_utvonal_vagolap_szoveg().as_str(), foto);

    app.set_nezo_filmszalag(ModelRc::new(VecModel::from(vec![NezoFilmszalagCella {
        id: 0,
        ut: foto.into(),
        van: true,
        aktualis: true,
        ..NezoFilmszalagCella::default()
    }])));
    app.set_nezo_nyitva(true);
    kattint_menuparancs(&proba, "menuEditCopy")?;
    assert_eq!(
        felulet.get_fajl_vagolap_utak().row_data(0),
        Some(foto.into()),
        "rendszer-vágólap nélkül a néző a fájlt tartja meg"
    );
    kattint_helyi_menuparancs(&proba, "viewerMenuCopyFullPath", true)?;
    assert_eq!(
        felulet.get_utvonal_vagolap_szoveg().as_str(),
        foto,
        "a néző a megjelenített kép útját adja át"
    );
    // 5: a fájlok a rendszer vágólapjára (menü, Ctrl+C, menü, Ctrl+X); 4: a néző Másolása
    assert_eq!(&*kerelmek.borrow(), &[5, 5, 5, 5, 0, 0, 1, 2, 3, 4, 3]);
    Ok(())
}
