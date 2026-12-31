//! A mappaáthelyezés alatt kért Mentés, Visszaállítás és új album sora (#1093).
use super::*;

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
