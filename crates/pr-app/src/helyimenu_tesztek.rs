//! A helyi menük modelljének tesztjei.
//!
//! A `tests/data/helyimenu_kinyeres.tsv` a kinyerő (`tests/helyimenu_kinyero.py`) kimenete: a
//! Rust táblától független másolat, ezért a tábla szerkesztése (tétel kihagyása, két tétel
//! cseréje, felirat elírása, gyorsbillentyű cseréje, egy egész menü kihagyása) itt bukik meg.
//! A menük tartalmának számai a QML-ből, megjegyzésmentes reguláris számlálással készültek,
//! a kinyerő fájától függetlenül. A funkcióleltárral való összevetés és a működő tételek
//! tesztje a `helyimenu_leltar_tesztek.rs` fájlban van.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

const KINYERES: &str = include_str!("../tests/data/helyimenu_kinyeres.tsv");

const FEJLEC: &str = "szint\tfajta\tazonosito\tangol\tmagyar\tgyorsbillentyu\tmagyar_gyorsbillentyu\tallapot\tjelzok\tfeltetel\tforras";

/// A 21 helyi menü a PicasaPy forrásában: azonosító, a QML fájl törzse, majd a menü
/// parancsainak, elválasztóinak, almenüinek és futásidőben épülő csoportjainak száma.
/// A számok a QML-ből valók (`Menu`, `PicasaMenu`, `MenuItem`, `PicasaMenuItem`,
/// `MenuSeparator`, `Instantiator`, `Repeater`), a kollázs kétszer használt almenüsablonja
/// példányonként számolva.
#[rustfmt::skip]
const MENUK_ELVART: [(&str, &str, usize, usize, usize, usize); 21] = [
    ("photoContextMenu", "PhotoContextMenu", 32, 13, 4, 3),
    ("folderContextMenu", "FolderContextMenu", 27, 8, 2, 1),
    ("folderListContextMenu", "FolderListContextMenu", 14, 4, 1, 0),
    ("albumContextMenu", "AlbumContextMenu", 14, 3, 1, 0),
    ("peopleAlbumContextMenu", "PeopleAlbumContextMenu", 6, 3, 0, 0),
    ("collectionContextMenu", "CollectionContextMenu", 3, 0, 0, 0),
    ("tagContextMenu", "TagContextMenu", 3, 1, 0, 0),
    ("trayContextMenu", "TrayContextMenu", 7, 1, 0, 0),
    ("viewerContextMenu", "ViewerContextMenu", 22, 12, 2, 1),
    ("recentlyUpdatedContextMenu", "RecentlyUpdatedContextMenu", 13, 5, 1, 0),
    ("collageNodeMenuSingle", "CollageContextMenus", 13, 0, 2, 0),
    ("collageNodeMenuGroup", "CollageContextMenus", 8, 0, 2, 0),
    ("collageCanvasMenu", "CollageContextMenus", 4, 0, 0, 0),
    ("textFieldContextMenu", "TextFieldContextMenu", 7, 2, 0, 0),
    ("hierFolderContextMenu", "FolderHierarchyView", 5, 1, 0, 0),
    ("importSourceChooseMenu", "ImportSourcePickerPanel", 2, 0, 0, 0),
    ("importSourceThumbMenu", "ImportSourcePreview", 4, 0, 0, 0),
    ("headerOnlineOptionsMenu", "LightboxHeaderButtons", 15, 5, 0, 0),
    ("configureButtonsContextMenu", "MainWindowCommands", 1, 0, 0, 0),
    ("propertiesPanelContextMenu", "PropertiesPanel", 2, 0, 0, 0),
    ("trayAddToMenu", "TrayScratchPanel", 4, 0, 0, 1),
];

fn fajta_neve(fajta: Fajta) -> &'static str {
    match fajta {
        Fajta::Fomenu => "fomenu",
        Fajta::Almenu => "almenu",
        Fajta::Parancs => "parancs",
        Fajta::Elvalaszto => "elvalaszto",
        Fajta::Dinamikus => "dinamikus",
    }
}

fn allapot_neve(allapot: Allapot) -> &'static str {
    match allapot {
        Allapot::Elo => "elo",
        Allapot::Helyfoglalo => "helyfoglalo",
        Allapot::Nyugdijazott => "nyugdijazott",
    }
}

fn jelzok(tetel: &Tetel) -> String {
    let mut jelek = Vec::new();
    if tetel.sajat {
        jelek.push("sajat");
    }
    if tetel.kapcsolhato {
        jelek.push("kapcsolhato");
    }
    jelek.join(",")
}

fn menu_sora(menu: &HelyiMenu) -> String {
    let mut mezok = vec![String::new(); 11];
    mezok[0] = "0".to_string();
    mezok[1] = "helyimenu".to_string();
    mezok[2] = menu.azonosito.to_string();
    mezok[10] = menu.forras.to_string();
    mezok.join("\t")
}

fn tetel_sora(hely: &Hely) -> String {
    let t = hely.tetel;
    [
        hely.szint.to_string(),
        fajta_neve(t.fajta).to_string(),
        t.azonosito.to_string(),
        t.angol.to_string(),
        t.magyar.to_string(),
        t.gyorsbillentyu.to_string(),
        t.magyar_gyorsbillentyu.to_string(),
        allapot_neve(t.allapot).to_string(),
        jelzok(t),
        t.feltetel.to_string(),
        hely.menu.forras.to_string(),
    ]
    .join("\t")
}

fn valtozat_sora(szint: usize, valtozat: &Valtozat) -> String {
    let mut mezok = vec![String::new(); 11];
    mezok[0] = szint.to_string();
    mezok[1] = "valtozat".to_string();
    mezok[3] = valtozat.angol.to_string();
    mezok[4] = valtozat.magyar.to_string();
    mezok[9] = valtozat.feltetel.to_string();
    mezok.join("\t")
}

/// A teljes tábla a kinyerő TSV-formátumában: menü, tételei, a tétel felirat-változatai.
fn tsv_sorok() -> Vec<String> {
    let mut sorok = vec![FEJLEC.to_string()];
    for menu in menuk() {
        sorok.push(menu_sora(menu));
        for hely in bejar()
            .iter()
            .filter(|hely| hely.menu.azonosito == menu.azonosito)
        {
            sorok.push(tetel_sora(hely));
            for valtozat in hely.tetel.valtozatok {
                sorok.push(valtozat_sora(hely.szint + 1, valtozat));
            }
        }
    }
    sorok
}

fn elso_elteres(tenyleges: &[String], elvart: &[&str]) -> Option<String> {
    for (sorszam, par) in tenyleges.iter().zip(elvart.iter()).enumerate() {
        if par.0 != par.1 {
            return Some(format!(
                "a(z) {}. sor eltér\n  tábla:   {:?}\n  kinyerő: {:?}",
                sorszam + 1,
                par.0,
                par.1
            ));
        }
    }
    if tenyleges.len() != elvart.len() {
        return Some(format!(
            "a sorok száma eltér: a tábla {}, a kinyerő {}",
            tenyleges.len(),
            elvart.len()
        ));
    }
    None
}

fn tetel_keres(azonosito: &str) -> Result<Hely, String> {
    keres(azonosito).ok_or_else(|| format!("hiányzik a(z) {azonosito} tétel"))
}

fn almenu_gyerekei(azonosito: &str) -> Result<Vec<&'static Tetel>, String> {
    Ok(tetel_keres(azonosito)?.tetel.gyerekek.iter().collect())
}

#[test]
fn a_tabla_egyezik_a_kinyero_kimenetevel() -> Result<(), String> {
    let elvart: Vec<&str> = KINYERES.lines().collect();
    match elso_elteres(&tsv_sorok(), &elvart) {
        Some(hiba) => Err(hiba),
        None => Ok(()),
    }
}

#[test]
fn a_kinyeres_fajlja_egysoros_rekordokbol_all_vissza_sortoresre_vegzodve() {
    assert!(
        KINYERES.ends_with('\n'),
        "a fájl végén sortörésnek kell állnia"
    );
    assert!(
        !KINYERES.contains('\r'),
        "a fájl nem tartalmazhat kocsivissza jelet"
    );
    for (sorszam, sor) in KINYERES.lines().enumerate() {
        assert_eq!(
            sor.split('\t').count(),
            FEJLEC.split('\t').count(),
            "a(z) {}. sor oszlopszáma hibás: {sor:?}",
            sorszam + 1
        );
    }
}

#[test]
fn a_huszonegy_helyi_menu_a_picasapy_sorrendjeben_all() {
    let tenyleges: Vec<(&str, &str)> = menuk()
        .iter()
        .map(|menu| (menu.azonosito, menu.forras))
        .collect();
    let elvart: Vec<(&str, &str)> = MENUK_ELVART
        .iter()
        .map(|(azonosito, forras, ..)| (*azonosito, *forras))
        .collect();
    assert_eq!(tenyleges, elvart);
}

#[test]
fn minden_menu_tartalmanak_szamai_egyeznek_a_qml_szamlalasaval() {
    for (azonosito, _, parancs, elvalaszto, almenu, dinamikus) in MENUK_ELVART {
        // az ötödik szám a főmenük száma: helyi menüben nem lehet
        let mut tenyleges = (0, 0, 0, 0, 0);
        for hely in bejar().iter().filter(|h| h.menu.azonosito == azonosito) {
            match hely.tetel.fajta {
                Fajta::Parancs => tenyleges.0 += 1,
                Fajta::Elvalaszto => tenyleges.1 += 1,
                Fajta::Almenu => tenyleges.2 += 1,
                Fajta::Dinamikus => tenyleges.3 += 1,
                Fajta::Fomenu => tenyleges.4 += 1,
            }
        }
        assert_eq!(
            tenyleges,
            (parancs, elvalaszto, almenu, dinamikus, 0),
            "{azonosito}: parancs, elválasztó, almenü, futásidejű csoport, főmenü"
        );
    }
}

#[test]
fn a_helyi_menuk_osszes_tetele_a_qml_szamlalasaval_egyezik() {
    let parancs: usize = MENUK_ELVART.iter().map(|m| m.2).sum();
    let elvalaszto: usize = MENUK_ELVART.iter().map(|m| m.3).sum();
    let almenu: usize = MENUK_ELVART.iter().map(|m| m.4).sum();
    let dinamikus: usize = MENUK_ELVART.iter().map(|m| m.5).sum();
    assert_eq!((parancs, elvalaszto, almenu, dinamikus), (206, 58, 15, 6));
    let parancsok = bejar()
        .iter()
        .filter(|hely| hely.tetel.fajta == Fajta::Parancs)
        .count();
    assert_eq!(parancsok, 206);
}

#[test]
fn a_fotomenu_elrejtes_tetele_a_kijelolessel_valtoztatja_a_feliratat() -> Result<(), String> {
    let elrejtes = tetel_keres("contextMenuHide")?.tetel;
    assert_eq!(elrejtes.angol, "Hide");
    let valtozatok: Vec<(&str, &str)> = elrejtes
        .valtozatok
        .iter()
        .map(|v| (v.feltetel, v.angol))
        .collect();
    assert_eq!(valtozatok, [("menu.hideChecked", "Unhide")]);
    Ok(())
}

#[test]
fn a_torles_billentyuje_a_fotomenuben_magyarul_a_nezoben_angolul_all() -> Result<(), String> {
    for azonosito in [
        "contextMenuDelete",
        "contextMenuRemoveFromAlbum",
        "contextMenuRemoveFromPeopleAlbum",
    ] {
        let tetel = tetel_keres(azonosito)?.tetel;
        assert_eq!(tetel.gyorsbillentyu, "Ctrl+Delete", "{azonosito}");
        assert_eq!(tetel.magyar_gyorsbillentyu, "Ctrl+Törlés", "{azonosito}");
    }
    // a néző menüje a billentyűt fordítatlanul írja ki: a PicasaPy mért viselkedése
    let nezo = tetel_keres("viewerMenuDelete")?.tetel;
    assert_eq!(nezo.angol, "Delete from Disk");
    assert_eq!(nezo.gyorsbillentyu, "Ctrl+Delete");
    assert_eq!(nezo.magyar_gyorsbillentyu, "");
    let valtozatok: Vec<(&str, &str)> = nezo
        .valtozatok
        .iter()
        .map(|v| (v.feltetel, v.angol))
        .collect();
    assert_eq!(valtozatok, [("menu.removesFromAlbum", "Remove from Album")]);
    Ok(())
}

#[test]
fn a_magyar_gyorsbillentyu_csak_ott_all_ahol_eltér_az_angoltol() {
    let eltero: BTreeSet<&str> = bejar()
        .iter()
        .filter(|hely| !hely.tetel.magyar_gyorsbillentyu.is_empty())
        .map(|hely| hely.tetel.azonosito)
        .collect();
    assert_eq!(
        eltero,
        BTreeSet::from([
            "contextMenuDelete",
            "contextMenuRemoveFromAlbum",
            "contextMenuRemoveFromPeopleAlbum"
        ])
    );
    for hely in bejar() {
        let t = hely.tetel;
        if !t.magyar_gyorsbillentyu.is_empty() {
            assert!(!t.gyorsbillentyu.is_empty(), "{}", t.azonosito);
            assert_ne!(
                t.magyar_gyorsbillentyu, t.gyorsbillentyu,
                "{}: a magyar billentyű csak eltérés esetén áll",
                t.azonosito
            );
        }
    }
}

#[test]
fn az_albumhoz_adas_almenu_az_albumokkal_kezd_es_uj_albummal_zar() -> Result<(), String> {
    let almenu = tetel_keres("contextMenuAddToAlbum")?.tetel;
    assert_eq!(almenu.fajta, Fajta::Almenu);
    let fajtak: Vec<Fajta> = almenu.gyerekek.iter().map(|g| g.fajta).collect();
    assert_eq!(
        fajtak,
        [
            Fajta::Dinamikus,
            Fajta::Elvalaszto,
            Fajta::Parancs,
            Fajta::Parancs,
            Fajta::Elvalaszto,
            Fajta::Parancs
        ]
    );
    assert_eq!(almenu.gyerekek[0].feltetel, "menu.albums");
    assert_eq!(almenu.gyerekek[1].feltetel, "menu.albums.length > 0");
    assert_eq!(almenu.gyerekek[2].angol, "Starred Photos");
    assert_eq!(almenu.gyerekek[2].magyar, "Csillagozott képek");
    assert_eq!(almenu.gyerekek[5].angol, "New Album...");
    Ok(())
}

#[test]
fn a_talca_albumhoz_adas_menujeben_a_futasideju_albumok_a_ket_kulonleges_sor_utan_allnak(
) -> Result<(), String> {
    // a QML-ben a `Instantiator` az első, de az `onObjectAdded` a `2 + index` helyre szúr be
    let menu = menuk()
        .iter()
        .find(|menu| menu.azonosito == "trayAddToMenu")
        .ok_or("hiányzik a tálca menüje")?;
    let sorrend: Vec<(Fajta, &str)> = menu
        .tetelek
        .iter()
        .map(|t| {
            let ismert = if t.fajta == Fajta::Dinamikus {
                ""
            } else {
                t.azonosito
            };
            (t.fajta, ismert)
        })
        .collect();
    assert_eq!(
        sorrend,
        [
            (Fajta::Parancs, "trayAddToScreensaverItem"),
            (Fajta::Parancs, "trayAddToStarredPhotosItem"),
            (Fajta::Dinamikus, ""),
            (Fajta::Parancs, "trayAddToNewAlbumItem"),
        ]
    );
    assert_eq!(menu.tetelek[2].gyerekek[0].azonosito, "trayAddToAlbumItem");
    Ok(())
}

#[test]
fn a_fotomenu_futasidoben_rejtett_almenui_a_kotott_feltetelt_viselik() -> Result<(), String> {
    let elvart = [
        (
            "contextMenuAddToPeopleAlbumMenu",
            "menu.personName !== \"\"",
        ),
        ("contextMenuLocateMenu", "menu._keresesAlmenu"),
        ("contextMenuOpenWithMenu", "!menu.nativeOpenWith"),
        ("viewerMenuLocateMenu", "menu._keresesAlmenu"),
    ];
    for (azonosito, feltetel) in elvart {
        let tetel = tetel_keres(azonosito)?.tetel;
        assert_eq!(tetel.fajta, Fajta::Almenu, "{azonosito}");
        assert_eq!(tetel.feltetel, feltetel, "{azonosito}");
    }
    Ok(())
}

#[test]
fn a_leszallitott_szolgaltatasok_nyugdijazottak_es_csak_egy_tetel_helyfoglalo() {
    let allapotok = |allapot: Allapot| -> BTreeSet<&str> {
        bejar()
            .iter()
            .filter(|hely| hely.tetel.allapot == allapot)
            .map(|hely| hely.tetel.azonosito)
            .collect()
    };
    assert_eq!(
        allapotok(Allapot::Nyugdijazott),
        BTreeSet::from([
            "contextMenuBlockUpload",
            "contextMenuUploadToWebAlbums",
            "albumMenuOnlineActions",
            "recentMenuUploadToGooglePhotos",
            "viewerMenuBlockUpload",
            "viewerMenuQuickUpload"
        ])
    );
    assert_eq!(
        allapotok(Allapot::Helyfoglalo),
        BTreeSet::from(["viewerMenuOpenWith"])
    );
}

#[test]
fn a_pipalhato_tetelek_a_mappalistaban_a_gyujtemeny_almenuben_es_a_szovegmezoben_vannak() {
    let kapcsolhatok: Vec<(&str, &str)> = bejar()
        .iter()
        .filter(|hely| hely.tetel.kapcsolhato)
        .map(|hely| (hely.menu.azonosito, hely.tetel.azonosito))
        .collect();
    assert_eq!(kapcsolhatok.len(), 22);
    let menuben = |menu: &str| kapcsolhatok.iter().filter(|(m, _)| *m == menu).count();
    assert_eq!(menuben("folderListContextMenu"), 14);
    assert_eq!(menuben("folderContextMenu"), 7);
    assert_eq!(menuben("textFieldContextMenu"), 1);
    assert!(bejar().iter().all(|hely| !hely.tetel.sajat));
}

#[test]
fn a_mappalista_menu_minden_parancsa_pipalhato() {
    for hely in bejar()
        .iter()
        .filter(|h| h.menu.azonosito == "folderListContextMenu" && h.tetel.fajta == Fajta::Parancs)
    {
        assert!(hely.tetel.kapcsolhato, "{}", hely.tetel.azonosito);
    }
}

#[test]
fn a_kollazs_menuk_ketszer_tartalmazzak_a_keret_es_az_igazitas_almenut() -> Result<(), String> {
    for menu in ["collageNodeMenuSingle", "collageNodeMenuGroup"] {
        let almenuk: Vec<(&str, usize)> = menuk()
            .iter()
            .find(|m| m.azonosito == menu)
            .ok_or("hiányzik a kollázs menü")?
            .tetelek
            .iter()
            .filter(|t| t.fajta == Fajta::Almenu)
            .map(|t| (t.angol, t.gyerekek.len()))
            .collect();
        assert_eq!(
            almenuk,
            [("Change Border", 3), ("Align Rotation", 4)],
            "{menu}"
        );
    }
    Ok(())
}

#[test]
fn a_nem_litera_feliratok_csak_a_futasidoben_kesz_tetelek() {
    let kulonosek: BTreeSet<&str> = bejar()
        .iter()
        .filter(|hely| hely.tetel.angol.starts_with('<'))
        .map(|hely| hely.tetel.azonosito)
        .collect();
    assert_eq!(
        kulonosek,
        BTreeSet::from([
            "contextMenuAddToAlbumItem",
            "contextMenuAddToPeopleAlbumItem",
            "contextMenuOpenWithApp",
            "folderContextMenuMoveToCollectionItem",
            "trayAddToAlbumItem",
            "viewerMenuAddToAlbumItem",
        ])
    );
}

#[test]
fn minden_futasideju_csoport_egy_sablont_es_egy_modellt_tartalmaz() {
    let mut csoportok = 0;
    for hely in bejar()
        .iter()
        .filter(|hely| hely.tetel.fajta == Fajta::Dinamikus)
    {
        csoportok += 1;
        assert!(!hely.tetel.feltetel.is_empty(), "{}", hely.tetel.azonosito);
        assert_eq!(hely.tetel.gyerekek.len(), 1, "{}", hely.tetel.azonosito);
        assert_eq!(hely.tetel.gyerekek[0].fajta, Fajta::Parancs);
    }
    assert_eq!(csoportok, 6);
}

#[test]
fn minden_literal_feliratnak_van_magyar_parja() {
    for hely in bejar() {
        let t = hely.tetel;
        if matches!(t.fajta, Fajta::Elvalaszto | Fajta::Dinamikus) {
            continue;
        }
        assert!(!t.angol.is_empty(), "{}: üres angol felirat", t.azonosito);
        assert!(!t.magyar.is_empty(), "{}: üres magyar felirat", t.azonosito);
    }
}

#[test]
fn az_azonositok_egyediek_a_teljes_helyi_menu_tablan() {
    let mut latott: BTreeMap<&str, usize> = BTreeMap::new();
    for hely in bejar() {
        if !hely.tetel.azonosito.is_empty() {
            *latott.entry(hely.tetel.azonosito).or_default() += 1;
        }
    }
    for menu in menuk() {
        *latott.entry(menu.azonosito).or_default() += 1;
    }
    let ismetlodok: Vec<&str> = latott
        .iter()
        .filter(|(_, darab)| **darab > 1)
        .map(|(azonosito, _)| *azonosito)
        .collect();
    assert!(
        ismetlodok.is_empty(),
        "ismétlődő azonosítók: {ismetlodok:?}"
    );
    assert!(
        bejar()
            .iter()
            .filter(|hely| hely.tetel.fajta != Fajta::Elvalaszto)
            .all(|hely| !hely.tetel.azonosito.is_empty()),
        "azonosító nélküli tétel"
    );
}

#[test]
fn a_feltetel_nelkuli_elvalaszto_nem_all_a_menu_szelen_es_nem_all_ketszer_egymas_utan() {
    let ellenoriz = |hely: &str, gyerekek: &[Tetel]| {
        let allando = |t: &Tetel| t.fajta == Fajta::Elvalaszto && t.feltetel.is_empty();
        assert!(
            !gyerekek.first().is_some_and(allando),
            "{hely}: elválasztóval kezdődik"
        );
        assert!(
            !gyerekek.last().is_some_and(allando),
            "{hely}: elválasztóval végződik"
        );
        for par in gyerekek.windows(2) {
            assert!(
                !(allando(&par[0]) && allando(&par[1])),
                "{hely}: két elválasztó egymás mellett"
            );
        }
    };
    for menu in menuk() {
        ellenoriz(menu.azonosito, menu.tetelek);
    }
    for hely in bejar() {
        if !hely.tetel.gyerekek.is_empty() {
            ellenoriz(hely.tetel.azonosito, hely.tetel.gyerekek);
        }
    }
}

#[test]
fn minden_felirat_valtozatnak_van_feltetele_es_felirata() {
    let mut valtozatok = 0;
    for hely in bejar() {
        for valtozat in hely.tetel.valtozatok {
            valtozatok += 1;
            assert!(
                !valtozat.feltetel.trim().is_empty(),
                "{}: feltétel nélküli változat: {valtozat:?}",
                hely.tetel.azonosito
            );
            assert!(
                !valtozat.angol.is_empty() && !valtozat.magyar.is_empty(),
                "{}: üres változatfelirat: {valtozat:?}",
                hely.tetel.azonosito
            );
        }
    }
    assert_eq!(valtozatok, 4, "a feltételes feliratok száma megváltozott");
}

#[test]
fn az_elvalasztonak_nincs_felirata_es_billentyuje() {
    for hely in bejar() {
        let t = hely.tetel;
        if t.fajta == Fajta::Elvalaszto {
            assert!(
                t.angol.is_empty() && t.magyar.is_empty() && t.gyorsbillentyu.is_empty(),
                "{}",
                t.azonosito
            );
            assert!(t.gyerekek.is_empty() && t.valtozatok.is_empty());
        }
    }
}

/// Egy testvércsoport: a tartó (menü vagy almenü) azonosítója és a közvetlen tételei.
type Csoport = (&'static str, &'static [Tetel]);

/// A testvértételek csoportjai: minden menü tételei, majd minden almenü gyerekei.
fn testver_csoportok() -> Vec<Csoport> {
    let mut csoportok: Vec<Csoport> = menuk()
        .iter()
        .map(|menu| (menu.azonosito, menu.tetelek))
        .collect();
    for hely in bejar() {
        if !hely.tetel.gyerekek.is_empty() {
            csoportok.push((hely.tetel.azonosito, hely.tetel.gyerekek));
        }
    }
    csoportok
}

#[test]
fn az_egy_billentyut_osztozo_testvertetelek_mind_feltetelhez_kotottek() {
    let mut osztott: BTreeMap<(&str, &str), Vec<&Tetel>> = BTreeMap::new();
    for (csoport, tetelek) in testver_csoportok() {
        for tetel in tetelek.iter().filter(|t| !t.gyorsbillentyu.is_empty()) {
            osztott
                .entry((csoport, tetel.gyorsbillentyu))
                .or_default()
                .push(tetel);
        }
    }
    osztott.retain(|_, tetelek| tetelek.len() > 1);
    for (kulcs, tetelek) in &osztott {
        for tetel in tetelek {
            assert!(
                !tetel.feltetel.is_empty(),
                "{kulcs:?}: a(z) {} feltétel nélkül osztozik a billentyűn",
                tetel.azonosito
            );
        }
    }
    // a fotómenüben a három törlés tétel ugyanazt a billentyűt viseli: egyszerre csak az látszik,
    // amelyik feltétele teljesül
    let osztozok: Vec<_> = osztott
        .iter()
        .map(|(kulcs, tetelek)| {
            let azonositok: Vec<&str> = tetelek.iter().map(|t| t.azonosito).collect();
            (*kulcs, azonositok)
        })
        .collect();
    assert_eq!(
        osztozok,
        [(
            ("photoContextMenu", "Ctrl+Delete"),
            vec![
                "contextMenuRemoveFromAlbum",
                "contextMenuRemoveFromPeopleAlbum",
                "contextMenuDelete"
            ]
        )]
    );
}

#[test]
fn a_kereses_azonosito_szerint_a_menu_es_a_tetel_helyet_adja() -> Result<(), String> {
    let hely = tetel_keres("textMenuCut")?;
    assert_eq!(hely.menu.azonosito, "textFieldContextMenu");
    assert_eq!(hely.szint, 1);
    assert_eq!(hely.tetel.angol, "Cut");
    assert!(keres("").is_none());
    assert!(keres("nincsilyentetel").is_none());
    let rendezes = almenu_gyerekei("folderMenuSortBy")?;
    assert_eq!(rendezes.len(), 6);
    Ok(())
}
