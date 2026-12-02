use pr_index::mappa_rendezes::MappaRendezesiSor;

pub fn lathato_sorok() -> Vec<MappaRendezesiSor> {
    vec![
        MappaRendezesiSor {
            nev: "10-album".into(),
            ut: "10-album".into(),
            kep_db: 1,
            datum: Some("2024-01-01".into()),
            osszmeret: 10,
            utolso_valtozas: 1700000010000000000,
        },
        MappaRendezesiSor {
            nev: "9-kezd".into(),
            ut: "9-kezd".into(),
            kep_db: 1,
            datum: Some("2020-05-06".into()),
            osszmeret: 6,
            utolso_valtozas: 1700000030000000000,
        },
        MappaRendezesiSor {
            nev: "Beta".into(),
            ut: "Beta".into(),
            kep_db: 1,
            datum: Some("2022-03-04".into()),
            osszmeret: 10,
            utolso_valtozas: 1700000020000000000,
        },
        MappaRendezesiSor {
            nev: "STRASSE".into(),
            ut: "STRASSE".into(),
            kep_db: 1,
            datum: Some("2021-02-03".into()),
            osszmeret: 5,
            utolso_valtozas: 1700000040000000000,
        },
        MappaRendezesiSor {
            nev: "Straße".into(),
            ut: "Straße".into(),
            kep_db: 1,
            datum: Some("2021-02-03".into()),
            osszmeret: 5,
            utolso_valtozas: 1700000040000000000,
        },
        MappaRendezesiSor {
            nev: "beta".into(),
            ut: "beta".into(),
            kep_db: 1,
            datum: Some("2022-03-04".into()),
            osszmeret: 10,
            utolso_valtozas: 1700000020000000000,
        },
        MappaRendezesiSor {
            nev: "csak-rejtett".into(),
            ut: "csak-rejtett".into(),
            kep_db: 0,
            datum: Some("2023-07-08".into()),
            osszmeret: 13,
            utolso_valtozas: 1700000070000000000,
        },
        MappaRendezesiSor {
            nev: "dupla".into(),
            ut: "csoport/dupla".into(),
            kep_db: 1,
            datum: Some("2021-02-03".into()),
            osszmeret: 5,
            utolso_valtozas: 1700000040000000000,
        },
        MappaRendezesiSor {
            nev: "dupla".into(),
            ut: "csoport\\dupla".into(),
            kep_db: 1,
            datum: Some("2021-02-03".into()),
            osszmeret: 5,
            utolso_valtozas: 1700000040000000000,
        },
        MappaRendezesiSor {
            nev: "datum-nelkul".into(),
            ut: "datum-nelkul".into(),
            kep_db: 1,
            datum: None,
            osszmeret: 8,
            utolso_valtozas: 1700000100000000000,
        },
        MappaRendezesiSor {
            nev: "rejtett-kep".into(),
            ut: "rejtett-kep".into(),
            kep_db: 1,
            datum: Some("2023-07-08".into()),
            osszmeret: 13,
            utolso_valtozas: 1700000060000000000,
        },
        MappaRendezesiSor {
            nev: "szamitott-datum".into(),
            ut: "szamitott-datum".into(),
            kep_db: 1,
            datum: Some("2024-01-01T00:00:00".into()),
            osszmeret: 7,
            utolso_valtozas: 1704067200000000000,
        },
        MappaRendezesiSor {
            nev: "Árvíz".into(),
            ut: "Árvíz".into(),
            kep_db: 1,
            datum: Some("2020-05-06".into()),
            osszmeret: 6,
            utolso_valtozas: 1700000030000000000,
        },
        MappaRendezesiSor {
            nev: "árvíz".into(),
            ut: "árvíz".into(),
            kep_db: 1,
            datum: Some("2020-05-06".into()),
            osszmeret: 6,
            utolso_valtozas: 1700000030000000000,
        },
    ]
}

pub fn minden_sorok() -> Vec<MappaRendezesiSor> {
    vec![
        MappaRendezesiSor {
            nev: "10-album".into(),
            ut: "10-album".into(),
            kep_db: 1,
            datum: Some("2024-01-01".into()),
            osszmeret: 10,
            utolso_valtozas: 1700000010000000000,
        },
        MappaRendezesiSor {
            nev: "9-kezd".into(),
            ut: "9-kezd".into(),
            kep_db: 1,
            datum: Some("2020-05-06".into()),
            osszmeret: 6,
            utolso_valtozas: 1700000030000000000,
        },
        MappaRendezesiSor {
            nev: "Beta".into(),
            ut: "Beta".into(),
            kep_db: 1,
            datum: Some("2022-03-04".into()),
            osszmeret: 10,
            utolso_valtozas: 1700000020000000000,
        },
        MappaRendezesiSor {
            nev: "STRASSE".into(),
            ut: "STRASSE".into(),
            kep_db: 1,
            datum: Some("2021-02-03".into()),
            osszmeret: 5,
            utolso_valtozas: 1700000040000000000,
        },
        MappaRendezesiSor {
            nev: "Straße".into(),
            ut: "Straße".into(),
            kep_db: 1,
            datum: Some("2021-02-03".into()),
            osszmeret: 5,
            utolso_valtozas: 1700000040000000000,
        },
        MappaRendezesiSor {
            nev: "beta".into(),
            ut: "beta".into(),
            kep_db: 1,
            datum: Some("2022-03-04".into()),
            osszmeret: 10,
            utolso_valtozas: 1700000020000000000,
        },
        MappaRendezesiSor {
            nev: "csak-rejtett".into(),
            ut: "csak-rejtett".into(),
            kep_db: 1,
            datum: Some("2023-07-08".into()),
            osszmeret: 13,
            utolso_valtozas: 1700000070000000000,
        },
        MappaRendezesiSor {
            nev: "dupla".into(),
            ut: "csoport/dupla".into(),
            kep_db: 1,
            datum: Some("2021-02-03".into()),
            osszmeret: 5,
            utolso_valtozas: 1700000040000000000,
        },
        MappaRendezesiSor {
            nev: "dupla".into(),
            ut: "csoport\\dupla".into(),
            kep_db: 1,
            datum: Some("2021-02-03".into()),
            osszmeret: 5,
            utolso_valtozas: 1700000040000000000,
        },
        MappaRendezesiSor {
            nev: "datum-nelkul".into(),
            ut: "datum-nelkul".into(),
            kep_db: 1,
            datum: None,
            osszmeret: 8,
            utolso_valtozas: 1700000100000000000,
        },
        MappaRendezesiSor {
            nev: "rejtett-kep".into(),
            ut: "rejtett-kep".into(),
            kep_db: 2,
            datum: Some("2023-07-08".into()),
            osszmeret: 13,
            utolso_valtozas: 1700000060000000000,
        },
        MappaRendezesiSor {
            nev: "rejtett-mappa".into(),
            ut: "rejtett-mappa".into(),
            kep_db: 1,
            datum: Some("2024-01-01".into()),
            osszmeret: 11,
            utolso_valtozas: 1700000080000000000,
        },
        MappaRendezesiSor {
            nev: "szamitott-datum".into(),
            ut: "szamitott-datum".into(),
            kep_db: 1,
            datum: Some("2024-01-01T00:00:00".into()),
            osszmeret: 7,
            utolso_valtozas: 1704067200000000000,
        },
        MappaRendezesiSor {
            nev: "Árvíz".into(),
            ut: "Árvíz".into(),
            kep_db: 1,
            datum: Some("2020-05-06".into()),
            osszmeret: 6,
            utolso_valtozas: 1700000030000000000,
        },
        MappaRendezesiSor {
            nev: "árvíz".into(),
            ut: "árvíz".into(),
            kep_db: 1,
            datum: Some("2020-05-06".into()),
            osszmeret: 6,
            utolso_valtozas: 1700000030000000000,
        },
    ]
}

pub const LATHATO_KIMENETEK: &[(&str, bool, &str)] = &[
    ("date", false, "szamitott-datum|10-album|rejtett-kep|csak-rejtett|beta|Beta|csoport\\dupla|csoport/dupla|Straße|STRASSE|árvíz|Árvíz|9-kezd|datum-nelkul"),
    ("date", true, "datum-nelkul|9-kezd|Árvíz|árvíz|STRASSE|Straße|csoport/dupla|csoport\\dupla|Beta|beta|csak-rejtett|rejtett-kep|10-album|szamitott-datum"),
    ("changed", false, "szamitott-datum|datum-nelkul|csak-rejtett|rejtett-kep|STRASSE|Straße|csoport/dupla|csoport\\dupla|9-kezd|Árvíz|árvíz|Beta|beta|10-album"),
    ("changed", true, "10-album|Beta|beta|9-kezd|Árvíz|árvíz|STRASSE|Straße|csoport/dupla|csoport\\dupla|rejtett-kep|csak-rejtett|datum-nelkul|szamitott-datum"),
    ("size", false, "csak-rejtett|rejtett-kep|10-album|Beta|beta|datum-nelkul|szamitott-datum|9-kezd|Árvíz|árvíz|STRASSE|Straße|csoport/dupla|csoport\\dupla"),
    ("size", true, "STRASSE|Straße|csoport/dupla|csoport\\dupla|9-kezd|Árvíz|árvíz|szamitott-datum|datum-nelkul|10-album|Beta|beta|csak-rejtett|rejtett-kep"),
    ("name", false, "10-album|9-kezd|Beta|beta|csak-rejtett|datum-nelkul|csoport/dupla|csoport\\dupla|rejtett-kep|STRASSE|Straße|szamitott-datum|Árvíz|árvíz"),
    ("name", true, "Árvíz|árvíz|szamitott-datum|STRASSE|Straße|rejtett-kep|csoport/dupla|csoport\\dupla|datum-nelkul|csak-rejtett|Beta|beta|9-kezd|10-album"),
    ("ismeretlen", false, "szamitott-datum|10-album|rejtett-kep|csak-rejtett|beta|Beta|csoport\\dupla|csoport/dupla|Straße|STRASSE|árvíz|Árvíz|9-kezd|datum-nelkul"),
    ("ismeretlen", true, "datum-nelkul|9-kezd|Árvíz|árvíz|STRASSE|Straße|csoport/dupla|csoport\\dupla|Beta|beta|csak-rejtett|rejtett-kep|10-album|szamitott-datum"),
];

pub const MINDEN_KIMENETEK: &[(&str, bool, &str)] = &[
    ("date", false, "szamitott-datum|rejtett-mappa|10-album|rejtett-kep|csak-rejtett|beta|Beta|csoport\\dupla|csoport/dupla|Straße|STRASSE|árvíz|Árvíz|9-kezd|datum-nelkul"),
    ("date", true, "datum-nelkul|9-kezd|Árvíz|árvíz|STRASSE|Straße|csoport/dupla|csoport\\dupla|Beta|beta|csak-rejtett|rejtett-kep|10-album|rejtett-mappa|szamitott-datum"),
    ("changed", false, "szamitott-datum|datum-nelkul|rejtett-mappa|csak-rejtett|rejtett-kep|STRASSE|Straße|csoport/dupla|csoport\\dupla|9-kezd|Árvíz|árvíz|Beta|beta|10-album"),
    ("changed", true, "10-album|Beta|beta|9-kezd|Árvíz|árvíz|STRASSE|Straße|csoport/dupla|csoport\\dupla|rejtett-kep|csak-rejtett|rejtett-mappa|datum-nelkul|szamitott-datum"),
    ("size", false, "csak-rejtett|rejtett-kep|rejtett-mappa|10-album|Beta|beta|datum-nelkul|szamitott-datum|9-kezd|Árvíz|árvíz|STRASSE|Straße|csoport/dupla|csoport\\dupla"),
    ("size", true, "STRASSE|Straße|csoport/dupla|csoport\\dupla|9-kezd|Árvíz|árvíz|szamitott-datum|datum-nelkul|10-album|Beta|beta|rejtett-mappa|csak-rejtett|rejtett-kep"),
    ("name", false, "10-album|9-kezd|Beta|beta|csak-rejtett|datum-nelkul|csoport/dupla|csoport\\dupla|rejtett-kep|rejtett-mappa|STRASSE|Straße|szamitott-datum|Árvíz|árvíz"),
    ("name", true, "Árvíz|árvíz|szamitott-datum|STRASSE|Straße|rejtett-mappa|rejtett-kep|csoport/dupla|csoport\\dupla|datum-nelkul|csak-rejtett|Beta|beta|9-kezd|10-album"),
    ("ismeretlen", false, "szamitott-datum|rejtett-mappa|10-album|rejtett-kep|csak-rejtett|beta|Beta|csoport\\dupla|csoport/dupla|Straße|STRASSE|árvíz|Árvíz|9-kezd|datum-nelkul"),
    ("ismeretlen", true, "datum-nelkul|9-kezd|Árvíz|árvíz|STRASSE|Straße|csoport/dupla|csoport\\dupla|Beta|beta|csak-rejtett|rejtett-kep|10-album|rejtett-mappa|szamitott-datum"),
];

pub fn egyetlen_sor() -> Vec<MappaRendezesiSor> {
    vec![
        MappaRendezesiSor {
            nev: "egy".into(),
            ut: "egy".into(),
            kep_db: 1,
            datum: Some("2025-01-02".into()),
            osszmeret: 2,
            utolso_valtozas: 1700000090000000000,
        },
    ]
}

pub const EGYETLEN_KIMENETEK: &[(&str, bool, &str)] = &[
    ("date", false, "egy"),
    ("date", true, "egy"),
    ("changed", false, "egy"),
    ("changed", true, "egy"),
    ("size", false, "egy"),
    ("size", true, "egy"),
    ("name", false, "egy"),
    ("name", true, "egy"),
    ("ismeretlen", false, "egy"),
    ("ismeretlen", true, "egy"),
];

pub fn ures_sorok() -> Vec<MappaRendezesiSor> {
    vec![

    ]
}

pub const URES_KIMENETEK: &[(&str, bool, &str)] = &[
    ("date", false, ""),
    ("date", true, ""),
    ("changed", false, ""),
    ("changed", true, ""),
    ("size", false, ""),
    ("size", true, ""),
    ("name", false, ""),
    ("name", true, ""),
    ("ismeretlen", false, ""),
    ("ismeretlen", true, ""),
];
