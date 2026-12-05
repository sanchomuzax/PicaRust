//! A kötések hatóköre, tiltásai és a funkcióleltár billentyűsorai. A mérce sorrendje: az eredeti
//! Picasa spec; ahol hallgat, a PicasaPy QML. A 2.4 szerint ellentmondáskor a menüsáv rekordtáblája
//! dönt. A várt hatókörök forrása soronként szerepel, nem a `KOTESEK` táblából származik.

use std::collections::BTreeSet;

use super::tesztek::{minden_allapot, nezo, parancs, racs};
use super::{felold, kotes_engedelyezett, Allapot, Felulet, Nezettipus, ParancsAzonosito, KOTESEK};
const FUNKCIOLELTAR: &str = include_str!("../../../docs/leltar/funkcioleltar.csv");

/// Billentyűnként az engedélyezett felületek: `R` rács, `N` néző, `E` más, `T` képtálca.
/// Minden elvárt sor közvetlenül megadja az elvárás forrását.
const HATOKOROK: &[(&str, &str, &str)] = &[
    ("Ctrl+0", "R", "spec 10.3 Ctrl+0"),
    ("Ctrl+A", "R", "spec 2.5 #16 és 3.3 0xd6dc48"),
    ("Ctrl+D", "R", "spec 2.5 #18 és 3.3 0xd6dc84"),
    ("Ctrl+I", "R", "spec 2.5 #17 és 3.3 0xd6dc70"),
    ("Ctrl+K", "R", "spec 6.2 #3"),
    ("Ctrl+T", "R", "spec 2.5 #12 és 3.3 0xd6e018"),
    ("Ctrl+8", "R", "spec 10.3 Ctrl+8"),
    (
        "F4",
        "RN",
        "spec 10.10, 10.13; PicasaPy MainKeyboardShortcuts.qml:70-78",
    ),
    (
        "F3",
        "R",
        "spec 10.10; PicasaPy MainKeyboardShortcuts.qml:54-64",
    ),
    ("Ctrl+F", "R", "spec 10.3 Ctrl+F; 6.2 #2"),
    ("F5", "R", "spec 10.10 és 10.22"),
    ("Ctrl+F6", "R", "spec 10.3 Ctrl+F6"),
    (
        "Ctrl+F7",
        "R",
        "spec 10.3 Ctrl+F7; PicasaPy MainKeyboardShortcuts.qml:137-143",
    ),
    (
        "Ctrl+F8",
        "R",
        "spec 10.3 Ctrl+F8; PicasaPy MainKeyboardShortcuts.qml:146-152",
    ),
    (
        "Ctrl+Shift+G",
        "R",
        "spec 10.22; PicasaPy MainKeyboardShortcuts.qml:206-214",
    ),
    (
        "Ctrl+Shift+B",
        "RN",
        "spec 10.3, 10.13; PicasaPy MainKeyboardShortcuts.qml:170-186",
    ),
    (
        "Ctrl+Shift+E",
        "RN",
        "spec 10.3, 10.13; PicasaPy MainKeyboardShortcuts.qml:189-203",
    ),
    (
        "Ctrl+Shift+H",
        "RN",
        "spec 10.3; PicasaPy MainKeyboardShortcuts.qml:339-345",
    ),
    (
        "Ctrl+Shift+V",
        "RN",
        "spec 10.3; PicasaPy MainKeyboardShortcuts.qml:347-353",
    ),
    ("Ctrl+Delete", "RN", "spec 4.1 0x00730790/0x007327a0"),
    ("Delete", "RN", "spec 3.3 0xd6daf0; 4.1"),
    (
        "Shift+Delete",
        "RN",
        "PicasaPy MainKeyboardShortcuts.qml; spec 6 nem adja",
    ),
    ("Ctrl+N", "RNE", "spec 2.5 #1 és 3.3 0xd6d960"),
    (
        "Ctrl+O",
        "R",
        "spec 2.5 #2; PicasaPy PicasaMenuBar.qml:719-722",
    ),
    (
        "Ctrl+M",
        "R",
        "spec 2.5 #3; PicasaPy PicasaMenuBar.qml:709-712",
    ),
    ("Ctrl+Shift+O", "RN", "spec 2.5 #4 és 3.3 0xd6d9ec"),
    (
        "F2",
        "RN",
        "spec 2.5 #5; PicasaPy MainKeyboardShortcuts.qml:450-455",
    ),
    ("Ctrl+S", "RN", "spec 2.5 #7 és 3.3 0xd6da50"),
    ("Ctrl+Shift+S", "R", "spec 2.5 #6 és 3.3 0xd6dab4"),
    (
        "Ctrl+Enter",
        "RNT",
        "spec 2.5 #8 és 3.3 0xd6dadc/0xd6e2b0; 4.1 0x00732ee0",
    ),
    ("Ctrl+P", "RN", "spec 2.5 #10 és 3.3 0xd6db18"),
    ("Ctrl+E", "RN", "spec 2.5 #11 és 3.3 0xd6db2c"),
    (
        "Ctrl+X",
        "R",
        "spec 2.5 #13; PicasaPy MainKeyboardShortcuts.qml:296-300",
    ),
    ("Ctrl+C", "RN", "spec 2.5 #14 és 3.3 0xd6db94"),
    ("Ctrl+V", "R", "spec 2.5 #15 és 3.3 0xd6dba8"),
    ("Ctrl+1", "R", "spec 2.5 #19 és 3.3 0xd6dfb4"),
    ("Ctrl+2", "R", "spec 2.5 #20 és 3.3 0xd6dfc8"),
    ("Ctrl+3", "RN", "spec 2.5 #21 és 3.3 0xd6dfdc/0xd6e498"),
    ("Ctrl+4", "RNE", "spec 2.5 #23 és 3.3 0xd6e07c/0xd6e1d4"),
    (
        "Ctrl+5",
        "RE",
        "spec 2.5 #24; PicasaPy MainKeyboardShortcuts.qml:439-445",
    ),
    (
        "Ctrl+Shift+P",
        "R",
        "spec 3.3 0xd6e274, §5, §11 Z1; PicasaPy §6.2 #48/§11 #25 eltér",
    ),
    ("Alt+Enter", "RNT", "spec 3.3 0xd6e560 és 4.1 0x00732ee0"),
    (
        "F1",
        "RNE",
        "spec 2.5 #30 és 3.3 0xd6e9b8; PicasaPy MainKeyboardShortcuts.qml:218-224",
    ),
    (
        "Shift+F1",
        "RNE",
        "spec §11 #4462; PicasaPy MainKeyboardShortcuts.qml:227-232",
    ),
    (
        "F11",
        "RN",
        "spec 10.10; PicasaPy MainKeyboardShortcuts.qml:414-420",
    ),
    ("Enter", "R", "spec 3.3 0xd6e498 és 4.1"),
    ("Esc", "N", "spec 4.1 0x007327a0 és 5"),
    ("Ctrl+H", "T", "spec 4.1 0x00732ee0 és 5"),
    (
        "Ctrl+R",
        "RNT",
        "spec 2.5 #27, 3.3 0xd6e340, 4.1 0x00732ee0",
    ),
    (
        "Ctrl+Shift+R",
        "RNT",
        "spec 2.5 #28, 3.3 0xd6e354, 4.1 0x00732ee0",
    ),
];

/// A PicasaPy diavetítés-kapus (`!slideshowOpen`) billentyűi.
const VETITES_ALATT_TILTOTT: &[&str] = &[
    "Ctrl+5",
    "Ctrl+8",
    "Ctrl+R",
    "Ctrl+Shift+G",
    "Ctrl+Shift+R",
    "F2",
    "F3",
    "F4",
    "F11",
    "Ctrl+Shift+B",
    "Ctrl+Shift+E",
];

/// A modellben kötetlen billentyűk: a spec §10.5 ág nélküli sora, a modell körén kívüli
/// `Ctrl+W` és `F12` (§10.15, §10.6), valamint hibás alakok.
const KOTETLEN: &[&str] = &[
    "Ctrl+7",
    "Ctrl+J",
    "Ctrl+Q",
    "Ctrl+Z",
    "Ctrl+F1",
    "Ctrl+F2",
    "Ctrl+F3",
    "Ctrl+F4",
    "Ctrl+F5",
    "Ctrl+W",
    "F12",
    "Ctrl+Shift+A",
    "ctrl+a",
    "Ctrl+",
    "R",
    "",
];

#[test]
fn minden_billentyu_a_spec_szerinti_feluleteken_el() {
    let tablabol: BTreeSet<&str> = KOTESEK.iter().map(|kotes| kotes.billentyu).collect();
    let vartbol: BTreeSet<&str> = HATOKOROK
        .iter()
        .map(|(billentyu, _, _)| *billentyu)
        .collect();
    assert_eq!(tablabol, vartbol);
    assert_eq!(HATOKOROK.len(), vartbol.len(), "ismétlődő billentyű");

    let allapotok = minden_allapot();
    for (billentyu, vart, forras) in HATOKOROK {
        let kapott: String = [
            (Felulet::Racs, 'R'),
            (Felulet::Nezo, 'N'),
            (Felulet::Egyeb, 'E'),
            (Felulet::Talka, 'T'),
        ]
        .iter()
        .filter(|(felulet, _)| {
            allapotok
                .iter()
                .any(|allapot| allapot.felulet == *felulet && felold(billentyu, *allapot).is_some())
        })
        .map(|(_, jel)| *jel)
        .collect();
        assert_eq!(kapott, *vart, "{billentyu} ({forras})");
    }
}

#[test]
fn a_diavetites_minden_kotesen_a_picasapy_szerint_tilt() {
    for billentyu in VETITES_ALATT_TILTOTT {
        assert!(
            KOTESEK.iter().any(|kotes| kotes.billentyu == *billentyu),
            "nincs kötés: {billentyu}"
        );
    }
    let allapotok = minden_allapot();
    for kotes in KOTESEK {
        let tiltott = VETITES_ALATT_TILTOTT.contains(&kotes.billentyu);
        let mut elo = 0_usize;
        for allapot in allapotok
            .iter()
            .filter(|allapot| !allapot.diavetites_fut && kotes_engedelyezett(kotes, **allapot))
        {
            elo += 1;
            let vetites_alatt = Allapot {
                diavetites_fut: true,
                ..*allapot
            };
            assert_eq!(
                kotes_engedelyezett(kotes, vetites_alatt),
                !tiltott,
                "{} {vetites_alatt:?}",
                kotes.billentyu
            );
        }
        assert!(elo > 0, "soha nem él: {}", kotes.billentyu);
    }
}

#[test]
fn a_szovegmezo_fokusza_minden_kotest_tilt_a_keresesi_kivetellel() {
    let allapotok = minden_allapot();
    for kotes in KOTESEK {
        for allapot in allapotok
            .iter()
            .filter(|allapot| allapot.szovegmezo_fokuszban)
        {
            let kivetel = kotes.billentyu == "Ctrl+F"
                && allapot.felulet == Felulet::Racs
                && allapot.nezettipus != Nezettipus::Gyujtemeny
                && allapot.keresomezo_fokuszban
                && allapot.kereses_aktiv;
            assert_eq!(
                kotes_engedelyezett(kotes, *allapot),
                kivetel,
                "{} {allapot:?}",
                kotes.billentyu
            );
        }
        assert!(
            allapotok.iter().any(
                |allapot| !allapot.szovegmezo_fokuszban && kotes_engedelyezett(kotes, *allapot)
            ),
            "soha nem él: {}",
            kotes.billentyu
        );
    }
}

#[test]
fn a_kotetlen_billentyu_semmire_nem_oldodik_fel() {
    let allapotok = minden_allapot();
    for billentyu in KOTETLEN {
        for allapot in &allapotok {
            assert_eq!(
                parancs(billentyu, *allapot),
                None,
                "{billentyu:?} {allapot:?}"
            );
        }
    }
}

/// A leltár két billentyűs QML-fájljának sorai, a modell billentyűalakjára hozva.
fn leltar_billentyui() -> Vec<String> {
    FUNKCIOLELTAR
        .lines()
        .filter(|sor| {
            sor.starts_with("shortcut:MainKeyboardShortcuts:")
                || sor.starts_with("shortcut:PicasaMenuBar:")
        })
        .filter_map(|sor| sor.split(',').nth(3))
        .filter_map(|nev| nev.split(" (").next())
        .map(|billentyu| billentyu.replace("Return", "Enter"))
        .collect()
}

#[test]
fn a_leltar_minden_billentyusora_kotest_kap() {
    let billentyuk = leltar_billentyui();
    assert_eq!(billentyuk.len(), 49);
    let leltarbol: BTreeSet<&str> = billentyuk.iter().map(String::as_str).collect();
    for billentyu in &leltarbol {
        let kotott = KOTESEK.iter().any(|kotes| kotes.billentyu == *billentyu);
        assert!(
            kotott,
            "a leltári billentyű nincs a kötéstáblában: {billentyu}"
        );
    }
}

#[test]
fn a_forgatas_kepnelkul_vetites_es_szovegmezo_alatt_tiltott() {
    for (billentyu, vart) in [
        ("Ctrl+R", ParancsAzonosito::ForgatasJobbra),
        ("Ctrl+Shift+R", ParancsAzonosito::ForgatasBalra),
    ] {
        let ures_kijeloles = Allapot {
            kijelolt_sorok: 0,
            ..racs()
        };
        for allapot in [racs(), nezo()] {
            assert_eq!(
                parancs(billentyu, allapot),
                Some(vart),
                "{billentyu} {allapot:?}"
            );
        }
        let nezo_kep_nelkul = Allapot {
            nezoben_aktualis_kep: false,
            ..nezo()
        };
        for allapot in [ures_kijeloles, nezo_kep_nelkul] {
            assert_eq!(parancs(billentyu, allapot), None, "{billentyu} {allapot:?}");
        }
        let vetites = Allapot {
            diavetites_fut: true,
            ..nezo()
        };
        let szovegben = Allapot {
            szovegmezo_fokuszban: true,
            ..racs()
        };
        for allapot in [vetites, szovegben] {
            assert_eq!(parancs(billentyu, allapot), None, "{billentyu} {allapot:?}");
        }
    }
}

#[test]
fn az_f5_minden_foto_nezettipusban_a_megtartott_mappat_frissiti() {
    for nezettipus in [
        Nezettipus::Mappa,
        Nezettipus::Album,
        Nezettipus::EmberekAlbum,
    ] {
        let alap = Allapot {
            nezettipus,
            kijelolt_sorok: 0,
            ..racs()
        };
        let vetites = Allapot {
            diavetites_fut: true,
            ..alap
        };
        for allapot in [alap, vetites] {
            assert_eq!(
                parancs("F5", allapot),
                Some(ParancsAzonosito::MappaFrissites),
                "{allapot:?}"
            );
        }
        let ures_utvonal = Allapot {
            aktualis_mappa_utvonala_nem_ures: false,
            ..alap
        };
        let projektlap = Allapot {
            aktiv_konyvtari_mappa: false,
            ..alap
        };
        let nezoben = Allapot {
            felulet: Felulet::Nezo,
            ..alap
        };
        for allapot in [ures_utvonal, projektlap, nezoben] {
            assert_eq!(parancs("F5", allapot), None, "{allapot:?}");
        }
    }
}

#[test]
fn a_ctrl_s_csak_mentetlen_szerkesztesu_celra_oldodik_fel() {
    for alap in [racs(), nezo()] {
        assert_eq!(parancs("Ctrl+S", alap), Some(ParancsAzonosito::Mentes));
        let mentett = Allapot {
            mentetlen_szerkesztes_a_celban: false,
            ..alap
        };
        assert_eq!(parancs("Ctrl+S", mentett), None, "{mentett:?}");
    }
    let kijeloles_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    let kep_nelkul = Allapot {
        nezoben_aktualis_kep: false,
        ..nezo()
    };
    for allapot in [kijeloles_nelkul, kep_nelkul] {
        assert_eq!(parancs("Ctrl+S", allapot), None, "{allapot:?}");
    }
}

#[test]
fn a_kepmuveletek_celkep_nelkul_nem_oldodnek_fel() {
    for (billentyu, vart) in [
        ("Ctrl+C", ParancsAzonosito::Masolas),
        ("Ctrl+P", ParancsAzonosito::Nyomtatas),
        ("Ctrl+E", ParancsAzonosito::Email),
        (
            "Ctrl+Shift+O",
            ParancsAzonosito::FajlSzerkesztobenMegnyitasa,
        ),
    ] {
        for alap in [racs(), nezo()] {
            assert_eq!(parancs(billentyu, alap), Some(vart), "{billentyu}");
        }
        let kijeloles_nelkul = Allapot {
            kijelolt_sorok: 0,
            ..racs()
        };
        let kep_nelkul = Allapot {
            nezoben_aktualis_kep: false,
            ..nezo()
        };
        for allapot in [kijeloles_nelkul, kep_nelkul] {
            assert_eq!(parancs(billentyu, allapot), None, "{billentyu} {allapot:?}");
        }
    }
}

#[test]
fn a_kivagas_es_a_beillesztes_csak_a_konyvtarban_el() {
    let kijeloles_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    assert_eq!(parancs("Ctrl+X", racs()), Some(ParancsAzonosito::Kivagas));
    assert_eq!(parancs("Ctrl+X", kijeloles_nelkul), None);
    assert_eq!(parancs("Ctrl+X", nezo()), None);

    for allapot in [racs(), kijeloles_nelkul] {
        assert_eq!(
            parancs("Ctrl+V", allapot),
            Some(ParancsAzonosito::Beillesztes),
            "{allapot:?}"
        );
    }
    let tiltott_vagolap = Allapot {
        beillesztes_engedelyezett: false,
        ..racs()
    };
    assert_eq!(parancs("Ctrl+V", tiltott_vagolap), None);
    assert_eq!(parancs("Ctrl+V", nezo()), None);
}
