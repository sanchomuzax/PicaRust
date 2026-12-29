//! A mappalista nézetmenüjének felület és lemez nélküli modellje (#324).
//!
//! A modell az eredeti Picasa `docs/specs/picasa-mappanezet.md` (35-305., az alapspec
//! helyesbítése, mert a `picasa-mappakezelo.md` a Mappakezelő ablakot írja le), a
//! `docs/specs/paritas-folyamat-7326.md` (2.1, 2.2, 3.1, 3.2, 4.) és a
//! `docs/specs/picasa-menu-parancsok-viselkedes.md` (36.3-36.5) leírását, valamint a
//! futtatott PicasaPy (`PicasaFolderViewMenu.qml`, `FolderListContextMenu.qml`,
//! `folder_hierarchy_controller.py`, `controller_folder_view_mixin.py`) viselkedését követi.
//!
//! Az egyszerűsített fanézet (`watched`) a spec szerint a két karakternél hosszabb
//! figyelt gyökerekre szűkít, mellettük az öt rendszermappával
//! (`picasa-mappanezet.md:109-117`, `246-305`); az egygyermekes köztes szinteket a
//! PicasaPy szerint vonja össze. A lapos sorrendezés a `pr_index::mappa_rendezes`
//! modulra, a mappafa a `crate::mappafa` modulra épül.

use pr_index::mappa_rendezes::{rendezett_mappa_sorok, MappaRendezesiSor};

use crate::mappafa::{self, HierNode, MappaBemenet};

/// A fanézet beállításkulcsa a PicasaPy `QSettings` tárolójában.
pub const KULCS_FA_NEZET: &str = "view/folderTreeView";
/// Az egyszerűsített fanézet beállításkulcsa (`SimplifiedHierarchy` megfelelője).
pub const KULCS_EGYSZERUSITETT: &str = "view/folderSimplified";
/// A könyvtári mappaborítók kapcsolójának beállításkulcsa (`ShowAlbumThumbnails2` megfelelője).
pub const KULCS_BELYEGKEPEK: &str = "view/folderAlbumThumbs";
/// A választott rendszermappa-gyökér beállításkulcsa (`LastViewRoot` megfelelője).
pub const KULCS_GYOKER: &str = "view/folderViewRoot";
/// A bal hasáb rendezési szempontjának beállításkulcsa (`datesort` megfelelője).
pub const KULCS_RENDEZES: &str = "view/paneSort";
/// A fordított rendezési sorrend beállításkulcsa (`albumlistflip` megfelelője).
pub const KULCS_FORDITOTT: &str = "view/paneSortReverse";
/// A Mappa menü legutóbbi változtatások szerinti rendezésének beállításkulcsa (#1066).
pub const KULCS_MAPPA_RENDEZES: &str = "view/folderSort";

/// A rendezés alapértelmezett szempontja (`datesort = 0`, dátum).
pub const ALAP_RENDEZES: &str = "date";
/// Az érvényes rendezési módok a PicasaPy és az eredeti menü sorrendjében.
pub const RENDEZES_MODOK: &[&str] = &["date", "changed", "size", "name"];

/// A bal hasáb két, egymást kizáró fő nézetmódja (`[+0x9d] == 0` vagy `!= 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NezetMod {
    Lapos,
    Fa,
}

impl NezetMod {
    /// A nézetmód szöveges megnevezése.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lapos => "flat",
            Self::Fa => "tree",
        }
    }
}

/// A `Shortcuts` almenü három rendszermappa-gyökere (`view/folderViewRoot` tárolható tokenjei).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendszerGyoker {
    Desktop,
    MyDocs,
    MyPics,
}

impl RendszerGyoker {
    /// A token szöveges alakja a tárolt beállításban és a menükben.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::MyDocs => "mydocs",
            Self::MyPics => "mypics",
        }
    }

    /// A tárolt tokenből `RendszerGyoker`-t képez; a `flat`/`all`/`watched` és a hibás érték `None`.
    pub fn from_token(token: &str) -> Option<Self> {
        match token {
            "desktop" => Some(Self::Desktop),
            "mydocs" => Some(Self::MyDocs),
            "mypics" => Some(Self::MyPics),
            _ => None,
        }
    }
}

/// A hasáb aktív gyökerét jelző hat token (`picasa-mappanezet.md` 4. pont).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GyokerToken {
    Flat,
    All,
    Watched,
    Desktop,
    MyDocs,
    MyPics,
}

impl GyokerToken {
    /// A PicasaPy `viewRoot` tulajdonságának megfelelő token.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::All => "all",
            Self::Watched => "watched",
            Self::Desktop => "desktop",
            Self::MyDocs => "mydocs",
            Self::MyPics => "mypics",
        }
    }

    /// Szövegből gyökértokent képez; ismeretlen értékre `None`.
    pub fn from_token(token: &str) -> Option<Self> {
        match token {
            "flat" => Some(Self::Flat),
            "all" => Some(Self::All),
            "watched" => Some(Self::Watched),
            "desktop" => Some(Self::Desktop),
            "mydocs" => Some(Self::MyDocs),
            "mypics" => Some(Self::MyPics),
            _ => None,
        }
    }
}

/// A mappalista négy érvényes rendezési módja (`paritas-folyamat-7326.md` 3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendezesMod {
    Date,
    Changed,
    Size,
    Name,
}

impl RendezesMod {
    /// A PicasaPy `paneSort` beállításértéke.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Date => "date",
            Self::Changed => "changed",
            Self::Size => "size",
            Self::Name => "name",
        }
    }

    /// Szövegből rendezési módot képez; érvénytelen értékre `None`.
    pub fn from_nev(s: &str) -> Option<Self> {
        match s {
            "date" => Some(Self::Date),
            "changed" => Some(Self::Changed),
            "size" => Some(Self::Size),
            "name" => Some(Self::Name),
            _ => None,
        }
    }
}

/// A `Nézet ▸ Mappanézet` almenü és a hasáb legördülőjének közös, mappalista-szintű tételei.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuTetel {
    FlatFolderView,
    TreeView,
    SortByDate,
    SortByRecent,
    SortBySize,
    SortByName,
    SortReverse,
    /// A Mappa ▸ Rendezés ▸ Legutóbbi változtatások kapcsolója (#1066).
    SortByChanged,
    ShortcutDesktop,
    ShortcutMyDocuments,
    ShortcutMyPictures,
    ShortcutMyComputer,
    AlbumThumbnails,
    SimplifiedTreeView,
}

const MENU_AZONOSITOK: [(MenuTetel, &str, Option<&str>); 14] = [
    (MenuTetel::FlatFolderView, "menuViewFlatFolderView", None),
    (MenuTetel::TreeView, "menuViewTreeView", None),
    (
        MenuTetel::SortByDate,
        "menuViewSortByDate",
        Some("sort-by-date"),
    ),
    (
        MenuTetel::SortByRecent,
        "menuViewSortByRecent",
        Some("sort-by-recent-changes"),
    ),
    (
        MenuTetel::SortBySize,
        "menuViewSortBySize",
        Some("sort-by-size"),
    ),
    (
        MenuTetel::SortByName,
        "menuViewSortByName",
        Some("sort-by-name"),
    ),
    (
        MenuTetel::SortReverse,
        "menuViewSortReverse",
        Some("re-verse-sort"),
    ),
    (MenuTetel::SortByChanged, "menuFolderSortByChanged", None),
    (
        MenuTetel::ShortcutDesktop,
        "menuViewShortcutDesktop",
        Some("desktop"),
    ),
    (
        MenuTetel::ShortcutMyDocuments,
        "menuViewShortcutMyDocuments",
        Some("my-do-cuments"),
    ),
    (
        MenuTetel::ShortcutMyPictures,
        "menuViewShortcutMyPictures",
        Some("my-pictures"),
    ),
    (
        MenuTetel::ShortcutMyComputer,
        "menuViewShortcutMyComputer",
        Some("my-computer"),
    ),
    (
        MenuTetel::AlbumThumbnails,
        "menuViewAlbumThumbnails",
        Some("show-thumbnails-in-library"),
    ),
    (
        MenuTetel::SimplifiedTreeView,
        "menuViewSimplifiedTreeView",
        Some("simplified-tree-view"),
    ),
];

impl MenuTetel {
    /// A `menusor_tabla.rs` menütétel-azonosítója.
    pub fn menu_azonosito(self) -> &'static str {
        MENU_AZONOSITOK
            .iter()
            .find(|(tetel, _, _)| *tetel == self)
            .map_or("", |(_, id, _)| *id)
    }

    /// A `helyimenu_tabla.rs` `folderListContextMenu` azonosítója, ha van megfelelője.
    pub fn helyi_azonosito(self) -> Option<&'static str> {
        MENU_AZONOSITOK
            .iter()
            .find(|(tetel, _, _)| *tetel == self)
            .and_then(|(_, _, helyi)| *helyi)
    }

    /// A főmenüsor azonosítójából képez menütételt.
    pub fn from_menu_azonosito(azonosito: &str) -> Option<Self> {
        MENU_AZONOSITOK
            .iter()
            .find(|(_, id, _)| *id == azonosito)
            .map(|(tetel, _, _)| *tetel)
    }

    /// A helyi menü azonosítójából képez menütételt.
    pub fn from_helyi_azonosito(azonosito: &str) -> Option<Self> {
        MENU_AZONOSITOK
            .iter()
            .find(|(_, _, helyi)| *helyi == Some(azonosito))
            .map(|(tetel, _, _)| *tetel)
    }
}

/// A környezetből feloldott létező rendszermappák útvonalai.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RendszerMappak {
    pub desktop: Option<String>,
    pub mydocs: Option<String>,
    pub mypics: Option<String>,
}

impl RendszerMappak {
    /// A `FolderHierarchyController._feloldott_rendszermappa` szabálya szerint adja meg az útvonalat:
    /// a `mypics` feloldhatatlanul a Dokumentumokra esik vissza.
    pub fn feloldott(&self, gyoker: RendszerGyoker) -> Option<&str> {
        match gyoker {
            RendszerGyoker::Desktop => nem_ures(self.desktop.as_deref()),
            RendszerGyoker::MyDocs => nem_ures(self.mydocs.as_deref()),
            RendszerGyoker::MyPics => {
                nem_ures(self.mypics.as_deref()).or_else(|| nem_ures(self.mydocs.as_deref()))
            }
        }
    }
}

/// A tartós tárolóból (`QSettings`) beolvasott nyers kulcsértékek.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaroltBeallitas<'a> {
    pub fa_nezet: Option<&'a str>,
    pub egyszerusitett: Option<&'a str>,
    pub belyegkepek: Option<&'a str>,
    pub gyoker: Option<&'a str>,
    pub rendezes: Option<&'a str>,
    pub forditott: Option<&'a str>,
    pub mappa_rendezes: Option<&'a str>,
}

/// A tárolóba kiírandó érték (`QSettings.setValue` típusai).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaroltErtek {
    Logikai(bool),
    Szoveg(String),
}

/// Egy menütétel kiváltásának eredménye: az esetleg felfedendő mappa és a tárolandó kulcsok.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValasztasEredmeny {
    pub felfedendo_ut: Option<String>,
    pub tarolt_valtozasok: Vec<(&'static str, TaroltErtek)>,
}

/// A mappalista modelljének kimenete az aktív nézetmódtól függően.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MappalistaKimenet {
    /// Lapos nézet: a `pr-index` által rendezett mappasorok és a bélyegkép-kapcsoló állapota.
    Lapos {
        sorok: Vec<MappaRendezesiSor>,
        belyegkepek: bool,
    },
    /// Fanézet: a `mappafa` által felépített fa, a gyökértoken és a letiltott bélyegkép-kapcsoló.
    Fa {
        fa: HierNode,
        gyoker: GyokerToken,
        belyegkepek_engedelyezve: bool,
    },
}

/// A mappalista nézetmenüjének teljes, felülettől és lemeztől független állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappalistaNezetAllapot {
    fa_nezet: bool,
    egyszerusitett: bool,
    belyegkepek: bool,
    rendszer_gyoker: Option<RendszerGyoker>,
    nyers_rendezes: String,
    forditott: bool,
    nyers_mappa_rendezes: String,
}

impl MappalistaNezetAllapot {
    /// Betölti az állapotot a PicasaPy `QSettings` olvasási szabályai szerint.
    pub fn betolt(tarolt: &TaroltBeallitas<'_>) -> Self {
        let rendszer_gyoker = tarolt.gyoker.and_then(RendszerGyoker::from_token);
        let mut fa_nezet = tarolt.fa_nezet.is_some_and(olvas_hierarchia_logikai);
        if rendszer_gyoker.is_some() {
            fa_nezet = true;
        }
        Self {
            fa_nezet,
            egyszerusitett: tarolt.egyszerusitett.is_some_and(olvas_hierarchia_logikai),
            belyegkepek: tarolt.belyegkepek.is_some_and(olvas_hierarchia_logikai),
            rendszer_gyoker,
            nyers_rendezes: tarolt.rendezes.unwrap_or(ALAP_RENDEZES).to_owned(),
            forditott: tarolt.forditott.is_some_and(olvas_rendezes_forditott),
            nyers_mappa_rendezes: tarolt.mappa_rendezes.unwrap_or(ALAP_RENDEZES).to_owned(),
        }
    }

    /// Az aktív nézetmód (`Lapos` vagy `Fa`).
    pub fn nezet_mod(&self) -> NezetMod {
        if self.fa_nezet {
            NezetMod::Fa
        } else {
            NezetMod::Lapos
        }
    }

    /// Igaz, ha a bal hasáb fanézetben áll.
    pub fn fa_nezet(&self) -> bool {
        self.fa_nezet
    }

    /// Az „Egyszerűsített fanézet” kapcsoló állapota (a fő nézetmódtól független).
    pub fn egyszerusitett(&self) -> bool {
        self.egyszerusitett
    }

    /// A „Show Thumbnails in Library” kapcsoló tárolt állapota.
    pub fn belyegkepek(&self) -> bool {
        self.belyegkepek
    }

    /// A választott rendszermappa-gyökér, ha van ilyen.
    pub fn rendszer_gyoker(&self) -> Option<RendszerGyoker> {
        self.rendszer_gyoker
    }

    /// A hasáb aktív gyökerét jelző származtatott token (`flat`/`all`/`watched`/rendszermappa).
    pub fn gyoker_token(&self) -> GyokerToken {
        if let Some(gyoker) = self.rendszer_gyoker {
            return match gyoker {
                RendszerGyoker::Desktop => GyokerToken::Desktop,
                RendszerGyoker::MyDocs => GyokerToken::MyDocs,
                RendszerGyoker::MyPics => GyokerToken::MyPics,
            };
        }
        if !self.fa_nezet {
            GyokerToken::Flat
        } else if self.egyszerusitett {
            GyokerToken::Watched
        } else {
            GyokerToken::All
        }
    }

    /// A rendezés aktív módja; érvénytelen tárolt érték esetén a `Date` alapértékre esik vissza.
    pub fn aktiv_rendezes(&self) -> RendezesMod {
        RendezesMod::from_nev(&self.nyers_rendezes).unwrap_or(RendezesMod::Date)
    }

    /// A tárolt vagy alapértelmezett rendezési kulcsszöveg nyersen (hibás értéknél is megmarad).
    pub fn rendezes_nyers(&self) -> &str {
        &self.nyers_rendezes
    }

    /// Igaz, ha a fordított rendezési sorrend aktív.
    pub fn forditott(&self) -> bool {
        self.forditott
    }

    /// Igaz, ha a rács mappái a legutóbbi változtatás szerint állnak (#1066).
    pub fn legutobbi_valtoztatasok(&self) -> bool {
        self.nyers_mappa_rendezes == "changed"
    }

    /// A rács mappablokkjainak rendezési módja és iránya (#1066): a legutóbbi
    /// változtatások módja a hasáb rendezésétől eltér, különben az érvényes.
    pub fn racs_rendezes(&self) -> (&str, bool) {
        if self.legutobbi_valtoztatasok() {
            ("changed", false)
        } else {
            (&self.nyers_rendezes, self.forditott)
        }
    }

    /// A hasáb fejlécfelirata (`Default View`, `My Computer`, vagy a feloldott mappa alapneve).
    pub fn fejlec_felirat(&self, mappak: &RendszerMappak) -> String {
        match self.gyoker_token() {
            GyokerToken::Flat => "Default View".to_owned(),
            GyokerToken::All | GyokerToken::Watched => "My Computer".to_owned(),
            GyokerToken::Desktop => mappa_alapnev(mappak.feloldott(RendszerGyoker::Desktop)),
            GyokerToken::MyDocs => mappa_alapnev(mappak.feloldott(RendszerGyoker::MyDocs)),
            GyokerToken::MyPics => mappa_alapnev(mappak.feloldott(RendszerGyoker::MyPics)),
        }
    }

    /// A `Shortcuts ▸ Desktop` és `My Pictures` engedélyezettsége a könyvtár mappalistájából.
    pub fn gyorsparancsok_elerhetosege(
        &self,
        mappautak: &[&str],
        mappak: &RendszerMappak,
        windows: bool,
    ) -> (bool, bool) {
        let van_alatta = |gyoker: RendszerGyoker| -> bool {
            let Some(cel) = mappak.feloldott(gyoker) else {
                return false;
            };
            let gyoker_alak = gyoker_alak(cel, windows);
            mappautak
                .iter()
                .any(|ut| alatta_vagy_egyezik(&gyoker_alak, ut, windows))
        };
        (
            van_alatta(RendszerGyoker::Desktop),
            van_alatta(RendszerGyoker::MyPics),
        )
    }

    /// Igaz, ha az adott menütétel mellett pipa jelenik meg.
    pub fn menu_pipa(&self, tetel: MenuTetel) -> bool {
        let gyoker = self.gyoker_token();
        match tetel {
            MenuTetel::FlatFolderView => !self.fa_nezet,
            MenuTetel::TreeView => self.fa_nezet,
            MenuTetel::SortByDate => self.nyers_rendezes == "date",
            MenuTetel::SortByRecent => self.nyers_rendezes == "changed",
            MenuTetel::SortBySize => self.nyers_rendezes == "size",
            MenuTetel::SortByName => self.nyers_rendezes == "name",
            MenuTetel::SortReverse => self.forditott,
            MenuTetel::SortByChanged => self.legutobbi_valtoztatasok(),
            MenuTetel::ShortcutDesktop => gyoker == GyokerToken::Desktop,
            MenuTetel::ShortcutMyDocuments => gyoker == GyokerToken::MyDocs,
            MenuTetel::ShortcutMyPictures => gyoker == GyokerToken::MyPics,
            MenuTetel::ShortcutMyComputer => gyoker == GyokerToken::All,
            MenuTetel::AlbumThumbnails => self.belyegkepek,
            MenuTetel::SimplifiedTreeView => self.egyszerusitett,
        }
    }

    /// Igaz, ha a menütétel engedélyezett (nem szürke).
    pub fn menu_engedelyezve(
        &self,
        tetel: MenuTetel,
        asztal_elerheto: bool,
        kepek_elerheto: bool,
    ) -> bool {
        match tetel {
            MenuTetel::AlbumThumbnails => !self.fa_nezet,
            MenuTetel::ShortcutDesktop => asztal_elerheto,
            MenuTetel::ShortcutMyPictures => kepek_elerheto,
            _ => true,
        }
    }

    /// A hét beállításkulcs aktuális tárolandó értéke.
    pub fn tarolt_kulcs_ertekek(&self) -> [(&'static str, TaroltErtek); 7] {
        use TaroltErtek::{Logikai, Szoveg};
        let gyoker = self.rendszer_gyoker.map_or("", RendszerGyoker::as_str);
        [
            (KULCS_FA_NEZET, Logikai(self.fa_nezet)),
            (KULCS_EGYSZERUSITETT, Logikai(self.egyszerusitett)),
            (KULCS_BELYEGKEPEK, Logikai(self.belyegkepek)),
            (KULCS_GYOKER, Szoveg(gyoker.to_owned())),
            (KULCS_RENDEZES, Szoveg(self.nyers_rendezes.clone())),
            (KULCS_FORDITOTT, Logikai(self.forditott)),
            (
                KULCS_MAPPA_RENDEZES,
                Szoveg(self.nyers_mappa_rendezes.clone()),
            ),
        ]
    }

    /// Beállítja a fa/lapos nézetet (`setTreeView`), és elhagyja a rendszermappa-gyökeret, ha váltott.
    pub fn allit_fa_nezet(&mut self, fa: bool) -> Vec<(&'static str, TaroltErtek)> {
        if fa == self.fa_nezet {
            return Vec::new();
        }
        self.fa_nezet = fa;
        let mut valtozasok = vec![(KULCS_FA_NEZET, TaroltErtek::Logikai(self.fa_nezet))];
        if let Some(torles) = self.rendszer_gyokeret_allit(None) {
            valtozasok.push(torles);
        }
        valtozasok
    }

    /// Beállítja az egyszerűsített fanézetet (`setSimplified`), és elhagyja a rendszermappa-gyökeret.
    pub fn allit_egyszerusitett(&mut self, ertek: bool) -> Vec<(&'static str, TaroltErtek)> {
        if ertek == self.egyszerusitett {
            return Vec::new();
        }
        self.egyszerusitett = ertek;
        let mut valtozasok = vec![(
            KULCS_EGYSZERUSITETT,
            TaroltErtek::Logikai(self.egyszerusitett),
        )];
        if let Some(torles) = self.rendszer_gyokeret_allit(None) {
            valtozasok.push(torles);
        }
        valtozasok
    }

    /// Átbillenti az egyszerűsített fanézet kapcsolóját (`toggleSimplified`).
    pub fn kapcsol_egyszerusitettet(&mut self) -> Vec<(&'static str, TaroltErtek)> {
        self.allit_egyszerusitett(!self.egyszerusitett)
    }

    /// Beállítja a könyvtári mappaborítók kapcsolóját (`setAlbumThumbs`).
    pub fn allit_belyegkepek(&mut self, ertek: bool) -> Vec<(&'static str, TaroltErtek)> {
        if ertek == self.belyegkepek {
            return Vec::new();
        }
        self.belyegkepek = ertek;
        vec![(KULCS_BELYEGKEPEK, TaroltErtek::Logikai(self.belyegkepek))]
    }

    /// Átbillenti a könyvtári mappaborítók kapcsolóját (`toggleAlbumThumbs`).
    pub fn kapcsol_belyegkepeket(&mut self) -> Vec<(&'static str, TaroltErtek)> {
        self.allit_belyegkepek(!self.belyegkepek)
    }

    /// Beállítja a rendezési szempontot (`setPaneSort`); a fordított sorrend változatlan marad.
    pub fn valaszt_rendezest(&mut self, mod_nev: &str) -> (bool, Vec<(&'static str, TaroltErtek)>) {
        if !RENDEZES_MODOK.contains(&mod_nev) {
            return (false, Vec::new());
        }
        self.nyers_rendezes = mod_nev.to_owned();
        let mut valtozasok = vec![(KULCS_RENDEZES, TaroltErtek::Szoveg(mod_nev.to_owned()))];
        // a hasáb rendezésének választása kikapcsolja a legutóbbi változtatásokat (#1066)
        if self.legutobbi_valtoztatasok() {
            self.nyers_mappa_rendezes = ALAP_RENDEZES.to_owned();
            valtozasok.push((
                KULCS_MAPPA_RENDEZES,
                TaroltErtek::Szoveg(ALAP_RENDEZES.to_owned()),
            ));
        }
        (true, valtozasok)
    }

    /// Átbillenti a legutóbbi változtatások szerinti rendezést (#1066).
    pub fn kapcsol_legutobbi_valtoztatasokat(&mut self) -> Vec<(&'static str, TaroltErtek)> {
        self.nyers_mappa_rendezes = if self.legutobbi_valtoztatasok() {
            ALAP_RENDEZES.to_owned()
        } else {
            "changed".to_owned()
        };
        vec![(
            KULCS_MAPPA_RENDEZES,
            TaroltErtek::Szoveg(self.nyers_mappa_rendezes.clone()),
        )]
    }

    /// Átbillenti a fordított sorrendet (`togglePaneSortReverse`).
    pub fn kapcsol_forditottat(&mut self) -> Vec<(&'static str, TaroltErtek)> {
        self.forditott = !self.forditott;
        vec![(KULCS_FORDITOTT, TaroltErtek::Logikai(self.forditott))]
    }

    /// Végrehajt egy gyökérválasztást (`setViewRoot`); visszaadja az esetlegesen felfedendő utat.
    pub fn valaszt_gyokeret(
        &mut self,
        token: &str,
        mappak: &RendszerMappak,
    ) -> (Option<String>, Vec<(&'static str, TaroltErtek)>) {
        let Some(gyoker) = GyokerToken::from_token(token) else {
            return (None, Vec::new());
        };
        let mut valtozasok = Vec::new();
        match gyoker {
            GyokerToken::Desktop | GyokerToken::MyDocs | GyokerToken::MyPics => {
                let rendszer = match gyoker {
                    GyokerToken::Desktop => RendszerGyoker::Desktop,
                    GyokerToken::MyDocs => RendszerGyoker::MyDocs,
                    GyokerToken::MyPics => RendszerGyoker::MyPics,
                    _ => return (None, Vec::new()),
                };
                valtozasok.extend(self.allit_fa_nezet(true));
                let Some(ut) = mappak.feloldott(rendszer).map(str::to_owned) else {
                    if let Some(torles) = self.rendszer_gyokeret_allit(None) {
                        valtozasok.push(torles);
                    }
                    return (None, valtozasok);
                };
                if let Some(beallitas) = self.rendszer_gyokeret_allit(Some(rendszer)) {
                    valtozasok.push(beallitas);
                }
                (Some(ut), valtozasok)
            }
            GyokerToken::Flat | GyokerToken::All | GyokerToken::Watched => {
                if let Some(torles) = self.rendszer_gyokeret_allit(None) {
                    valtozasok.push(torles);
                }
                valtozasok.extend(self.allit_fa_nezet(gyoker != GyokerToken::Flat));
                if gyoker == GyokerToken::Watched && !self.egyszerusitett {
                    valtozasok.extend(self.allit_egyszerusitett(true));
                }
                (None, valtozasok)
            }
        }
    }

    /// Végrehajtja egy menütétel kiválasztását.
    pub fn valaszt_menutetelt(
        &mut self,
        tetel: MenuTetel,
        mappak: &RendszerMappak,
    ) -> ValasztasEredmeny {
        let tarolt = match tetel {
            MenuTetel::FlatFolderView => self.allit_fa_nezet(false),
            MenuTetel::TreeView => self.allit_fa_nezet(true),
            MenuTetel::SortByDate => self.valaszt_rendezest("date").1,
            MenuTetel::SortByRecent => self.valaszt_rendezest("changed").1,
            MenuTetel::SortBySize => self.valaszt_rendezest("size").1,
            MenuTetel::SortByName => self.valaszt_rendezest("name").1,
            MenuTetel::SortReverse => self.kapcsol_forditottat(),
            MenuTetel::SortByChanged => self.kapcsol_legutobbi_valtoztatasokat(),
            MenuTetel::AlbumThumbnails => self.kapcsol_belyegkepeket(),
            MenuTetel::SimplifiedTreeView => self.kapcsol_egyszerusitettet(),
            MenuTetel::ShortcutDesktop
            | MenuTetel::ShortcutMyDocuments
            | MenuTetel::ShortcutMyPictures
            | MenuTetel::ShortcutMyComputer => {
                let token = match tetel {
                    MenuTetel::ShortcutDesktop => "desktop",
                    MenuTetel::ShortcutMyDocuments => "mydocs",
                    MenuTetel::ShortcutMyPictures => "mypics",
                    _ => "all",
                };
                let (felfedendo_ut, tarolt_valtozasok) = self.valaszt_gyokeret(token, mappak);
                return ValasztasEredmeny {
                    felfedendo_ut,
                    tarolt_valtozasok,
                };
            }
        };
        ValasztasEredmeny {
            felfedendo_ut: None,
            tarolt_valtozasok: tarolt,
        }
    }

    /// Előállítja a mappalista modelljének kimenetét az aktív nézetmód szerint.
    pub fn mappalista_kimenet(
        &self,
        lapos_sorok: &[MappaRendezesiSor],
        fa_bemenet: &[MappaBemenet],
        figyelt_gyokerek: &[String],
        rendszermappak: &[String],
    ) -> MappalistaKimenet {
        if !self.fa_nezet {
            return MappalistaKimenet::Lapos {
                sorok: rendezett_mappa_sorok(lapos_sorok, &self.nyers_rendezes, self.forditott),
                belyegkepek: self.belyegkepek,
            };
        }
        let fa = if self.egyszerusitett {
            mappafa::build_watched_hierarchy(fa_bemenet, figyelt_gyokerek, rendszermappak)
        } else {
            mappafa::build_full_hierarchy(fa_bemenet, rendszermappak)
        };
        MappalistaKimenet::Fa {
            fa,
            gyoker: self.gyoker_token(),
            belyegkepek_engedelyezve: false,
        }
    }

    fn rendszer_gyokeret_allit(
        &mut self,
        uj: Option<RendszerGyoker>,
    ) -> Option<(&'static str, TaroltErtek)> {
        if uj == self.rendszer_gyoker {
            return None;
        }
        self.rendszer_gyoker = uj;
        let szoveg = uj.map_or("", RendszerGyoker::as_str).to_owned();
        Some((KULCS_GYOKER, TaroltErtek::Szoveg(szoveg)))
    }
}

fn olvas_hierarchia_logikai(ertek: &str) -> bool {
    matches!(
        ertek.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes"
    )
}

fn olvas_rendezes_forditott(ertek: &str) -> bool {
    matches!(ertek, "true" | "1")
}

fn nem_ures(ertek: Option<&str>) -> Option<&str> {
    ertek.filter(|s| !s.is_empty())
}

fn mappa_alapnev(ut: Option<&str>) -> String {
    let Some(ut) = ut else {
        return "My Computer".to_owned();
    };
    let vagott = ut.trim_end_matches(['/', '\\']);
    vagott
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("My Computer")
        .to_owned()
}

fn osszehasonlito_alak(ut: &str, windows: bool) -> String {
    let kisbetus = if windows {
        ut.to_lowercase()
    } else {
        ut.to_owned()
    };
    kisbetus.replace('\\', "/")
}

fn gyoker_alak(gyoker: &str, windows: bool) -> String {
    if gyoker.is_empty() {
        return String::new();
    }
    osszehasonlito_alak(gyoker, windows)
        .trim_end_matches('/')
        .to_owned()
}

fn alatta_vagy_egyezik(gyoker_alak: &str, ut: &str, windows: bool) -> bool {
    if ut.is_empty() {
        return false;
    }
    let alak = osszehasonlito_alak(ut, windows);
    let alak = alak.trim_end_matches('/');
    alak == gyoker_alak
        || (alak.starts_with(gyoker_alak) && alak.as_bytes().get(gyoker_alak.len()) == Some(&b'/'))
}

#[cfg(test)]
#[path = "mappalista_nezet_tesztek.rs"]
mod tesztek;
