// Generált fájl: a futtatott PicasaPy átvétele (`pmp_439_picasapy_folyamat_meres.py`).
struct FolyamatMappa {
    jelszo: Option<&'static str>,
    contacts: Option<&'static str>,
    hianyzik: bool,
}

struct FolyamatEset {
    nev: &'static str,
    tarolt_elotte: Option<&'static str>,
    kapcsolo_elotte: bool,
    mappak: &'static [FolyamatMappa],
    tarolt_utana: Option<&'static str>,
    kapcsolo_utana: bool,
    figyelmeztetesek: &'static [&'static str],
    hibaval_zarult: bool,
}

const PICASAPY_FOLYAMAT_ESETEK: &[FolyamatEset] = &[
    FolyamatEset {
        nev: "masodik_mappa_hibaja",
        tarolt_elotte: None,
        kapcsolo_elotte: true,
        mappak: &[
            FolyamatMappa { jelszo: Some("0123456789ABCDEF0123456789abcdef"), contacts: Some("<contacts><contact id=\"a\" name=\"Törött\"/></contacts><tail>"), hianyzik: false },
            FolyamatMappa { jelszo: None, contacts: None, hianyzik: true },
        ],
        tarolt_utana: Some("0123456789abcdef0123456789abcdef"),
        kapcsolo_utana: false,
        figyelmeztetesek: &["A Picasa contacts.xml nem vehető át", "A Picasa-import elakadt"],
        hibaval_zarult: true,
    },
    FolyamatEset {
        nev: "uj_jelszo_zarolja_a_rejtetteket",
        tarolt_elotte: None,
        kapcsolo_elotte: true,
        mappak: &[
            FolyamatMappa { jelszo: Some("0123456789ABCDEF0123456789abcdef"), contacts: None, hianyzik: false },
        ],
        tarolt_utana: Some("0123456789abcdef0123456789abcdef"),
        kapcsolo_utana: false,
        figyelmeztetesek: &[],
        hibaval_zarult: false,
    },
    FolyamatEset {
        nev: "uj_jelszo_kikapcsolt_kapcsoloval",
        tarolt_elotte: None,
        kapcsolo_elotte: false,
        mappak: &[
            FolyamatMappa { jelszo: Some("0123456789ABCDEF0123456789abcdef"), contacts: None, hianyzik: false },
        ],
        tarolt_utana: Some("0123456789abcdef0123456789abcdef"),
        kapcsolo_utana: false,
        figyelmeztetesek: &[],
        hibaval_zarult: false,
    },
    FolyamatEset {
        nev: "meglevo_jelszo_db3_nelkul",
        tarolt_elotte: Some("picasapy-pbkdf2-sha256$1$QUJD$QUJD"),
        kapcsolo_elotte: true,
        mappak: &[
            FolyamatMappa { jelszo: None, contacts: None, hianyzik: false },
        ],
        tarolt_utana: Some("picasapy-pbkdf2-sha256$1$QUJD$QUJD"),
        kapcsolo_utana: true,
        figyelmeztetesek: &[],
        hibaval_zarult: false,
    },
    FolyamatEset {
        nev: "meglevo_jelszo_db3_jelszoval",
        tarolt_elotte: Some("picasapy-pbkdf2-sha256$1$QUJD$QUJD"),
        kapcsolo_elotte: true,
        mappak: &[
            FolyamatMappa { jelszo: Some("0123456789ABCDEF0123456789abcdef"), contacts: None, hianyzik: false },
        ],
        tarolt_utana: Some("picasapy-pbkdf2-sha256$1$QUJD$QUJD"),
        kapcsolo_utana: true,
        figyelmeztetesek: &[],
        hibaval_zarult: false,
    },
    FolyamatEset {
        nev: "nincs_jelszo_sehol",
        tarolt_elotte: None,
        kapcsolo_elotte: true,
        mappak: &[
            FolyamatMappa { jelszo: None, contacts: None, hianyzik: false },
        ],
        tarolt_utana: None,
        kapcsolo_utana: true,
        figyelmeztetesek: &[],
        hibaval_zarult: false,
    },
    FolyamatEset {
        nev: "csak_a_masodik_mappaban",
        tarolt_elotte: None,
        kapcsolo_elotte: true,
        mappak: &[
            FolyamatMappa { jelszo: None, contacts: None, hianyzik: false },
            FolyamatMappa { jelszo: Some("fedcba9876543210fedcba9876543210"), contacts: None, hianyzik: false },
        ],
        tarolt_utana: Some("fedcba9876543210fedcba9876543210"),
        kapcsolo_utana: false,
        figyelmeztetesek: &[],
        hibaval_zarult: false,
    },
    FolyamatEset {
        nev: "mindket_mappaban_az_elso_dont",
        tarolt_elotte: None,
        kapcsolo_elotte: true,
        mappak: &[
            FolyamatMappa { jelszo: Some("0123456789ABCDEF0123456789abcdef"), contacts: None, hianyzik: false },
            FolyamatMappa { jelszo: Some("fedcba9876543210fedcba9876543210"), contacts: None, hianyzik: false },
        ],
        tarolt_utana: Some("0123456789abcdef0123456789abcdef"),
        kapcsolo_utana: false,
        figyelmeztetesek: &[],
        hibaval_zarult: false,
    },
    FolyamatEset {
        nev: "hibas_xml_a_masodik_mappaban",
        tarolt_elotte: None,
        kapcsolo_elotte: false,
        mappak: &[
            FolyamatMappa { jelszo: None, contacts: None, hianyzik: false },
            FolyamatMappa { jelszo: None, contacts: Some("<contacts><contact id=\"a\" name=\"Törött\"/></contacts><tail>"), hianyzik: false },
        ],
        tarolt_utana: None,
        kapcsolo_utana: false,
        figyelmeztetesek: &["A Picasa contacts.xml nem vehető át"],
        hibaval_zarult: false,
    },
];
