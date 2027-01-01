//! A főmenüsor felület nélküli adatmodellje, a PicasaPy nyolc főmenüje szerint.
//!
//! A modell csak adat: menük sorrendben, tételenként azonosító, angol és magyar felirat,
//! gyorsbillentyű, elválasztó, almenü és a feltételek (változó felirat, feltételes
//! megjelenés, futásidőben épülő tétel). A felület (Slint) bekötése külön feladat.
//!
//! Az adatokat a `crates/pr-app/tests/menusor_kinyero.py` (a QML-elemzője a
//! `menusor_qml.py`) olvassa ki a PicasaPy `Picasa*Menu.qml` fájljaiból és a `picasapy_hu.ts`
//! fordításból. Forrás: PicasaPy main `f344ecf32`; a munkafa gyökere a PICASAPY_ROOT
//! környezeti változó. A kimenete bájtra megegyezik a beágyazott `menusor_tabla.rs` táblával:
//!
//! ```sh
//! PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/menusor_kinyero.py | cmp - crates/pr-app/src/menusor_tabla.rs
//! PICASAPY_ROOT=/ut/a/PicasaPy python3 -B crates/pr-app/tests/menusor_kinyero.py --tsv | cmp - crates/pr-app/tests/data/menusor_kinyeres.tsv
//! ```
//!
//! A táblát kézzel nem szerkesztjük: a forrás változásakor a kinyerőt futtatjuk újra.

#[path = "menusor_tabla.rs"]
mod tabla;

/// A menüelem fajtája.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fajta {
    /// A menüsor egy menüje (Fájl, Szerkesztés, ...).
    Fomenu,
    /// Almenü: saját tételei vannak, a `gyerekek` listában.
    Almenu,
    /// Végrehajtható parancs (QML `MenuItem` vagy `PicasaMenuItem`).
    Parancs,
    /// Csoporthatár (QML `MenuSeparator`).
    Elvalaszto,
    /// Futásidőben épülő tételcsoport (QML `Instantiator`); a `gyerekek` a sablon.
    Dinamikus,
}

/// A tétel állapota a PicasaPy QML-je szerint (a `PicasaMenuItem` jelölései).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allapot {
    /// Él: a PicasaPyban végrehajtódik.
    Elo,
    /// Helyfoglaló: a helye megvan, de a PicasaPyban sincs bekötve.
    Helyfoglalo,
    /// Nyugdíjazott: megszűnt szolgáltatás, véglegesen szürke.
    Nyugdijazott,
}

/// Feltételes felirat: ha a feltétel igaz, az alap felirat helyett ez látszik.
/// A változatokat sorrendben kell kiértékelni, az első egyező nyer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Valtozat {
    pub feltetel: &'static str,
    pub angol: &'static str,
    pub magyar: &'static str,
}

/// Egy menüelem. A felirat a QML `qsTr` szövege a `&` gyorsbetűvel együtt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tetel {
    /// A QML `objectName`, annak híján az `id`, végül a felirat szlugja (a funkcióleltár
    /// azonosítóképzése szerint). Elválasztónak üres.
    pub azonosito: &'static str,
    pub fajta: Fajta,
    /// Az alap (feltétel nélküli) angol felirat; a `qsTr` szövege, `&`-val.
    pub angol: &'static str,
    /// Az alap magyar felirat a `picasapy_hu.ts` fordításából.
    pub magyar: &'static str,
    /// A felirat mellett látszó billentyű, például `Ctrl+N`; üres, ha nincs.
    pub gyorsbillentyu: &'static str,
    pub allapot: Allapot,
    /// A PicasaPy saját parancsa, az eredeti Picasában nem létezett.
    pub sajat: bool,
    /// Pipálható tétel (QML `checkable`).
    pub kapcsolhato: bool,
    /// Feltétel, amelyhez a tétel megjelenése vagy a csoport léte kötött; üres, ha mindig látszik.
    pub feltetel: &'static str,
    /// A felirat feltételes változatai.
    pub valtozatok: &'static [Valtozat],
    /// A QML fájl törzse, ahol a menü kezdődik; csak a fájl gyökerén áll, egyébként üres.
    pub forras: &'static str,
    pub gyerekek: &'static [Tetel],
}

/// A tábla közös alapértéke; a generált sorok ebből indulnak.
pub const ALAP: Tetel = Tetel {
    azonosito: "",
    fajta: Fajta::Parancs,
    angol: "",
    magyar: "",
    gyorsbillentyu: "",
    allapot: Allapot::Elo,
    sajat: false,
    kapcsolhato: false,
    feltetel: "",
    valtozatok: &[],
    forras: "",
    gyerekek: &[],
};

/// Csoporthatár.
pub const ELVALASZTO: Tetel = Tetel {
    fajta: Fajta::Elvalaszto,
    ..ALAP
};

/// Azok a tételek (azonosító szerint), amelyeknek a parancsát a PicaRust már végrehajtja.
/// A parancsokat a `menusor_felulet.rs` osztja el: a Fájl ▸ Kilépés leállítja a programot, a
/// Nézet ▸ Library View pedig a nézőből visszavisz a könyvtárba, ugyanúgy, mint az Esc a
/// `ui/app.slint` `key-pressed` kezelőjében (`root.vissza()`, a `felulet.rs` `on_vissza`
/// hívása). A Szerkesztés menü kijelölési tételei a rács kijelölését módosítják, a Nézet ▸
/// Nézet ▸ Indexkép felirata öt tétele a rács feliratmódját állítja, a Mappanézet 13 tétele pedig
/// a bal oldalsáv nézetmenüjének műveletét hívja (`nezet-menu-valasztva`). Az Eszközök ▸ Import a
/// Picasából tétel megnyitja a régi Picasa adatainak párbeszédét. A Keresés a lemezen tételek a
/// rendszer fájlkezelőjét nyitják meg (`lemezen_megkeres_felulet`). A Fájl ▸ Fájl(ok)
/// megnyitása szerkesztőben a kijelölt képeket a rendszer társított programjának adja (#1000).
/// A Fájl ▸ Nyomtatás a kijelölt képek nyomtatási párbeszédét nyitja (#982).
/// A Nézet ▸ Kis és Normál indexképek a csúszka útján 96, illetve 144 képpontra állítja a rácsot.
/// A tesztek ehhez a forráshoz kötik a listát.
pub const MUKODO_TETELEK: &[&str] = &[
    "menuFileNewAlbum",
    "menuFileAddFolder",
    "menuFileImportFrom",
    "menuFileOpenInEditor",
    "menuFileMoveToNewFolder",
    "menuFileRename",
    "menuFileSave",
    "menuFileRevert",
    "menuFileSaveAs",
    "menuFileSaveCopy",
    "menuFileExport",
    "menuFileLocate",
    "menuFileDelete",
    "menuFilePrint",
    "menuFileEmail",
    "menuFileExit",
    "menuEditUndoPasteAllEffects",
    "menuEditUndoBatchEdit",
    "menuEditCut",
    "menuEditCopy",
    "menuEditPaste",
    "menuEditCopyEffects",
    "menuEditPasteEffects",
    "menuEditCopyText",
    "menuEditPasteText",
    "select-all",
    "select-starred",
    "menuEditInvertSelection",
    "c-lear-selection",
    "menuViewLibraryView",
    "menuViewSmallThumbnails",
    "menuViewNormalThumbnails",
    "menuViewEditView",
    "menuViewProperties",
    "menuViewSlideshow",
    "menuViewTimeline",
    "menuViewHidden",
    "menuViewThumbCaptionNone",
    "menuViewThumbCaptionFilename",
    "menuViewThumbCaptionCaption",
    "menuViewThumbCaptionTags",
    "menuViewThumbCaptionResolution",
    "menuViewFlatFolderView",
    "menuViewTreeView",
    "menuViewSortByDate",
    "menuViewSortByRecent",
    "menuViewSortBySize",
    "menuViewSortByName",
    "menuViewSortReverse",
    "menuViewShortcutDesktop",
    "menuViewShortcutMyDocuments",
    "menuViewShortcutMyPictures",
    "menuViewShortcutMyComputer",
    "menuViewAlbumThumbnails",
    "menuViewSimplifiedTreeView",
    "menuFolderEditDescription",
    "menuFolderSlideshow",
    "refresh-thumbnails",
    "menuFolderSortByDate",
    "menuFolderSortByName",
    "menuFolderSortBySize",
    "menuFolderSortByChanged",
    "menuFolderSortReverse",
    "menuFolderHide",
    "menuFolderShow",
    "menuFolderWebExport",
    "menuFolderLocate",
    "menuFolderRemoveFromPicasa",
    "menuFolderMove",
    "menuFolderDelete",
    "menuPictureViewAndEdit",
    "menuBatchRename",
    "menuBatchRotateRight",
    "menuBatchRotateLeft",
    "menuBatchAutoContrast",
    "menuBatchAutoColor",
    "menuBatchEnhance",
    "menuBatchSepia",
    "menuBatchSharpen",
    "menuBatchWarmify",
    "menuBatchFilmGrain",
    "menuBatchBlackWhite",
    "menuBatchAutoRedeye",
    "menuPictureShowText",
    "menuPictureHideText",
    "menuPictureUndoAllEdits",
    "menuPictureProperties",
    "menuCreateWallpaper",
    "menuCreatePoster",
    "menuToolsFolderManager",
    "menuToolsAdjustTimestamp",
    "menuToolsClearGeotag",
    "menuToolsPublishFtp",
    "menuToolsDedup",
    "menuToolsDedupManager",
    "menuToolsSearchRed",
    "menuToolsSearchOrange",
    "menuToolsSearchYellow",
    "menuToolsSearchGreen",
    "menuToolsSearchBlue",
    "menuToolsSearchPurple",
    "menuToolsSearchBlack",
    "menuToolsSaveSearch",
    "menuToolsCompactDatabase",
    "menuToolsOptions",
    "menuToolsImportFromPicasa",
];

impl Tetel {
    /// Végrehajtja-e már a PicaRust ezt a tételt.
    pub fn mukodik(&self) -> bool {
        MUKODO_TETELEK.contains(&self.azonosito)
    }
}

/// Egy menüelem a bejárásban: a hely a fában és a QML fájl, ahol a tétel él.
#[derive(Debug, Clone, Copy)]
pub struct Hely {
    pub tetel: &'static Tetel,
    /// 0 a főmenü, 1 a főmenü tételei, 2 az almenü tételei, és így tovább.
    pub szint: usize,
    /// A QML fájl törzse (például `PicasaFileMenu`), ahol a tétel definiálva van.
    pub forras: &'static str,
}

/// A menüsor menüi a PicasaPy sorrendjében.
pub fn fomenuk() -> &'static [Tetel] {
    tabla::FOMENUK
}

/// A teljes fa mélységi, sorrendtartó bejárása: a szülő megelőzi a gyerekeit.
pub fn bejar() -> Vec<Hely> {
    let mut vegeredmeny = Vec::new();
    let mut verem: Vec<Hely> = fomenuk()
        .iter()
        .rev()
        .map(|tetel| Hely {
            tetel,
            szint: 0,
            forras: tetel.forras,
        })
        .collect();
    while let Some(hely) = verem.pop() {
        vegeredmeny.push(hely);
        for gyerek in hely.tetel.gyerekek.iter().rev() {
            verem.push(Hely {
                tetel: gyerek,
                szint: hely.szint + 1,
                forras: if gyerek.forras.is_empty() {
                    hely.forras
                } else {
                    gyerek.forras
                },
            });
        }
    }
    vegeredmeny
}

/// A tétel keresése azonosító szerint; az azonosítók egyediek a teljes menüsoron.
pub fn keres(azonosito: &str) -> Option<&'static Tetel> {
    if azonosito.is_empty() {
        return None;
    }
    bejar()
        .into_iter()
        .map(|hely| hely.tetel)
        .find(|tetel| tetel.azonosito == azonosito)
}

#[cfg(test)]
#[path = "menusor_tesztek.rs"]
mod tesztek;
