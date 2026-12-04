// A táblát az albumlista_picasapy_meres.py futtatott PicasaPy-kimenetből írta.
// Kézzel nem szerkesztendő; a mérő `--check` kapcsolója bájtra veti össze.
const MERES_MOST_NS: u128 = 1780000000000000000;
const ALAP_MINTA: MeresMinta = MeresMinta {
    mappak: &[
        MeresMappa {
            albumok: &[("1f2e3d4c5b6a79880123456789abcdef", Some("Beta album")), ("604c294a68b0de9cc9222c4714f289d5", Some("alpha Album"))],
            fotok: &[
                MeresFoto {
                    ut: "keptar/a/z.jpg",
                    modositva_ns: 1779913600000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: true,
                    albumok: &["604c294a68b0de9cc9222c4714f289d5", "1f2e3d4c5b6a79880123456789abcdef"],
                    albumorder: None,
                },
            ],
        },
        MeresMappa {
            albumok: &[("1f2e3d4c5b6a79880123456789abcdef", Some("Beta album")), ("604c294a68b0de9cc9222c4714f289d5", Some("alpha Album"))],
            fotok: &[
                MeresFoto {
                    ut: "keptar/a/b/c.jpg",
                    modositva_ns: 1779827200000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: true,
                    albumok: &["604c294a68b0de9cc9222c4714f289d5", "1f2e3d4c5b6a79880123456789abcdef"],
                    albumorder: Some("1f2e3d4c5b6a79880123456789abcdef:1.0"),
                },
            ],
        },
        MeresMappa {
            albumok: &[("1f2e3d4c5b6a79880123456789abcdef", Some("Beta album")), ("604c294a68b0de9cc9222c4714f289d5", Some("alpha Album"))],
            fotok: &[
                MeresFoto {
                    ut: "keptar/a-b/d.jpg",
                    modositva_ns: 1779740800000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: true,
                    albumok: &["604c294a68b0de9cc9222c4714f289d5", "1f2e3d4c5b6a79880123456789abcdef"],
                    albumorder: None,
                },
            ],
        },
        MeresMappa {
            albumok: &[("00000000000000000000000000000001", None), ("9a8b7c6d5e4f30211203f4e5d6c7b8a9", Some("gamma album")), ("ffffffffffffffffffffffffffffff01", Some("Zeta ures"))],
            fotok: &[
                MeresFoto {
                    ut: "keptar/m/exif-friss.jpg",
                    modositva_ns: 1777408000000000000,
                    felvetel_mp: Some(1779827200),
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/m/exif-regi.jpg",
                    modositva_ns: 1779913600000000000,
                    felvetel_mp: Some(1745440000),
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/m/kezi-1960.jpg",
                    modositva_ns: 1779913600000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: Some(-305042400),
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/m/kezi-friss.jpg",
                    modositva_ns: 1777408000000000000,
                    felvetel_mp: Some(1745440000),
                    kezi_datum_mp: Some(1779913600),
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/m/kezi-regi-exif-nelkul.jpg",
                    modositva_ns: 1779913600000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: Some(1745440000),
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/m/kezi-regi.jpg",
                    modositva_ns: 1779913600000000000,
                    felvetel_mp: Some(1779913600),
                    kezi_datum_mp: Some(1745440000),
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/m/nevtelen.jpg",
                    modositva_ns: 1778272000000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &["00000000000000000000000000000001"],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/m/regi.jpg",
                    modositva_ns: 1777408000000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: true,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/m/sorrend-1.jpg",
                    modositva_ns: 1778272000000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &["9a8b7c6d5e4f30211203f4e5d6c7b8a9"],
                    albumorder: Some("604c294a68b0de9cc9222c4714f289d5:0.1,9a8b7c6d5e4f30211203f4e5d6c7b8a9:2.0"),
                },
                MeresFoto {
                    ut: "keptar/m/sorrend-2.jpg",
                    modositva_ns: 1778272000000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &["9a8b7c6d5e4f30211203f4e5d6c7b8a9"],
                    albumorder: Some("9a8b7c6d5e4f30211203f4e5d6c7b8a9:1.0"),
                },
                MeresFoto {
                    ut: "keptar/m/sorrend-nelkuli-tagsag.jpg",
                    modositva_ns: 1778272000000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &[],
                    albumorder: Some("604c294a68b0de9cc9222c4714f289d5:0.0"),
                },
            ],
        },
    ],
    sorok: &[
        MeresSor {
            token: "]updated",
            nev: Some("Recently Updated"),
            tagok: &["keptar/m/kezi-friss.jpg", "keptar/m/exif-friss.jpg", "keptar/a-b/d.jpg", "keptar/a/b/c.jpg", "keptar/a/z.jpg"],
        },
        MeresSor {
            token: "]star",
            nev: Some("Starred photos"),
            tagok: &["keptar/a/z.jpg", "keptar/a-b/d.jpg", "keptar/a/b/c.jpg", "keptar/m/regi.jpg"],
        },
        MeresSor {
            token: "604c294a68b0de9cc9222c4714f289d5",
            nev: Some("alpha Album"),
            tagok: &["keptar/a/z.jpg", "keptar/a-b/d.jpg", "keptar/a/b/c.jpg"],
        },
        MeresSor {
            token: "1f2e3d4c5b6a79880123456789abcdef",
            nev: Some("Beta album"),
            tagok: &["keptar/a/b/c.jpg", "keptar/a/z.jpg", "keptar/a-b/d.jpg"],
        },
        MeresSor {
            token: "9a8b7c6d5e4f30211203f4e5d6c7b8a9",
            nev: Some("gamma album"),
            tagok: &["keptar/m/sorrend-2.jpg", "keptar/m/sorrend-1.jpg"],
        },
        MeresSor {
            token: "ffffffffffffffffffffffffffffff01",
            nev: Some("Zeta ures"),
            tagok: &[],
        },
        MeresSor {
            token: "00000000000000000000000000000001",
            nev: None,
            tagok: &["keptar/m/nevtelen.jpg"],
        },
    ],
};
const HATAR_MINTA: MeresMinta = MeresMinta {
    mappak: &[
        MeresMappa {
            albumok: &[],
            fotok: &[
                MeresFoto {
                    ut: "keptar/h/exif-hatar-utan.jpg",
                    modositva_ns: 1745440000000000000,
                    felvetel_mp: Some(1779395201),
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/h/exif-hatar.jpg",
                    modositva_ns: 1745440000000000000,
                    felvetel_mp: Some(1779395200),
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/h/fajlido-hatar-utan.jpg",
                    modositva_ns: 1779395200000000001,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/h/fajlido-hatar.jpg",
                    modositva_ns: 1779395200000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/h/kezi-hatar-utan.jpg",
                    modositva_ns: 1745440000000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: Some(1779395201),
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
                MeresFoto {
                    ut: "keptar/h/kezi-hatar.jpg",
                    modositva_ns: 1745440000000000000,
                    felvetel_mp: None,
                    kezi_datum_mp: Some(1779395200),
                    csillagos: false,
                    albumok: &[],
                    albumorder: None,
                },
            ],
        },
    ],
    sorok: &[
        MeresSor {
            token: "]updated",
            nev: Some("Recently Updated"),
            tagok: &["keptar/h/kezi-hatar-utan.jpg", "keptar/h/fajlido-hatar-utan.jpg", "keptar/h/exif-hatar-utan.jpg"],
        },
        MeresSor {
            token: "]star",
            nev: Some("Starred photos"),
            tagok: &[],
        },
    ],
};
const PLAFON_BEMENET_DB: usize = 255;
const PLAFON_DB: usize = 250;
const PLAFON_ELSO: &str = "keptar/p/254.jpg";
const PLAFON_UTOLSO: &str = "keptar/p/005.jpg";
