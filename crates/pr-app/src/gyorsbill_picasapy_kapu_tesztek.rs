//! A modell független összevetése a futó PicasaPy engedélyezési feltételeivel (#320). A
//! felületjelek kézzel, a QML `enabled` kifejezéseiből és billentyűkezelőiből (main `f344ecf32`)
//! vannak levezetve, nem a `KOTESEK` táblából: ahol a modell mást old fel, ott próbával igazolt
//! tételnek kell állnia a `PICASAPY_ELTERESEK` listában.
//!
//! Az összevetés a rácsot, a nézőt és a projektlapot nézi, alapállapotban, vetítés alatt és
//! szövegmezőben. Nem veti össze az Időrendet (a PicasaPy-ban külön ablak, `TimelineView.qml`) és
//! a képtálcát (a modell saját felülete); ezekre a `ctrl-5`, az `f11` és a `talca-felulet` tétel
//! próbái vonatkoznak. A kijelöletlen és az üres állapotok eltéréseit az egyes tételek próbái
//! őrzik.

use std::collections::BTreeSet;

use super::elteres_tesztek::probak;
use super::tesztek::{nezo, parancs, projektlap, racs};
use super::{felold, Allapot, Nezettipus, KOTESEK};

/// Billentyűk egy közös QML-kapuval. A felületjelek: `R` rács, `N` néző, `P` projektlap.
struct Kapu {
    billentyuk: &'static [&'static str],
    alap: &'static str,
    vetites: &'static str,
    mezoben: &'static str,
    forras: &'static str,
}

const fn kapu(
    billentyuk: &'static [&'static str],
    alap: &'static str,
    vetites: &'static str,
    forras: &'static str,
) -> Kapu {
    Kapu {
        billentyuk,
        alap,
        vetites,
        mezoben: "",
        forras,
    }
}

const PICASAPY_KAPUK: &[Kapu] = &[
    kapu(
        &[
            "Ctrl+0",
            "Ctrl+A",
            "Ctrl+D",
            "Ctrl+I",
            "Ctrl+K",
            "Ctrl+T",
            "Ctrl+3",
            "Ctrl+F",
            "Ctrl+F6",
            "Ctrl+F7",
            "Ctrl+F8",
            "Ctrl+X",
            "Ctrl+V",
            "Ctrl+Shift+S",
            "Alt+Enter",
        ],
        "RP",
        "RP",
        "MainKeyboardShortcuts.qml _konyvtariGyorsbillentyuEngedelyezve: !viewerOpen",
    ),
    kapu(
        &["F3", "Ctrl+8", "Ctrl+Shift+G"],
        "RP",
        "",
        "MainKeyboardShortcuts.qml: könyvtári kapu és !slideshowRunning",
    ),
    kapu(
        &["F5"],
        "R",
        "R",
        "MainKeyboardShortcuts.qml refreshCurrentFolderShortcut: libraryActive",
    ),
    kapu(
        &["F2", "F4", "Ctrl+R", "Ctrl+Shift+R", "F11"],
        "RNP",
        "",
        "MainKeyboardShortcuts.qml: szövegfókusz és !slideshowRunning",
    ),
    kapu(
        &["Ctrl+5"],
        "RP",
        "",
        "MainKeyboardShortcuts.qml Ctrl+5: !viewerOpen és !slideshowRunning",
    ),
    kapu(
        &[
            "Ctrl+Shift+H",
            "Ctrl+Shift+V",
            "Ctrl+4",
            "Ctrl+N",
            "F1",
            "Shift+F1",
            "Ctrl+Shift+P",
        ],
        "RNP",
        "RNP",
        "MainKeyboardShortcuts.qml és PicasaMenuBar.qml: csak a szövegfókusz tilt",
    ),
    kapu(
        &[
            "Ctrl+S",
            "Ctrl+C",
            "Ctrl+E",
            "Ctrl+P",
            "Ctrl+Shift+O",
            "Ctrl+Enter",
            "Ctrl+Delete",
            "Shift+Delete",
        ],
        "RNP",
        "RNP",
        "MainKeyboardShortcuts.qml és PicasaMenuBar.qml: célkép; nézőben saját kötés vagy kapu",
    ),
    kapu(
        &["Ctrl+Shift+B", "Ctrl+Shift+E"],
        "RNP",
        "RP",
        "MainKeyboardShortcuts.qml: könyvtári kapu vagy nezoiEffektBillentyuEngedelyezve",
    ),
    kapu(
        &["Delete", "Ctrl+O", "Ctrl+M", "Ctrl+1", "Ctrl+2"],
        "RP",
        "RP",
        "PicasaMenuBar.qml: !editorActive",
    ),
    kapu(
        &["Ctrl+Left", "Ctrl+Right", "Ctrl+Tab", "Ctrl+Shift+Tab"],
        "RNP",
        "RNP",
        "DocumentTabStrip.qml: hasProjectTabs",
    ),
    kapu(
        &["Ctrl+W"],
        "P",
        "P",
        "DocumentTabStrip.qml closeTabOnCtrlW: !libraryActive",
    ),
    kapu(
        &["Esc"],
        "NP",
        "NP",
        "PhotoViewerKeyboard.qml onEscapePressed; DocumentTabStrip.qml closeTabOnEscape",
    ),
    kapu(
        &["Ctrl+H"],
        "RP",
        "RP",
        "TrayBar.qml trayKeepSelectionShortcut: !viewerOpen, kijelölés",
    ),
    Kapu {
        billentyuk: &["Ctrl+9"],
        alap: "N",
        vetites: "N",
        mezoben: "N",
        forras: "PhotoViewerEditWorkflow.qml toggleEditorDrawerShortcut: viewer.visible",
    },
    kapu(
        &["Enter"],
        "RN",
        "RN",
        "LightboxFeed.qml Enter; PhotoViewerNavigation.qml handleReturnPressed",
    ),
    kapu(
        &[
            "Home",
            "End",
            "Shift+Home",
            "Shift+End",
            "Ctrl+Home",
            "Ctrl+End",
        ],
        "R",
        "R",
        "LightboxFeed.qml jumpToGroupEdge, extendToGroupEdge, scrollToFeedEdge",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Valtozat {
    Alap,
    Vetites,
    Mezoben,
}

impl Valtozat {
    fn alkalmaz(self, allapot: Allapot) -> Allapot {
        Allapot {
            diavetites_fut: self == Valtozat::Vetites,
            szovegmezo_fokuszban: self == Valtozat::Mezoben,
            ..allapot
        }
    }
}

/// A három összevetett felület alapállapota, nyitott projektlappal; a projektlap mögött egy
/// kijelölt, nem látható rácskép áll.
fn feluletek() -> [(char, Allapot); 3] {
    let lappal = |allapot| Allapot {
        van_nyitott_projektlap: true,
        ..allapot
    };
    [
        ('R', lappal(racs())),
        ('N', lappal(nezo())),
        ('P', projektlap()),
    ]
}

fn igazolt_elteres_van(billentyu: &str, allapot: Allapot) -> bool {
    let modell = felold(billentyu, allapot).is_some();
    probak().iter().any(|proba| {
        proba.billentyu == billentyu && proba.allapot == allapot && proba.vart.is_some() == modell
    })
}

fn picasapy_kapu_engedelyezett(billentyu: &str, felulet: char, valtozat: Valtozat) -> Option<bool> {
    let kapu = PICASAPY_KAPUK
        .iter()
        .find(|kapu| kapu.billentyuk.contains(&billentyu))?;
    let feluletek = match valtozat {
        Valtozat::Alap => kapu.alap,
        Valtozat::Vetites => kapu.vetites,
        Valtozat::Mezoben => kapu.mezoben,
    };
    Some(feluletek.contains(felulet))
}

#[test]
fn a_picasapy_kapuk_a_modell_minden_billentyujet_pontosan_egyszer_sorolja_fel() {
    let felsorolt: Vec<&str> = PICASAPY_KAPUK
        .iter()
        .flat_map(|kapu| kapu.billentyuk.iter().copied())
        .collect();
    let egyedi: BTreeSet<&str> = felsorolt.iter().copied().collect();
    let modellbol: BTreeSet<&str> = KOTESEK.iter().map(|kotes| kotes.billentyu).collect();
    assert_eq!(felsorolt.len(), egyedi.len(), "ismétlődő billentyű");
    assert!(
        modellbol.is_subset(&egyedi),
        "modellbillentyű hiányzik a QML-leltárból"
    );
}

/// Spec 12.2 `Ctrl+Left`: projektlap nélkül a fókuszált rács az előző képet jelöli ki;
/// PicasaPy `LightboxFeed.qml` `Ctrl+Left` ága ugyanezt az útvonalat használja.
#[test]
fn a_ctrl_balra_projectlap_nelkul_a_racs_elzo_kepet_jeloli() {
    let allapot = racs();
    assert_eq!(
        parancs("Ctrl+Left", allapot),
        Some(super::ParancsAzonosito::ElozoKepKijelolese),
        "spec 12.2: 0x00717eb0, PicasaPy LightboxFeed.qml"
    );
}

/// A QML-leltár kapuit és az eltéréslistában rögzített döntést azonos, fontos határállapotokon
/// összeveti. A QML-forrásokat a `PICASAPY_KAPUK` sorai nevezik meg.
#[test]
fn a_qml_kapuk_ures_nezeten_es_kulonleges_forrasokon_elternek_a_spec_modelltol() {
    let ures_lap = Allapot {
        aktualis_nezet_ures: true,
        ..projektlap()
    };
    let gyujtemeny_racs = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..racs()
    };
    let gyujtemeny_nezo = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..nezo()
    };
    let ures_album = Allapot {
        nezettipus: Nezettipus::Album,
        aktualis_nezet_ures: true,
        kijelolt_sorok: 0,
        megnyitott_sajat_album_ures: true,
        ..racs()
    };
    let ures_emberek_album = Allapot {
        nezettipus: Nezettipus::EmberekAlbum,
        aktualis_nezet_ures: true,
        kijelolt_sorok: 0,
        megnyitott_sajat_album_ures: true,
        ..racs()
    };
    let esetek = [
        (
            "Ctrl+4",
            'R',
            Valtozat::Alap,
            Allapot {
                aktualis_nezet_ures: true,
                ..racs()
            },
        ),
        ("Ctrl+4", 'P', Valtozat::Alap, ures_lap),
        ("Ctrl+Shift+P", 'R', Valtozat::Alap, gyujtemeny_racs),
        ("Ctrl+Shift+P", 'R', Valtozat::Alap, ures_album),
        ("Ctrl+Shift+P", 'R', Valtozat::Alap, ures_emberek_album),
        ("Ctrl+Shift+P", 'N', Valtozat::Alap, nezo()),
        ("Ctrl+Shift+P", 'P', Valtozat::Alap, projektlap()),
        ("Ctrl+9", 'N', Valtozat::Alap, gyujtemeny_nezo),
        (
            "Ctrl+9",
            'N',
            Valtozat::Mezoben,
            Allapot {
                szovegmezo_fokuszban: true,
                ..gyujtemeny_nezo
            },
        ),
        ("Shift+Delete", 'R', Valtozat::Alap, racs()),
        ("Shift+Delete", 'N', Valtozat::Alap, nezo()),
        ("Ctrl+H", 'R', Valtozat::Alap, racs()),
        ("Ctrl+H", 'P', Valtozat::Alap, projektlap()),
    ];
    for (billentyu, felulet, valtozat, allapot) in esetek {
        assert_eq!(
            picasapy_kapu_engedelyezett(billentyu, felulet, valtozat),
            Some(true),
            "QML-kapu: {billentyu} {felulet} {valtozat:?}"
        );
        assert_eq!(
            felold(billentyu, allapot),
            None,
            "spec szerinti modell: {allapot:?}"
        );
        assert!(
            igazolt_elteres_van(billentyu, allapot),
            "nincs azonos állapotú eltéréspróba: {billentyu} {allapot:?}"
        );
    }

    assert_eq!(
        picasapy_kapu_engedelyezett("Ctrl+4", 'P', Valtozat::Alap),
        Some(true)
    );
    assert_eq!(
        felold("Ctrl+4", projektlap()).map(|kotes| kotes.parancsazonosito),
        Some(super::ParancsAzonosito::Diavetites),
        "spec 10.13: a nem üres háttérforrás nem némítja el a Ctrl+4-et"
    );
}

#[test]
fn a_modell_minden_picasapy_tol_valo_elterese_szerepel_az_elteresek_kozott() {
    let mut hianyzo = Vec::new();
    for kapu in PICASAPY_KAPUK {
        for billentyu in kapu.billentyuk {
            for (jel, felulet) in feluletek() {
                for (valtozat, elo) in [
                    (Valtozat::Alap, kapu.alap),
                    (Valtozat::Vetites, kapu.vetites),
                    (Valtozat::Mezoben, kapu.mezoben),
                ] {
                    let allapot = valtozat.alkalmaz(felulet);
                    let elter = felold(billentyu, allapot).is_some() != elo.contains(jel);
                    if elter && !igazolt_elteres_van(billentyu, allapot) {
                        hianyzo.push(format!("{billentyu} {jel} {valtozat:?} ({})", kapu.forras));
                    }
                }
            }
        }
    }
    assert!(hianyzo.is_empty(), "feljegyzetlen eltérés: {hianyzo:#?}");
}

/// A spec 4.1 és 5 a `Ctrl+H`-t kizárólag a képtálca helyi menüjéhez köti; a PicasaPy
/// `TrayBar.qml` rácsbeli kötése nem kerül át a modellbe.
#[test]
fn a_ctrl_h_a_racsban_nem_old_fel_talcai_parancsot() {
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
            parancs("Ctrl+H", allapot),
            None,
            "spec 4.1 és 5: {allapot:?}"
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
    for allapot in [kijeloles_nelkul, mezoben, nezo()] {
        assert_eq!(parancs("Ctrl+H", allapot), None, "{allapot:?}");
    }
}
