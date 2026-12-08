// A táblát a meres_elso_inditas.py futtatott PicasaPy-kimenetből írta.
pub const PICASAPY_KIHAGYAS_BEALLITAS_KULCSA: &str = "startup/skipinitialscan";
pub const PICASAPY_KIHAGYAS_BEALLITAS_ERTEKE: &str = "true";
pub const PICASAPY_KIHAGYAS_MERESI_MINTAK: &[(&str, Option<&str>, bool)] = &[
    ("alapertelmezett", None, false),
    ("hamis", Some("false"), false),
    ("igaz", Some("true"), true),
    ("nagybetus_igaz", Some("TRUE"), true),
    ("egyes", Some("1"), true),
    ("igen", Some("yes"), true),
    ("szokozos_igen", Some(" yes "), false),
];
pub const PICASAPY_MERESI_MINTAK: &[(&str, &[&str])] = &[
    ("windows_szeles", &["C:\\", "E:\\", "Z:\\"]),
    (
        "windows_szuku_hianyzo_asztal",
        &[
            "C:\\Users\\felhasznalo\\Documents",
            "C:\\Users\\felhasznalo\\Pictures",
        ],
    ),
    (
        "windows_xdg_perjeles_normalizalasa",
        &[
            "C:\\Users\\felhasznalo\\Documents",
            "C:\\Users\\felhasznalo\\Pictures",
        ],
    ),
    (
        "windows_xdg_unc",
        &[
            "\\\\server\\share\\Fotos",
            "C:\\Users\\felhasznalo\\Pictures",
        ],
    ),
    ("windows_xdg_meghajto_relativ_c_foo", &["C:foo"]),
    ("windows_xdg_meghajto_relativ_c_y", &["C:y"]),
    ("windows_xdg_unc_megosztas_nelkul", &["\\\\x"]),
    ("windows_xdg_perjeles_csupasz_unc", &["\\\\"]),
    ("windows_xdg_unc_vegi_perjellel", &["\\\\x\\"]),
    ("windows_xdg_unc_home_gyokeres", &["\\\\srv\\sh\\user"]),
    ("windows_xdg_unc_pont_megosztas", &["\\\\srv\\.\\x\\user"]),
    ("windows_xdg_csupasz_c_gyoker", &["C:\\"]),
    ("windows_xdg_perjeles_unc", &["\\\\server\\share\\"]),
    ("windows_xdg_csupasz_unc_asztal", &["\\\\"]),
    (
        "windows_xdg_tilde_masik_felhasznalo",
        &["D:\\Users\\felhasznalo2\\Pictures"],
    ),
    (
        "windows_xdg_tilde_username_home_nev_elter",
        &["D:\\Users\\x\\P"],
    ),
    ("windows_xdg_tilde_gyoker_ures_username", &["C:\\y\\P"]),
    (
        "windows_xdg_tilde_unc_ures_username",
        &["\\\\srv\\share\\y\\P"],
    ),
    (
        "windows_xdg_tilde_zaro_perjel_ures_username",
        &["D:\\Users\\x\\y\\P"],
    ),
    (
        "windows_xdg_tilde_zaro_perjel_sajat_username",
        &["D:\\Users\\x\\P"],
    ),
    (
        "linux_szuku_angol_alapnevek",
        &[
            "/home/felhasznalo/Documents",
            "/home/felhasznalo/Pictures",
            "/home/felhasznalo/Desktop",
        ],
    ),
    (
        "linux_szuku_nem_angol_hianyzo_kepek_asztal",
        &["/home/felhasznalo/Dokumentumok"],
    ),
    (
        "linux_xdg_tilde_es_tilde_perjellel",
        &[
            "/home/felhasznalo",
            "/home/felhasznalo",
            "/home/felhasznalo/Desktop",
        ],
    ),
    (
        "linux_xdg_masik_felhasznalo",
        &[
            "/home/felhasznalo-masik/Képek",
            "/home/felhasznalo/Pictures",
            "/home/felhasznalo/Desktop",
        ],
    ),
    (
        "linux_xdg_relativ_pont_es_zaro_perjel",
        &[
            "/home/felhasznalo/Photos",
            "/home/felhasznalo/Other/Pictures",
            "/home/felhasznalo/Asztal",
        ],
    ),
    (
        "linux_xdg_dupla_perjel_pont_es_zaro_perjel",
        &[
            "//home/felhasznalo/Documents",
            "/home/felhasznalo/Pictures",
            "/home/felhasznalo/Desktop",
        ],
    ),
    (
        "linux_xdg_home_zaro_perjel_asztal",
        &[
            "/home/felhasznalo/Documents",
            "/home/felhasznalo/Pictures",
            "/home/felhasznalo",
        ],
    ),
    (
        "linux_xdg_ekezetes_utvonal",
        &[
            "/home/felhasznalo/Documents",
            "/home/felhasználó/Képek",
            "/home/felhasznalo/Desktop",
        ],
    ),
    (
        "linux_xdg_strip_vezerlokarakterekkel",
        &[
            "/home/felhasznalo/Documents",
            "/home/felhasznalo/Pictures",
            "/home/felhasznalo/Desktop",
        ],
    ),
    (
        "linux_szeles",
        &[
            "/home/felhasznalo",
            "/media/felhasznalo/kulso",
            "/run/media/felhasznalo/usb",
        ],
    ),
    ("linux_szeles_hianyzo_home", &[]),
    (
        "linux_szeles_nem_mappa_duplazas_beagyazott_sub_x_mnt",
        &[
            "/home/felhasznalo",
            "/media/felhasznalo/dupla",
            "/run/media/felhasznalo/usb",
        ],
    ),
    (
        "linux_szeles_home_dupla_csatolaskent",
        &["/media/felhasznalo/felhasznalo"],
    ),
    (
        "linux_szeles_forditott_bemeneti_sorrend",
        &[
            "/home/felhasznalo",
            "/media/felhasznalo/dupla",
            "/run/media/felhasznalo/usb",
        ],
    ),
    (
        "linux_szeles_home_gyoker",
        &["/", "/media/kulso", "/run/media/usb"],
    ),
    (
        "linux_szeles_mely_csatolas_kizarva",
        &[
            "/home/felhasznalo",
            "/media/felhasznalo/sub",
            "/run/media/felhasznalo/usb",
        ],
    ),
    (
        "linux_szeles_home_gyoker_mely_csatolas_kizarva",
        &["/", "/media/kulso", "/run/media/usb"],
    ),
    (
        "linux_szeles_mentes_visszaolvasas",
        &[
            "/home/felhasznalo",
            "/media/felhasznalo/kulso",
            "/run/media/felhasznalo/usb",
        ],
    ),
    (
        "windows_szeles_mentes_visszaolvasas",
        &["C:\\", "E:\\", "Z:\\"],
    ),
];
pub const PICASAPY_KIVETELEK: &[(&str, &str)] = &[
    ("windows_xdg_tilde_username_nem_egyezik", "RuntimeError"),
    (
        "windows_xdg_tilde_username_nem_egyezik_kepek",
        "RuntimeError",
    ),
    (
        "windows_xdg_tilde_username_nem_egyezik_asztal",
        "RuntimeError",
    ),
    ("windows_xdg_tilde_gyoker_hianyzo_username", "RuntimeError"),
    ("windows_xdg_tilde_unc_hianyzo_username", "RuntimeError"),
    ("windows_xdg_tilde_zaro_perjel_username_x", "RuntimeError"),
    ("linux_xdg_tilde_visszaperjellel", "RuntimeError"),
    ("linux_xdg_ismeretlen_felhasznalo", "RuntimeError"),
    ("linux_xdg_ismeretlen_felhasznalo_kepek", "RuntimeError"),
    ("linux_xdg_ismeretlen_felhasznalo_asztal", "RuntimeError"),
];
pub type PicasaPyElsoInditasMeresiMinta = (&'static str, usize, bool, Option<usize>, bool, bool);
pub const PICASAPY_ELSO_IND_MERESI_MINTAK: &[PicasaPyElsoInditasMeresiMinta] = &[
    (
        "kerdez_ures_nem_kihagyott_tiszta",
        0,
        false,
        Some(0),
        true,
        false,
    ),
    ("nem_kerdez_ures_kihagyott", 0, true, Some(0), false, false),
    (
        "nem_kerdez_mar_van_figyelt",
        1,
        false,
        Some(0),
        false,
        false,
    ),
    ("kerdez_migracio_jelzessel", 0, false, Some(1), true, true),
    (
        "hiba_a_telepitesek_felderitesenel",
        0,
        false,
        None,
        true,
        false,
    ),
];
pub const PICASAPY_WINDOWS_SPLITDRIVE_MERESI_MINTAK: &[(&str, &str, &str)] = &[
    ("\\\\srv", "\\\\srv", ""),
    ("\\\\srv\\", "\\\\srv\\", ""),
    ("\\\\\\x", "\\\\\\x", ""),
    ("\\\\srv\\share", "\\\\srv\\share", ""),
    (
        "\\\\srv\\share\\Profiles\\felhasznalo",
        "\\\\srv\\share",
        "\\Profiles\\felhasznalo",
    ),
    ("\\\\?\\UNC\\srv\\share\\x", "\\\\?\\UNC\\srv\\share", "\\x"),
    ("\\\\?\\C:\\x", "\\\\?\\C:", "\\x"),
    ("\\\\.\\C:\\x", "\\\\.\\C:", "\\x"),
    ("\\\\.\\pipe\\x", "\\\\.\\pipe", "\\x"),
    ("C:\\Profiles\\felhasznalo", "C:", "\\Profiles\\felhasznalo"),
    ("C:x", "C:", "x"),
    ("~C:x", "", "~C:x"),
    ("\\x", "", "\\x"),
    ("\\:x", "", "\\:x"),
    ("/:x", "", "/:x"),
    ("é:x", "é:", "x"),
];
pub const PICASAPY_WINDOWS_JOIN_MERESI_MINTAK: &[(&str, &str, &str)] = &[
    ("C:\\Profiles", "~C:x", "C:\\Profiles\\~C:x"),
    ("C:\\Profiles", "C:x", "C:\\Profiles\\x"),
    ("C:\\Profiles", "D:x", "D:x"),
    ("\\\\srv\\share", "x", "\\\\srv\\share\\x"),
    ("\\\\srv", "x", "\\\\srv\\x"),
    ("\\\\srv\\", "x", "\\\\srv\\x"),
    ("\\\\?\\UNC\\srv\\share", "x", "\\\\?\\UNC\\srv\\share\\x"),
    ("\\\\.\\C:", "x", "\\\\.\\C:x"),
    ("C:\\Profiles", "\\x", "C:\\x"),
    ("\\\\srv\\", "\\x", "\\\\srv\\\\x"),
    ("\\\\srv/", "x", "\\\\srv/x"),
    ("C:\\Profiles", "", "C:\\Profiles\\"),
    ("é:\\Profiles", "É:x", "É:\\Profiles\\x"),
];
pub const PICASAPY_WINDOWS_EXPANDUSER_MERESI_MINTAK: &[(&str, &str, &str, &str)] = &[
    ("\\\\srv", "srv", "~", "\\\\srv"),
    ("\\\\srv", "srv", "~y", "~y"),
    ("\\\\srv", "srv", "~y\\z", "~y\\z"),
    ("\\\\srv", "srv", "~C:x", "~C:x"),
    ("\\\\srv", "srv", "~srv", "\\\\srv"),
    (
        "\\\\srv\\share\\felhasznalo",
        "felhasznalo",
        "~",
        "\\\\srv\\share\\felhasznalo",
    ),
    (
        "\\\\srv\\share\\felhasznalo",
        "felhasznalo",
        "~y",
        "\\\\srv\\share\\y",
    ),
    (
        "\\\\srv\\share\\felhasznalo",
        "felhasznalo",
        "~y\\z",
        "\\\\srv\\share\\y\\z",
    ),
    ("\\\\srv\\share\\felhasznalo", "felhasznalo", "~C:x", "C:x"),
    (
        "\\\\srv\\share\\felhasznalo",
        "felhasznalo",
        "~srv",
        "\\\\srv\\share\\srv",
    ),
    ("\\\\srv\\", "srv", "~", "\\\\srv\\"),
    ("\\\\srv\\", "srv", "~y", "~y"),
    ("\\\\srv\\", "srv", "~y\\z", "~y\\z"),
    ("\\\\srv\\", "srv", "~C:x", "~C:x"),
    ("\\\\srv\\", "srv", "~srv", "\\\\srv\\"),
    (
        "C:\\Profiles\\felhasznalo",
        "felhasznalo",
        "~",
        "C:\\Profiles\\felhasznalo",
    ),
    (
        "C:\\Profiles\\felhasznalo",
        "felhasznalo",
        "~y",
        "C:\\Profiles\\y",
    ),
    (
        "C:\\Profiles\\felhasznalo",
        "felhasznalo",
        "~y\\z",
        "C:\\Profiles\\y\\z",
    ),
    (
        "C:\\Profiles\\felhasznalo",
        "felhasznalo",
        "~C:x",
        "C:\\Profiles\\x",
    ),
    (
        "C:\\Profiles\\felhasznalo",
        "felhasznalo",
        "~srv",
        "C:\\Profiles\\srv",
    ),
];
