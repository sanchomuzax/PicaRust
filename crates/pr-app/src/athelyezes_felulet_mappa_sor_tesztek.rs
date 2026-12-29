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

#[test]
fn a_mappaathelyezes_alatt_az_albumhoz_adas_es_a_mentes_is_sorba_all_1093() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _torles = torlest_bekot(&k, None);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    // a tálca albumhoz adása ugyanazt az eseményt küldi, mint a tálca menüje
    kuld(
        &k,
        FeluletiEsemeny::Talca(crate::keptalca::felulet::TalcaEsemeny::AlbumhozAd(
            "probaalbum".to_owned(),
            vec![forras.join("a.jpg")],
        )),
    )?;
    // valódi menüpont: Fájl, Mentés
    k.p.app
        .global::<crate::MentesAllapot>()
        .set_van_menu_mentendo(true);
    k.p.menupont_kattintas("menuFile", "menuFileSave")?;
    billentyu(&k, Key::F2);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 3, "albumhoz adás, Mentés és átnevezés vár");
    let sor = &k.p.kezelo.athelyezes.varakozo;
    assert!(
        matches!(&sor[0], FeluletiEsemeny::Talca(
            crate::keptalca::felulet::TalcaEsemeny::AlbumhozAd(_, u))
            if *u == [forras.join("a.jpg")]),
        "első az albumhoz adás"
    );
    assert!(
        matches!(&sor[1], FeluletiEsemeny::MentesKerelemUtak(u, false)
            if *u == [forras.join("a.jpg")]),
        "második a Mentés"
    );
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    let uj = masik.join("Nyári képek");
    k.var("az albumtagság az új helyen", |_| {
        fs::read_to_string(uj.join(".picasa.ini"))
            .is_ok_and(|ini| ini.contains("albums=probaalbum"))
    })?;
    assert!(sor_ures(&k), "a sor kiürült");
    Ok(())
}

/// Valódi Ctrl+S billentyűesemény.
fn ctrl_s(k: &Kornyezet) {
    use slint::ComponentHandle as _;
    let ablak = k.p.app.window();
    let ctrl: slint::SharedString = Key::Control.into();
    for (szoveg, lenyomas) in [
        (ctrl.clone(), true),
        ("s".into(), true),
        ("s".into(), false),
        (ctrl, false),
    ] {
        ablak.dispatch_event(if lenyomas {
            slint::platform::WindowEvent::KeyPressed { text: szoveg }
        } else {
            slint::platform::WindowEvent::KeyReleased { text: szoveg }
        });
    }
}

#[test]
fn a_mappaathelyezes_alatt_ket_ctrl_s_mentes_is_az_uj_helyen_ment_1093() -> Eredmeny {
    let mut k = Kornyezet::felepitve(|gyoker| {
        kep(&gyoker.join("Nyári képek").join("a.jpg"))?;
        kep(&gyoker.join("Nyári képek").join("b.jpg"))?;
        fs::write(
            gyoker.join("Nyári képek").join(".picasa.ini"),
            "[a.jpg]\nfilters=sepia=1;\n[b.jpg]\nfilters=sepia=1;\n",
        )?;
        kep(&gyoker.join("Cél mappa").join("z.jpg"))
    })?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    utem(&mut k);
    k.p.app
        .global::<crate::MentesAllapot>()
        .set_van_menu_mentendo(true);
    ctrl_s(&k);
    kijelolt(&mut k, &forras.join("b.jpg"))?;
    ctrl_s(&k);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 2, "két mentési kérés vár");
    let sor = &k.p.kezelo.athelyezes.varakozo;
    assert!(
        matches!(&sor[0], FeluletiEsemeny::MentesKerelemUtak(u, false)
            if *u == [forras.join("a.jpg")]),
        "első az a.jpg mentése"
    );
    assert!(
        matches!(&sor[1], FeluletiEsemeny::MentesKerelemUtak(u, false)
            if *u == [forras.join("b.jpg")]),
        "második a b.jpg mentése, nem veszett el"
    );
    valasz.send(())?;
    let uj = masik.join("Nyári képek");
    // az első mentés kérdése az új helyen nyílik meg
    k.var("az első mentés kérdése", |k| {
        k.p.app.global::<crate::MentesAllapot>().get_parbeszed() == 1
    })?;
    k.p.app
        .global::<crate::MentesAllapot>()
        .invoke_valasz(true, false);
    // a második kérés a párbeszéd és a mentés után indul, szintén kérdez
    k.var("az első kép mentve, a második kérdez", |k| {
        uj.join(".picasaoriginals").join("a.jpg").is_file()
            && k.p.app.global::<crate::MentesAllapot>().get_parbeszed() == 1
    })?;
    k.p.app
        .global::<crate::MentesAllapot>()
        .invoke_valasz(true, false);
    k.var("a második kép is mentve az új helyen", |k| {
        uj.join(".picasaoriginals").join("b.jpg").is_file()
            && sor_ures(k)
            && k.p.app.global::<crate::MentesAllapot>().get_parbeszed() == 0
    })?;
    let ini = fs::read_to_string(uj.join(".picasa.ini"))?;
    assert!(ini.contains("backuphash="), "{ini}");
    assert!(!ini.contains("filters="), "{ini}");
    Ok(())
}

#[test]
fn a_mappaathelyezes_alatt_keri_visszaallitas_es_uj_album_is_sorba_all_1093() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    utem(&mut k);
    // valódi menüpont: Fájl, Visszaállítás
    k.p.app
        .global::<crate::MentesAllapot>()
        .set_van_visszaallithato(true);
    k.p.menupont_kattintas("menuFile", "menuFileRevert")?;
    // az üres albumsorra ejtett kép új albuma is sorba áll
    kuld(
        &k,
        FeluletiEsemeny::Talca(crate::keptalca::felulet::TalcaEsemeny::UjAlbumKepekkel(
            vec![forras.join("a.jpg")],
        )),
    )?;
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 2, "Visszaállítás és új album vár");
    let sor = &k.p.kezelo.athelyezes.varakozo;
    assert!(
        matches!(&sor[0], FeluletiEsemeny::MentesKerelemUtak(u, true)
            if *u == [forras.join("a.jpg")]),
        "első a Visszaállítás"
    );
    valasz.send(())?;
    // a Visszaállítás kérdése az új helyen nyílik meg, Mégse zárja
    k.var("a Visszaállítás kérdése", |k| {
        k.p.app.global::<crate::MentesAllapot>().get_parbeszed() == 4
    })?;
    k.p.app
        .global::<crate::MentesAllapot>()
        .invoke_vissza_valasz(0);
    // utána az új album ablaka nyílik meg a sorból
    lap_var(&mut k, AthelyezesLap::UjMappa)?;
    assert!(sor_ures(&k), "a sor kiürült");
    Ok(())
}
