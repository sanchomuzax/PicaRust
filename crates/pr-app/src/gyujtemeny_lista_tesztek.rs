use super::*;

fn lista(nevek: &[&str]) -> Vec<Gyujtemeny> {
    nevek
        .iter()
        .map(|nev| Gyujtemeny {
            nev: (*nev).to_owned(),
            csukott: false,
            bezart: false,
            talalt: false,
        })
        .collect()
}

fn nevek(lista: &[Gyujtemeny]) -> Vec<&str> {
    lista.iter().map(|gy| gy.nev.as_str()).collect()
}

#[test]
fn gyujtemeny_904_a_nev_ures_es_foglalt_nem_lehet_a_beepitett_igen() {
    let meglevok = lista(&["Utazás"]);
    assert_eq!(
        nev_ellenorzes(&meglevok, "  ", None),
        Err(NevHiba::Ervenytelen)
    );
    assert_eq!(
        nev_ellenorzes(&meglevok, "utazás", None),
        Err(NevHiba::Foglalt)
    );
    // átnevezésnél a saját (akár kisbetűs) neve nem ütközés
    assert_eq!(
        nev_ellenorzes(&meglevok, " UTAZÁS ", Some("Utazás")),
        Ok("UTAZÁS".to_owned())
    );
    // a PicasaPy a beépített neveket is elfogadja (mért `validateCollectionName`)
    for beepitett in [
        "Projects",
        "folders",
        "Other Stuff",
        "Projects (internal)",
        "Folders on Disk",
        "Mappák",
    ] {
        assert_eq!(
            nev_ellenorzes(&meglevok, beepitett, None),
            Ok(beepitett.to_owned()),
            "{beepitett}"
        );
    }
    assert_eq!(nev_besorolasa("folders"), None);
    assert_eq!(
        nev_besorolasa("Projects"),
        Some("Projects (internal)".to_owned())
    );
    assert_eq!(nev_besorolasa("Mappák"), Some("Mappák".to_owned()));
    assert_eq!(
        nev_ellenorzes(&meglevok, " Család ", None),
        Ok("Család".to_owned())
    );
}

#[test]
fn gyujtemeny_904_a_definiciok_sorrendje_az_elso_a_talalt_uj_a_vegere_kerul() {
    let talalt = ["zeta", "Utazás", "Alfa", "Projects (internal)", "utazás"];
    let egyesitett = egyesit(&lista(&["Üres", "Utazás", "üres"]), talalt.into_iter());
    assert_eq!(nevek(&egyesitett), ["Üres", "Utazás", "Alfa", "zeta"]);
}

#[test]
fn gyujtemeny_904_a_tarolt_alak_egy_sor_es_visszaolvashato() {
    let eredeti = vec![
        Gyujtemeny {
            nev: "Nyár | tél % ősz".to_owned(),
            csukott: true,
            bezart: false,
            talalt: false,
        },
        Gyujtemeny {
            nev: "Család".to_owned(),
            csukott: false,
            bezart: true,
            talalt: false,
        },
    ];
    let tarolt = kodol(&eredeti);
    assert!(!tarolt.contains('\n'), "a beállításfájl soralapú: {tarolt}");
    assert_eq!(dekodol(&tarolt), eredeti);
    assert!(dekodol("").is_empty());
    // a csak talált név a csukott helyén jelölve tárolódik
    let talalt = egyesit(&[], ["Talált"].into_iter());
    assert_eq!(kodol(&talalt), "t0Talált");
    assert_eq!(dekodol("t0Talált"), talalt);
}

#[test]
fn gyujtemeny_904_az_atnevezes_helyben_marad_a_torles_kiveszi() {
    let meglevok = vec![
        Gyujtemeny {
            nev: "Alfa".to_owned(),
            csukott: true,
            bezart: false,
            talalt: false,
        },
        Gyujtemeny {
            nev: "Béta".to_owned(),
            csukott: false,
            bezart: false,
            talalt: false,
        },
    ];
    let atnevezett = atnevez(&meglevok, "Alfa", "Gamma");
    assert_eq!(nevek(&atnevezett), ["Gamma", "Béta"]);
    assert!(
        !atnevezett[0].csukott,
        "az átnevezett gyűjtemény nyitva jelenik meg"
    );
    assert_eq!(nevek(&torol(&atnevezett, "gamma")), ["Béta"]);
    assert_eq!(
        nevek(&hozzaad(&atnevezett, "Delta")),
        ["Gamma", "Béta", "Delta"]
    );
    assert!(!csukott_beallit(&atnevezett, "Gamma", false)[0].csukott);
    // a talált név becsukása nem teszi definícióvá
    let talalt = egyesit(&[], ["Talált"].into_iter());
    let becsukott = csukott_beallit(&talalt, "Talált", true);
    assert!(becsukott[0].csukott && becsukott[0].talalt);
}

#[test]
fn gyujtemeny_904_a_bezaras_a_csukottsagtol_fuggetlenul_valthato() {
    let zart = bezart_beallit(&lista(&["Alfa", "Béta"]), "alfa", true);
    assert!(zart[0].bezart && !zart[0].csukott && !zart[1].bezart);
    assert!(!atnevez(&zart, "Alfa", "Gamma")[0].bezart);
    assert!(csukott_beallit(&zart, "Alfa", true)[0].bezart);
    assert!(!bezart_beallit(&zart, "Alfa", false)[0].bezart);
}

#[test]
fn gyujtemeny_904_a_menu_a_picasapy_szerint_nevezi_a_mappa_gyujtemenyet() {
    assert_eq!(menu_nev(""), "Folders");
    assert_eq!(menu_nev("folders on disk"), "Folders");
    assert_eq!(menu_nev("Projects (internal)"), "Projects");
    assert_eq!(menu_nev("Other Stuff"), "Other Stuff");
    assert_eq!(menu_nev("Utazás"), "Utazás");
}

#[test]
fn gyujtemeny_904_a_menutetel_azonositoja_a_muveletet_adja() {
    assert_eq!(
        menu_muvelet("folderContextMenuMoveToCollectionBuiltin_Projects"),
        Some(MenuMuvelet::Athelyezes(Some(
            "Projects (internal)".to_owned()
        )))
    );
    assert_eq!(
        menu_muvelet("folderContextMenuMoveToCollectionBuiltin_Folders"),
        Some(MenuMuvelet::Athelyezes(None))
    );
    assert_eq!(
        menu_muvelet("folderContextMenuMoveToCollectionItem_Utazás"),
        Some(MenuMuvelet::Athelyezes(Some("Utazás".to_owned())))
    );
    assert_eq!(
        menu_muvelet("folderContextMenuNewCollection"),
        Some(MenuMuvelet::Uj)
    );
    assert_eq!(
        menu_muvelet("collectionMenuRename"),
        Some(MenuMuvelet::Atnevezes)
    );
    assert_eq!(
        menu_muvelet("collectionMenuRemove"),
        Some(MenuMuvelet::Torles)
    );
    assert_eq!(
        menu_muvelet("folderContextMenuMoveToCollectionBuiltin_HiddenFolders"),
        Some(MenuMuvelet::Athelyezes(Some("Hidden Folders".to_owned())))
    );
    assert_eq!(
        menu_muvelet("folderMenuHideFolder"),
        Some(MenuMuvelet::Elrejtes)
    );
    for (tetel, ertek) in [
        ("ExportedPictures", "Exported Pictures"),
        ("WebAlbums", "Web Albums"),
    ] {
        assert_eq!(
            menu_muvelet(&format!("folderContextMenuMoveToCollectionBuiltin_{tetel}")),
            Some(MenuMuvelet::Athelyezes(Some(ertek.to_owned()))),
            "{tetel}"
        );
    }
}

#[test]
fn gyujtemeny_904_a_rejtett_mappa_tetelei_elnek_a_mostani_kivetelevel() {
    let rejtett = "Hidden Folders";
    for cel in [None, Some("Other Stuff"), Some("Utazás")] {
        let muvelet = MenuMuvelet::Athelyezes(cel.map(str::to_owned));
        assert!(menu_engedelyezett(&muvelet, rejtett, false), "{cel:?}");
    }
    let ide = MenuMuvelet::Athelyezes(Some(rejtett.to_owned()));
    assert!(!menu_engedelyezett(&ide, rejtett, false));
    assert!(menu_engedelyezett(&MenuMuvelet::Uj, rejtett, false));
    assert!(menu_engedelyezett(&MenuMuvelet::Elrejtes, rejtett, false));
    assert!(menu_engedelyezett(&MenuMuvelet::Elrejtes, "", false));
    assert!(!menu_engedelyezett(&MenuMuvelet::Elrejtes, "Utazás", true));
}

#[test]
fn gyujtemeny_904_a_pipa_a_mostani_gyujtemenyen_all_es_oda_nem_helyezheto_at() {
    let utazas = "folderContextMenuMoveToCollectionItem_Utazás";
    let mappak = "folderContextMenuMoveToCollectionBuiltin_Folders";
    assert!(menu_pipalt(utazas, "utazás"));
    assert!(!menu_pipalt(utazas, ""));
    assert!(menu_pipalt(mappak, ""));
    assert!(menu_pipalt(mappak, "Folders on Disk"));

    let ide = MenuMuvelet::Athelyezes(Some("Utazás".to_owned()));
    assert!(!menu_engedelyezett(&ide, "Utazás", false));
    assert!(menu_engedelyezett(&ide, "", false));
    // a fejléc menüje a gyűjteményt kezeli, a mappáé a besorolást
    assert!(menu_engedelyezett(&MenuMuvelet::Torles, "Utazás", true));
    assert!(!menu_engedelyezett(
        &MenuMuvelet::Atnevezes,
        "Utazás",
        false
    ));
    assert!(!menu_engedelyezett(&MenuMuvelet::Uj, "Utazás", true));
}
