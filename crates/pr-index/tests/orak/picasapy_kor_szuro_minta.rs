use pr_index::kor_szuro::Idopont;

pub struct CsuszkaMinta {
    pub nev: &'static str,
    pub s: f64,
    pub most: Idopont,
    pub napok: Option<f64>,
    pub vagopont: Option<Idopont>,
    pub felirat_angol: Option<&'static str>,
    pub felirat_magyar: Option<&'static str>,
    pub sav_angol: Option<&'static str>,
    pub sav_magyar: Option<&'static str>,
}

pub struct CsuszkaHibaMinta {
    pub s: f64,
    pub tipus: &'static str,
}

pub struct FeliratMinta {
    pub nev: &'static str,
    pub nap: f64,
    pub angol: &'static str,
    pub magyar: &'static str,
    pub sav_angol: &'static str,
    pub sav_magyar: &'static str,
}

pub struct VagopontMinta {
    pub nev: &'static str,
    pub nap: f64,
    pub most: Idopont,
    pub vagopont: Idopont,
}

pub const CSUSZKA_MINTAK: &[CsuszkaMinta] = &[
    CsuszkaMinta {
        nev: "nincs_szures",
        s: f64::from_bits(0x0000000000000000),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: None,
        vagopont: None,
        felirat_angol: None,
        felirat_magyar: None,
        sav_angol: None,
        sav_magyar: None,
    },
    CsuszkaMinta {
        nev: "nagyon_kicsi",
        s: f64::from_bits(0x3e112e0be826d695),
        most: Idopont {
            datum_ordinal: 739252,
            mikroszekundum: 654321,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x40c0007ffd94c658)),
        vagopont: Some(Idopont {
            datum_ordinal: 731059,
            mikroszekundum: 7032144,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 22 years old."),
        felirat_magyar: Some("Legfeljebb 22 éves képek."),
        sav_angol: Some("Date Range:  Pictures up to 22 years old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 22 éves képek."),
    },
    CsuszkaMinta {
        nev: "kozepe",
        s: f64::from_bits(0x3fe0000000000000),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x4056e09e667f3bcd)),
        vagopont: Some(Idopont {
            datum_ordinal: 738856,
            mikroszekundum: 1260808958,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 3 months old."),
        felirat_magyar: Some("Legfeljebb 3 hónapos képek."),
        sav_angol: Some("Date Range:  Pictures up to 3 months old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 3 hónapos képek."),
    },
    CsuszkaMinta {
        nev: "kozel_egy",
        s: f64::from_bits(0x3feccccccccccccd),
        most: Idopont {
            datum_ordinal: 739372,
            mikroszekundum: 5025654321,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x400bb2c47bff8328)),
        vagopont: Some(Idopont {
            datum_ordinal: 739368,
            mikroszekundum: 51483899695,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 3 days old."),
        felirat_magyar: Some("Legfeljebb 3 napos képek."),
        sav_angol: Some("Date Range:  Pictures up to 3 days old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 3 napos képek."),
    },
    CsuszkaMinta {
        nev: "vegpont",
        s: f64::from_bits(0x3ff0000000000000),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x4000000000000000)),
        vagopont: Some(Idopont {
            datum_ordinal: 738945,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 2 days old."),
        felirat_magyar: Some("Legfeljebb 2 napos képek."),
        sav_angol: Some("Date Range:  Pictures up to 2 days old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 2 napos képek."),
    },
    CsuszkaMinta {
        nev: "fix_idozona",
        s: f64::from_bits(0x3ff0000000000000),
        most: Idopont {
            datum_ordinal: 739252,
            mikroszekundum: 1800123456,
            zonaeltolas_mikroszekundum: Some(3600000000),
        },
        napok: Some(f64::from_bits(0x4000000000000000)),
        vagopont: Some(Idopont {
            datum_ordinal: 739250,
            mikroszekundum: 1800123456,
            zonaeltolas_mikroszekundum: Some(3600000000),
        }),
        felirat_angol: Some("Pictures up to 2 days old."),
        felirat_magyar: Some("Legfeljebb 2 napos képek."),
        sav_angol: Some("Date Range:  Pictures up to 2 days old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 2 napos képek."),
    },
    CsuszkaMinta {
        nev: "hetek_napok_kicsit_fele",
        s: f64::from_bits(0x3fe40ab97973ac0f),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x403e00002bd7754e)),
        vagopont: Some(Idopont {
            datum_ordinal: 738917,
            mikroszekundum: 45295897679,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 4 weeks old."),
        felirat_magyar: Some("Legfeljebb 4 hetes képek."),
        sav_angol: Some("Date Range:  Pictures up to 4 weeks old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 4 hetes képek."),
    },
    CsuszkaMinta {
        nev: "hetek_napok_kicsit_tul",
        s: f64::from_bits(0x3fe40ab984307381),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x403dffffd4288af1)),
        vagopont: Some(Idopont {
            datum_ordinal: 738917,
            mikroszekundum: 45296349233,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 29 days old."),
        felirat_magyar: Some("Legfeljebb 29 napos képek."),
        sav_angol: Some("Date Range:  Pictures up to 29 days old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 29 napos képek."),
    },
    CsuszkaMinta {
        nev: "honapok_hetek_kicsit_fele",
        s: f64::from_bits(0x3fe0f6b0929ff0c7),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x405180001a1405cb)),
        vagopont: Some(Idopont {
            datum_ordinal: 738877,
            mikroszekundum: 45295586261,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 2 months old."),
        felirat_magyar: Some("Legfeljebb 2 hónapos képek."),
        sav_angol: Some("Date Range:  Pictures up to 2 months old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 2 hónapos képek."),
    },
    CsuszkaMinta {
        nev: "honapok_hetek_kicsit_tul",
        s: f64::from_bits(0x3fe0f6b09d5cb839),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x40517fffe5ebfa63)),
        vagopont: Some(Idopont {
            datum_ordinal: 738877,
            mikroszekundum: 45296660651,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 9 weeks old."),
        felirat_magyar: Some("Legfeljebb 9 hetes képek."),
        sav_angol: Some("Date Range:  Pictures up to 9 weeks old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 9 hetes képek."),
    },
    CsuszkaMinta {
        nev: "evek_honapok_kicsit_fele",
        s: f64::from_bits(0x3fd5a4c88b0e726d),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x4078600024c15259)),
        vagopont: Some(Idopont {
            datum_ordinal: 738557,
            mikroszekundum: 45293094924,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 1 years old."),
        felirat_magyar: Some("Legfeljebb 1 éves képek."),
        sav_angol: Some("Date Range:  Pictures up to 1 years old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 1 éves képek."),
    },
    CsuszkaMinta {
        nev: "evek_honapok_kicsit_tul",
        s: f64::from_bits(0x3fd5a4c8a088014f),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        napok: Some(f64::from_bits(0x40785fffdb3eade6)),
        vagopont: Some(Idopont {
            datum_ordinal: 738557,
            mikroszekundum: 45299151988,
            zonaeltolas_mikroszekundum: None,
        }),
        felirat_angol: Some("Pictures up to 12 months old."),
        felirat_magyar: Some("Legfeljebb 12 hónapos képek."),
        sav_angol: Some("Date Range:  Pictures up to 12 months old."),
        sav_magyar: Some("Dátumtartomány:  Legfeljebb 12 hónapos képek."),
    },
];

pub const HIBAS_CSUSZKA_MINTAK: &[CsuszkaHibaMinta] = &[
    CsuszkaHibaMinta {
        s: f64::from_bits(0xbfb999999999999a),
        tipus: "ValueError",
    },
    CsuszkaHibaMinta {
        s: f64::from_bits(0x3ff000001ad7f29b),
        tipus: "ValueError",
    },
    CsuszkaHibaMinta {
        s: f64::from_bits(0x7ff8000000000000),
        tipus: "ValueError",
    },
    CsuszkaHibaMinta {
        s: f64::from_bits(0x7ff0000000000000),
        tipus: "ValueError",
    },
    CsuszkaHibaMinta {
        s: f64::from_bits(0xfff0000000000000),
        tipus: "ValueError",
    },
];

pub const FELIRAT_MINTAK: &[FeliratMinta] = &[
    FeliratMinta {
        nev: "csonkolas_29_9",
        nap: f64::from_bits(0x403de66666666666),
        angol: "Pictures up to 29 days old.",
        magyar: "Legfeljebb 29 napos képek.",
        sav_angol: "Date Range:  Pictures up to 29 days old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 29 napos képek.",
    },
    FeliratMinta {
        nev: "nap_hatar",
        nap: f64::from_bits(0x403e000000000000),
        angol: "Pictures up to 4 weeks old.",
        magyar: "Legfeljebb 4 hetes képek.",
        sav_angol: "Date Range:  Pictures up to 4 weeks old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 4 hetes képek.",
    },
    FeliratMinta {
        nev: "het_csonkolas",
        nap: f64::from_bits(0x405179999999999a),
        angol: "Pictures up to 9 weeks old.",
        magyar: "Legfeljebb 9 hetes képek.",
        sav_angol: "Date Range:  Pictures up to 9 weeks old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 9 hetes képek.",
    },
    FeliratMinta {
        nev: "het_hatar",
        nap: f64::from_bits(0x4051800000000000),
        angol: "Pictures up to 2 months old.",
        magyar: "Legfeljebb 2 hónapos képek.",
        sav_angol: "Date Range:  Pictures up to 2 months old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 2 hónapos képek.",
    },
    FeliratMinta {
        nev: "honap_csonkolas",
        nap: f64::from_bits(0x4072be6666666666),
        angol: "Pictures up to 9 months old.",
        magyar: "Legfeljebb 9 hónapos képek.",
        sav_angol: "Date Range:  Pictures up to 9 months old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 9 hónapos képek.",
    },
    FeliratMinta {
        nev: "honap_12",
        nap: f64::from_bits(0x4077200000000000),
        angol: "Pictures up to 12 months old.",
        magyar: "Legfeljebb 12 hónapos képek.",
        sav_angol: "Date Range:  Pictures up to 12 months old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 12 hónapos képek.",
    },
    FeliratMinta {
        nev: "ev_hatar_alatt",
        nap: f64::from_bits(0x40785e6666666666),
        angol: "Pictures up to 12 months old.",
        magyar: "Legfeljebb 12 hónapos képek.",
        sav_angol: "Date Range:  Pictures up to 12 months old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 12 hónapos képek.",
    },
    FeliratMinta {
        nev: "ev_hatar",
        nap: f64::from_bits(0x4078600000000000),
        angol: "Pictures up to 1 years old.",
        magyar: "Legfeljebb 1 éves képek.",
        sav_angol: "Date Range:  Pictures up to 1 years old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 1 éves képek.",
    },
    FeliratMinta {
        nev: "negativ_nap",
        nap: f64::from_bits(0xbfeccccccccccccd),
        angol: "Pictures up to 0 days old.",
        magyar: "Legfeljebb 0 napos képek.",
        sav_angol: "Date Range:  Pictures up to 0 days old.",
        sav_magyar: "Dátumtartomány:  Legfeljebb 0 napos képek.",
    },
];

pub const VAGOPONT_MINTAK: &[VagopontMinta] = &[
    VagopontMinta {
        nev: "tort_nap",
        nap: f64::from_bits(0x3fb999999999999a),
        most: Idopont {
            datum_ordinal: 738946,
            mikroszekundum: 123456,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 738945,
            mikroszekundum: 77760123456,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "fel_nap",
        nap: f64::from_bits(0x3fe0000000000000),
        most: Idopont {
            datum_ordinal: 738946,
            mikroszekundum: 123456,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 738945,
            mikroszekundum: 43200123456,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "leap_nap",
        nap: f64::from_bits(0x4000000000000000),
        most: Idopont {
            datum_ordinal: 738947,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 738945,
            mikroszekundum: 45296123456,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "fel_mikro",
        nap: f64::from_bits(0x3d99739fdcab50dc),
        most: Idopont {
            datum_ordinal: 738946,
            mikroszekundum: 0,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 738946,
            mikroszekundum: 0,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "masfel_mikro",
        nap: f64::from_bits(0x3db316b7e5807ca5),
        most: Idopont {
            datum_ordinal: 738946,
            mikroszekundum: 0,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 738945,
            mikroszekundum: 86399999998,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "minusz_fel_mikro",
        nap: f64::from_bits(0xbd99739fdcab50dc),
        most: Idopont {
            datum_ordinal: 738946,
            mikroszekundum: 0,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 738946,
            mikroszekundum: 0,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_ellenpelda",
        nap: f64::from_bits(0x4006f209d276dad3),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 731642,
            mikroszekundum: 22660733583,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_01",
        nap: f64::from_bits(0x40bf9a20404b2015),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 723555,
            mikroszekundum: 386965337,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_02",
        nap: f64::from_bits(0x40af84c167a78d5e),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 727610,
            mikroszekundum: 65034650279,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_03",
        nap: f64::from_bits(0x40bd9d6a789856fa),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 724063,
            mikroszekundum: 61737739569,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_04",
        nap: f64::from_bits(0x40bc61c20bd12444),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 724379,
            mikroszekundum: 32181148221,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_05",
        nap: f64::from_bits(0x40b555979fb3b61a),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 726183,
            mikroszekundum: 46498682595,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_06",
        nap: f64::from_bits(0x40901222452db2ac),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 730616,
            mikroszekundum: 51580176687,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_07",
        nap: f64::from_bits(0x40a2c5960a9c5fbe),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 729242,
            mikroszekundum: 29152232773,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_08",
        nap: f64::from_bits(0x40bf1fedb7fa547c),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 723677,
            mikroszekundum: 17441678295,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_09",
        nap: f64::from_bits(0x40ab1c629d7ec7fe),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 728174,
            mikroszekundum: 81030409557,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_10",
        nap: f64::from_bits(0x40b304463f310908),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 726776,
            mikroszekundum: 73963418055,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_11",
        nap: f64::from_bits(0x40bbefe219fa19be),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 724493,
            mikroszekundum: 21362480257,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_12",
        nap: f64::from_bits(0x40af676a6bc47130),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 727625,
            mikroszekundum: 36513189171,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_13",
        nap: f64::from_bits(0x40bdb23293a2fc62),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 724042,
            mikroszekundum: 80602089041,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_14",
        nap: f64::from_bits(0x40bf4931df536e9c),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 723635,
            mikroszekundum: 80839803417,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_15",
        nap: f64::from_bits(0x40bc31c9705d97a1),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 724427,
            mikroszekundum: 29686088985,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_16",
        nap: f64::from_bits(0x40bfd7306b8e1b16),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 723493,
            mikroszekundum: 81329930945,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_17",
        nap: f64::from_bits(0x40a9fd460c3ab738),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 728318,
            mikroszekundum: 42651165875,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_18",
        nap: f64::from_bits(0x40b226c30e86e380),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 726998,
            mikroszekundum: 31840075533,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_19",
        nap: f64::from_bits(0x40b7b2838b7792c2),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 725578,
            mikroszekundum: 53275359483,
            zonaeltolas_mikroszekundum: None,
        },
    },
    VagopontMinta {
        nev: "kerekitesi_20",
        nap: f64::from_bits(0x40b5b3531a3dcdb9),
        most: Idopont {
            datum_ordinal: 731645,
            mikroszekundum: 11271727220,
            zonaeltolas_mikroszekundum: None,
        },
        vagopont: Idopont {
            datum_ordinal: 726089,
            mikroszekundum: 69624631597,
            zonaeltolas_mikroszekundum: None,
        },
    },
];
