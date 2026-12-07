//! A rács navigációs billentyűi és a projektlap-sáv (#320). Mérce: `picasa-eger-es-kijeloles.md`
//! 12.2, `picasa-gyorsbillentyuk.md` 10.13, 10.15 és 12.14-12.16, `kollazs-panel-ui-spec.md` 3.3;
//! ahol ezek hallgatnak, a PicasaPy `LightboxFeed.qml` és `DocumentTabStrip.qml` (main
//! `f344ecf32`).

use super::tesztek::{nezo, parancs, projektlap, racs};
use super::{Allapot, Felulet, Nezettipus, ParancsAzonosito as P};

const KEPES: [Nezettipus; 3] = [
    Nezettipus::Mappa,
    Nezettipus::Album,
    Nezettipus::EmberekAlbum,
];

const MINDEN_FORRAS: [Nezettipus; 4] = [
    Nezettipus::Mappa,
    Nezettipus::Album,
    Nezettipus::EmberekAlbum,
    Nezettipus::Gyujtemeny,
];

/// A spec 12.2 hat Home/End viselkedése; az utolsó oszlop igaz, ha a parancs a jelenlegi mappa
/// képeire hat, tehát üres nézetben nincs célja.
const HOME_END: [(&str, P, bool); 6] = [
    ("Home", P::ElsoKepKijelolese, true),
    ("End", P::UtolsoKepKijelolese, true),
    ("Shift+Home", P::KijelolesBovitesAMappaElejeig, true),
    ("Shift+End", P::KijelolesBovitesAMappaVegeig, true),
    ("Ctrl+Home", P::GorgetesAKonyvtarElejere, false),
    ("Ctrl+End", P::GorgetesAzUtolsoMappahoz, false),
];

/// A spec 10.15 négy lapváltó billentyűje.
const LAPVALTOK: [(&str, P); 4] = [
    ("Ctrl+Left", P::ProjektlapElozo),
    ("Ctrl+Right", P::ProjektlapKovetkezo),
    ("Ctrl+Tab", P::ProjektlapKovetkezo),
    ("Ctrl+Shift+Tab", P::ProjektlapElozo),
];

fn talca() -> Allapot {
    Allapot {
        felulet: Felulet::Talka,
        talcaban_van_kijeloles: true,
        ..racs()
    }
}

fn egyeb() -> Allapot {
    Allapot {
        felulet: Felulet::Egyeb,
        ..racs()
    }
}

fn lappal(alap: Allapot) -> Allapot {
    Allapot {
        van_nyitott_projektlap: true,
        ..alap
    }
}

fn mezoben(alap: Allapot) -> Allapot {
    Allapot {
        szovegmezo_fokuszban: true,
        ..alap
    }
}

#[test]
fn a_home_es_end_valtozatai_a_racsban_kijelolestol_fuggetlenul_elnek() {
    for (billentyu, vart, _) in HOME_END {
        for nezettipus in KEPES {
            for kijelolt_sorok in [0, 1, 3] {
                let allapot = Allapot {
                    nezettipus,
                    kijelolt_sorok,
                    ..racs()
                };
                assert_eq!(
                    parancs(billentyu, allapot),
                    Some(vart),
                    "spec 12.2: {billentyu} {allapot:?}"
                );
            }
        }
    }
}

#[test]
fn a_home_es_end_valtozatai_szovegmezoben_gyujtemenyben_es_a_racson_kivul_nem_elnek() {
    let gyujtemeny = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..racs()
    };
    for (billentyu, _, _) in HOME_END {
        for allapot in [
            mezoben(racs()),
            gyujtemeny,
            nezo(),
            egyeb(),
            talca(),
            projektlap(),
        ] {
            assert_eq!(parancs(billentyu, allapot), None, "{billentyu} {allapot:?}");
        }
    }
}

/// Spec 12.2: a `Home`/`End` a jelenlegi mappa csomópontján dolgozik, a `Ctrl+Home`/`Ctrl+End`
/// a könyvtárban görget (`0x0076a2f0`), ezért ez utóbbit az üres nézet nem tiltja.
#[test]
fn ures_nezetben_csak_a_konyvtar_gorgetese_el() {
    let ures = Allapot {
        aktualis_nezet_ures: true,
        kijelolt_sorok: 0,
        ..racs()
    };
    for (billentyu, vart, mappakepre_hat) in HOME_END {
        let vart = (!mappakepre_hat).then_some(vart);
        assert_eq!(parancs(billentyu, ures), vart, "{billentyu}");
    }
}

/// Spec 12.16: a rácsban a `Ctrl+Left` az előző képet jelöli ki. A léptető üres kijelölésnél is
/// választ (12.2, `0x00717eb0`: `-1` iránynál az utolsót), tehát csak nem üres nézet kell.
#[test]
fn a_ctrl_left_a_racsban_kijeloles_nelkul_is_lep() {
    for nezettipus in KEPES {
        for kijelolt_sorok in [0, 1, 3] {
            let allapot = Allapot {
                nezettipus,
                kijelolt_sorok,
                ..racs()
            };
            assert_eq!(
                parancs("Ctrl+Left", allapot),
                Some(P::ElozoKepKijelolese),
                "spec 12.16: {allapot:?}"
            );
        }
    }
    let ures = Allapot {
        aktualis_nezet_ures: true,
        ..racs()
    };
    let gyujtemeny = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..racs()
    };
    for allapot in [ures, gyujtemeny, mezoben(racs()), nezo(), egyeb(), talca()] {
        assert_eq!(parancs("Ctrl+Left", allapot), None, "{allapot:?}");
    }
}

/// Spec 10.13/10.15: a lapsáv kezelője nyitott lapnál (`[panel+0xccc]`) a lánc elején fogja el a
/// négy billentyűt; PicasaPy `DocumentTabStrip.qml`: `hasProjectTabs`, a könyvtár lapján is.
#[test]
fn a_lapvalto_billentyuk_nyitott_projektlapnal_minden_foablaki_feluleten_elnek() {
    let gyujtemenyes_lap = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..projektlap()
    };
    let ures_konyvtar = Allapot {
        aktualis_nezet_ures: true,
        kijelolt_sorok: 0,
        ..lappal(racs())
    };
    for (billentyu, vart) in LAPVALTOK {
        for allapot in [
            lappal(racs()),
            ures_konyvtar,
            lappal(nezo()),
            lappal(egyeb()),
            projektlap(),
            gyujtemenyes_lap,
        ] {
            assert_eq!(
                parancs(billentyu, allapot),
                Some(vart),
                "spec 10.15: {billentyu} {allapot:?}"
            );
        }
        for allapot in [
            lappal(talca()),
            mezoben(lappal(racs())),
            mezoben(projektlap()),
        ] {
            assert_eq!(parancs(billentyu, allapot), None, "{billentyu} {allapot:?}");
        }
    }
}

#[test]
fn nyitott_projektlap_nelkul_a_lapvalto_billentyuk_nem_valtanak_lapot() {
    let lap_nelkul = Allapot {
        van_nyitott_projektlap: false,
        ..projektlap()
    };
    for (billentyu, _) in LAPVALTOK {
        for allapot in [nezo(), egyeb(), lap_nelkul] {
            assert_eq!(parancs(billentyu, allapot), None, "{billentyu} {allapot:?}");
        }
        let racsban = (billentyu == "Ctrl+Left").then_some(P::ElozoKepKijelolese);
        assert_eq!(parancs(billentyu, racs()), racsban, "rács: {billentyu}");
    }
}

/// `Ctrl+W`: spec 10.15 `0x005b23dd`. `Esc`: `kollazs-panel-ui-spec.md` 3.3 (`escapekey 1`).
/// Mindkettő csak aktív, nem könyvtári lapot zár (PicasaPy `DocumentTabStrip.qml`
/// `closeTabOnCtrlW` és `closeTabOnEscape`: `!libraryActive`). Ha a hívó a lapsáv felületén is
/// aktív könyvtárlapot jelez, a kapu akkor sem enged zárást.
#[test]
fn a_ctrl_w_es_az_esc_csak_az_aktiv_projektlapot_zarja() {
    let gyujtemenyes_lap = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..projektlap()
    };
    let lap_nelkul = Allapot {
        van_nyitott_projektlap: false,
        ..projektlap()
    };
    for billentyu in ["Ctrl+W", "Esc"] {
        for allapot in [projektlap(), gyujtemenyes_lap] {
            assert_eq!(
                parancs(billentyu, allapot),
                Some(P::ProjektlapBezarasa),
                "{billentyu} {allapot:?}"
            );
        }
        let konyvtar_aktiv = Allapot {
            aktiv_konyvtari_mappa: true,
            ..projektlap()
        };
        for allapot in [
            mezoben(projektlap()),
            lap_nelkul,
            lappal(talca()),
            konyvtar_aktiv,
        ] {
            assert_eq!(parancs(billentyu, allapot), None, "{billentyu} {allapot:?}");
        }
    }
    for allapot in [lappal(racs()), lappal(egyeb()), lappal(nezo())] {
        assert_eq!(parancs("Ctrl+W", allapot), None, "{allapot:?}");
    }
    for allapot in [lappal(racs()), lappal(egyeb())] {
        assert_eq!(parancs("Esc", allapot), None, "{allapot:?}");
    }
    assert_eq!(
        parancs("Esc", lappal(nezo())),
        Some(P::VisszateresAKonyvtarba)
    );
}

/// A projektlapon is továbbadott főablaki billentyűk.
const TOVABBADOTT: [(&str, P); 5] = [
    ("F1", P::Sugo),
    ("Shift+F1", P::Temasugo),
    ("Ctrl+N", P::UjAlbum),
    ("Ctrl+4", P::Diavetites),
    ("Ctrl+5", P::Idorend),
];

/// Spec 10.13: a lapsáv a nem saját billentyűit `0xf4241`-gyel továbbadja a láncon; a lap mögött
/// álló könyvtári forrás, a gyűjtemény sem némítja el őket. PicasaPy: ezek kapui a forrást nem
/// vizsgálják.
#[test]
fn a_projektlapon_a_foablaki_billentyuk_tovabbra_is_elnek() {
    for nezettipus in MINDEN_FORRAS {
        let lap = Allapot {
            nezettipus,
            ..projektlap()
        };
        for (billentyu, vart) in TOVABBADOTT {
            assert_eq!(
                parancs(billentyu, lap),
                Some(vart),
                "spec 10.13: {billentyu} {lap:?}"
            );
            assert_eq!(
                parancs(billentyu, mezoben(lap)),
                None,
                "szövegmező: {billentyu}"
            );
        }
    }
}

/// Spec 5: üres mappában a `Ctrl+4` tiltott; diavetítés alatt a `Ctrl+5` nem indul (PicasaPy
/// `MainKeyboardShortcuts.qml` `Ctrl+5`: `!slideshowRunning`). Mindkét tiltás a lapon is áll.
#[test]
fn a_projektlapon_a_tovabbadott_billentyuk_sajat_tiltasai_is_allnak() {
    for nezettipus in MINDEN_FORRAS {
        let ures = Allapot {
            nezettipus,
            aktualis_nezet_ures: true,
            ..projektlap()
        };
        assert_eq!(parancs("Ctrl+4", ures), None, "spec 5: üres mappa {ures:?}");
        let vetites = Allapot {
            nezettipus,
            diavetites_fut: true,
            ..projektlap()
        };
        assert_eq!(parancs("Ctrl+5", vetites), None, "{vetites:?}");
    }
}

/// A projektlapon a modellnek nincs műveleti célja: a rejtett rácskijelölésre, a nézőképre és a
/// tálcára sem hat parancs (szándékos eltérés, `PICASAPY_ELTERESEK`).
#[test]
fn a_projektlapon_nincs_muveleti_cel() {
    let minden_kijelolve = Allapot {
        kijelolt_sorok: 3,
        nezoben_aktualis_kep: true,
        talcaban_van_kijeloles: true,
        ..projektlap()
    };
    for billentyu in [
        "F2",
        "F4",
        "Ctrl+R",
        "Ctrl+Shift+R",
        "Delete",
        "Ctrl+Delete",
        "Shift+Delete",
        "Ctrl+Enter",
        "Alt+Enter",
        "Ctrl+C",
        "Ctrl+S",
    ] {
        assert_eq!(parancs(billentyu, minden_kijelolve), None, "{billentyu}");
    }
}
