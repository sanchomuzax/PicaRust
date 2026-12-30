use super::*;

fn valasz_pelda(app: &AppWindow) -> KategoriaValasz {
    let helyi = app.global::<HelyiMenuAllapot>();
    helyi.set_mappa_ut("/keptar/export-cel".into());
    KategoriaValasz {
        sorszam: 17,
        ut: "/keptar/export-cel".to_owned(),
        x: 20.0,
        y: 30.0,
        pillanat: KategoriaMenuPillanat::mostani(app),
        kategoria: Err("teszt olvasási hiba".to_owned()),
    }
}

#[test]
fn gyujtemeny_904z_export_menu_olvasasi_hibanal_nincs_pipa() -> Result<(), String> {
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let kategoria = kategoria_olvasas_utan(Err("teszt".to_owned()));
    assert_eq!(kategoria, KATEGORIA_OLVASASI_HIBA);
    for azonosito in [
        "folderContextMenuMoveToCollectionBuiltin_Folders",
        "folderContextMenuMoveToCollectionBuiltin_OtherStuff",
        "folderContextMenuMoveToCollectionItem_Utazás",
    ] {
        assert!(
            !crate::gyujtemeny_lista::menu_pipalt(azonosito, &kategoria),
            "olvasási hibánál ne pipálja ki: {azonosito}"
        );
    }
    let valasz = valasz_pelda(&app);
    assert!(kategoria_valasz_ervenyes(&app, &valasz, 17));
    assert!(
        !kategoria_valasz_ervenyes(&app, &valasz, 18),
        "közbenső kattintás után ne nyíljon meg a késői menü"
    );
    app.set_oldalsav_gorgetes(1.0);
    assert!(
        !kategoria_valasz_ervenyes(&app, &valasz, 17),
        "közbenső görgetés után ne nyíljon meg a késői menü"
    );

    let masik_nezet = valasz_pelda(&app);
    app.set_fa_nezet(true);
    assert!(
        !kategoria_valasz_ervenyes(&app, &masik_nezet, 17),
        "nézetváltás után ne nyíljon meg a késői menü"
    );

    app.set_fa_nezet(false);
    let album_nezet = valasz_pelda(&app);
    app.set_aktiv_album("alb1".into());
    assert!(
        !kategoria_valasz_ervenyes(&app, &album_nezet, 17),
        "albumváltás után ne nyíljon meg a késői menü"
    );

    app.set_aktiv_album("".into());
    let nyitott_menu = valasz_pelda(&app);
    app.global::<MenuAllapot>().set_nyitott(1);
    assert!(
        !kategoria_valasz_ervenyes(&app, &nyitott_menu, 17),
        "másik menü nyitása után ne nyíljon meg a késői menü"
    );
    Ok(())
}

#[test]
fn gyujtemeny_904z_kulso_mappa_ismetelt_kattintasa_egy_munkaszalat_hasznal() {
    for _ in 0..8 {
        let _ = kategoria_valaszok();
    }
    assert_eq!(
        KATEGORIA_MUNKAS_SZALAK.load(std::sync::atomic::Ordering::Relaxed),
        1
    );
}

/// Egy rejtett besorolású exportcélnak is a mappa menüje nyílik, nem a gyűjteményé.
#[test]
fn gyujtemeny_904z_rejtett_exportcelnak_a_mappa_menuje_nyilik() -> Result<(), String> {
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let (ki, be) = mpsc::channel();
    KATEGORIA_VALASZ_BE.with(|valaszok| *valaszok.borrow_mut() = Some(be));
    let valasz = KategoriaValasz {
        sorszam: kulso_menu_sorszam(),
        kategoria: Ok(Some("Hidden Folders".to_owned())),
        ..valasz_pelda(&app)
    };
    ki.send(valasz).map_err(|hiba| hiba.to_string())?;
    utem(&app);
    let helyi = app.global::<HelyiMenuAllapot>();
    assert_eq!(helyi.get_mappa_kategoria(), "Hidden Folders");
    assert!(!helyi.get_mappa_rejtett());
    Ok(())
}

/// Egy átvevő nélkül maradt válasz után az olvasószál a következő kérést is kiszolgálja.
#[test]
fn gyujtemeny_904z_az_elveszett_valasz_nem_allitja_le_az_olvasot() -> Result<(), String> {
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let keres = |valasz_ki| KategoriaKeres {
        sorszam: 1,
        ut: "/nincs/ilyen".to_owned(),
        x: 0.0,
        y: 0.0,
        pillanat: KategoriaMenuPillanat::mostani(&app),
        valasz_ki,
    };
    let (elveszett, _) = mpsc::channel();
    let (ki, be) = mpsc::channel();
    for valasz_ki in [elveszett, ki] {
        kategoria_valaszok()
            .send(keres(valasz_ki))
            .map_err(|hiba| hiba.to_string())?;
    }
    let valasz = be
        .recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|hiba| format!("az olvasószál leállt: {hiba}"))?;
    assert_eq!(valasz.ut, "/nincs/ilyen");
    Ok(())
}
