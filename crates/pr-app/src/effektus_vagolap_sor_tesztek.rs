//! A #943 kéréseinek sorrendje: a futó munka és a még ki nem írt szerkesztés mellett kért
//! másolás, beillesztés és visszavonás, valamint a kilépés.

use std::time::Duration;

use slint::ComponentHandle;

use super::{
    allapot_nullazasa, db, felulettel, ini, utemek, van_masolat, van_visszavonas, var, Eredmeny,
};
use crate::felulet::racs_tesztek::Proba;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::MenuAllapot;

/// A menüpont kérése ütem nélkül, hogy több kérés egymás után sorba állhasson.
fn kerve(proba: &Proba, azonosito: &str) {
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_effektus_kerve(azonosito.into());
}

#[test]
fn futo_beillesztes_kozben_kert_visszavonas_a_kattintas_allapotara_hat() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-sor-visszavonas")?;
    // másolás és azonnali beillesztés: a sorban előtte álló másolás lánca
    // íródik ki, nem a kattintáskor még üres vágólap
    proba.kep_kattintas(1, &[])?;
    kerve(&proba, "menuEditCopyEffects");
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[2]);
    kerve(&proba, "menuEditPasteEffects");
    let mappa2 = mappa.clone();
    var(&mut proba, "másolás utáni beillesztés", |_| {
        db(&ini(&mappa2), "filters=sepia=1;") == 2
    })?;
    // átfedő célkép: beillesztés, ugyanoda még egyszer, közben visszavonás.
    // A visszavonás a legutóbbi beillesztést vonja vissza, az első marad,
    // a korabbi üres lesz
    proba.kep_kattintas(0, &[])?;
    kerve(&proba, "menuEditCopyEffects");
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[1]);
    kerve(&proba, "menuEditPasteEffects");
    kerve(&proba, "menuEditPasteEffects");
    kerve(&proba, "menuEditUndoPasteAllEffects");
    var(&mut proba, "sorban futó visszavonás", |_| {
        !van_visszavonas() && db(&ini(&mappa2), "filters=bw=1;crop64=1,000000008000ffff;") == 2
    })?;
    assert_eq!(db(&ini(&mappa), "filters=sepia=1;"), 1, "{}", ini(&mappa));
    Ok(())
}

#[test]
fn a_meg_ki_nem_irt_szerkesztes_utan_kert_beillesztes_marad_meg() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("effektus-fuggo-mentes")?;
    // a rács próbájának nincs szerkesztője: a valódi mentési sorral kötjük be újra
    drop(orzo);
    let munkas = SzerkesztoMunkas::indit(proba.kezelo.eredmeny_kuldo().clone());
    proba.kezelo.szerkeszto_munkas = Some(munkas.clone());
    let _orzo = super::super::bekot(&proba.app, &proba.kezelo);
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    let (felold_ki, felold_be) = std::sync::mpsc::channel();
    let (elert_ki, elert_be) = std::sync::mpsc::channel();
    munkas.teszt_mentes_kaput_beallit(felold_be, elert_ki);
    let foto = proba.kezelo.allapot.borrow().fotok[1].clone();
    assert!(munkas.mentes(1, &foto, 1, "invert=1;".into(), None));
    elert_be
        .recv_timeout(Duration::from_secs(20))
        .map_err(|hiba| hiba.to_string())?;
    // a szerkesztés mentése még áll, a beillesztés megvárja
    proba.kep_kattintas(1, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    std::thread::sleep(Duration::from_millis(200));
    utemek(&mut proba, 4);
    assert!(!van_visszavonas(), "a beillesztés megelőzte a mentést");
    felold_ki.send(()).map_err(|hiba| hiba.to_string())?;
    var(&mut proba, "beillesztés", |_| van_visszavonas())?;
    let tartalom = ini(&mappa);
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        2,
        "nem a beillesztett lánc maradt: {tartalom}"
    );
    // a visszavonás a kiírt szerkesztést adja vissza, nem a mentés előtti láncot
    proba.menupont_kattintas("menuEdit", "menuEditUndoPasteAllEffects")?;
    let mappa2 = mappa.clone();
    var(&mut proba, "visszavonás", |_| {
        db(&ini(&mappa2), "filters=invert=1;") == 1
    })?;
    Ok(())
}

#[test]
fn kilepeskor_a_sorban_allo_keresek_is_lefutnak() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("effektus-kilepes")?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[1]);
    let menu = proba.app.global::<MenuAllapot>();
    menu.invoke_effektus_kerve("menuEditPasteEffects".into());
    menu.invoke_effektus_kerve("menuEditUndoPasteAllEffects".into());
    drop(orzo);
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=sepia=1;"), "{tartalom}");
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        1,
        "{tartalom}"
    );
    assert!(!van_visszavonas());
    Ok(())
}

#[test]
fn inditasi_hiba_utan_a_kovetkezo_keres_indul() -> Eredmeny {
    allapot_nullazasa();
    let varakozo: super::super::VarakozoSor = std::rc::Rc::new(std::cell::RefCell::new(
        [
            super::super::Keres::Visszavonas,
            super::super::Keres::Visszavonas,
        ]
        .into_iter()
        .collect(),
    ));
    let hatter = super::super::Hatter {
        gyorstar: None,
        szerkeszto: None,
    };
    let mut probalkozasok = 0;
    let hibak = super::super::kovetkezo_inditasa(&varakozo, &hatter, |_munka| {
        probalkozasok += 1;
        if probalkozasok == 1 {
            Err("a szál nem indult".to_string())
        } else {
            Ok(())
        }
    });
    assert_eq!(probalkozasok, 2, "a második kérés nem indult el");
    assert_eq!(hibak.len(), 1);
    assert!(varakozo.borrow().is_empty());
    Ok(())
}
