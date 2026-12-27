//! A `PICASAPY_ELTERESEK` tételei viselkedéssel (#320): minden tétel minden billentyűjéhez
//! próbaállapot tartozik, ahol a modellnek a tétel döntése szerint kell viselkednie.

use std::collections::BTreeSet;

use super::tesztek::{nezo, parancs, projektlap, racs};
use super::{Allapot, Felulet, Nezettipus, ParancsAzonosito as P, PICASAPY_ELTERESEK};

/// A jelenleg ismert eltérések; tétel eltűnése vagy új, próba nélküli tétel is buktat.
const ISMERT_ELTERESEK: [&str; 18] = [
    "nezo-delete",
    "ures-album-delete",
    "shift-delete",
    "ctrl-9",
    "ctrl-4",
    "ctrl-shift-p",
    "ctrl-5",
    "f11",
    "f5",
    "lap-muveleti-cel",
    "lap-racsparancs",
    "nezo-enter",
    "alt-enter",
    "ctrl-3",
    "vetites-effektus",
    "nezo-kep-nelkul",
    "talca-felulet",
    "nezo-export",
];

pub(super) struct Proba {
    azonosito: &'static str,
    pub(super) billentyu: &'static str,
    pub(super) allapot: Allapot,
    pub(super) vart: Option<P>,
}

fn proba(
    azonosito: &'static str,
    billentyu: &'static str,
    allapot: Allapot,
    vart: Option<P>,
) -> Proba {
    Proba {
        azonosito,
        billentyu,
        allapot,
        vart,
    }
}

fn felulet_probak() -> Vec<Proba> {
    let album_racs = Allapot {
        nezettipus: Nezettipus::Album,
        ..racs()
    };
    let album_nezo = Allapot {
        nezettipus: Nezettipus::Album,
        ..nezo()
    };
    let ures_album = Allapot {
        aktualis_nezet_ures: true,
        kijelolt_sorok: 0,
        megnyitott_sajat_album_ures: true,
        ..album_racs
    };
    let ures_emberek_album = Allapot {
        nezettipus: Nezettipus::EmberekAlbum,
        aktualis_nezet_ures: true,
        ..ures_album
    };
    let emberek_racs = Allapot {
        nezettipus: Nezettipus::EmberekAlbum,
        ..racs()
    };
    let ures_mappa = Allapot {
        aktualis_nezet_ures: true,
        ..racs()
    };
    let nezo_mezoben = Allapot {
        szovegmezo_fokuszban: true,
        ..nezo()
    };
    let nezo_lappal = Allapot {
        van_nyitott_projektlap: true,
        ..nezo()
    };
    let album_nezo_lappal = Allapot {
        nezettipus: Nezettipus::Album,
        ..nezo_lappal
    };
    let racs_lappal = Allapot {
        van_nyitott_projektlap: true,
        ..racs()
    };
    let nezo_lappal_mezoben = Allapot {
        szovegmezo_fokuszban: true,
        ..nezo_lappal
    };
    let gyujtemeny_racs = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..racs()
    };
    let gyujtemeny_nezo = Allapot {
        nezettipus: Nezettipus::Gyujtemeny,
        ..nezo()
    };
    let ures_lap = Allapot {
        aktualis_nezet_ures: true,
        ..projektlap()
    };
    let idorend = Allapot {
        felulet: Felulet::Egyeb,
        ..racs()
    };
    vec![
        proba("nezo-delete", "Delete", nezo(), None),
        proba(
            "nezo-delete",
            "Ctrl+Delete",
            nezo(),
            Some(P::LemezrolTorles),
        ),
        proba("nezo-delete", "Delete", nezo_lappal, None),
        proba(
            "nezo-delete",
            "Delete",
            Allapot {
                diavetites_fut: true,
                ..nezo_lappal
            },
            None,
        ),
        proba("nezo-delete", "Delete", album_nezo, None),
        proba("ures-album-delete", "Delete", ures_album, None),
        proba("shift-delete", "Shift+Delete", album_racs, None),
        proba("shift-delete", "Shift+Delete", nezo(), None),
        proba("shift-delete", "Shift+Delete", racs_lappal, None),
        proba("shift-delete", "Shift+Delete", nezo_lappal, None),
        proba(
            "shift-delete",
            "Shift+Delete",
            Allapot {
                diavetites_fut: true,
                ..racs_lappal
            },
            None,
        ),
        proba(
            "shift-delete",
            "Shift+Delete",
            Allapot {
                diavetites_fut: true,
                ..nezo_lappal
            },
            None,
        ),
        proba("ctrl-9", "Ctrl+9", nezo(), Some(P::BalFiokValtas)),
        proba("ctrl-9", "Ctrl+9", nezo_mezoben, None),
        proba("ctrl-9", "Ctrl+9", nezo_lappal_mezoben, None),
        proba("ctrl-9", "Ctrl+9", racs(), None),
        proba("ctrl-9", "Ctrl+9", gyujtemeny_nezo, None),
        proba(
            "ctrl-9",
            "Ctrl+9",
            Allapot {
                diavetites_fut: true,
                ..gyujtemeny_nezo
            },
            None,
        ),
        proba(
            "ctrl-9",
            "Ctrl+9",
            Allapot {
                szovegmezo_fokuszban: true,
                ..gyujtemeny_nezo
            },
            None,
        ),
        proba("ctrl-4", "Ctrl+4", ures_mappa, None),
        proba("ctrl-4", "Ctrl+4", ures_lap, None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", ures_mappa, None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", ures_album, None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", ures_emberek_album, None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", gyujtemeny_racs, None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", nezo(), None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", nezo_lappal, None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", ures_lap, None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", album_nezo_lappal, None),
        proba("ctrl-shift-p", "Ctrl+Shift+P", projektlap(), None),
        proba(
            "ctrl-shift-p",
            "Ctrl+Shift+P",
            Allapot {
                diavetites_fut: true,
                ..nezo_lappal
            },
            None,
        ),
        proba(
            "ctrl-shift-p",
            "Ctrl+Shift+P",
            Allapot {
                diavetites_fut: true,
                ..projektlap()
            },
            None,
        ),
        proba(
            "ctrl-shift-p",
            "Ctrl+Shift+P",
            album_racs,
            Some(P::IndexkepekNyomtatasa),
        ),
        proba(
            "ctrl-shift-p",
            "Ctrl+Shift+P",
            emberek_racs,
            Some(P::IndexkepekNyomtatasa),
        ),
        proba("shift-delete", "Shift+Delete", racs(), None),
        proba(
            "shift-delete",
            "Shift+Delete",
            Allapot {
                diavetites_fut: true,
                ..projektlap()
            },
            None,
        ),
        proba("shift-delete", "Shift+Delete", emberek_racs, None),
        proba("ctrl-5", "Ctrl+5", idorend, Some(P::Idorend)),
        proba("ctrl-5", "Ctrl+5", projektlap(), Some(P::Idorend)),
        proba("f11", "F11", racs(), Some(P::TeljesKepernyoValtas)),
        proba("f11", "F11", nezo(), Some(P::TeljesKepernyoValtas)),
        proba("f11", "F11", idorend, None),
        proba("f11", "F11", projektlap(), None),
        proba("f5", "F5", racs(), Some(P::MappaFrissites)),
        proba("f5", "F5", nezo(), None),
    ]
}

/// A projektlapon a rejtett rácskijelölésre ható parancsok.
const LAP_CELPARANCSOK: [&str; 22] = [
    "Delete",
    "Shift+Delete",
    "Ctrl+Delete",
    "F2",
    "F4",
    "Ctrl+R",
    "Ctrl+Shift+R",
    "Ctrl+8",
    "Ctrl+Shift+B",
    "Ctrl+Shift+E",
    "Ctrl+Shift+H",
    "Ctrl+Shift+V",
    "Ctrl+Shift+O",
    "Ctrl+S",
    "Ctrl+C",
    "Ctrl+E",
    "Ctrl+P",
    "Ctrl+X",
    "Ctrl+Shift+S",
    "Ctrl+Enter",
    "Alt+Enter",
    "Ctrl+H",
];

/// A projektlapon a rácshoz kötött parancsok.
const LAP_RACSPARANCSOK: [&str; 18] = [
    "Ctrl+A",
    "Ctrl+D",
    "Ctrl+I",
    "Ctrl+O",
    "Ctrl+M",
    "Ctrl+1",
    "Ctrl+2",
    "Ctrl+0",
    "Ctrl+K",
    "Ctrl+T",
    "Ctrl+3",
    "Ctrl+F",
    "F3",
    "Ctrl+F6",
    "Ctrl+F7",
    "Ctrl+F8",
    "Ctrl+Shift+G",
    "Ctrl+V",
];

fn projektlap_probak() -> Vec<Proba> {
    let kijelolve = Allapot {
        kijelolt_sorok: 1,
        ..projektlap()
    };
    let vetitesben = Allapot {
        diavetites_fut: true,
        ..kijelolve
    };
    let mezoben = Allapot {
        szovegmezo_fokuszban: true,
        ..kijelolve
    };
    let mut probak = Vec::new();
    for allapot in [kijelolve, vetitesben, mezoben] {
        probak.extend(
            LAP_CELPARANCSOK.map(|billentyu| proba("lap-muveleti-cel", billentyu, allapot, None)),
        );
        probak.extend(
            LAP_RACSPARANCSOK.map(|billentyu| proba("lap-racsparancs", billentyu, allapot, None)),
        );
    }
    probak
}

fn allapot_probak() -> Vec<Proba> {
    let kijeloles_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    let vetites = Allapot {
        diavetites_fut: true,
        ..racs()
    };
    let vetites_lappal = Allapot {
        diavetites_fut: true,
        van_nyitott_projektlap: true,
        ..racs()
    };
    let nezo_kep_nelkul = Allapot {
        nezoben_aktualis_kep: false,
        ..nezo()
    };
    let nezo_lappal = Allapot {
        van_nyitott_projektlap: true,
        ..nezo()
    };
    vec![
        proba("nezo-enter", "Enter", nezo(), None),
        proba("nezo-enter", "Enter", nezo_lappal, None),
        proba(
            "nezo-enter",
            "Enter",
            Allapot {
                diavetites_fut: true,
                ..nezo_lappal
            },
            None,
        ),
        proba("alt-enter", "Alt+Enter", nezo(), Some(P::Tulajdonsagok)),
        proba(
            "alt-enter",
            "Alt+Enter",
            nezo_lappal,
            Some(P::Tulajdonsagok),
        ),
        proba(
            "alt-enter",
            "Alt+Enter",
            Allapot {
                diavetites_fut: true,
                ..nezo_lappal
            },
            Some(P::Tulajdonsagok),
        ),
        proba("alt-enter", "Alt+Enter", kijeloles_nelkul, None),
        proba("ctrl-3", "Ctrl+3", kijeloles_nelkul, None),
        proba("vetites-effektus", "Ctrl+Shift+B", vetites, None),
        proba("vetites-effektus", "Ctrl+Shift+E", vetites, None),
        proba("vetites-effektus", "Ctrl+Shift+B", vetites_lappal, None),
        proba("vetites-effektus", "Ctrl+Shift+E", vetites_lappal, None),
        proba("nezo-kep-nelkul", "Ctrl+Enter", nezo_kep_nelkul, None),
    ]
}

fn talca_probak() -> Vec<Proba> {
    let talca = Allapot {
        felulet: Felulet::Talka,
        kijelolt_sorok: 0,
        talcaban_van_kijeloles: true,
        ..racs()
    };
    let talcai = [
        ("Ctrl+H", P::KijelolesMegtartasa),
        ("Ctrl+R", P::ForgatasJobbra),
        ("Ctrl+Shift+R", P::ForgatasBalra),
        ("Ctrl+Enter", P::FajlLemezenKeresese),
        ("Alt+Enter", P::Tulajdonsagok),
    ]
    .map(|(billentyu, vart)| proba("talca-felulet", billentyu, talca, Some(vart)))
    .into_iter();
    let racs_lappal = Allapot {
        van_nyitott_projektlap: true,
        ..racs()
    };
    talcai
        .chain([
            proba(
                "talca-felulet",
                "Ctrl+H",
                racs(),
                Some(P::KijelolesMegtartasa),
            ),
            proba(
                "talca-felulet",
                "Ctrl+H",
                racs_lappal,
                Some(P::KijelolesMegtartasa),
            ),
            proba(
                "talca-felulet",
                "Ctrl+H",
                Allapot {
                    diavetites_fut: true,
                    ..racs_lappal
                },
                Some(P::KijelolesMegtartasa),
            ),
        ])
        .collect()
}

fn export_probak() -> [Proba; 3] {
    let lappal = |allapot| Allapot {
        van_nyitott_projektlap: true,
        ..allapot
    };
    let vetites = Allapot {
        diavetites_fut: true,
        ..lappal(racs())
    };
    let export = Some(P::KepExportalasa);
    [
        proba("nezo-export", "Ctrl+Shift+S", nezo(), export),
        proba("nezo-export", "Ctrl+Shift+S", lappal(nezo()), export),
        proba("nezo-export", "Ctrl+Shift+S", vetites, None),
    ]
}

pub(super) fn probak() -> Vec<Proba> {
    felulet_probak()
        .into_iter()
        .chain(export_probak())
        .chain(projektlap_probak())
        .chain(allapot_probak())
        .chain(talca_probak())
        .collect()
}

#[test]
fn minden_eltereshez_es_billentyujehez_tartozik_proba() {
    let azonositok: BTreeSet<&str> = PICASAPY_ELTERESEK
        .iter()
        .map(|elteres| elteres.azonosito)
        .collect();
    assert_eq!(azonositok.len(), PICASAPY_ELTERESEK.len(), "ismétlődő név");
    assert_eq!(azonositok, BTreeSet::from(ISMERT_ELTERESEK));
    let listabol: BTreeSet<(&str, &str)> = PICASAPY_ELTERESEK
        .iter()
        .flat_map(|elteres| {
            elteres
                .billentyu
                .split(", ")
                .map(move |billentyu| (elteres.azonosito, billentyu))
        })
        .collect();
    let probakbol: BTreeSet<(&str, &str)> = probak()
        .iter()
        .map(|proba| (proba.azonosito, proba.billentyu))
        .collect();
    assert_eq!(listabol, probakbol);
    for elteres in PICASAPY_ELTERESEK {
        for szoveg in [elteres.spec, elteres.picasapy, elteres.dontes] {
            assert!(!szoveg.is_empty(), "{}", elteres.azonosito);
        }
    }
}

#[test]
fn a_modell_az_eltereseknel_a_rogzitett_dontes_szerint_viselkedik() {
    for proba in probak() {
        assert_eq!(
            parancs(proba.billentyu, proba.allapot),
            proba.vart,
            "{} {} {:?}",
            proba.azonosito,
            proba.billentyu,
            proba.allapot
        );
    }
}
