//! A néző és a képtálca kötései (#318). Az elvárt táblák a spec §4.1 helyimenü-soraiból, illetve
//! a PicasaPy nézőben élő kötéseiből vezetettek, soronként megnevezett forrással; egyik sem a
//! `KOTESEK` táblából származik.

use std::collections::BTreeSet;

use super::tesztek::{minden_allapot, nezo, parancs, racs};
use super::{felold, Allapot, Felulet, Nezettipus, ParancsAzonosito, KOTESEK};

const SPEC: &str = include_str!("../../../docs/specs/picasa-gyorsbillentyuk.md");

/// A néző (OneUp) helyi menüjének építőcíme a spec §4.1 táblájában.
const NEZO_EPITO: &str = "0x007327a0";
/// A képtálca helyi menüjének építőcíme a spec §4.1 táblájában.
const TALCA_EPITO: &str = "0x00732ee0";

struct Elvart {
    billentyu: &'static str,
    parancs: ParancsAzonosito,
    /// Igaz, ha célkép nélkül tiltott: a nézőben aktuális kép, a tálcán tálcakijelölés kell.
    kepet_kivan: bool,
    forras: &'static str,
}

const fn kepes(billentyu: &'static str, parancs: ParancsAzonosito, forras: &'static str) -> Elvart {
    Elvart {
        billentyu,
        parancs,
        kepet_kivan: true,
        forras,
    }
}

const fn kep_nelkul_is(
    billentyu: &'static str,
    parancs: ParancsAzonosito,
    forras: &'static str,
) -> Elvart {
    Elvart {
        billentyu,
        parancs,
        kepet_kivan: false,
        forras,
    }
}

/// A néző helyi menüjének nyolc rekordja, lemezmappából megnyitott képen.
const NEZO_HELYI_MENU: &[Elvart] = {
    use ParancsAzonosito as P;
    &[
        kep_nelkul_is(
            "Esc",
            P::VisszateresAKonyvtarba,
            "spec 4.1 0x007327a0; 5 Esc: cmd 0x9cc6, csak nézőben él",
        ),
        kepes(
            "Ctrl+R",
            P::ForgatasJobbra,
            "spec 4.1 0x007327a0; 3.3 0xd6e340 cmd 0x9ca2; 5: kép nélkül tiltott",
        ),
        kepes(
            "Ctrl+Shift+R",
            P::ForgatasBalra,
            "spec 4.1 0x007327a0; 3.3 0xd6e354 cmd 0x9ca3; 5: kép nélkül tiltott",
        ),
        kepes(
            "Ctrl+Shift+O",
            P::FajlSzerkesztobenMegnyitasa,
            "spec 4.1 0x007327a0; 3.3 0xd6d9ec cmd 0x9c9b; 5: kép nélkül tiltott",
        ),
        kepes(
            "Ctrl+S",
            P::Mentes,
            "spec 4.1 0x007327a0; 3.3 0xd6da50 cmd 0xe103; 5: mentetlen szerkesztés kell",
        ),
        kepes(
            "Ctrl+Enter",
            P::FajlLemezenKeresese,
            "spec 4.1 0x007327a0; 3.3 0xd6dadc cmd 0x9c99; 5: kép nélkül tiltott",
        ),
        kepes(
            "Ctrl+Delete",
            P::LemezrolTorles,
            "spec 4.1 0x007327a0; 5 (2026-08-27): cmd 0x9c9a, mappában Lomtár",
        ),
        kepes(
            "Alt+Enter",
            P::Tulajdonsagok,
            "spec 4.1 0x007327a0; 3.3 0xd6e560 cmd 0x9ca8",
        ),
    ]
};

/// A képtálca helyi menüjének öt rekordja. A parancs a tálca saját kijelölésére hat.
const TALCA_HELYI_MENU: &[Elvart] = {
    use ParancsAzonosito as P;
    &[
        kepes(
            "Ctrl+H",
            P::KijelolesMegtartasa,
            "spec 4.1 0x00732ee0; 5 Ctrl+H: cmd 0x9cca, üres tálcán tiltott",
        ),
        kepes(
            "Ctrl+R",
            P::ForgatasJobbra,
            "spec 4.1 0x00732ee0; 3.3 0xd6e340 cmd 0x9ca2; 5: kép nélkül tiltott",
        ),
        kepes(
            "Ctrl+Shift+R",
            P::ForgatasBalra,
            "spec 4.1 0x00732ee0; 3.3 0xd6e354 cmd 0x9ca3; 5: kép nélkül tiltott",
        ),
        kepes(
            "Ctrl+Enter",
            P::FajlLemezenKeresese,
            "spec 4.1 0x00732ee0; 3.3 0xd6dadc cmd 0x9c99; 5: kép nélkül tiltott",
        ),
        kepes(
            "Alt+Enter",
            P::Tulajdonsagok,
            "spec 4.1 0x00732ee0; 3.3 0xd6e560 cmd 0x9ca8",
        ),
    ]
};

/// A nézőben élő további kötések, amelyekről a néző helyi menüje hallgat (lemezmappából).
const NEZO_TOVABBI: &[Elvart] = {
    use ParancsAzonosito as P;
    &[
        kepes(
            "Ctrl+Shift+S",
            P::KepExportalasa,
            "spec 3.3 0xd6dab4: menürekord, a nézőben a látott képet exportálja (#738)",
        ),
        kepes(
            "Ctrl+Delete",
            P::LemezrolTorles,
            "PicasaPy PhotoViewerKeyboard.qml; a sima Delete a nézőben nem töröl (#600)",
        ),
        kep_nelkul_is(
            "Ctrl+9",
            P::BalFiokValtas,
            "spec 10.34, 12.14; PicasaPy PhotoViewerEditWorkflow.qml toggleEditorDrawerShortcut",
        ),
        kepes(
            "F2",
            P::Atnevezes,
            "spec 3.3 0xd6da28; PicasaPy MainKeyboardShortcuts.qml shortcutRename",
        ),
        kepes(
            "F4",
            P::CsillagAllapotValtas,
            "spec 10.10, 10.13; PicasaPy MainKeyboardShortcuts.qml shortcutStarToggle",
        ),
        kep_nelkul_is(
            "F11",
            P::TeljesKepernyoValtas,
            "spec 10.10; PicasaPy MainKeyboardShortcuts.qml shortcutViewerFullscreen",
        ),
        kep_nelkul_is(
            "F1",
            P::Sugo,
            "spec 3.3 0xd6e9b8; PicasaPy MainKeyboardShortcuts.qml shortcutHelp",
        ),
        kep_nelkul_is(
            "Shift+F1",
            P::Temasugo,
            "PicasaPy MainKeyboardShortcuts.qml shortcutHelpContext",
        ),
        kepes(
            "Ctrl+C",
            P::Masolas,
            "spec 3.3 0xd6db94; PicasaPy MainKeyboardShortcuts.qml shortcutCopyFiles",
        ),
        kepes(
            "Ctrl+E",
            P::Email,
            "spec 3.3 0xd6db2c; PicasaPy MainKeyboardShortcuts.qml shortcutEmail",
        ),
        kepes(
            "Ctrl+P",
            P::Nyomtatas,
            "spec 3.3 0xd6db18; PicasaPy PicasaMenuBar.qml shortcutPrint",
        ),
        kep_nelkul_is(
            "Ctrl+N",
            P::UjAlbum,
            "spec 3.3 0xd6d960; PicasaPy PicasaMenuBar.qml shortcutNewAlbum",
        ),
        kep_nelkul_is(
            "Ctrl+4",
            P::Diavetites,
            "spec 3.3 0xd6e07c; PicasaPy MainKeyboardShortcuts.qml shortcutSlideshow",
        ),
        kepes(
            "Ctrl+Shift+B",
            P::FeketeFeherEffektus,
            "spec 10.3; PicasaPy MainKeyboardShortcuts.qml shortcutBatchBlackWhite",
        ),
        kepes(
            "Ctrl+Shift+E",
            P::AutomatikusJavitas,
            "spec 10.3; PicasaPy MainKeyboardShortcuts.qml shortcutBatchEnhance",
        ),
        kepes(
            "Ctrl+Shift+H",
            P::VizszintesTukrozes,
            "spec 10.3; PicasaPy MainKeyboardShortcuts.qml shortcutFlipHorizontal",
        ),
        kepes(
            "Ctrl+Shift+V",
            P::FuggolegesTukrozes,
            "spec 10.3; PicasaPy MainKeyboardShortcuts.qml shortcutFlipVertical",
        ),
    ]
};

/// A képtálca kijelöléssel; a rácsbeli kijelölés és a nézőkép szándékosan hiányzik.
fn talca() -> Allapot {
    Allapot {
        felulet: Felulet::Talka,
        kijelolt_sorok: 0,
        talcaban_van_kijeloles: true,
        ..racs()
    }
}

/// A spec §4.1 táblájában az építő sorának billentyűi.
fn spec_4_1_billentyui(epito: &str) -> Vec<&'static str> {
    let kezdet = format!("| `{epito}` |");
    SPEC.lines()
        .skip_while(|sor| !sor.starts_with("### 4.1"))
        .skip(1)
        .take_while(|sor| !sor.starts_with("## "))
        .filter(|sor| sor.starts_with(&kezdet))
        .filter_map(|sor| sor.split('|').nth(3))
        .flat_map(|cella| cella.split('`').skip(1).step_by(2))
        .collect()
}

fn billentyuk<'a>(sorok: impl IntoIterator<Item = &'a Elvart>) -> BTreeSet<&'static str> {
    sorok.into_iter().map(|sor| sor.billentyu).collect()
}

/// A felületen legalább egy állapotban feloldódó billentyűk, nyitott projektlappal vagy anélkül.
fn felulet_billentyui(felulet: Felulet, nyitott_lappal: bool) -> BTreeSet<&'static str> {
    let allapotok: Vec<Allapot> = minden_allapot()
        .into_iter()
        .filter(|allapot| {
            allapot.felulet == felulet && allapot.van_nyitott_projektlap == nyitott_lappal
        })
        .collect();
    KOTESEK
        .iter()
        .map(|kotes| kotes.billentyu)
        .filter(|billentyu| {
            allapotok
                .iter()
                .any(|allapot| felold(billentyu, *allapot).is_some())
        })
        .collect()
}

fn ellenorizd_a_tablat(tabla: &[Elvart], allapot: Allapot) {
    for sor in tabla {
        assert_eq!(
            parancs(sor.billentyu, allapot),
            Some(sor.parancs),
            "{} ({}) {allapot:?}",
            sor.billentyu,
            sor.forras
        );
    }
}

#[test]
fn a_nezo_es_a_talca_elvart_tablaja_lefedi_a_spec_4_1_sorait() {
    for (epito, tabla, darab) in [
        (NEZO_EPITO, NEZO_HELYI_MENU, 8),
        (TALCA_EPITO, TALCA_HELYI_MENU, 5),
    ] {
        let specbol = spec_4_1_billentyui(epito);
        assert_eq!(specbol.len(), darab, "{epito}: {specbol:?}");
        let vart = billentyuk(tabla);
        assert_eq!(vart.len(), tabla.len(), "{epito}: ismétlődő billentyű");
        assert_eq!(
            specbol.into_iter().collect::<BTreeSet<_>>(),
            vart,
            "spec 4.1 {epito}"
        );
    }
}

#[test]
fn a_nezo_helyi_menujenek_kotesei_a_nezoben_feloldodnak() {
    ellenorizd_a_tablat(NEZO_HELYI_MENU, nezo());
}

#[test]
fn a_nezo_tovabbi_kotesei_a_nezoben_feloldodnak() {
    ellenorizd_a_tablat(NEZO_TOVABBI, nezo());
}

#[test]
fn a_talca_helyi_menujenek_kotesei_a_talcan_feloldodnak() {
    for nezettipus in [
        Nezettipus::Mappa,
        Nezettipus::Album,
        Nezettipus::EmberekAlbum,
    ] {
        ellenorizd_a_tablat(
            TALCA_HELYI_MENU,
            Allapot {
                nezettipus,
                ..talca()
            },
        );
    }
}

#[test]
fn a_nezoben_es_a_talcan_a_felsoroltakon_kivul_semmi_nem_el() {
    let nezoben = billentyuk(NEZO_HELYI_MENU.iter().chain(NEZO_TOVABBI));
    assert_eq!(felulet_billentyui(Felulet::Nezo, false), nezoben, "néző");
    // Nyitott projektlapnál a néző fölött a spec 10.15 négy lapváltó billentyűje jön hozzá.
    let lappal: BTreeSet<&str> = nezoben
        .iter()
        .copied()
        .chain(["Ctrl+Left", "Ctrl+Right", "Ctrl+Tab", "Ctrl+Shift+Tab"])
        .collect();
    assert_eq!(
        felulet_billentyui(Felulet::Nezo, true),
        lappal,
        "néző, nyitott lappal"
    );
    // A tálcán a helyi menün kívül semmi nincs, így törlés sem indulhat onnan.
    for nyitott_lappal in [false, true] {
        assert_eq!(
            felulet_billentyui(Felulet::Talka, nyitott_lappal),
            billentyuk(TALCA_HELYI_MENU),
            "képtálca"
        );
    }
}

#[test]
fn szovegmezo_fokuszban_a_nezo_es_a_talca_kotesei_nem_elnek() {
    for (alap, sorok) in [
        (
            nezo(),
            NEZO_HELYI_MENU
                .iter()
                .chain(NEZO_TOVABBI)
                .collect::<Vec<_>>(),
        ),
        (talca(), TALCA_HELYI_MENU.iter().collect()),
    ] {
        let mezoben = Allapot {
            szovegmezo_fokuszban: true,
            ..alap
        };
        let keresomezoben = Allapot {
            keresomezo_fokuszban: true,
            kereses_aktiv: true,
            ..mezoben
        };
        for sor in sorok {
            for allapot in [mezoben, keresomezoben] {
                assert_eq!(
                    parancs(sor.billentyu, allapot),
                    None,
                    "szövegmező-fókusz: {} ({}) {allapot:?}",
                    sor.billentyu,
                    sor.forras
                );
            }
        }
    }
}

#[test]
fn a_nezoben_aktualis_kep_nelkul_csak_a_kephez_nem_kotott_billentyuk_elnek() {
    // A rácsbeli és a tálcabeli kijelölés nem pótolja a nézőképet.
    let allapot = Allapot {
        nezoben_aktualis_kep: false,
        kijelolt_sorok: 3,
        talcaban_van_kijeloles: true,
        ..nezo()
    };
    for sor in NEZO_HELYI_MENU.iter().chain(NEZO_TOVABBI) {
        let vart = (!sor.kepet_kivan).then_some(sor.parancs);
        assert_eq!(
            parancs(sor.billentyu, allapot),
            vart,
            "kép nélkül: {} ({})",
            sor.billentyu,
            sor.forras
        );
    }
}

#[test]
fn a_talcan_talcakijeloles_nelkul_egyik_kotes_sem_el() {
    // A rácsbeli kijelölés és a nézőkép nem pótolja a tálca kijelölését.
    let allapot = Allapot {
        talcaban_van_kijeloles: false,
        kijelolt_sorok: 3,
        nezoben_aktualis_kep: true,
        ..talca()
    };
    for sor in TALCA_HELYI_MENU {
        assert!(sor.kepet_kivan, "{}", sor.billentyu);
        assert_eq!(
            parancs(sor.billentyu, allapot),
            None,
            "kép nélkül: {} ({})",
            sor.billentyu,
            sor.forras
        );
    }
}

#[test]
fn a_talcan_a_return_alakok_is_feloldodnak() {
    for (qt_alak, spec_alak) in [("Ctrl+Return", "Ctrl+Enter"), ("Alt+Return", "Alt+Enter")] {
        let kapott = felold(qt_alak, talca());
        assert!(kapott.is_some(), "{qt_alak}");
        assert_eq!(kapott, felold(spec_alak, talca()), "{qt_alak}");
    }
}
