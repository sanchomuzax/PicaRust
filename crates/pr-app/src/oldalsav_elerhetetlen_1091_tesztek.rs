//! A nem elérhető mappa üzenetének helyei és a súgó görgetéskor (#1091).

use super::*;

/// Az üzenet a PicasaPy `selectFolder` helyein szól: a mappa mutatása útján, a Nézet
/// menü gyorsmappa-ugrásnál és az induláskor visszaállított mappánál; a rács
/// fókusza és a látható hibaüzenet felülírása nélkül (#1091).
#[test]
fn az_uzenet_a_picasapy_helyein_szol_es_hibat_nem_ir_felul_1091() -> Result<(), String> {
    let mut proba = ket_mappa("elerhetetlen-helyek-1091")?;
    proba.lecsatol();
    let almappa_szoveg = proba.almappa.to_string_lossy().into_owned();
    let sav = proba.app.global::<HibasavAllapot>();

    // látható hibaüzenetet a sor kattintása sem ír felül
    sav.set_szoveg("hiba".into());
    sav.set_ertesites_szoveg(Default::default());
    let (almappa_index, _) = sor(&proba.kezelo, &almappa_szoveg)?;
    kattint_a_sorra(&proba.ablak, &proba.app, almappa_index);
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        sav.get_szoveg().as_str(),
        "hiba",
        "a tájékoztató felülírta a hibát"
    );

    // a rács fókusza másik mappáról átlépve, üres sáv mellett sem ad üzenetet
    sav.set_szoveg(Default::default());
    let (helyi_index, _) = sor(&proba.kezelo, &proba.helyi.to_string_lossy())?;
    kattint_a_sorra(&proba.ablak, &proba.app, helyi_index);
    proba.kezelo.utem(&proba.app);
    let aktiv = |proba: &KetMappa| {
        let ok = proba.kezelo.oldalsav_kezelo.borrow();
        ok.modell.aktiv_ut().map(str::to_owned)
    };
    assert_eq!(
        aktiv(&proba),
        Some(proba.helyi.to_string_lossy().into_owned())
    );
    let kep_id = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|foto| foto.ut.parent() == Some(proba.almappa.as_path()))
        .ok_or_else(|| "a lecsatolt mappa képe nincs a rácsban".to_owned())?;
    proba.app.invoke_kep_kattintas(kep_id as i32, false, false);
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        aktiv(&proba),
        Some(almappa_szoveg.clone()),
        "a rács fókusza nem váltott mappát, a próba nem mér"
    );
    assert_eq!(
        sav.get_szoveg().as_str(),
        "",
        "a rács fókusza üzenetet adott"
    );

    // az idővonal kártyája a mappát megnyitja, majd megmutatja: egyszer szól
    {
        use crate::idorend_felulet::Mappaforras;
        let allapot = std::rc::Rc::clone(&proba.kezelo.allapot);
        let mut ok = proba.kezelo.oldalsav_kezelo.borrow_mut();
        ok.mappa_megnyitva(&proba.app, &almappa_szoveg);
        ok.mappat_mutat(&proba.app, &allapot, &almappa_szoveg);
    }
    assert_eq!(
        sav.get_szoveg().as_str(),
        SZOVEG,
        "a mappa mutatása nem szólt"
    );

    // a Nézet menü gyorsmappa-ugrása szól
    sav.set_szoveg(Default::default());
    sav.set_ertesites_szoveg(Default::default());
    {
        let mut ok = proba.kezelo.oldalsav_kezelo.borrow_mut();
        ok.modell.frissit_kornyezet(
            crate::mappalista_nezet::RendszerMappak {
                desktop: None,
                mydocs: Some(almappa_szoveg.clone()),
                mypics: None,
            },
            Vec::new(),
            Vec::new(),
        );
        ok.szinkronizal(&proba.app);
    }
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewShortcutMyDocuments".into());
    assert_eq!(
        sav.get_szoveg().as_str(),
        SZOVEG,
        "a gyorsmappa-ugrás nem szólt"
    );

    // az induláskor visszaállított utolsó mappa szól
    sav.set_szoveg(Default::default());
    sav.set_ertesites_szoveg(Default::default());
    {
        let allapot = std::rc::Rc::clone(&proba.kezelo.allapot);
        let mut ok = proba.kezelo.oldalsav_kezelo.borrow_mut();
        ok.modell.aktivat_elenged();
        ok.utolso.mentett = None;
        ok.utolso.tarolt = Some(almappa_szoveg.clone());
        ok.utolso.gorgetendo = None;
        ok.utolso.oldalsav_gorgetendo = None;
        ok.visszaallitas(&proba.app, &allapot, true);
    }
    assert_eq!(
        sav.get_szoveg().as_str(),
        SZOVEG,
        "a visszaállított mappa nem szólt"
    );
    Ok(())
}

/// A sor súgója görgetés közben eltűnik, nem ragad a régi helyén (#1091).
#[test]
fn a_sugo_gorgeteskor_eltunik_1091() -> Result<(), String> {
    let proba = ket_mappa("elerhetetlen-sugo-gorgetes-1091")?;
    let almappa_szoveg = proba.almappa.to_string_lossy().into_owned();
    let sugo = proba.app.global::<MappaSugoAllapot>();
    let kivar = |ms| ProbaOra::megallit().leptet(Duration::from_millis(ms));
    // hosszú listán az első sor a jelölt mappa
    let sorok: Vec<MappaElem> = (0..40)
        .map(|index| MappaElem {
            nev: format!("mappa{index}").into(),
            db: 1,
            fajta: "folder".into(),
            ut: if index == 0 {
                almappa_szoveg.as_str().into()
            } else {
                format!("mappa{index}").into()
            },
            elerhetetlen: index == 0,
            ..MappaElem::default()
        })
        .collect();
    proba.app.set_mappak(ModelRc::new(VecModel::from(sorok)));
    // a hosszú lista tetejéről indulunk, a korábbi görgetési helyzet nem viheti el
    // az első sort a mutató alól
    proba.app.set_oldalsav_gorgetes(0.0);
    slint::platform::update_timers_and_animations();
    let _ = proba.rajz();
    // a mutató a második sorról lép az elsőre, ahogy a felhasználó mozgatja
    for y in [55.0, 33.0] {
        let position = LogicalPosition::new(60.0, proba.app.get_mappafejlec_y() + y);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
    }
    kivar(700);
    assert!(sugo.get_lathato(), "görgetés előtt nincs súgó");
    proba.app.set_oldalsav_gorgetes(-44.0);
    slint::platform::update_timers_and_animations();
    kivar(700);
    assert!(
        sugo.get_szoveg().is_empty(),
        "görgetés közben beragadt a súgó"
    );
    assert!(!sugo.get_lathato(), "görgetés után is látszik a súgó");
    Ok(())
}

/// A mérés a mappalista után érkezik: a visszaállított mappa üzenete az első mérésnél `vart`, a
/// későbbieknél semmi.
fn kesoi_meres(nev: &str, marad_aktiv: bool, vart: &str) -> Result<(), String> {
    let mut proba = ket_mappa(nev)?;
    let almappa = proba.almappa.to_string_lossy().into_owned();
    let helyi = proba.helyi.to_string_lossy().into_owned();
    {
        let allapot = std::rc::Rc::clone(&proba.kezelo.allapot);
        let mut ok = proba.kezelo.oldalsav_kezelo.borrow_mut();
        ok.modell.aktivat_elenged();
        ok.utolso.elerhetetlen_merve = false;
        ok.utolso.mentett = None;
        ok.utolso.tarolt = Some(almappa.clone());
        ok.utolso.gorgetendo = None;
        ok.utolso.oldalsav_gorgetendo = None;
        ok.visszaallitas(&proba.app, &allapot, true);
        assert_eq!(ok.modell.aktiv_ut(), Some(almappa.as_str()));
        if !marad_aktiv {
            ok.modell.kijelol_utat(&helyi);
        }
    }
    let sav = proba.app.global::<HibasavAllapot>();
    assert_eq!(sav.get_szoveg().as_str(), "", "a mérés előtt szólt");
    let meres = Eredmeny::ElerhetetlenMappak;
    let lista = HashSet::from([proba.almappa.clone()]);
    proba.kezelo.egy_eredmeny(&proba.app, meres(lista.clone()));
    assert_eq!(sav.get_szoveg().as_str(), vart, "az első mérés");

    // a későbbi mérés már nem szól
    sav.set_szoveg(Default::default());
    proba.kezelo.egy_eredmeny(&proba.app, meres(HashSet::new()));
    proba.kezelo.egy_eredmeny(&proba.app, meres(lista));
    assert_eq!(sav.get_szoveg().as_str(), "", "a második mérés is szólt");
    Ok(())
}

#[test]
fn a_visszaallitott_mappa_a_kesobb_erkezo_meresnel_is_szol_1091() -> Result<(), String> {
    kesoi_meres("elerhetetlen-kesoi-1091", true, SZOVEG)
}

#[test]
fn a_kozben_elhagyott_mappa_a_kesobb_erkezo_meresnel_nem_szol_1091() -> Result<(), String> {
    kesoi_meres("elerhetetlen-kesoi-elhagyott-1091", false, "")
}

/// A borostyán tájékoztató csak mappa választáskor jön, és látszó hibaüzenetet nem
/// ír felül (#1261).
#[test]
fn a_tajekoztato_nem_ir_felul_hibauzenetet_1261() -> Result<(), String> {
    let mut proba = ket_mappa("elerhetetlen-tajekoztato-1261")?;
    let (helyi, almappa) = (proba.helyi.clone(), proba.almappa.clone());
    proba.lecsatol();
    assert!(
        proba.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "a tájékoztató magától megjelent"
    );
    let (almappa_index, _) = sor(&proba.kezelo, &almappa.to_string_lossy())?;
    kattint_a_sorra(&proba.ablak, &proba.app, almappa_index);
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<HibasavAllapot>().get_szoveg().as_str(),
        SZOVEG,
        "választáskor nem jött a tájékoztató"
    );

    let (helyi_index, _) = sor(&proba.kezelo, &helyi.to_string_lossy())?;
    kattint_a_sorra(&proba.ablak, &proba.app, helyi_index);
    proba.kezelo.utem(&proba.app);
    {
        let sav = proba.app.global::<HibasavAllapot>();
        sav.set_ertesites_szoveg(Default::default());
        sav.set_szoveg("látszó hiba".into());
    }
    kattint_a_sorra(&proba.ablak, &proba.app, almappa_index);
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<HibasavAllapot>().get_szoveg().as_str(),
        "látszó hiba",
        "a tájékoztató felülírta a hibaüzenetet"
    );
    Ok(())
}
