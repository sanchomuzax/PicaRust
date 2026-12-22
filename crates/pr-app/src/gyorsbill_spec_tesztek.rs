//! A teljes specifikációs kötéslista független elvárásai és a vitás kapuk.

use super::tesztek::{nezo, parancs, projektlap, racs};
use super::{felold, Allapot, Felulet, Nezettipus, ParancsAzonosito, KOTESEK};

#[derive(Clone, Copy)]
enum ProbaAllapot {
    Racs,
    Nezo,
    ProjektlapSav,
    Talka,
}

struct SpecKotes {
    billentyu: &'static str,
    felulet: ProbaAllapot,
    parancs: &'static str,
    forras: &'static str,
}

/// A specifikáció 3.3, 4.1, 5. és 10.3 sorai szerinti új és helyesbített kötések.
/// A parancsnevek a tábla kódjától független, felhasználói műveletek.
const SPEC_KOTESEK: &[SpecKotes] = &[
    SpecKotes {
        billentyu: "Ctrl+0",
        felulet: ProbaAllapot::Racs,
        parancs: "JobbFiokValtas",
        forras: "spec 10.3 Ctrl+0",
    },
    SpecKotes {
        billentyu: "Ctrl+F7",
        felulet: ProbaAllapot::Racs,
        parancs: "HasonloKepKeresese",
        forras: "spec 10.3 Ctrl+F7",
    },
    SpecKotes {
        billentyu: "Ctrl+F8",
        felulet: ProbaAllapot::Racs,
        parancs: "HasonlosagMintaTorlese",
        forras: "spec 10.3 Ctrl+F8",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+B",
        felulet: ProbaAllapot::Racs,
        parancs: "FeketeFeherEffektus",
        forras: "spec 10.3 Ctrl+Shift+B; 2.5 #31",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+B",
        felulet: ProbaAllapot::Nezo,
        parancs: "FeketeFeherEffektus",
        forras: "spec 10.3 Ctrl+Shift+B; 2.5 #31",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+E",
        felulet: ProbaAllapot::Racs,
        parancs: "AutomatikusJavitas",
        forras: "spec 10.3 Ctrl+Shift+E; 2.5 #32",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+E",
        felulet: ProbaAllapot::Nezo,
        parancs: "AutomatikusJavitas",
        forras: "spec 10.3 Ctrl+Shift+E; 2.5 #32",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+H",
        felulet: ProbaAllapot::Racs,
        parancs: "VizszintesTukrozes",
        forras: "spec 10.3 Ctrl+Shift+H; 2.5 #35",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+H",
        felulet: ProbaAllapot::Nezo,
        parancs: "VizszintesTukrozes",
        forras: "spec 10.3 Ctrl+Shift+H; 2.5 #35",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+V",
        felulet: ProbaAllapot::Racs,
        parancs: "FuggolegesTukrozes",
        forras: "spec 10.3 Ctrl+Shift+V; 2.5 #36",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+V",
        felulet: ProbaAllapot::Nezo,
        parancs: "FuggolegesTukrozes",
        forras: "spec 10.3 Ctrl+Shift+V; 2.5 #36",
    },
    SpecKotes {
        billentyu: "F11",
        felulet: ProbaAllapot::Racs,
        parancs: "TeljesKepernyoValtas",
        forras: "spec 10.10 F11; PicasaPy shortcutViewerFullscreen",
    },
    SpecKotes {
        billentyu: "F11",
        felulet: ProbaAllapot::Nezo,
        parancs: "TeljesKepernyoValtas",
        forras: "spec 10.10 F11; PicasaPy shortcutViewerFullscreen",
    },
    SpecKotes {
        billentyu: "Ctrl+9",
        felulet: ProbaAllapot::Nezo,
        parancs: "BalFiokValtas",
        forras: "spec 10.34 és 12.14: csak a szerkesztőnézőben; 10.22 editpanel/toggle_left_drawer",
    },
    SpecKotes {
        billentyu: "Shift+Home",
        felulet: ProbaAllapot::Racs,
        parancs: "KijelolesBovitesAMappaElejeig",
        forras: "picasa-eger-es-kijeloles.md 12.2, 0x00718880",
    },
    SpecKotes {
        billentyu: "Shift+End",
        felulet: ProbaAllapot::Racs,
        parancs: "KijelolesBovitesAMappaVegeig",
        forras: "picasa-eger-es-kijeloles.md 12.2, 0x00718930",
    },
    SpecKotes {
        billentyu: "Ctrl+Home",
        felulet: ProbaAllapot::Racs,
        parancs: "GorgetesAKonyvtarElejere",
        forras: "picasa-eger-es-kijeloles.md 12.2, 0x0076a2f0",
    },
    SpecKotes {
        billentyu: "Ctrl+End",
        felulet: ProbaAllapot::Racs,
        parancs: "GorgetesAzUtolsoMappahoz",
        forras: "picasa-eger-es-kijeloles.md 12.2, 0x0076a400",
    },
    SpecKotes {
        billentyu: "Esc",
        felulet: ProbaAllapot::ProjektlapSav,
        parancs: "ProjektlapBezarasa",
        forras: "kollazs-panel-ui-spec.md 3.3, cancelbutton escapekey 1",
    },
    SpecKotes {
        billentyu: "Home",
        felulet: ProbaAllapot::Racs,
        parancs: "ElsoKepKijelolese",
        forras: "spec 2.5 #40, 0x0076a390 -> 0x00718880; 5 Home",
    },
    SpecKotes {
        billentyu: "End",
        felulet: ProbaAllapot::Racs,
        parancs: "UtolsoKepKijelolese",
        forras: "spec 2.5 #41, 0x0076a400 -> 0x00718930; 5 End",
    },
    SpecKotes {
        billentyu: "Ctrl+Left",
        felulet: ProbaAllapot::ProjektlapSav,
        parancs: "ProjektlapElozo",
        forras: "spec 10.15 Ctrl+Left, 0x005b23a6",
    },
    SpecKotes {
        billentyu: "Ctrl+Right",
        felulet: ProbaAllapot::ProjektlapSav,
        parancs: "ProjektlapKovetkezo",
        forras: "spec 10.15 Ctrl+Right, 0x005b23b6",
    },
    SpecKotes {
        billentyu: "Ctrl+Tab",
        felulet: ProbaAllapot::ProjektlapSav,
        parancs: "ProjektlapKovetkezo",
        forras: "spec 10.15 Ctrl+Tab, 0x005b23c8",
    },
    SpecKotes {
        billentyu: "Ctrl+Shift+Tab",
        felulet: ProbaAllapot::ProjektlapSav,
        parancs: "ProjektlapElozo",
        forras: "spec 10.15 Ctrl+Shift+Tab, 0x005b23c8 Shift-ág",
    },
    SpecKotes {
        billentyu: "Ctrl+W",
        felulet: ProbaAllapot::ProjektlapSav,
        parancs: "ProjektlapBezarasa",
        forras: "spec 10.15 Ctrl+W, 0x005b23dd",
    },
    SpecKotes {
        billentyu: "Ctrl+Left",
        felulet: ProbaAllapot::Racs,
        parancs: "ElozoKepKijelolese",
        forras: "spec 12.16: a könyvtári rácsban az előző képet jelöli ki",
    },
    SpecKotes {
        billentyu: "Shift+F1",
        felulet: ProbaAllapot::Racs,
        parancs: "Temasugo",
        forras: "spec 6; PicasaPy MainKeyboardShortcuts.qml shortcutHelpContext",
    },
    SpecKotes {
        billentyu: "Enter",
        felulet: ProbaAllapot::Racs,
        parancs: "KepNezeteSzerkesztese",
        forras: "spec 3.3 0xd6e498; 4.1; 5 Enter",
    },
    SpecKotes {
        billentyu: "Esc",
        felulet: ProbaAllapot::Nezo,
        parancs: "VisszateresAKonyvtarba",
        forras: "spec 4.1; 5 Esc",
    },
    SpecKotes {
        billentyu: "Ctrl+H",
        felulet: ProbaAllapot::Talka,
        parancs: "KijelolesMegtartasa",
        forras: "spec 4.1 0x00732ee0; 5 Ctrl+H",
    },
];

fn proba_allapot(hely: ProbaAllapot) -> Allapot {
    match hely {
        ProbaAllapot::Racs => racs(),
        ProbaAllapot::Nezo => nezo(),
        ProbaAllapot::ProjektlapSav => projektlap(),
        ProbaAllapot::Talka => Allapot {
            felulet: Felulet::Talka,
            talcaban_van_kijeloles: true,
            ..racs()
        },
    }
}

#[test]
fn minden_felsorolt_kotes_a_spec_parancsara_oldodik_fel() {
    for kotes in SPEC_KOTESEK {
        let kapott = felold(kotes.billentyu, proba_allapot(kotes.felulet))
            .map(|talalat| format!("{:?}", talalat.parancsazonosito));
        assert_eq!(
            kapott.as_deref(),
            Some(kotes.parancs),
            "{} ({})",
            kotes.billentyu,
            kotes.forras
        );
    }
}

#[test]
fn a_kotelezo_kotesek_nincsenek_a_kihagyott_listaban() {
    for billentyu in [
        "Ctrl+0",
        "Ctrl+F7",
        "Ctrl+F8",
        "Ctrl+Shift+B",
        "Ctrl+Shift+E",
        "Ctrl+Shift+H",
        "Ctrl+Shift+V",
        "F11",
        "Ctrl+9",
        "Home",
        "End",
        "Shift+Home",
        "Shift+End",
        "Ctrl+Home",
        "Ctrl+End",
        "Ctrl+Left",
        "Ctrl+Right",
        "Ctrl+Tab",
        "Ctrl+Shift+Tab",
        "Ctrl+W",
        "Shift+F1",
        "Enter",
        "Esc",
        "Ctrl+H",
    ] {
        assert!(
            KOTESEK.iter().any(|kotes| kotes.billentyu == billentyu),
            "hiányzó kötés: {billentyu}"
        );
    }
}

#[test]
fn a_delete_es_az_alt_enter_a_nezoben_is_a_spec_parancsara_oldodik_fel() {
    assert_eq!(
        parancs("Delete", nezo()),
        None,
        "a nézőben a sima Delete nem töröl (#600)"
    );
    assert!(
        parancs("Ctrl+Delete", nezo()).is_some(),
        "a nézőben a Ctrl+Delete töröl"
    );
    assert_eq!(
        felold("Alt+Enter", nezo()).map(|kotes| format!("{:?}", kotes.parancsazonosito)),
        Some("Tulajdonsagok".to_owned()),
        "spec 4.1: Alt+Enter a nézőben is él"
    );
}

/// Spec 3.3 Kép-menürekordjának rács-hatókörét és a tényleges `felold` útvonalát külön ellenőrzi;
/// a Ctrl+3 billentyűre a spec 10.3 elsődleges Nézet-menürekordja oldódik fel.
#[test]
fn a_ctrl_3_kep_menu_racsrekordja_a_feloldasi_uton_elso_nezetparancsot_adja() {
    let kep_rekord = KOTESEK.iter().find(|kotes| {
        kotes.billentyu == "Ctrl+3"
            && kotes.parancsazonosito == ParancsAzonosito::KepNezeteSzerkesztese
    });
    assert!(
        kep_rekord.is_some(),
        "spec 3.3 0xd6e498: hiányzó Kép-rekord"
    );
    let Some(kep_rekord) = kep_rekord else { return };
    assert_eq!(kep_rekord.hatokor, super::Hatokor::Racs);
    assert!(kep_rekord.menutetelek.contains(&"menuPictureViewAndEdit"));
    for nezettipus in [
        Nezettipus::Mappa,
        Nezettipus::Album,
        Nezettipus::EmberekAlbum,
    ] {
        let allapot = Allapot {
            nezettipus,
            ..racs()
        };
        assert_eq!(
            felold("Ctrl+3", allapot).map(|kotes| kotes.parancsazonosito),
            Some(ParancsAzonosito::SzerkesztesiNezet),
            "spec 10.3 0x005e624f, {allapot:?}"
        );
    }
    let kijeloles_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    let mezoben = Allapot {
        szovegmezo_fokuszban: true,
        ..racs()
    };
    let gyujtemeny = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..racs()
    };
    let egyeb = Allapot {
        felulet: Felulet::Egyeb,
        ..racs()
    };
    let talka = Allapot {
        felulet: Felulet::Talka,
        talcaban_van_kijeloles: true,
        ..racs()
    };
    for allapot in [
        nezo(),
        kijeloles_nelkul,
        mezoben,
        gyujtemeny,
        egyeb,
        talka,
        projektlap(),
    ] {
        assert_eq!(parancs("Ctrl+3", allapot), None, "{allapot:?}");
    }
}

#[test]
fn a_ctrl_shift_p_mappaban_es_albumokban_nem_ures_nezetben_el() {
    let mappa_kijeloles_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    assert_eq!(
        parancs("Ctrl+Shift+P", mappa_kijeloles_nelkul),
        Some(super::ParancsAzonosito::IndexkepekNyomtatasa),
        "spec 3.3 0xd6e274 és 5: a mappaparancs kijelölés nélkül is aktív"
    );

    let ures_mappa = Allapot {
        aktualis_nezet_ures: true,
        ..mappa_kijeloles_nelkul
    };
    assert_eq!(
        parancs("Ctrl+Shift+P", ures_mappa),
        None,
        "spec 5: üres mappában tiltott"
    );

    for nezettipus in [Nezettipus::Album, Nezettipus::EmberekAlbum] {
        let allapot = Allapot {
            nezettipus,
            ..mappa_kijeloles_nelkul
        };
        assert_eq!(
            parancs("Ctrl+Shift+P", allapot),
            Some(super::ParancsAzonosito::IndexkepekNyomtatasa),
            "spec 3.3 Mappa/Album és 5: az indexképnyomtatás albumokban is él, {allapot:?}"
        );
    }

    let gyujtemeny = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..mappa_kijeloles_nelkul
    };
    assert_eq!(parancs("Ctrl+Shift+P", gyujtemeny), None);

    for nezettipus in [Nezettipus::Album, Nezettipus::EmberekAlbum] {
        let ures = Allapot {
            nezettipus,
            ..ures_mappa
        };
        assert_eq!(
            parancs("Ctrl+Shift+P", ures),
            None,
            "spec 5: üres albumban tiltott, {ures:?}"
        );
    }
    let mezoben = Allapot {
        szovegmezo_fokuszban: true,
        ..racs()
    };
    for allapot in [nezo(), mezoben, projektlap()] {
        assert_eq!(parancs("Ctrl+Shift+P", allapot), None, "{allapot:?}");
    }
}

/// Spec 10.34 (Picasa 3.9, `job-121`/`job-122`): a `Ctrl+9` a könyvtárnézetben látható hatás
/// nélküli, a szerkesztőnézőben ki- és bekapcsolja a bal fiókot; 12.14: a könyvtárban a
/// `0x00579330` őr tiltja. PicasaPy `PhotoViewerEditWorkflow.qml`: `enabled: viewer.visible`,
/// tehát aktuális kép sem kell.
#[test]
fn a_ctrl_9_csak_a_nezoben_valtja_a_bal_fiokot() {
    let kep_nelkul = Allapot {
        nezoben_aktualis_kep: false,
        ..nezo()
    };
    let album = Allapot {
        nezettipus: Nezettipus::Album,
        ..nezo()
    };
    let szemely = Allapot {
        nezettipus: Nezettipus::EmberekAlbum,
        ..nezo()
    };
    for allapot in [nezo(), kep_nelkul, album, szemely] {
        assert_eq!(
            parancs("Ctrl+9", allapot),
            Some(ParancsAzonosito::BalFiokValtas),
            "{allapot:?}"
        );
    }
    let mezoben = Allapot {
        szovegmezo_fokuszban: true,
        ..nezo()
    };
    let gyujtemeny = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..nezo()
    };
    let egyeb = Allapot {
        felulet: Felulet::Egyeb,
        ..racs()
    };
    let talka = Allapot {
        felulet: Felulet::Talka,
        talcaban_van_kijeloles: true,
        ..racs()
    };
    for allapot in [racs(), mezoben, gyujtemeny, egyeb, talka, projektlap()] {
        assert_eq!(parancs("Ctrl+9", allapot), None, "{allapot:?}");
    }
}

#[test]
fn a_kepparancsokhoz_kijeloles_vagy_nezobeli_aktualis_kep_kell() {
    use super::ParancsAzonosito as P;

    for (billentyu, vart, forras) in [
        ("F4", P::CsillagAllapotValtas, "spec 10.10 és 10.13"),
        (
            "Ctrl+Shift+B",
            P::FeketeFeherEffektus,
            "spec 10.3 Ctrl+Shift+B és 2.5 #31",
        ),
        (
            "Ctrl+Shift+E",
            P::AutomatikusJavitas,
            "spec 10.3 Ctrl+Shift+E és 2.5 #32",
        ),
        (
            "Ctrl+Shift+H",
            P::VizszintesTukrozes,
            "spec 10.3 Ctrl+Shift+H és 2.5 #35",
        ),
        (
            "Ctrl+Shift+V",
            P::FuggolegesTukrozes,
            "spec 10.3 Ctrl+Shift+V és 2.5 #36",
        ),
        ("Alt+Enter", P::Tulajdonsagok, "spec 3.3 0xd6e560 és 4.1"),
    ] {
        for allapot in [racs(), nezo()] {
            assert_eq!(
                parancs(billentyu, allapot),
                Some(vart),
                "{forras}: {billentyu} {allapot:?}"
            );
        }
        let kijeloles_nelkul = Allapot {
            kijelolt_sorok: 0,
            ..racs()
        };
        let aktualis_kep_nelkul = Allapot {
            nezoben_aktualis_kep: false,
            ..nezo()
        };
        for allapot in [kijeloles_nelkul, aktualis_kep_nelkul] {
            assert_eq!(
                parancs(billentyu, allapot),
                None,
                "{forras}, spec §5 és §4.1 célkép-kapu: {billentyu} {allapot:?}"
            );
        }
    }

    assert_eq!(
        parancs("Ctrl+8", racs()),
        Some(P::CsillagAllapotValtas),
        "spec 10.3 Ctrl+8: kijelölt képre oldódik fel"
    );
    let kijeloles_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    assert_eq!(
        parancs("Ctrl+8", kijeloles_nelkul),
        None,
        "spec 10.3 Ctrl+8: kijelölés nélkül nincs célkép"
    );
}

#[test]
fn a_f1_es_shift_f1_azonos_feluleti_hatokoru() {
    let racs = racs();
    let nezo = nezo();
    let egyeb = Allapot {
        felulet: Felulet::Egyeb,
        ..racs
    };
    let talka = Allapot {
        felulet: Felulet::Talka,
        ..racs
    };
    for allapot in [racs, nezo, egyeb, projektlap()] {
        assert_eq!(
            parancs("F1", allapot),
            Some(super::ParancsAzonosito::Sugo),
            "PicasaPy MainKeyboardShortcuts.qml: F1 hatóköre"
        );
        assert_eq!(
            parancs("Shift+F1", allapot),
            Some(super::ParancsAzonosito::Temasugo),
            "spec 11. #4462: Shift+F1 ugyanazon a főablak-hatókörön él"
        );
    }
    assert_eq!(parancs("F1", talka), None);
    assert_eq!(parancs("Shift+F1", talka), None);
}

#[test]
fn az_f11_idorendben_nem_el_a_ctrl5_visszavalt() {
    let racs = racs();
    let nezo = nezo();
    let idorend = Allapot {
        felulet: Felulet::Egyeb,
        ..racs
    };
    assert_eq!(
        parancs("F11", idorend),
        None,
        "PicasaPy MainKeyboardShortcuts.qml shortcutViewerFullscreen: Időrendben tiltott"
    );
    assert_eq!(
        parancs("Ctrl+5", idorend),
        Some(super::ParancsAzonosito::Idorend),
        "spec 11. #4462: nyitott Időrendből a Ctrl+5 visszavált"
    );
    assert_eq!(
        parancs("Ctrl+5", racs),
        Some(super::ParancsAzonosito::Idorend)
    );
    assert_eq!(parancs("Ctrl+5", nezo), None);
    assert_eq!(
        parancs("Ctrl+5", projektlap()),
        Some(super::ParancsAzonosito::Idorend),
        "spec 10.13: a lapsáv a nem saját billentyűit továbbadja"
    );
    let diavetites = Allapot {
        diavetites_fut: true,
        ..idorend
    };
    assert_eq!(parancs("Ctrl+5", diavetites), None);
}

#[test]
fn a_return_alakok_az_enter_alakok_alaesesei() {
    let racs = racs();
    assert_eq!(felold("Return", racs), felold("Enter", racs));
    assert_eq!(felold("Ctrl+Return", racs), felold("Ctrl+Enter", racs));
    assert_eq!(felold("Alt+Return", racs), felold("Alt+Enter", racs));
}

/// Nyitott projektlap nélkül; a lapváltó billentyűk a nézet forrásától függetlenek.
#[test]
fn a_gyujtemenyben_csak_a_ctrl_enter_mappakeresese_el() {
    let gyujtemeny = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..racs()
    };
    for kotes in KOTESEK {
        if kotes.billentyu != "Ctrl+Enter" {
            assert_eq!(
                parancs(kotes.billentyu, gyujtemeny),
                None,
                "{}",
                kotes.billentyu
            );
        }
    }
    let kijeloles_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..gyujtemeny
    };
    assert_eq!(
        parancs("Ctrl+Enter", kijeloles_nelkul).map(|p| format!("{p:?}")),
        Some("MappaLemezenKeresese".to_owned())
    );
}

#[test]
fn a_leltar_tizenkent_teteleinek_spec_szerinti_negativ_esetei() {
    let focus = Allapot {
        szovegmezo_fokuszban: true,
        ..racs()
    };
    let vetites = Allapot {
        diavetites_fut: true,
        ..racs()
    };
    let nincs_mappa = Allapot {
        aktualis_mappa_utvonala_nem_ures: false,
        ..racs()
    };
    let ures_kijeloles = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    let aktiv_keresomezo = Allapot {
        szovegmezo_fokuszban: true,
        keresomezo_fokuszban: true,
        kereses_aktiv: false,
        ..racs()
    };
    let esetek = [
        ("Ctrl+A", focus),
        ("Ctrl+D", ures_kijeloles),
        ("Ctrl+I", focus),
        ("Ctrl+K", focus),
        ("Ctrl+8", vetites),
        ("F4", focus),
        ("F3", focus),
        ("Ctrl+F", aktiv_keresomezo),
        ("F5", nincs_mappa),
        ("Ctrl+F6", focus),
        ("Ctrl+Shift+G", vetites),
        ("Ctrl+Delete", ures_kijeloles),
    ];
    for (billentyu, allapot) in esetek {
        assert_eq!(parancs(billentyu, allapot), None, "{billentyu} {allapot:?}");
    }

    let altalanos_szovegmezo = Allapot {
        szovegmezo_fokuszban: true,
        keresomezo_fokuszban: false,
        ..racs()
    };
    for billentyu in [
        "Ctrl+A",
        "Ctrl+D",
        "Ctrl+I",
        "Ctrl+K",
        "Ctrl+8",
        "F4",
        "F3",
        "Ctrl+F",
        "F5",
        "Ctrl+F6",
        "Ctrl+Shift+G",
        "Ctrl+Delete",
    ] {
        assert_eq!(
            parancs(billentyu, altalanos_szovegmezo),
            None,
            "szövegmező-fókusz: {billentyu}"
        );
    }

    let nezo = nezo();
    for billentyu in [
        "Ctrl+A",
        "Ctrl+D",
        "Ctrl+I",
        "Ctrl+K",
        "Ctrl+8",
        "F3",
        "Ctrl+F",
        "F5",
        "Ctrl+F6",
        "Ctrl+Shift+G",
    ] {
        assert_eq!(parancs(billentyu, nezo), None, "néző: {billentyu}");
    }
    assert_eq!(
        parancs("F4", nezo),
        Some(super::ParancsAzonosito::CsillagAllapotValtas),
        "F4 a nézőben a PicasaPy szerint él"
    );
    assert_eq!(
        parancs("Ctrl+Delete", nezo),
        Some(super::ParancsAzonosito::LemezrolTorles),
        "Ctrl+Delete a nézőben a PicasaPy szerint él"
    );

    let ures_album_kijeloles_nelkul = Allapot {
        nezettipus: Nezettipus::Album,
        aktualis_nezet_ures: true,
        kijelolt_sorok: 0,
        megnyitott_sajat_album_ures: true,
        ..racs()
    };
    assert_eq!(
        parancs("Delete", ures_album_kijeloles_nelkul),
        None,
        "spec 5: üres albumon, kijelölés nélkül a Delete tiltott"
    );

    let ures_nezet = Allapot {
        aktualis_nezet_ures: true,
        ..racs()
    };
    for billentyu in ["Ctrl+A", "Ctrl+I", "Ctrl+4", "Ctrl+Shift+P"] {
        assert_eq!(parancs(billentyu, ures_nezet), None, "spec 5: {billentyu}");
    }

    for billentyu in [
        "Ctrl+D",
        "Ctrl+R",
        "Ctrl+Shift+R",
        "F2",
        "Ctrl+Shift+O",
        "Ctrl+Shift+S",
        "Ctrl+P",
        "Ctrl+E",
        "Ctrl+3",
        "Enter",
        "Delete",
        "Ctrl+Delete",
    ] {
        assert_eq!(
            parancs(billentyu, ures_kijeloles),
            None,
            "spec 5 és 12.1: {billentyu}"
        );
    }

    let ures_talka = Allapot {
        felulet: Felulet::Talka,
        talcaban_van_kijeloles: false,
        ..racs()
    };
    assert_eq!(parancs("Ctrl+H", ures_talka), None, "spec 5: üres tálca");
}
