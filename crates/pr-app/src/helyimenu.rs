//! A helyi (jobb gombos és előugró) menük felület nélküli adatmodellje, a PicasaPy 21 helyi
//! menüje szerint.
//!
//! A modell csak adat: menük sorrendben, tételenként azonosító, angol és magyar felirat,
//! gyorsbillentyű (angolul és, ha eltér, magyarul), elválasztó, almenü és a feltételek (változó
//! felirat, feltételes megjelenés, futásidőben épülő tétel). A felület bekötése külön feladat.
//! A főmenüsor modellje a `menusor` modul; a tétel jelölései (`Fajta`, `Allapot`, `Valtozat`)
//! közösek.
//!
//! Az adatokat a `crates/pr-app/tests/helyimenu_kinyero.py` (a QML-elemzője a `menusor_qml.py`)
//! olvassa ki a PicasaPy QML fájljaiból és a `picasapy_hu.ts` fordításból. Forrás: PicasaPy main
//! `f344ecf32`; a munkafa gyökere a PICASAPY_ROOT környezeti változó. A kimenete bájtra
//! megegyezik a beágyazott `helyimenu_tabla.rs` táblával:
//!
//! ```sh
//! PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/helyimenu_kinyero.py | cmp - crates/pr-app/src/helyimenu_tabla.rs
//! PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/helyimenu_kinyero.py --tsv | cmp - crates/pr-app/tests/data/helyimenu_kinyeres.tsv
//! ```
//!
//! A táblát kézzel nem szerkesztjük: a forrás változásakor a kinyerőt futtatjuk újra.
//!
//! Mi tartozik ide: minden QML menü, amely nem a főmenüsor része (`Menu` vagy `PicasaMenu`
//! gyökérrel), a fájlon belüli `component` sablonok példányonként kibontva. Mi nem: a
//! `MainPhotoContextMenu` (a `PhotoContextMenu` példánya, saját tétele nincs), a
//! `FolderPaneMenus` és a `PhotoViewerContextActions` (menüket befogadó tartók) és a
//! `CollageFormatMenu` (legördülő választólista, nem `Menu`).

pub use crate::menusor::{Allapot, Fajta, Valtozat};

#[path = "helyimenu_tabla.rs"]
mod tabla;

/// Egy helyi menü tétele. A felirat a QML `qsTr` szövege a `&` gyorsbetűvel együtt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tetel {
    /// A QML `objectName`, annak híján az `id`, végül a felirat szlugja (a funkcióleltár
    /// azonosítóképzése szerint; ismétlődéskor `~2`, `~3` utótaggal). Elválasztónak csak akkor
    /// van, ha a QML nevet adott neki.
    pub azonosito: &'static str,
    pub fajta: Fajta,
    /// Az alap (feltétel nélküli) angol felirat; a `qsTr` szövege, `&`-val.
    pub angol: &'static str,
    /// Az alap magyar felirat a `picasapy_hu.ts` fordításából.
    pub magyar: &'static str,
    /// A felirat mellett látszó billentyű, például `Ctrl+Enter`; üres, ha nincs.
    pub gyorsbillentyu: &'static str,
    /// A magyar felületen látszó billentyű, ha a PicasaPy lefordítja (például `Ctrl+Törlés`);
    /// üres, ha megegyezik az angollal.
    pub magyar_gyorsbillentyu: &'static str,
    pub allapot: Allapot,
    /// A PicasaPy saját parancsa, az eredeti Picasában nem létezett.
    pub sajat: bool,
    /// Pipálható tétel (QML `checkable`).
    pub kapcsolhato: bool,
    /// Feltétel (a QML-kifejezés szó szerint), amelyhez a tétel megjelenése vagy a csoport léte
    /// kötött; üres, ha mindig látszik. Futásidőben épülő csoportnál a modell kifejezése.
    pub feltetel: &'static str,
    /// A felirat feltételes változatai; sorrendben kell kiértékelni, az első egyező nyer.
    pub valtozatok: &'static [Valtozat],
    pub gyerekek: &'static [Tetel],
}

/// A tábla közös alapértéke; a generált sorok ebből indulnak.
pub const ALAP: Tetel = Tetel {
    azonosito: "",
    fajta: Fajta::Parancs,
    angol: "",
    magyar: "",
    gyorsbillentyu: "",
    magyar_gyorsbillentyu: "",
    allapot: Allapot::Elo,
    sajat: false,
    kapcsolhato: false,
    feltetel: "",
    valtozatok: &[],
    gyerekek: &[],
};

/// Csoporthatár.
pub const ELVALASZTO: Tetel = Tetel {
    fajta: Fajta::Elvalaszto,
    ..ALAP
};

/// Egy helyi menü: a QML gyökérelemének azonosítója és fájlja, majd a tételei sorrendben.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelyiMenu {
    /// A QML `objectName` (annak híján az `id`).
    pub azonosito: &'static str,
    /// A QML fájl törzse (például `PhotoContextMenu`), ahol a menü definiálva van.
    pub forras: &'static str,
    pub tetelek: &'static [Tetel],
}

/// Azok a tételek (azonosító szerint), amelyeknek a parancsát a PicaRust már végrehajtja
/// (`menusor_felulet::tetel_parancsa`):
///
/// - a kép menüjének View and Edit tétele a nézőben nyitja a képet, mint a dupla kattintás;
/// - a kép menüjének Move to New Folder tétele az „Áthelyezés új mappába” ablakot nyitja (#548);
/// - a kép menüjének Open With tételei a társított programmal, a saját választóval, illetve
///   Windowson a regisztrált programmal, illetve a rendszer párbeszédével nyitják meg a képet
///   (`megnyitas_ezzel_felulet`);
/// - a mappa menüjének három kijelölési tétele a rács kijelölésmodelljét használja;
/// - a mappa „Áthelyezés gyűjteménybe” tételei és az Új gyűjtemény, valamint a saját gyűjtemény
///   fejlécének átnevezése és eltávolítása a mappák `.picasa.ini` besorolását írja
///   (`oldalsav_felulet_gyujtemenyek`, #904); a Rejtett mappákba helyezés nincs bekötve;
/// - a kép és a néző menüjének Visszaállítás tétele a mentett kép visszaállító kérdését nyitja
///   (`mentes_eredeti_felulet_vissza`, #873);
/// - a kép és a néző menüjének Tulajdonságok tétele a jobb oldali panelt nyitja vagy zárja
///   (`tulajdonsag_felulet`, #905);
/// - a kép és a néző menüjének Teljes elérési út másolása tétele a kép útját teszi a
///   vágólapra (#988);
/// - a kép, a mappa és a fanézet köztes mappájának Keresés a lemezen tétele a rendszer
///   fájlkezelőjét nyitja meg (`lemezen_megkeres_felulet`);
/// - a kép és a néző menüjének Fájl megnyitása tétele a társított programmal nyitja meg
///   a képet, a Keresés almenüje a megőrzött eredetivel együtt jelenik meg, a
///   Keresés a Picasában tétel a kép valódi mappájára ugrik (#1000);
/// - a kép és a néző menüjének forgatás és Csillagozott képek tétele a kijelölt, illetve a nézett
///   képre hat (`csoportos_jelek`, #987);
/// - a nézőmenü Back to Library tétele a könyvtárba visz vissza, mint az Esc billentyű az
///   `ui/app.slint` `key-pressed` kezelőjében (`root.vissza()`, a `felulet.rs` `on_vissza`
///   hívása). A nézőmenü maga még nincs bekötve (a #357 a rácsot és az oldalsávot köti be);
/// - a Tulajdonságok panel menüjének dátum tétele a meglévő dátum párbeszédet nyitja, a
///   kulcsszavak tétele a felület elkészültéig szürke (#972);
/// - az albumsor és a Legutóbb frissítve sor menüje (#971): kijelölés, leírás, rendezés,
///   névcímkék, indexkép-frissítés és az album törlése (`albummenu_felulet`); a Legutóbb
///   frissítve soron a leírás, a rendezés és a névcímkék a PicasaPy-hoz hasonlóan hatástalanok;
/// - a szövegmező menüjének hat tétele a keresőmezőn és a Picasa-adatátvétel mappamezőjén a
///   mezőnek küldött billentyűvel hat (`szovegmenu_felulet`, #516). Az Automatikus kitöltés ezen a
///   két mezőn nem látszik, ezért nincs parancsa.
pub const MUKODO_TETELEK: &[&str] = &[
    "contextMenuOpen",
    "contextMenuAddToAlbumItem",
    "contextMenuAddToStarredPhotos",
    "contextMenuNewAlbum",
    "contextMenuRemoveFromAlbum",
    "contextMenuRotateRight",
    "contextMenuRotateLeft",
    "contextMenuUndoAllEdits",
    "contextMenuMove",
    "contextMenuSplitFolder",
    "contextMenuOpenFile",
    "contextMenuOpenWithApp",
    "contextMenuOpenWithChoose",
    "contextMenuOpenWithNative",
    "contextMenuSave",
    "contextMenuRevert",
    "contextMenuLocate",
    "contextMenuLocateFile",
    "contextMenuLocateOriginal",
    "contextMenuLocateInPicasa",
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
    "folderMenuExportAsHtml",
    "folderMenuAddNameTags",
    "albumMenuDelete",
    "albumMenuEditDescription",
    "albumMenuAddNameTags",
    "albumMenuSelectAll",
    "albumMenuClearSelection",
    "albumMenuInvertSelection",
    "albumMenuRefreshThumbnails",
    "albumMenuSortByDate",
    "albumMenuSortByName",
    "albumMenuSortBySize",
    "albumMenuSortReverse",
    "albumMenuExportAsHtml",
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
    "viewerMenuAddToAlbumItem",
    "viewerMenuAddToStarredPhotos",
    "viewerMenuNewAlbum",
    "viewerMenuRotateRight",
    "viewerMenuRotateLeft",
    "viewerMenuUndoAllEdits",
    "viewerMenuOpenFile",
    "viewerMenuSave",
    "viewerMenuRevert",
    "viewerMenuLocate",
    "viewerMenuLocateFile",
    "viewerMenuLocateOriginal",
    "viewerMenuDelete",
    "viewerMenuCopyFullPath",
    "viewerMenuProperties",
    "recentMenuEditDescription",
    "recentMenuSelectAll",
    "recentMenuClearSelection",
    "recentMenuInvertSelection",
    "recentMenuRefreshThumbnails",
    "recentMenuSortByDate",
    "recentMenuSortByName",
    "recentMenuSortBySize",
    "recentMenuSortReverse",
    "recentMenuExportAsHtml",
    "recentMenuAddNameTags",
    "textMenuUndo",
    "textMenuCut",
    "textMenuCopy",
    "textMenuPaste",
    "textMenuDelete",
    "textMenuSelectAll",
    "hierMenuExpandAll",
    "hierMenuCollapseAll",
    "hierMenuLocateOnDisk",
    "hierMenuRemoveFromPicasa",
    "hierMenuMoveFolder",
    "propertiesMenuAdjustTimestamp",
    "trayAddToStarredPhotosItem",
    "trayAddToAlbumItem",
    "trayAddToNewAlbumItem",
];

/// Végrehajtja-e már a PicaRust ezt a tételt.
pub fn mukodik(tetel: &Tetel) -> bool {
    MUKODO_TETELEK.contains(&tetel.azonosito)
}

/// Egy menüelem a bejárásban: a menü és a hely a fában.
#[derive(Debug, Clone, Copy)]
pub struct Hely {
    pub menu: &'static HelyiMenu,
    pub tetel: &'static Tetel,
    /// 1 a menü tételei, 2 az almenü tételei, és így tovább (a 0 a menü maga).
    pub szint: usize,
}

/// A helyi menük a kinyerő sorrendjében (a PicasaPy menüsorrendje, fájlonként forrásrendben).
pub fn menuk() -> &'static [HelyiMenu] {
    tabla::MENUK
}

/// A teljes fa mélységi, sorrendtartó bejárása menükként: a szülő megelőzi a gyerekeit.
pub fn bejar() -> Vec<Hely> {
    let mut vegeredmeny = Vec::new();
    for menu in menuk() {
        let mut verem: Vec<Hely> = menu
            .tetelek
            .iter()
            .rev()
            .map(|tetel| Hely {
                menu,
                tetel,
                szint: 1,
            })
            .collect();
        while let Some(hely) = verem.pop() {
            vegeredmeny.push(hely);
            for gyerek in hely.tetel.gyerekek.iter().rev() {
                verem.push(Hely {
                    menu,
                    tetel: gyerek,
                    szint: hely.szint + 1,
                });
            }
        }
    }
    vegeredmeny
}

/// A tétel keresése azonosító szerint; az azonosítók egyediek a teljes helyi menü táblán.
pub fn keres(azonosito: &str) -> Option<Hely> {
    if azonosito.is_empty() {
        return None;
    }
    bejar()
        .into_iter()
        .find(|hely| hely.tetel.azonosito == azonosito)
}

#[cfg(test)]
#[path = "helyimenu_leltar_tesztek.rs"]
mod leltar_tesztek;
#[cfg(test)]
#[path = "helyimenu_tesztek.rs"]
mod tesztek;
