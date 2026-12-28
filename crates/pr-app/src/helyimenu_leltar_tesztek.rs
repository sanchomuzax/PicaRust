//! A helyi menük modelljének összevetése a funkcióleltárral, és a működő tételek tesztje.
//!
//! A funkcióleltár (`docs/leltar/funkcioleltar.csv`) a PicasaPy QML-jéből külön, a kinyerőtől
//! független úton készült: azonosítóit a QML `objectName`, `id` és a felirat szlugja adja. A
//! leltár csak a `MenuItem`, a `PicasaMenuItem` és a `Menu` típusú elemeket sorolja; a
//! `PicasaMenu` almenüket és az elválasztókat nem, ezért az összevetés a parancsokra és a
//! `Menu` típusú sorokra szól.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

const FUNKCIOLELTAR: &str = include_str!("../../../docs/leltar/funkcioleltar.csv");
const NEZET_KOD: &str = include_str!("../ui/app.slint");
const FELULET_KOD: &str = include_str!("felulet.rs");
const NEZO_FELULET_KOD: &str = include_str!("nezo_felulet.rs");

/// A 19 QML fájl, amelyben helyi menü van (a fájlok listája a QML-ből, a kinyerőtől függetlenül
/// mérve: minden fájl, amely `Menu`, `PicasaMenu` vagy `MenuItem` elemet tartalmaz, és nem
/// főmenüsor vagy alapelem).
const HELYI_FORRASOK: [&str; 19] = [
    "PhotoContextMenu",
    "FolderContextMenu",
    "FolderListContextMenu",
    "AlbumContextMenu",
    "PeopleAlbumContextMenu",
    "CollectionContextMenu",
    "TagContextMenu",
    "TrayContextMenu",
    "ViewerContextMenu",
    "RecentlyUpdatedContextMenu",
    "CollageContextMenus",
    "TextFieldContextMenu",
    "FolderHierarchyView",
    "ImportSourcePickerPanel",
    "ImportSourcePreview",
    "LightboxHeaderButtons",
    "MainWindowCommands",
    "PropertiesPanel",
    "TrayScratchPanel",
];

/// A kollázs menüinek közös almenüsablonja (`component BorderSubmenu` és `RotationSubmenu`)
/// kétszer áll a menükben, a leltár viszont egyszer sorolja. A második példány tételeinek
/// azonosítóját a leltár azonosítóképzése `~2` utótaggal különbözteti meg.
const KOMPONENS_MASODPELDANYOK: [&str; 7] = [
    "none~2",
    "white-border~2",
    "instant-camera~2",
    "0-degrees~2",
    "90-degrees~2",
    "180-degrees~2",
    "270-degrees~2",
];

/// Egy CSV mező-táblázata; az idézőjeles mezők vesszőt és `""` párt is tartalmazhatnak.
fn csv_rekordok(szoveg: &str) -> Vec<Vec<String>> {
    let mut rekordok = Vec::new();
    let mut rekord = Vec::new();
    let mut mezo = String::new();
    let mut idezojelben = false;
    let mut karakterek = szoveg.chars().peekable();
    while let Some(c) = karakterek.next() {
        match (c, idezojelben) {
            ('"', true) => {
                if karakterek.peek() == Some(&'"') {
                    mezo.push('"');
                    karakterek.next();
                } else {
                    idezojelben = false;
                }
            }
            ('"', false) => idezojelben = true,
            (',', false) => rekord.push(std::mem::take(&mut mezo)),
            ('\n', false) => {
                rekord.push(std::mem::take(&mut mezo));
                rekordok.push(std::mem::take(&mut rekord));
            }
            ('\r', false) => {}
            (egyeb, _) => mezo.push(egyeb),
        }
    }
    if !mezo.is_empty() || !rekord.is_empty() {
        rekord.push(mezo);
        rekordok.push(rekord);
    }
    rekordok
}

/// A funkcióleltár egy sora: azonosító, típus, név.
struct LeltarSor {
    azonosito: String,
    tipus: String,
    nev: String,
}

fn leltar_sorok() -> Vec<LeltarSor> {
    csv_rekordok(FUNKCIOLELTAR)
        .into_iter()
        .skip(1)
        .filter(|rekord| rekord.len() >= 4)
        .map(|rekord| LeltarSor {
            azonosito: rekord[0].clone(),
            tipus: rekord[2].clone(),
            nev: rekord[3].clone(),
        })
        .collect()
}

fn helyi_forrasok() -> BTreeSet<&'static str> {
    HELYI_FORRASOK.into_iter().collect()
}

/// `<fajta>:<forrás>:<kulcs>` -> (fajta, forrás, kulcs), a `billentyu:` előtag nélkül.
fn leltar_kulcs(azonosito: &str) -> Option<(&str, &str, &str)> {
    let mut reszek = azonosito.splitn(3, ':');
    Some((reszek.next()?, reszek.next()?, reszek.next()?))
}

/// A leltár parancssorai a helyi menük fájljaiból: (forrás, kulcs).
fn leltar_parancsok() -> BTreeSet<(String, String)> {
    let forrasok = helyi_forrasok();
    leltar_sorok()
        .into_iter()
        .filter(|sor| sor.tipus == "menu")
        .filter_map(|sor| {
            let (fajta, forras, kulcs) = leltar_kulcs(&sor.azonosito)?;
            (matches!(fajta, "menuitem" | "picasamenuitem") && forrasok.contains(forras))
                .then(|| (forras.to_string(), kulcs.to_string()))
        })
        .collect()
}

fn modell_parancsok() -> BTreeSet<(String, String)> {
    bejar()
        .into_iter()
        .filter(|hely| hely.tetel.fajta == Fajta::Parancs)
        .map(|hely| {
            (
                hely.menu.forras.to_string(),
                hely.tetel.azonosito.to_string(),
            )
        })
        .collect()
}

#[test]
fn a_funkcioleltar_minden_helyi_menu_parancsa_megvan_a_modellben() {
    let leltar = leltar_parancsok();
    assert_eq!(
        leltar.len(),
        199,
        "a leltár helyi parancssorai megváltoztak"
    );
    let modell = modell_parancsok();
    let hianyzik: Vec<String> = leltar
        .iter()
        .filter(|kulcs| !modell.contains(*kulcs))
        .map(|(forras, kulcs)| format!("{forras}:{kulcs}"))
        .collect();
    assert!(hianyzik.is_empty(), "a modellből hiányzik: {hianyzik:#?}");
}

#[test]
fn a_modell_minden_parancsa_szerepel_a_funkcioleltarban_a_kollazs_sablon_masodik_peldanyai_nelkul()
{
    let leltar = leltar_parancsok();
    let tobblet: BTreeSet<String> = modell_parancsok()
        .into_iter()
        .filter(|kulcs| !leltar.contains(kulcs))
        .map(|(forras, kulcs)| {
            assert_eq!(forras, "CollageContextMenus", "{kulcs}");
            kulcs
        })
        .collect();
    let vart: BTreeSet<String> = KOMPONENS_MASODPELDANYOK
        .iter()
        .map(|kulcs| kulcs.to_string())
        .collect();
    assert_eq!(tobblet, vart);
}

#[test]
fn a_leltar_almenu_sorai_megvannak_a_modellben() {
    let forrasok = helyi_forrasok();
    let sorok: Vec<(String, String)> = leltar_sorok()
        .into_iter()
        .filter(|sor| sor.tipus == "menu")
        .filter_map(|sor| {
            let (fajta, forras, _) = leltar_kulcs(&sor.azonosito)?;
            (fajta == "menu" && forrasok.contains(forras))
                .then(|| (forras.to_string(), sor.nev.clone()))
        })
        .collect();
    assert_eq!(
        sorok
            .iter()
            .map(|(_, nev)| nev.as_str())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "Align Rotation",
            "Change Border",
            "configureButtonsContextMenu"
        ])
    );
    for (forras, nev) in sorok {
        let almenuben = bejar().iter().any(|hely| {
            hely.menu.forras == forras
                && hely.tetel.fajta == Fajta::Almenu
                && hely.tetel.angol.replace('&', "") == nev
        });
        let gyokerben = menuk()
            .iter()
            .any(|menu| menu.forras == forras && menu.azonosito == nev);
        assert!(almenuben || gyokerben, "{forras}: {nev}");
    }
}

#[test]
fn a_leltar_billentyusorai_egyeznek_a_modell_gyorsbillentyuivel() {
    let forrasok = helyi_forrasok();
    let mut modell: BTreeMap<(String, String), &str> = BTreeMap::new();
    for hely in bejar() {
        if hely.tetel.fajta == Fajta::Parancs {
            modell.insert(
                (
                    hely.menu.forras.to_string(),
                    hely.tetel.azonosito.to_string(),
                ),
                hely.tetel.gyorsbillentyu,
            );
        }
    }
    let mut leltar: BTreeMap<(String, String), String> = BTreeMap::new();
    for sor in leltar_sorok()
        .into_iter()
        .filter(|sor| sor.tipus == "billentyu")
    {
        let Some(ures) = sor.azonosito.strip_prefix("billentyu:") else {
            continue;
        };
        let Some((fajta, forras, kulcs)) = leltar_kulcs(ures) else {
            continue;
        };
        if !matches!(fajta, "menuitem" | "picasamenuitem") || !forrasok.contains(forras) {
            continue;
        }
        let billentyu = sor.nev.rsplit(": ").next().unwrap_or_default().to_string();
        leltar.insert((forras.to_string(), kulcs.to_string()), billentyu);
    }
    assert!(
        leltar.len() >= 20,
        "a leltár billentyűsorai nem olvashatók: {}",
        leltar.len()
    );
    let eltero: Vec<String> = leltar
        .iter()
        .filter(|(kulcs, billentyu)| modell.get(*kulcs) != Some(&billentyu.as_str()))
        .map(|((forras, kulcs), billentyu)| {
            format!(
                "{forras}:{kulcs}: leltár {billentyu:?}, modell {:?}",
                modell.get(&(forras.clone(), kulcs.clone()))
            )
        })
        .collect();
    assert!(eltero.is_empty(), "{eltero:#?}");
    // a modell többlete: a leltár szöveges elemzője nem látja ezeket a billentyűket. A négy
    // törlés tételnél a felirat nem szó szerinti (változó felirat, számított billentyű); a
    // `viewerMenuSave` billentyűjét a QML szó szerinti tabulátorjellel írja (`"<TAB>Ctrl+S"`),
    // a többi tétel `\t` kivezetéssel, és a leltár csak az utóbbit ismeri fel. Mindegyik
    // billentyű valódi: a PicasaPy menüjében látszik.
    let tobblet: BTreeSet<&str> = modell
        .iter()
        .filter(|(kulcs, billentyu)| !billentyu.is_empty() && !leltar.contains_key(*kulcs))
        .map(|((_, kulcs), _)| kulcs.as_str())
        .collect();
    assert_eq!(
        tobblet,
        BTreeSet::from([
            "contextMenuDelete",
            "contextMenuRemoveFromAlbum",
            "contextMenuRemoveFromPeopleAlbum",
            "viewerMenuDelete",
            "viewerMenuSave",
        ])
    );
}

#[test]
fn ma_a_kep_megnyitasa_es_a_konyvtarba_visszalepes_tartozik_mukodo_kodhoz() {
    let mukodok: Vec<&str> = bejar()
        .iter()
        .filter(|hely| mukodik(hely.tetel))
        .map(|hely| hely.tetel.azonosito)
        .collect();
    assert_eq!(
        mukodok,
        [
            "contextMenuOpen",
            "contextMenuAddToStarredPhotos",
            "contextMenuRotateRight",
            "contextMenuRotateLeft",
            "contextMenuMove",
            "contextMenuOpenWithApp",
            "contextMenuOpenWithChoose",
            "contextMenuOpenWithNative",
            "contextMenuRevert",
            "contextMenuLocate",
            "contextMenuDelete",
            "contextMenuCopyFullPath",
            "contextMenuProperties",
            "folderMenuEditDescription",
            "folderMenuSelectAll",
            "folderMenuClearSelection",
            "folderMenuInvertSelection",
            "folderContextMenuMoveToCollectionBuiltin_ExportedPictures",
            "folderContextMenuMoveToCollectionBuiltin_Folders",
            "folderContextMenuMoveToCollectionBuiltin_HiddenFolders",
            "folderContextMenuMoveToCollectionBuiltin_OtherStuff",
            "folderContextMenuMoveToCollectionBuiltin_Projects",
            "folderContextMenuMoveToCollectionBuiltin_WebAlbums",
            "folderContextMenuNewCollection",
            "folderMenuRefreshThumbnails",
            "folderMenuSortByName",
            "folderMenuSortByDate",
            "folderMenuSortBySize",
            "folderMenuSortByColor",
            "folderMenuSortByPriority",
            "folderMenuSortReverse",
            "folderMenuHideFolder",
            "folderMenuLocate",
            "folderMenuRemoveFromPicasa",
            "folderMenuMoveFolder",
            "folderMenuDeleteFolder",
            "collectionMenuRename",
            "collectionMenuRemove",
            "collectionMenuPassword",
            "trayMenuViewAndEdit",
            "trayMenuKeepSelection",
            "trayMenuRemoveSelection",
            "trayMenuRotateRight",
            "trayMenuRotateLeft",
            "trayMenuLocate",
            "trayMenuProperties",
            "viewerMenuBackToLibrary",
            "viewerMenuAddToStarredPhotos",
            "viewerMenuRotateRight",
            "viewerMenuRotateLeft",
            "viewerMenuRevert",
            "viewerMenuDelete",
            "viewerMenuCopyFullPath",
            "viewerMenuProperties",
            "textMenuUndo",
            "textMenuCut",
            "textMenuCopy",
            "textMenuPaste",
            "textMenuDelete",
            "textMenuSelectAll",
            "hierMenuLocateOnDisk",
            "hierMenuRemoveFromPicasa",
            "hierMenuMoveFolder",
            "propertiesMenuAdjustTimestamp",
            "trayAddToStarredPhotosItem",
            "trayAddToAlbumItem",
            "trayAddToNewAlbumItem"
        ]
    );
    assert_eq!(
        MUKODO_TETELEK,
        [
            "contextMenuOpen",
            "contextMenuAddToStarredPhotos",
            "contextMenuRotateRight",
            "contextMenuRotateLeft",
            "contextMenuMove",
            "contextMenuOpenWithApp",
            "contextMenuOpenWithChoose",
            "contextMenuOpenWithNative",
            "contextMenuRevert",
            "contextMenuLocate",
            "contextMenuDelete",
            "contextMenuCopyFullPath",
            "contextMenuProperties",
            "folderMenuEditDescription",
            "folderMenuSelectAll",
            "folderMenuClearSelection",
            "folderMenuInvertSelection",
            "folderContextMenuMoveToCollectionBuiltin_ExportedPictures",
            "folderContextMenuMoveToCollectionBuiltin_Folders",
            "folderContextMenuMoveToCollectionBuiltin_HiddenFolders",
            "folderContextMenuMoveToCollectionBuiltin_OtherStuff",
            "folderContextMenuMoveToCollectionBuiltin_Projects",
            "folderContextMenuMoveToCollectionBuiltin_WebAlbums",
            "folderContextMenuNewCollection",
            "folderMenuRefreshThumbnails",
            "folderMenuSortByName",
            "folderMenuSortByDate",
            "folderMenuSortBySize",
            "folderMenuSortByColor",
            "folderMenuSortByPriority",
            "folderMenuSortReverse",
            "folderMenuHideFolder",
            "folderMenuLocate",
            "folderMenuRemoveFromPicasa",
            "folderMenuMoveFolder",
            "folderMenuDeleteFolder",
            "collectionMenuRename",
            "collectionMenuRemove",
            "collectionMenuPassword",
            "trayMenuViewAndEdit",
            "trayMenuKeepSelection",
            "trayMenuRemoveSelection",
            "trayMenuRotateRight",
            "trayMenuRotateLeft",
            "trayMenuLocate",
            "trayMenuProperties",
            "viewerMenuBackToLibrary",
            "viewerMenuAddToStarredPhotos",
            "viewerMenuRotateRight",
            "viewerMenuRotateLeft",
            "viewerMenuRevert",
            "viewerMenuDelete",
            "viewerMenuCopyFullPath",
            "viewerMenuProperties",
            "textMenuUndo",
            "textMenuCut",
            "textMenuCopy",
            "textMenuPaste",
            "textMenuDelete",
            "textMenuSelectAll",
            "hierMenuLocateOnDisk",
            "hierMenuRemoveFromPicasa",
            "hierMenuMoveFolder",
            "propertiesMenuAdjustTimestamp",
            "trayAddToStarredPhotosItem",
            "trayAddToAlbumItem",
            "trayAddToNewAlbumItem"
        ]
    );
    // a nézőmenü tétele ugyanazt a parancsot hívja, mint az Esc billentyű (`viewer.kerBezaras()`)
    let tetel = keres("viewerMenuBackToLibrary").map(|hely| hely.tetel);
    assert_eq!(tetel.map(|t| t.gyorsbillentyu), Some("Esc"));
    // a parancs a pr-app forrásában: Esc a nézőben, `vissza()`, a felület hívja a kezelőt
    assert!(
        NEZET_KOD.contains("Key.Escape"),
        "az app.slint nem kezeli az Esc billentyűt"
    );
    assert!(
        NEZET_KOD.contains("root.vissza()"),
        "az app.slint nem hívja a vissza() kezelőt"
    );
    assert!(
        FELULET_KOD.contains("nezo_felulet::bekot_visszahivasok("),
        "a felulet.rs nem köti be a néző kezelőit"
    );
    assert!(
        NEZO_FELULET_KOD.contains("app.on_vissza("),
        "a nezo_felulet.rs nem köti be a vissza() kezelőt"
    );
}

#[test]
fn a_mukodo_tetelek_listaja_csak_letezo_parancsot_nevez() {
    for azonosito in MUKODO_TETELEK {
        let hely = keres(azonosito);
        assert!(hely.is_some(), "ismeretlen azonosító: {azonosito}");
        assert_eq!(hely.map(|h| h.tetel.fajta), Some(Fajta::Parancs));
    }
}
