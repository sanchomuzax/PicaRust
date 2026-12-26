use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slint::platform::Key;
use slint::ComponentHandle;

use super::{
    allapot_nullazasa, beillesztes, lanc_masolata, vagas_tukre, van_masolat, van_visszavonas,
    visszavonas,
};
use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::felulet_indulo::InduloAllapot;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::EffektusVagolapAllapot;
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::racsmodell::Allapot;

type Eredmeny = Result<(), String>;

fn utemek(proba: &mut Proba, db: usize) {
    for _ in 0..db {
        slint::platform::update_timers_and_animations();
        proba.kezelo.utem(&proba.app);
    }
}

fn var(proba: &mut Proba, mit: &str, mut feltetel: impl FnMut(&Proba) -> bool) -> Eredmeny {
    let veg = Instant::now() + Duration::from_secs(20);
    while !feltetel(proba) {
        if Instant::now() > veg {
            return Err(format!("időtúllépés: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(20));
        utemek(proba, 1);
    }
    Ok(())
}

fn felulettel(nev: &str) -> Result<(Proba, Tar, PathBuf, super::Orzo), String> {
    allapot_nullazasa();
    let jpg = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|hiba| hiba.to_string())?;
    let tar = Tar::uj(nev)?;
    let lib = tar.mappa("keptar")?;
    let gyorstar = tar.mappa("gyorstar")?;
    let mappa = lib.join("mappa");
    for fajl in ["a.jpg", "b.jpg", "c.jpg"] {
        ir(&mappa.join(fajl), &jpg)?;
    }
    ir(
        &mappa.join(".picasa.ini"),
        b"[a.jpg]\nfilters=bw=1;crop64=1,000000008000ffff;\ncrop=rect64(000000008000ffff)\n\
          [b.jpg]\nfilters=sepia=1;\n",
    )?;
    let mut proba = Proba::uj(680)?;
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&lib), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(20))?;
    let orzo = super::bekot(
        &proba.app,
        &proba.kezelo.allapot,
        proba.kezelo.felulet_ki.clone(),
    );
    utemek(&mut proba, 4);
    Ok((proba, tar, mappa, orzo))
}

fn ini(mappa: &PathBuf) -> String {
    fs::read_to_string(mappa.join(".picasa.ini")).unwrap_or_default()
}

fn db(tartalom: &str, minta: &str) -> usize {
    tartalom.matches(minta).count()
}

#[test]
fn masolas_beillesztes_es_visszavonas_a_menubol() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-menubol")?;
    proba.kezelo.allapot.borrow_mut().kijeloles_frissit(&[2, 0]);
    let utak = proba.kezelo.allapot.borrow().kijelolt_utak();
    assert!(
        utak[0].ends_with("c.jpg") && utak[1].ends_with("a.jpg"),
        "{utak:?}"
    );
    assert!(!van_masolat() && !van_visszavonas());
    proba.kep_kattintas(0, &[])?;
    assert!(!crate::menusor_felulet::elerheto(
        &proba.app,
        "menuEditPasteEffects"
    ));
    assert!(!crate::menusor_felulet::elerheto(
        &proba.app,
        "menuEditUndoPasteAllEffects"
    ));
    let elotte = ini(&mappa);
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    assert_eq!(ini(&mappa), elotte, "a másolás lemezre írt");
    proba.kep_kattintas(1, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    var(&mut proba, "beillesztés", |_| van_visszavonas())?;
    let tartalom = ini(&mappa);
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        3,
        "{tartalom}"
    );
    assert_eq!(
        db(&tartalom, "crop=rect64(000000008000ffff)"),
        3,
        "{tartalom}"
    );
    assert!(!tartalom.contains("sepia"), "a régi lánc megmaradt");
    proba.menupont_kattintas("menuEdit", "menuEditUndoPasteAllEffects")?;
    let mappa2 = mappa.clone();
    var(&mut proba, "visszavonás", |_| {
        !van_visszavonas() && ini(&mappa2).contains("filters=sepia=1;")
    })?;
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("[b.jpg]") && tartalom.contains("filters=sepia=1;"));
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        1,
        "{tartalom}"
    );
    assert_eq!(db(&tartalom, "crop=rect64"), 1);
    Ok(())
}

#[test]
fn tobb_kepnel_tajekoztato_ablak_nyilik_es_a_masolat_marad() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-tobb-kep")?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    utemek(&mut proba, 2);
    assert!(
        proba.app.global::<EffektusVagolapAllapot>().get_nyitva(),
        "nem nyílt meg a tájékoztató ablak"
    );
    assert!(van_masolat(), "a korábbi másolat elveszett");
    proba.billentyu(Key::Escape);
    assert!(!proba.app.global::<EffektusVagolapAllapot>().get_nyitva());
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    utemek(&mut proba, 2);
    assert!(proba.app.global::<EffektusVagolapAllapot>().get_nyitva());
    proba.menut_rajzol();
    proba.kattint(654.0, 377.0, &[]);
    assert!(!proba.app.global::<EffektusVagolapAllapot>().get_nyitva());
    proba.kep_kattintas(2, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    var(&mut proba, "beillesztés", |_| van_visszavonas())?;
    let tartalom = ini(&mappa);
    assert_eq!(
        db(&tartalom, "filters=bw=1;crop64=1,000000008000ffff;"),
        2,
        "{tartalom}"
    );
    assert!(
        tartalom.contains("filters=sepia=1;"),
        "a második kép változott"
    );
    Ok(())
}

#[test]
fn ures_lanc_beillesztese_torli_a_kulcsokat() -> Eredmeny {
    let tar = Tar::uj("effektus-ures")?;
    let mappa = tar.mappa("mappa")?;
    ir(
        &mappa.join(".picasa.ini"),
        b"[a.jpg]\nfilters=bw;\ncrop=rect64(000000008000ffff)\nstar=yes\n",
    )?;
    let utak = vec![mappa.join("a.jpg")];
    let korabbi = beillesztes(&utak, "").map_err(|hiba| hiba.to_string())?;
    let tartalom = ini(&mappa);
    assert!(!tartalom.contains("filters="), "maradt lánc: {tartalom}");
    assert!(
        !tartalom.contains("crop="),
        "maradt tükör kulcs: {tartalom}"
    );
    assert!(tartalom.contains("star=yes"), "más kulcs is törlődött");
    visszavonas(&korabbi).map_err(|hiba| hiba.to_string())?;
    let tartalom = ini(&mappa);
    assert!(tartalom.contains("filters=bw;"));
    assert!(tartalom.contains("crop=rect64(000000008000ffff)"));
    ir(&mappa.join(".picasa.ini"), b"[a.jpg]\nfilters=\nstar=yes\n")?;
    let korabbi = beillesztes(&utak, "bw=1;").map_err(|hiba| hiba.to_string())?;
    visszavonas(&korabbi).map_err(|hiba| hiba.to_string())?;
    assert!(
        ini(&mappa).contains("filters=\n"),
        "az üres sor elveszett: {}",
        ini(&mappa)
    );
    Ok(())
}

#[test]
fn a_lanc_alakja_es_a_vagas_tukre() -> Eredmeny {
    assert_eq!(lanc_masolata(None)?, "");
    assert_eq!(lanc_masolata(Some("bw=1"))?, "bw=1;");
    assert_eq!(lanc_masolata(Some("bw=1;;sepia=1"))?, "bw=1;sepia=1;");
    assert_eq!(lanc_masolata(Some("bw="))?, "bw=;");
    assert_eq!(
        lanc_masolata(Some("nincsilyen=1;bw=1;"))?,
        "nincsilyen=1;bw=1;"
    );
    assert_eq!(
        lanc_masolata(Some("colorfix=1,ff8040,0.500000;"))?,
        "colorfix=1,0.500000,ff8040;"
    );
    assert_eq!(
        lanc_masolata(Some("colorfix=1,ff8040;"))?,
        "colorfix=1,0.000000,ff8040;"
    );
    assert_eq!(
        lanc_masolata(Some("colorfix=1,0.500000,ff8040;"))?,
        "colorfix=1,0.500000,ff8040;"
    );
    assert!(lanc_masolata(Some("bw")).is_err());
    assert!(lanc_masolata(Some("=1;")).is_err());
    assert_eq!(vagas_tukre("bw=1;"), None);
    assert_eq!(
        vagas_tukre("crop64=1,000000008000ffff;crop64=1,40004000c000c000;").as_deref(),
        Some("rect64(40004000c000c000)"),
        "az utolsó vágás tükör kulcsa"
    );
    assert_eq!(vagas_tukre("crop64=1,zzzz;"), None);
    assert_eq!(
        vagas_tukre("crop64=1,8000ffffffff;").as_deref(),
        Some("rect64(00008000ffffffff)")
    );
    assert_eq!(
        vagas_tukre("crop64=1,40004000C000C000;").as_deref(),
        Some("rect64(40004000c000c000)")
    );
    assert_eq!(
        vagas_tukre("crop64=1,40004000c000c000;crop64=1;").as_deref(),
        Some("rect64(40004000c000c000)")
    );
    assert_eq!(
        vagas_tukre("crop64=1,40004000c000c000;crop64=1,zzzz;").as_deref(),
        Some("rect64(40004000c000c000)")
    );
    assert_eq!(
        lanc_masolata(Some("retouch=1,0.5,0.5;redeye=1;"))?,
        "retouch=1,0.5,0.5;redeye=1;"
    );
    Ok(())
}

#[test]
fn ket_mappas_beillesztes_sorrendje_es_hibaja() -> Eredmeny {
    let tar = Tar::uj("effektus-ket-mappa")?;
    let kesobbi = tar.mappa("z-mappa")?;
    let korabbi = tar.mappa("a-mappa")?;
    ir(&kesobbi.join(".picasa.ini"), b"[a.jpg]\nfilters=sepia=1;\n")?;
    ir(&korabbi.join(".picasa.ini"), b"[b.jpg]\nfilters=sepia=1;\n")?;
    let utak = vec![kesobbi.join("a.jpg"), korabbi.join("b.jpg")];
    let korabbi_allapot = beillesztes(&utak, "bw=1;").map_err(|hiba| hiba.to_string())?;
    assert_eq!(ini(&kesobbi), "[a.jpg]\nfilters=bw=1;\n");
    assert_eq!(ini(&korabbi), "[b.jpg]\nfilters=bw=1;\n");
    assert_eq!(korabbi_allapot[0].0, utak[0]);
    assert_eq!(korabbi_allapot[1].0, utak[1]);
    visszavonas(&korabbi_allapot).map_err(|hiba| hiba.to_string())?;
    assert!(ini(&kesobbi).contains("filters=sepia=1;"));
    assert!(ini(&korabbi).contains("filters=sepia=1;"));
    fs::remove_file(korabbi.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(korabbi.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    let hiba = beillesztes(&utak, "bw=1;").err().map(|h| h.to_string()).unwrap_or_default();
    assert!(!hiba.is_empty(), "a hiba üzenete üres");
    assert!(
        ini(&kesobbi).contains("filters=bw=1;"),
        "az első mappa nem módosult"
    );
    Ok(())
}

#[test]
fn nezo_celkep_nelkul_a_menu_szurke_es_a_nezo_frissul() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-nezo")?;
    proba.app.set_nezo_nyitva(true);
    assert!(
        !crate::menusor_felulet::elerheto(&proba.app, "menuEditCopyEffects"),
        "célkép nélkül is él a másolás"
    );
    proba.app.set_nezo_nyitva(false);
    proba.kep_kattintas(0, &[])?;
    assert!(crate::menusor_felulet::elerheto(
        &proba.app,
        "menuEditCopyEffects"
    ));
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    proba.app.set_nezo_nyitva(true);
    assert!(
        !crate::menusor_felulet::elerheto(&proba.app, "menuEditPasteEffects"),
        "célkép nélkül is él a beillesztés"
    );
    proba.app.set_nezo_nyitva(false);
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 1));
    var(&mut proba, "nézőkép", |proba| {
        proba.app.get_nezo_kep().size().width > 0
    })?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    let mut urult = false;
    var(&mut proba, "beillesztés", |proba| {
        if proba.app.get_nezo_kep().size().width == 0 {
            urult = true;
        }
        van_visszavonas() && proba.app.get_nezo_kep().size().width > 0
    })?;
    assert!(urult, "a nyitott néző képe nem töltődött újra");
    assert!(ini(&mappa).contains("[b.jpg]"));
    assert_eq!(
        db(&ini(&mappa), "filters=bw=1;crop64=1,000000008000ffff;"),
        2
    );
    Ok(())
}

#[test]
fn irasi_hiba_a_hibasavon_jelenik_meg() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("effektus-hibasav")?;
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    fs::remove_file(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    proba.kep_kattintas(1, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    var(&mut proba, "hibasáv", |proba| {
        !proba
            .app
            .global::<crate::HibasavAllapot>()
            .get_szoveg()
            .is_empty()
    })?;
    assert!(
        !van_visszavonas(),
        "hibás beillesztés után is él a visszavonás"
    );
    Ok(())
}
