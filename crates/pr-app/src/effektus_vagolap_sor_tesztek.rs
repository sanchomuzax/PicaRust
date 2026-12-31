//! A #943 kéréseinek sorrendje: a futó munka és a még ki nem írt szerkesztés mellett kért
//! másolás, beillesztés és visszavonás, valamint a kilépés.

use std::time::Duration;

use slint::platform::Key;
use slint::ComponentHandle;

use super::{db, felulettel, ini, utemek, van_masolat, van_visszavonas, var, Eredmeny};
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

/// A rács próbájának nincs szerkesztője: a valódi mentési sorral kötjük be újra a menüpontokat.
fn szerkesztovel(
    proba: &mut Proba,
    orzo: super::super::Orzo,
) -> (SzerkesztoMunkas, super::super::Orzo) {
    drop(orzo);
    let munkas = SzerkesztoMunkas::indit(proba.kezelo.eredmeny_kuldo().clone());
    proba.kezelo.szerkeszto_munkas = Some(munkas.clone());
    let orzo = super::super::bekot(&proba.app, &proba.kezelo);
    (munkas, orzo)
}

/// Lassú mentés mögött kért másolás és beillesztés sem előzi meg a rájuk következő szerkesztést.
#[test]
fn a_sorban_allo_beillesztes_utan_kert_szerkesztes_marad_meg() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("effektus-kesobbi-szerkesztes")?;
    let (munkas, _orzo) = szerkesztovel(&mut proba, orzo);
    let (felold_ki, felold_be) = std::sync::mpsc::channel();
    let (elert_ki, elert_be) = std::sync::mpsc::channel();
    munkas.teszt_mentes_kaput_beallit(felold_be, elert_ki);
    let fotok = proba.kezelo.allapot.borrow().fotok.clone();
    assert!(munkas.mentes(4, &fotok[4], 1, "invert=1;".into(), None));
    elert_be
        .recv_timeout(Duration::from_secs(20))
        .map_err(|hiba| hiba.to_string())?;
    proba.kep_kattintas(0, &[])?;
    kerve(&proba, "menuEditCopyEffects");
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[1, 2]);
    kerve(&proba, "menuEditPasteEffects");
    assert!(munkas.mentes(2, &fotok[2], 2, "grain2=1;".into(), None));
    felold_ki.send(()).map_err(|hiba| hiba.to_string())?;
    let mappa2 = mappa.clone();
    var(&mut proba, "minden írás", |_| {
        van_visszavonas() && ini(&mappa2).contains("grain2=1;")
    })?;
    assert_eq!(
        db(&ini(&mappa), "filters=bw=1;crop64=1,000000008000ffff;"),
        2,
        "{}",
        ini(&mappa)
    );
    Ok(())
}

/// Kilépéskor a mentések sorában futó és a még várakozó kérés is lefut (#943).
#[test]
fn kilepeskor_a_mentesek_soraban_allo_beillesztes_is_lefut() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("effektus-kilepes-szerkesztovel")?;
    // a kilépő program eredmény-fogadója már megszűnt: a sor attól még végigmegy
    drop(orzo);
    let (ki, fogado) = std::sync::mpsc::channel();
    drop(fogado);
    let munkas = SzerkesztoMunkas::indit(ki);
    proba.kezelo.szerkeszto_munkas = Some(munkas.clone());
    let orzo = super::super::bekot(&proba.app, &proba.kezelo);
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    let (felold_ki, felold_be) = std::sync::mpsc::channel();
    let (elert_ki, elert_be) = std::sync::mpsc::channel();
    munkas.teszt_mentes_kaput_beallit(felold_be, elert_ki);
    let foto = proba.kezelo.allapot.borrow().fotok[4].clone();
    assert!(munkas.mentes(4, &foto, 1, "invert=1;".into(), None));
    elert_be
        .recv_timeout(Duration::from_secs(20))
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[1]);
    kerve(&proba, "menuEditPasteEffects");
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[2]);
    kerve(&proba, "menuEditPasteEffects");
    // a lassú mentés csak a kilépés megkezdése után ér véget
    let lassu = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        felold_ki.send(())
    });
    drop(orzo);
    let tartalom = ini(&mappa);
    assert!(lassu.join().is_ok_and(|kuldes| kuldes.is_ok()));
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        3,
        "{tartalom}"
    );
    assert!(tartalom.contains("filters=invert=1;"), "{tartalom}");
    Ok(())
}

#[test]
fn a_meg_ki_nem_irt_szerkesztes_utan_kert_beillesztes_marad_meg() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("effektus-fuggo-mentes")?;
    let (munkas, _orzo) = szerkesztovel(&mut proba, orzo);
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
    proba.kep_kattintas(2, &[Key::Control])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    // a beillesztés után kért szerkesztés utána íródik ki, ott az marad meg
    let harmadik = proba.kezelo.allapot.borrow().fotok[2].clone();
    assert!(munkas.mentes(2, &harmadik, 2, "grain2=1;".into(), None));
    std::thread::sleep(Duration::from_millis(200));
    utemek(&mut proba, 4);
    assert!(!van_visszavonas(), "a beillesztés megelőzte a mentést");
    felold_ki.send(()).map_err(|hiba| hiba.to_string())?;
    let mappa2 = mappa.clone();
    var(
        &mut proba,
        "beillesztés és a későbbi szerkesztés",
        |_| van_visszavonas() && ini(&mappa2).contains("grain2=1;"),
    )?;
    let tartalom = ini(&mappa);
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        2,
        "nem a beillesztett lánc maradt: {tartalom}"
    );
    // a visszavonás a kiírt szerkesztést adja vissza, nem a mentés előtti láncot
    proba.menupont_kattintas("menuEdit", "menuEditUndoPasteAllEffects")?;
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
    // az utolsó beillesztés nélkül a végállapot a kiinduló mintával egyezne
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[2]);
    menu.invoke_effektus_kerve("menuEditPasteEffects".into());
    drop(orzo);
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=sepia=1;"), "{tartalom}");
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        2,
        "{tartalom}"
    );
    assert!(van_visszavonas());
    Ok(())
}

#[test]
fn inditasi_hiba_utan_a_kovetkezo_keres_indul() -> Eredmeny {
    let (mut proba, _tar, mappa, orzo) = felulettel("effektus-osszeomlo-iras")?;
    let (munkas, _orzo) = szerkesztovel(&mut proba, orzo);
    proba.kep_kattintas(0, &[])?;
    // az összeomló írás után a sor tovább él, a másolás és a beillesztés lefut
    let ures: Vec<u8> = Vec::new();
    assert!(munkas.iras_a_sorban(Box::new(move || {
        assert!(!ures.is_empty(), "próbához kért összeomlás");
        Vec::new()
    })));
    kerve(&proba, "menuEditCopyEffects");
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[2]);
    kerve(&proba, "menuEditPasteEffects");
    var(&mut proba, "beillesztés az összeomlás után", |_| {
        van_visszavonas()
    })?;
    assert!(ini(&mappa).contains("[c.jpg]"), "{}", ini(&mappa));
    Ok(())
}
