//! A sorba állított kérések próbái: sorrend, törlés és mappatörlés a mozgatás után.

use super::*;
use slint::ComponentHandle;
use std::fs;
use std::time::Duration;

#[test]
fn a_sorban_allt_sorszamozott_atnevezes_a_racs_sorrendjet_tartja() -> Eredmeny {
    let mut k = Kornyezet::felepitve(|gyoker| {
        kep(&gyoker.join("Nyári képek").join("a.jpg"))?;
        kep(&gyoker.join("Nyári képek").join("b.jpg"))?;
        kep(&gyoker.join("Cél mappa").join("z.jpg"))
    })?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    fs::write(forras.join("a.jpg"), b"a-tartalom")?;
    fs::write(forras.join("b.jpg"), b"b-tartalom")?;
    let valasz = blokkolo_athelyezes(&mut k, &masik, None, None)?;
    mozgatas_szakasz(&k);
    let (b_id, a_id) = (
        id(&k, &forras.join("b.jpg"))?,
        id(&k, &forras.join("a.jpg"))?,
    );
    // valódi kattintás fordított sorrendben: a sorba állított átnevezés a rács sorrendjét tartja
    k.p.kep_kattintas(b_id, &[])?;
    k.p.kep_kattintas(a_id, &[Key::Control])?;
    billentyu(&k, Key::F2);
    utem(&mut k);
    let sor = &k.p.kezelo.athelyezes.varakozo;
    assert!(
        matches!(&sor[0], FeluletiEsemeny::AtnevezesKerelemUtak(u)
        if *u == [forras.join("a.jpg"), forras.join("b.jpg")]),
        "rács sorrend"
    );
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    k.p.app
        .global::<AthelyezesAllapot>()
        .set_atnevezes_nev("másik".into());
    kuld(&k, FeluletiEsemeny::AthelyezesValasz(1))?;
    k.var("az átnevezés vége", |_| {
        forras.join("másik.jpg").is_file() && forras.join("másik-001.jpg").is_file()
    })?;
    assert_eq!(fs::read(forras.join("másik.jpg"))?, b"a-tartalom");
    assert_eq!(fs::read(forras.join("másik-001.jpg"))?, b"b-tartalom");
    Ok(())
}
#[test]
fn a_sorban_allt_huzas_a_kijelolest_es_a_nezot_nem_erinti() -> Eredmeny {
    let (mut k, forras, masik, _torles, valasz) = sor_proba(None, None)?;
    let kep_id = id(&k, &forras.join("a.jpg"))?;
    kuld(
        &k,
        FeluletiEsemeny::AthelyezesKerelem(kep_id, masik.clone()),
    )?;
    billentyu(&k, Key::F2);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 2, "húzás és átnevezés vár");
    let x = k.mappa("Évek").join("2024").join("x.jpg");
    kijelolt(&mut k, &x)?;
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Megerosites)?;
    assert_eq!(k.p.kezelo.kijeloles.kijelolt(), [id(&k, &x)?], "marad");
    assert!(!k.p.app.get_nezo_nyitva(), "a néző állapota marad");
    kuld(&k, FeluletiEsemeny::AthelyezesValasz(1))?;
    k.var("a húzott kép", |_| masik.join("a.jpg").is_file())?;
    std::thread::sleep(Duration::from_millis(300));
    utem(&mut k);
    assert_ne!(k.lap(), AthelyezesLap::Atnevezes, "a rácsra vár");
    k.p.kezelo
        .allapot
        .borrow_mut()
        .mappat_atir(&forras.join("a.jpg"), &masik.join("a.jpg"));
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    assert_eq!(
        k.p.kezelo.athelyezes.atnevezendo_eredeti_utak,
        [masik.join("a.jpg")],
        "az átnevezés az új úton indul"
    );
    assert_eq!(k.p.kezelo.kijeloles.kijelolt(), [id(&k, &x)?], "marad");
    Ok(())
}
#[test]
fn az_athelyezes_hibaaga_a_hibaablak_bezarasaig_varatja_a_sort() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    fs::create_dir_all(masik.join("Nyári képek"))?;
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    billentyu(&k, Key::F2);
    utem(&mut k);
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Hiba)?;
    std::thread::sleep(Duration::from_millis(300));
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1, "az átnevezés a hibaablakra vár");
    kuld(&k, FeluletiEsemeny::AthelyezesValasz(0))?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    Ok(())
}

#[test]
fn ket_sorban_allo_mappaathelyezes_sorrendben_indul() -> Eredmeny {
    let mut k = Kornyezet::felepitve(|gyoker| {
        kep(&gyoker.join("Nyári képek").join("a.jpg"))?;
        kep(&gyoker.join("Cél mappa").join("z.jpg"))?;
        kep(&gyoker.join("Harmadik").join("h.jpg"))
    })?;
    let (forras, masik, harmadik) = (
        k.mappa("Nyári képek"),
        k.mappa("Cél mappa"),
        k.mappa("Harmadik"),
    );
    let _torles = torlest_bekot(&k, None);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, None, None)?;
    mozgatas_szakasz(&k);
    helyi_athelyezes(&mut k, &masik)?;
    helyi_athelyezes(&mut k, &harmadik)?;
    billentyu(&k, Key::F2);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 3, "két áthelyezés és átnevezés vár");
    let sor = &k.p.kezelo.athelyezes.varakozo;
    assert!(
        matches!(&sor[0], FeluletiEsemeny::MappaAthelyezesKerelem(u) if u == &masik),
        "első"
    );
    assert!(
        matches!(&sor[1], FeluletiEsemeny::MappaAthelyezesKerelem(u) if u == &harmadik),
        "második"
    );
    assert!(
        matches!(&sor[2], FeluletiEsemeny::AtnevezesKerelemUtak(u)
        if *u == [forras.join("a.jpg")]),
        "harmadik az átnevezés"
    );
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    assert!(sor_ures(&k), "a sor sorrendben kiürült");
    assert_eq!(
        k.p.kezelo.athelyezes.atnevezendo_eredeti_utak,
        [forras.join("a.jpg")]
    );
    Ok(())
}

#[test]
fn a_sorban_allo_mappatorles_es_eltavolitas_nem_koveti_a_mappat() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _torles = torlest_bekot(&k, None);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    // valódi helyi menü: a mozgatás előtt kért törlés és eltávolítás a régi útra szól
    for tetel in ["folderMenuDeleteFolder", "folderMenuRemoveFromPicasa"] {
        k.jobb_kattintas_a_soron(&forras)?;
        k.nyitott_tetel(tetel)?;
        k.p.app
            .global::<crate::felulet_generalt::MappaMuveletAllapot>()
            .invoke_elfogad();
        utem(&mut k);
    }
    billentyu(&k, Key::F2);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 3, "törlés, eltávolítás és átnevezés vár");
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    let uj = masik.join("Nyári képek");
    assert!(uj.join("a.jpg").is_file(), "a mappa az új helyen ép marad");
    assert!(sor_ures(&k), "a sor kiürült");
    assert_eq!(
        hibasav(&mut k),
        "A sorban álló kérés elmaradt, mert a mappa közben megváltozott."
    );
    assert_eq!(
        k.p.kezelo.athelyezes.atnevezendo_eredeti_utak,
        [uj.join("a.jpg")]
    );
    Ok(())
}

#[test]
fn a_sorban_allo_mappatorles_nem_viszi_el_a_kozben_belekerult_mappat() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _torles = torlest_bekot(&k, None);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    // a célmappa törlését az áthelyezett mappa nélküli tartalomra erősítik meg
    k.jobb_kattintas_a_soron(&masik)?;
    k.nyitott_tetel("folderMenuDeleteFolder")?;
    k.p.app
        .global::<crate::felulet_generalt::MappaMuveletAllapot>()
        .invoke_elfogad();
    utem(&mut k);
    billentyu(&k, Key::F2);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 2, "a törlés és az átnevezés vár");
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    assert!(masik.join("Nyári képek").join("a.jpg").is_file());
    assert!(masik.join("z.jpg").is_file(), "a célmappa megmaradt");
    Ok(())
}

#[test]
fn a_sorbol_vett_torles_idegen_torles_mellett_is_a_sor_elejere_kerul_vissza() -> Eredmeny {
    let (lassu, indult, enged_ki) = lassu_lomtar();
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _torles = torlest_bekot(&k, Some(lassu));
    // idegen törlés indul előbb, és a lomtárban vár
    kijelolt(&mut k, &masik.join("z.jpg"))?;
    k.p.app.global::<AthelyezesAllapot>().invoke_torles_kert();
    lap_var(&mut k, AthelyezesLap::Megerosites)?;
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_torles_valasz(1);
    indult.recv_timeout(Duration::from_secs(5))?;
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, None, None)?;
    mozgatas_szakasz(&k);
    billentyuk(&k, &[Key::Delete, Key::F2]);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 2, "Delete és F2 vár");
    valasz.send(())?;
    std::thread::sleep(Duration::from_millis(300));
    // az elutasított törlés üzenetben tér vissza a sorba, és onnan nem indul újra
    for _ in 0..5 {
        utem(&mut k);
    }
    // a sorból vett törlés az idegen törlésnek ütközött: a sor elején marad, az F2 nem előzi meg
    assert_eq!(sor_hossz(&k), 2, "a Delete a sor elején vár");
    let sor = &k.p.kezelo.athelyezes.varakozo;
    assert!(
        matches!(&sor[0], FeluletiEsemeny::TorlesKerelem(u)
        if *u == [forras.join("a.jpg")]),
        "első a Delete"
    );
    assert!(
        matches!(&sor[1], FeluletiEsemeny::AtnevezesKerelemUtak(_)),
        "második az F2"
    );
    assert_eq!(
        k.lap(),
        AthelyezesLap::Nincs,
        "az átnevezés nem nyílik előbb"
    );
    enged_ki.send(())?;
    lap_var(&mut k, AthelyezesLap::Megerosites)?;
    assert!(!masik.join("z.jpg").exists(), "az idegen törlés kész");
    assert_eq!(sor_hossz(&k), 1, "az F2 a sorból vett törlésre vár");
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_torles_valasz(1);
    indult.recv_timeout(Duration::from_secs(5))?;
    enged_ki.send(())?;
    k.var("a sor vége", sor_ures)?;
    assert!(
        !forras.join("a.jpg").exists(),
        "a sorból vett Delete törölt"
    );
    assert_eq!(hibasav(&mut k), ELMARADT, "az F2 képei eltűntek");
    Ok(())
}

// A nézőből kért effekt és mentés áthelyezés alatt sorba áll (#1135).
use super::kepmenu_sor_tesztek::ini_olvas;
use crate::felulet::csoportos_szerkesztes_felulet::{bekot_kezelo, teszt_kesz_sorszam};
use crate::MenuAllapot;
fn nezo_megnyit(k: &mut Kornyezet, ut: &Path) -> Eredmeny {
    let kep_id = id(k, ut)?;
    k.p.app
        .invoke_kep_megnyitva(i32::try_from(kep_id).map_err(|e| e.to_string())?);
    utem(k);
    assert!(k.p.app.get_nezo_nyitva(), "a nézőnek nyitva kell lennie");
    Ok(())
}
/// Az Effektek fül első csempéje (Élesítés) a betöltött képen a beállítópanelt nyitja.
fn panelt_nyit(k: &mut Kornyezet) -> Eredmeny {
    k.var("a kép a szerkesztőben", |k| {
        k.p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    k.p.app.global::<crate::EffektAllapot>().set_ful(2);
    k.p.app.invoke_szerkeszto_esemeny("effekt".into(), 0.0);
    k.var("a beállítópanel nyitva", |k| {
        k.p.app
            .global::<crate::EffektAllapot>()
            .get_param_panel_nyitva()
    })
}
#[test]
fn a_nyitott_nezobol_kerve_az_effekt_es_a_csillag_is_sorba_all_athelyezes_alatt() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let c = forras.join("Al").join("c.jpg");
    // előre meglévő lánc: a sorbeli effekt nem írhatja kétszer és nem dobhatja el
    fs::write(
        forras.join("Al").join(".picasa.ini"),
        "[c.jpg]\nfilters=enhance=1;\n",
    )?;
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    nezo_megnyit(&mut k, &c)?;
    k.var("a lánc betöltve", |k| {
        k.p.kezelo.szerkeszto.borrow().lanc().contains("enhance=1")
    })?;
    let kesz_elotte = teszt_kesz_sorszam();
    // valódi menükattintással kért effekt és csillag mozgatás közben
    k.p.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("jelCsillagozas".into());
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 2, "az effekt és a csillag is sorban áll");
    let regi_ini = ini_olvas(&forras.join("Al"));
    assert!(
        !regi_ini.contains("sepia=") && !regi_ini.contains("star=yes"),
        "régi helyre nem ír: {regi_ini}"
    );
    valasz.send(())?;
    let uj_al = masik.join("Nyári képek").join("Al");
    k.var("az effekt és a csillag lefutott az új úton", |k| {
        sor_ures(k)
            && teszt_kesz_sorszam() > kesz_elotte
            && ini_olvas(&uj_al).contains("filters=enhance=1;sepia=1;")
            && ini_olvas(&uj_al).contains("star=yes")
    })?;
    let uj_ini = ini_olvas(&uj_al);
    assert!(
        uj_ini
            .lines()
            .any(|sor| sor == "filters=enhance=1;sepia=1;"),
        "teljes filters sor: {uj_ini}"
    );
    assert!(
        uj_ini.contains("star=yes"),
        "csillag az új helyen: {uj_ini}"
    );
    assert!(
        !k.p.app.get_nezo_nyitva(),
        "a néző az áthelyezett képen bezárul"
    );
    // bezárt nézőnél a köteg visszavonása védi az effektet, a csillag megmarad
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuEditUndoBatchEdit".into());
    k.var("a köteg visszavonása az áthelyezett képen", |k| {
        sor_ures(k)
            && ini_olvas(&uj_al)
                .lines()
                .any(|sor| sor == "filters=enhance=1;")
            && ini_olvas(&uj_al).contains("star=yes")
    })?;
    assert!(!forras.exists(), "a régi mappa nem jöhet létre újra");
    Ok(())
}

#[test]
fn a_sorban_allo_nezoeffekt_nyitott_panel_mellett_var_es_visszavonhato() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    let z = masik.join("z.jpg");
    nezo_megnyit(&mut k, &z)?;
    k.var("a szerkesztő a nézett képen áll", |k| {
        k.p.kezelo.szerkeszto.borrow().foto_ut() == Some(z.as_path())
    })?;
    k.p.menupont_kattintas("menuPicture", "menuBatchSepia")?; // panel csempe-eseménnyel nyílik, alatta kért újabb effekt nem áll sorba
    panelt_nyit(&mut k)?;
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchBlackWhite".into());
    utem(&mut k);
    assert_eq!(
        sor_hossz(&k),
        1,
        "csak a panel előtt kért effekt áll sorban"
    );
    valasz.send(())?;
    let uj_a = masik.join("Nyári képek").join("a.jpg");
    k.var("az áthelyezés lezárul", |k| lezarult(k, &uj_a))?;
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1, "a sor feje nyitott panel mellett vár");
    assert!(!ini_olvas(&masik).contains("sepia="), "panel alatt nem fut");
    k.p.app
        .global::<crate::EffektAllapot>()
        .invoke_param_megse();
    k.var("a panel bezárása után a váró effekt lefut", |k| {
        sor_ures(k) && ini_olvas(&masik).contains("sepia=1") && !ini_olvas(&masik).contains("bw=")
    })?; // a nézőbeli ágat a szerkesztő Visszavonása bizonyítja
    k.p.app.invoke_szerkeszto_esemeny("undo".into(), 0.0);
    k.var("a Visszavonás visszaveszi az effektet", |_| {
        !ini_olvas(&masik).contains("sepia=")
    })
}
#[test]
fn a_vagas_es_a_panelmentes_athelyezes_alatt_az_uj_ini_be_kerul() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let c = forras.join("Al").join("c.jpg");
    fs::write(
        forras.join("Al").join(".picasa.ini"),
        "[c.jpg]\nfilters=enhance=1;\n",
    )?;
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    nezo_megnyit(&mut k, &c)?;
    k.var("a lánc betöltve", |k| {
        k.p.kezelo.szerkeszto.borrow().lanc().contains("enhance=1")
    })?;
    panelt_nyit(&mut k)?;
    k.p.app
        .global::<crate::EffektAllapot>()
        .invoke_param_alkalmaz();
    k.p.app
        .global::<crate::VagasAllapot>()
        .invoke_elfogad(0.1, 0.1, 0.9, 0.9, false);
    // a sorbeli csillagozás valódi háttérírása lassítva fut, mellette érkezik a késői mentés
    let (indult_ki, indult_be) = mpsc::channel();
    let (enged_ki, enged_be) = mpsc::channel();
    crate::felulet::csoportos_szerkesztes_felulet::teszt_kovetkezo_munkat_lassit(
        indult_ki, enged_be,
    );
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("jelCsillagozas".into());
    utem(&mut k);
    assert_eq!(
        sor_hossz(&k),
        3,
        "a panel mentése, a vágás és a csillag sorban áll"
    );
    let regi_ini = ini_olvas(&forras.join("Al"));
    assert!(
        !regi_ini.contains("unsharp") && !regi_ini.contains("crop="),
        "régi helyre nem ír: {regi_ini}"
    );
    valasz.send(())?;
    let uj_al = masik.join("Nyári képek").join("Al");
    k.var("a sorbeli csillagozás írása fut", |_| {
        indult_be.try_recv().is_ok()
    })?;
    assert!(
        ini_olvas(&uj_al).contains("unsharp") && ini_olvas(&uj_al).contains("crop="),
        "a vágás és a panel mentése új helyen"
    );
    // későn átvett mentés régi úttal, valóban futó sorbeli írás mellett: sorba áll, majd új útra ír
    kuld(
        &k,
        FeluletiEsemeny::SzerkesztesMentesKerelem(c.clone(), "enhance=1;sepia=1;".into(), None),
    )?;
    utem(&mut k);
    assert_eq!(
        sor_hossz(&k),
        1,
        "futó írás mellett a mentés nem indul azonnal"
    );
    assert!(
        !ini_olvas(&uj_al).contains("sepia="),
        "a futó írással nem versenyez"
    );
    enged_ki.send(())?;
    k.var("a késői mentés az új úton", |k| {
        sor_ures(k)
            && ini_olvas(&uj_al).contains("sepia=1")
            && ini_olvas(&uj_al).contains("star=yes")
    })?;
    assert!(!forras.exists(), "a régi mappa nem jöhet létre újra");
    Ok(())
}
