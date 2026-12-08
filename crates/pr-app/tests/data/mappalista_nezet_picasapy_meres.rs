// A táblát a mappalista_nezet_picasapy_meres.py futtatott PicasaPy-kimenetből írta.
// Kézzel nem szerkesztendő; a mérő `--check` kapcsolója bájtra veti össze.

pub struct TaroltBetoltesMinta {
    pub eset: &'static str,
    pub fa_nyers: &'static str,
    pub egyszeru_nyers: &'static str,
    pub belyeg_nyers: &'static str,
    pub gyoker_nyers: &'static str,
    pub rendezes_nyers: &'static str,
    pub forditott_nyers: &'static str,
    pub vart_fa: bool,
    pub vart_egyszeru: bool,
    pub vart_belyeg: bool,
    pub vart_gyoker: &'static str,
    pub vart_rendezes: &'static str,
    pub vart_forditott: bool,
}

pub const PICASAPY_TAROLAS_BETOLTES: &[TaroltBetoltesMinta] = &[
    TaroltBetoltesMinta { eset: "alap", fa_nyers: "", egyszeru_nyers: "", belyeg_nyers: "", gyoker_nyers: "", rendezes_nyers: "", forditott_nyers: "", vart_fa: false, vart_egyszeru: false, vart_belyeg: false, vart_gyoker: "flat", vart_rendezes: "date", vart_forditott: false },
    TaroltBetoltesMinta { eset: "ervenyes_mind", fa_nyers: "true", egyszeru_nyers: "1", belyeg_nyers: "yes", gyoker_nyers: "", rendezes_nyers: "name", forditott_nyers: "1", vart_fa: true, vart_egyszeru: true, vart_belyeg: true, vart_gyoker: "watched", vart_rendezes: "name", vart_forditott: true },
    TaroltBetoltesMinta { eset: "rendszergyoker_felulirja_lapost", fa_nyers: "false", egyszeru_nyers: "", belyeg_nyers: "", gyoker_nyers: "desktop", rendezes_nyers: "", forditott_nyers: "", vart_fa: true, vart_egyszeru: false, vart_belyeg: false, vart_gyoker: "desktop", vart_rendezes: "date", vart_forditott: false },
    TaroltBetoltesMinta { eset: "nem_rendszergyoker_token_ures", fa_nyers: "false", egyszeru_nyers: "", belyeg_nyers: "", gyoker_nyers: "all", rendezes_nyers: "", forditott_nyers: "", vart_fa: false, vart_egyszeru: false, vart_belyeg: false, vart_gyoker: "flat", vart_rendezes: "date", vart_forditott: false },
    TaroltBetoltesMinta { eset: "ervenytelen_ertekek", fa_nyers: "hibas", egyszeru_nyers: "nem", belyeg_nyers: "2", gyoker_nyers: "ismeretlen", rendezes_nyers: "hibas-rendezes", forditott_nyers: "yes", vart_fa: false, vart_egyszeru: false, vart_belyeg: false, vart_gyoker: "flat", vart_rendezes: "hibas-rendezes", vart_forditott: false },
    TaroltBetoltesMinta { eset: "forditott_true_szoveg", fa_nyers: "", egyszeru_nyers: "", belyeg_nyers: "", gyoker_nyers: "", rendezes_nyers: "", forditott_nyers: "true", vart_fa: false, vart_egyszeru: false, vart_belyeg: false, vart_gyoker: "flat", vart_rendezes: "date", vart_forditott: true },
];

pub const PICASAPY_TAROLAS_IRAS: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("kezdet", "<nincs>", "<nincs>", "<nincs>", "<nincs>", "<nincs>", "<nincs>"),
    ("fa_be", "True", "<nincs>", "<nincs>", "<nincs>", "<nincs>", "<nincs>"),
    ("egyszerusitett_be", "True", "True", "<nincs>", "<nincs>", "<nincs>", "<nincs>"),
    ("belyegkepek_be", "True", "True", "True", "<nincs>", "<nincs>", "<nincs>"),
    ("rendezes_meret", "True", "True", "True", "<nincs>", "size", "<nincs>"),
    ("forditott_be", "True", "True", "True", "<nincs>", "size", "True"),
    ("ervenytelen_valasztas_elvetve", "True", "True", "True", "<nincs>", "size", "True"),
];

pub const MENU_TETELEK: &[&str] = &[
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
];

pub struct JelenetMinta {
    pub nev: &'static str,
    pub fa: bool,
    pub egyszerusitett: bool,
    pub belyegkepek: bool,
    pub gyoker: &'static str,
    pub fejlec: &'static str,
    pub rendezes: &'static str,
    pub forditott: bool,
    pub asztal_elerheto: bool,
    pub kepek_elerheto: bool,
    pub felfedett_rel: &'static str,
    pub pipak: [bool; 13],
    pub engedelyezve: [bool; 13],
}

pub const PICASAPY_JELENETEK: &[JelenetMinta] = &[
    JelenetMinta { nev: "kezdet", fa: false, egyszerusitett: false, belyegkepek: false, gyoker: "flat", fejlec: "Default View", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [true, false, true, false, false, false, false, false, false, false, false, false, false], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, true, true] },
    JelenetMinta { nev: "fa_nezet", fa: true, egyszerusitett: false, belyegkepek: false, gyoker: "all", fejlec: "My Computer", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [false, true, true, false, false, false, false, false, false, false, true, false, false], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "egyszerusitett_faban", fa: true, egyszerusitett: true, belyegkepek: false, gyoker: "watched", fejlec: "My Computer", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [false, true, true, false, false, false, false, false, false, false, false, false, true], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "laposra_valtva_egyszerusitett_megmarad", fa: false, egyszerusitett: true, belyegkepek: false, gyoker: "flat", fejlec: "Default View", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [true, false, true, false, false, false, false, false, false, false, false, false, true], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, true, true] },
    JelenetMinta { nev: "belyegkepek_laposban", fa: false, egyszerusitett: true, belyegkepek: true, gyoker: "flat", fejlec: "Default View", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [true, false, true, false, false, false, false, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, true, true] },
    JelenetMinta { nev: "belyegkepek_faban_szurke", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [false, true, true, false, false, false, false, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "shortcut_desktop", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "desktop", fejlec: "AsztalTeszt", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "rendszer/AsztalTeszt", pipak: [false, true, true, false, false, false, false, true, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "fa_kattintas_desktopon_megtartja", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "desktop", fejlec: "AsztalTeszt", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [false, true, true, false, false, false, false, true, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "shortcut_my_computer_egyszerusitetten", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [false, true, true, false, false, false, false, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "egyszerusitett_ki_all", fa: true, egyszerusitett: false, belyegkepek: true, gyoker: "all", fejlec: "My Computer", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [false, true, true, false, false, false, false, false, false, false, true, true, false], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "shortcut_mydocs", fa: true, egyszerusitett: false, belyegkepek: true, gyoker: "mydocs", fejlec: "DokumentumokTeszt", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "rendszer/DokumentumokTeszt", pipak: [false, true, true, false, false, false, false, false, true, false, false, true, false], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "lapos_elhagyja_rendszergyokeret", fa: false, egyszerusitett: false, belyegkepek: true, gyoker: "flat", fejlec: "Default View", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "", pipak: [true, false, true, false, false, false, false, false, false, false, false, true, false], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, true, true] },
    JelenetMinta { nev: "shortcut_mypics", fa: true, egyszerusitett: false, belyegkepek: true, gyoker: "mypics", fejlec: "KepekTeszt", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: true, felfedett_rel: "rendszer/KepekTeszt", pipak: [false, true, true, false, false, false, false, false, false, true, false, true, false], engedelyezve: [true, true, true, true, true, true, true, true, true, true, true, false, true] },
    JelenetMinta { nev: "egyszerusitett_be_elhagyja_rendszergyokeret", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "date", forditott: false, asztal_elerheto: true, kepek_elerheto: true, felfedett_rel: "", pipak: [false, true, true, false, false, false, false, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, true, true, false, true] },
    JelenetMinta { nev: "rendezes_recent", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "changed", forditott: false, asztal_elerheto: true, kepek_elerheto: true, felfedett_rel: "", pipak: [false, true, false, true, false, false, false, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, true, true, false, true] },
    JelenetMinta { nev: "forditott_be", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "changed", forditott: true, asztal_elerheto: true, kepek_elerheto: true, felfedett_rel: "", pipak: [false, true, false, true, false, false, true, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, true, true, false, true] },
    JelenetMinta { nev: "rendezes_size_forditott_marad", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "size", forditott: true, asztal_elerheto: true, kepek_elerheto: true, felfedett_rel: "", pipak: [false, true, false, false, true, false, true, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, true, true, false, true] },
    JelenetMinta { nev: "rendezes_name_forditott_marad", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "name", forditott: true, asztal_elerheto: true, kepek_elerheto: true, felfedett_rel: "", pipak: [false, true, false, false, false, true, true, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, true, true, false, true] },
    JelenetMinta { nev: "aktiv_rendezes_ujrakattintas", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "name", forditott: true, asztal_elerheto: true, kepek_elerheto: true, felfedett_rel: "", pipak: [false, true, false, false, false, true, true, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, true, true, false, true] },
    JelenetMinta { nev: "aktiv_nezet_ujrakattintas", fa: false, egyszerusitett: true, belyegkepek: true, gyoker: "flat", fejlec: "Default View", rendezes: "name", forditott: true, asztal_elerheto: true, kepek_elerheto: true, felfedett_rel: "", pipak: [true, false, false, false, false, true, true, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, true, true, true, true] },
    JelenetMinta { nev: "mypics_hianyzik_mydocs_visszaeses", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "mypics", fejlec: "DokumentumokTeszt", rendezes: "name", forditott: true, asztal_elerheto: true, kepek_elerheto: false, felfedett_rel: "rendszer/DokumentumokTeszt", pipak: [false, true, false, false, false, true, true, false, false, true, false, true, true], engedelyezve: [true, true, true, true, true, true, true, true, true, false, true, false, true] },
    JelenetMinta { nev: "desktop_hianyzik_all_visszaeses", fa: true, egyszerusitett: true, belyegkepek: true, gyoker: "watched", fejlec: "My Computer", rendezes: "name", forditott: true, asztal_elerheto: false, kepek_elerheto: false, felfedett_rel: "", pipak: [false, true, false, false, false, true, true, false, false, false, false, true, true], engedelyezve: [true, true, true, true, true, true, true, false, true, false, true, false, true] },
    JelenetMinta { nev: "hibas_tarolt_rendezes", fa: false, egyszerusitett: false, belyegkepek: false, gyoker: "flat", fejlec: "Default View", rendezes: "hibas-rendezes", forditott: false, asztal_elerheto: false, kepek_elerheto: false, felfedett_rel: "", pipak: [true, false, false, false, false, false, false, false, false, false, false, false, false], engedelyezve: [true, true, true, true, true, true, true, false, true, false, true, true, true] },
];

pub const PICASAPY_GYORSPARANCS_ELERHETOSEG: &[(&str, &[&str], bool, bool)] = &[
    ("ures_lista", &[], false, false),
    ("asztal_alatt", &["rendszer/AsztalTeszt/kep"], true, false),
    ("asztal_elotag_mas_mappa", &["rendszer/AsztalTesztMasolat/kep"], false, false),
    ("kepek_egyezik", &["rendszer/KepekTeszt"], false, true),
    ("kepek_elotag_mas_mappa", &["rendszer/KepekTesztMasolat"], false, false),
    ("mindketto", &["rendszer/AsztalTeszt/a", "rendszer/KepekTeszt/b"], true, true),
];

pub const PICASAPY_LAPOS_BEMENET: &[(&str, Option<&str>, u64, i128)] = &[
    ("/keptar/Beta", Some("2022-05-10T10:00:00"), 300, 1700000100000000000),
    ("/keptar/alpha", Some("2024-01-15T12:00:00"), 100, 1700000300000000000),
    ("/keptar/Zeta", Some("2020-03-01T08:00:00"), 500, 1700000200000000000),
    ("/keptar/datumnelkuli", None, 200, 1700000050000000000),
];

pub const PICASAPY_LAPOS_SORREND: &[(&str, bool, &[&str])] = &[
    ("date", false, &["/keptar/alpha", "/keptar/Beta", "/keptar/Zeta", "/keptar/datumnelkuli"]),
    ("date", true, &["/keptar/datumnelkuli", "/keptar/Zeta", "/keptar/Beta", "/keptar/alpha"]),
    ("changed", false, &["/keptar/alpha", "/keptar/Zeta", "/keptar/Beta", "/keptar/datumnelkuli"]),
    ("changed", true, &["/keptar/datumnelkuli", "/keptar/Beta", "/keptar/Zeta", "/keptar/alpha"]),
    ("size", false, &["/keptar/Zeta", "/keptar/Beta", "/keptar/datumnelkuli", "/keptar/alpha"]),
    ("size", true, &["/keptar/alpha", "/keptar/datumnelkuli", "/keptar/Beta", "/keptar/Zeta"]),
    ("name", false, &["/keptar/alpha", "/keptar/Beta", "/keptar/datumnelkuli", "/keptar/Zeta"]),
    ("name", true, &["/keptar/Zeta", "/keptar/datumnelkuli", "/keptar/Beta", "/keptar/alpha"]),
    ("hibas-rendezes", false, &["/keptar/alpha", "/keptar/Beta", "/keptar/Zeta", "/keptar/datumnelkuli"]),
    ("hibas-rendezes", true, &["/keptar/datumnelkuli", "/keptar/Zeta", "/keptar/Beta", "/keptar/alpha"]),
];

pub const PICASAPY_FA_BEMENET: &[(&str, u128)] = &[
    ("/keptar/alpha/egy", 2),
    ("/keptar/masik/ketto", 5),
    ("/egyeb/harom", 3),
];

pub const PICASAPY_FA_FIGYELT: &[&str] = &[
    "/keptar/alpha",
];

pub type FaSorAdat = (&'static str, &'static str, &'static str, usize, u128, u128);
pub const PICASAPY_FA_SOROK: &[(&str, &[FaSorAdat])] = &[
    ("fa_teljes", &[("root", "", "", 0, 10, 0), ("folder", "/", "/", 1, 10, 0), ("folder", "egyeb", "/egyeb", 2, 3, 0), ("folder", "harom", "/egyeb/harom", 3, 3, 3), ("folder", "keptar", "/keptar", 2, 7, 0), ("folder", "alpha", "/keptar/alpha", 3, 2, 0), ("folder", "egy", "/keptar/alpha/egy", 4, 2, 2), ("folder", "masik", "/keptar/masik", 3, 5, 0), ("folder", "ketto", "/keptar/masik/ketto", 4, 5, 5)]),
    ("fa_egyszerusitett", &[("root", "", "", 0, 2, 0), ("folder", "alpha/egy", "/keptar/alpha/egy", 1, 2, 2)]),
];
