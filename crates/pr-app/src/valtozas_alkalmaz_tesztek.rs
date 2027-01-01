use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use pr_scan::Valtozasok;
use slint::Model;

use crate::feladat::Sorban;
use crate::kijeloles::Kijeloles;
use crate::munkasok::{Foto, Mappa, Munka};
use crate::racsmodell::{Allapot, RacsModell};
use crate::valtozas_alkalmaz::{self, NezoEredmeny, NezoTeendo};

pub const PICASAPY_MERES: &str = r###"kijelolt_kep_torlese|2|-1|1
kurzor_alatti_kep_torlese|0,1|-1|1
egesz_mappa_megszunese|0|-1|1
atnevezes_torles_es_uj||-1|1
horgonykep_torlese|0|-1|2
horgony_nem_kurzor_torlese|2|2|2
uj_kep_kijeloles_mellett|2|2|1
minden_kep_torlese||-1|1
rendezetlen_kijeloles_torles_utan|1,0|0|0
horgonykezelo_fuggveny_es_modellcsere|1|1|2
"###;

pub const PICASAPY_NEZO_MERES: &str = r###"nezo_kozepso_kep_torlese|1|file:///picasapy-meres/album/c.jpg
nezo_utolso_kep_torlese|2|
nezo_utolso_kep_torlese_utan_uj_kep|2|file:///picasapy-meres/album/d.jpg
nezo_elotte_kep_torlese|0|file:///picasapy-meres/album/b.jpg
"###;

pub const PICASAPY_MODOSULT_MERES: &str = r###"modosult_kep_kijelolese|1|1|1
"###;

fn rogzits(tabla: &mut String, nev: &str, kijeloles: &Kijeloles) {
    let kijelolt = kijeloles
        .kijelolt()
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let kurzor = kijeloles.kurzor().map_or(-1, |index| index as i32);
    let horgony = kijeloles.horgony().map_or(-1, |index| index as i32);
    tabla.push_str(&format!("{nev}|{kijelolt}|{kurzor}|{horgony}\n"));
}

fn azonositok(ids: &[u32]) -> Vec<PathBuf> {
    ids.iter()
        .map(|id| PathBuf::from(format!("{id}.jpg")))
        .collect()
}

fn alkalmazas(kijeloles: &mut Kijeloles, regi: &[u32], uj: &[u32]) {
    kijeloles.valtozas_utan(&azonositok(regi), &azonositok(uj));
}

fn meresi_tabla() -> String {
    let mut tabla = String::new();

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(3, false, false, None);
    kijeloles.kattintas(1, true, false, None);
    alkalmazas(&mut kijeloles, &[101, 102, 103, 104], &[101, 103, 104]);
    rogzits(&mut tabla, "kijelolt_kep_torlese", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    for (index, ctrl) in [(0, false), (1, true), (2, true), (1, true)] {
        kijeloles.kattintas(index, ctrl, false, None);
    }
    alkalmazas(&mut kijeloles, &[101, 102, 103, 104], &[101, 103, 104]);
    rogzits(&mut tabla, "kurzor_alatti_kep_torlese", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    kijeloles.kattintas(1, true, false, None);
    alkalmazas(&mut kijeloles, &[201, 202, 301, 302], &[301, 302]);
    rogzits(&mut tabla, "egesz_mappa_megszunese", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(1, false, false, None);
    alkalmazas(&mut kijeloles, &[101, 102, 103], &[101, 201, 103]);
    rogzits(&mut tabla, "atnevezes_torles_es_uj", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(0, false, false, None);
    kijeloles.kattintas(2, true, false, None);
    alkalmazas(&mut kijeloles, &[101, 102, 103, 104], &[101, 102, 104]);
    rogzits(&mut tabla, "horgonykep_torlese", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    kijeloles.kattintas(3, false, true, None);
    alkalmazas(&mut kijeloles, &[101, 102, 103, 104], &[101, 102, 104]);
    rogzits(&mut tabla, "horgony_nem_kurzor_torlese", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(1, false, false, None);
    alkalmazas(&mut kijeloles, &[101, 102, 103], &[99, 101, 102, 103]);
    rogzits(&mut tabla, "uj_kep_kijeloles_mellett", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(0, false, false, None);
    kijeloles.kattintas(1, true, false, None);
    alkalmazas(&mut kijeloles, &[101, 102], &[]);
    rogzits(&mut tabla, "minden_kep_torlese", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    kijeloles.kattintas(0, true, false, None);
    alkalmazas(&mut kijeloles, &[100, 101, 102, 103], &[100, 102, 103]);
    rogzits(&mut tabla, "rendezetlen_kijeloles_torles_utan", &kijeloles);

    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    alkalmazas(&mut kijeloles, &[101, 102, 103, 104], &[102, 103, 104]);
    rogzits(
        &mut tabla,
        "horgonykezelo_fuggveny_es_modellcsere",
        &kijeloles,
    );
    tabla
}

fn nezo_sor(allapot: &Allapot, eredmeny: NezoEredmeny) -> (String, String) {
    match eredmeny {
        NezoEredmeny::Ujratoltendo { id, foto } | NezoEredmeny::Atnevezve { id, foto, .. } => (
            id.to_string(),
            format!("file://{}", foto.ut.to_string_lossy()),
        ),
        NezoEredmeny::Kiuritendo { id } => {
            assert_eq!(allapot.nezett, Some(id));
            (id.to_string(), String::new())
        }
        NezoEredmeny::Valtozatlan => {
            let ut = allapot
                .nezett
                .and_then(|id| allapot.fotok.get(id))
                .map_or_else(String::new, |foto| {
                    format!("file://{}", foto.ut.to_string_lossy())
                });
            (allapot.nezett.map_or(-1, |id| id as isize).to_string(), ut)
        }
    }
}

fn nezo_meresi_tabla() -> String {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let regi = [mappa(
        "/picasapy-meres/album",
        vec![
            foto("/picasapy-meres/album/a.jpg", 1, 1),
            foto("/picasapy-meres/album/b.jpg", 2, 2),
            foto("/picasapy-meres/album/c.jpg", 3, 3),
        ],
    )];
    let mut tabla = String::new();
    for (nev, kezdo_index, torolt, uj_fotok) in [
        (
            "nezo_kozepso_kep_torlese",
            1,
            "/picasapy-meres/album/b.jpg",
            vec![
                foto("/picasapy-meres/album/a.jpg", 1, 1),
                foto("/picasapy-meres/album/c.jpg", 3, 3),
            ],
        ),
        (
            "nezo_utolso_kep_torlese",
            2,
            "/picasapy-meres/album/c.jpg",
            vec![
                foto("/picasapy-meres/album/a.jpg", 1, 1),
                foto("/picasapy-meres/album/b.jpg", 2, 2),
            ],
        ),
    ] {
        let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
        allapot.hozzaad(regi[0].clone(), 3);
        allapot.nezett = Some(kezdo_index);
        let eredmeny = valtozas_alkalmaz::alkalmaz(
            &mut allapot,
            &mut Kijeloles::uj(),
            &Valtozasok {
                megszunt_kepek: vec![PathBuf::from(torolt)],
                ..Valtozasok::default()
            },
            &[mappa("/picasapy-meres/album", uj_fotok)],
        );
        let (index, ut) = nezo_sor(&allapot, eredmeny.nezo);
        tabla.push_str(&format!("{nev}|{index}|{ut}\n"));
        if nev == "nezo_utolso_kep_torlese" {
            let novekedett = valtozas_alkalmaz::alkalmaz(
                &mut allapot,
                &mut Kijeloles::uj(),
                &Valtozasok {
                    uj_kepek: vec![PathBuf::from("/picasapy-meres/album/d.jpg")],
                    ..Valtozasok::default()
                },
                &[mappa(
                    "/picasapy-meres/album",
                    vec![
                        foto("/picasapy-meres/album/a.jpg", 1, 1),
                        foto("/picasapy-meres/album/b.jpg", 2, 2),
                        foto("/picasapy-meres/album/d.jpg", 4, 4),
                    ],
                )],
            );
            let (uj_index, uj_ut) = nezo_sor(&allapot, novekedett.nezo);
            tabla.push_str(&format!(
                "nezo_utolso_kep_torlese_utan_uj_kep|{uj_index}|{uj_ut}\n"
            ));
        }
    }

    let mut elotte_allapot = Allapot::uj(2, Arc::clone(&munkak));
    elotte_allapot.hozzaad(regi[0].clone(), 3);
    elotte_allapot.nezett = Some(1);
    let eredmeny = valtozas_alkalmaz::alkalmaz(
        &mut elotte_allapot,
        &mut Kijeloles::uj(),
        &Valtozasok {
            megszunt_kepek: vec![PathBuf::from("/picasapy-meres/album/a.jpg")],
            ..Valtozasok::default()
        },
        &[mappa(
            "/picasapy-meres/album",
            vec![
                foto("/picasapy-meres/album/b.jpg", 2, 2),
                foto("/picasapy-meres/album/c.jpg", 3, 3),
            ],
        )],
    );
    let (index, ut) = nezo_sor(&elotte_allapot, eredmeny.nezo);
    tabla.push_str(&format!("nezo_elotte_kep_torlese|{index}|{ut}\n"));
    tabla
}

fn foto(ut: &str, meret: u64, mtime_ns: i128) -> Foto {
    Foto {
        ut: PathBuf::from(ut),
        meret,
        mtime_ns,
    }
}

fn mappa(ut: &str, fotok: Vec<Foto>) -> Mappa {
    Mappa {
        ut: PathBuf::from(ut),
        nev: PathBuf::from(ut)
            .file_name()
            .map_or_else(String::new, |nev| nev.to_string_lossy().into_owned()),
        fotok,
    }
}

#[test]
fn kijeloles_a_futtatott_picasapy_kimenetet_adja() {
    assert_eq!(meresi_tabla().as_bytes(), PICASAPY_MERES.as_bytes());
}

#[test]
fn a_nezo_torlesi_viselkedese_a_futtatott_picasapy_kimenetet_adja() {
    assert_eq!(
        nezo_meresi_tabla().as_bytes(),
        PICASAPY_NEZO_MERES.as_bytes()
    );
}

#[test]
fn a_rendezetlen_kijeloles_sorrendjet_a_picasapy_megtartja() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    kijeloles.kattintas(0, true, false, None);
    kijeloles.valtozas_utan(
        &azonositok(&[100, 101, 102, 103]),
        &azonositok(&[100, 102, 103]),
    );

    assert_eq!(kijeloles.kijelolt(), [1, 0]);
}

#[test]
fn teljes_bejaras_torles_uj_kep_modositott_belyegkep_es_mappablokk() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    for mappa in [
        mappa(
            "keptar/album",
            vec![
                foto("keptar/album/a.jpg", 1, 1),
                foto("keptar/album/b.jpg", 2, 2),
                foto("keptar/album/c.jpg", 3, 3),
            ],
        ),
        mappa("keptar/eltunt", vec![foto("keptar/eltunt/x.jpg", 4, 4)]),
    ] {
        allapot.hozzaad(mappa, 1);
    }
    for (id, szin) in [(1, 40), (2, 80), (3, 120)] {
        if let Some(foto) = allapot.fotok.get(id).cloned() {
            let _ = allapot.kep_erkezett(
                id,
                &foto,
                Some(pr_thumbs::belyegkep::Pixelek {
                    szel: 1,
                    mag: 1,
                    rgb: vec![szin; 3],
                }),
            );
        }
    }

    let uj_mappak = vec![mappa(
        "keptar/album",
        vec![
            foto("keptar/album/b.jpg", 2, 2),
            foto("keptar/album/c.jpg", 30, 30),
            foto("keptar/album/d.jpg", 5, 5),
        ],
    )];
    let valtozasok = Valtozasok {
        megszunt_mappak: vec![PathBuf::from("keptar/eltunt")],
        megszunt_kepek: vec![
            PathBuf::from("keptar/album/a.jpg"),
            PathBuf::from("keptar/eltunt/x.jpg"),
        ],
        uj_kepek: vec![PathBuf::from("keptar/album/d.jpg")],
        modosult_kepek: vec![PathBuf::from("keptar/album/c.jpg")],
        ..Valtozasok::default()
    };
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);

    let eredmeny =
        valtozas_alkalmaz::alkalmaz(&mut allapot, &mut kijeloles, &valtozasok, &uj_mappak);

    assert!(eredmeny.racs_frissult);
    assert_eq!(allapot.fotok, uj_mappak[0].fotok);
    assert_eq!(allapot.mappak.len(), 1);
    assert_eq!(allapot.mappak[0].tartomany.db, 3);
    assert_eq!(kijeloles.kijelolt(), [1]);
    assert_eq!(kijeloles.kurzor(), Some(1));
    assert_eq!(kijeloles.horgony(), Some(2));
    assert!(eredmeny.munkak.iter().any(|munka| {
        munka.foto.ut.as_path() == Path::new("keptar/album/c.jpg") && munka.mutat
    }));
    assert!(eredmeny.munkak.iter().any(|munka| {
        munka.foto.ut.as_path() == Path::new("keptar/album/d.jpg") && !munka.mutat
    }));

    let modell = RacsModell::uj(Rc::new(RefCell::new(allapot)));
    assert_eq!(modell.row_count(), 3);
    let sor = modell.row_data(1);
    assert!(sor.as_ref().is_some_and(|adat| {
        adat.cellak.row_data(0).is_some_and(|cella| cella.van)
            && adat.cellak.row_data(1).is_some_and(|cella| !cella.van)
    }));
}

#[test]
fn a_torolt_nyitott_kep_helyen_a_picasapy_azonos_racsindexu_kepet_mutatja() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    let regi = [mappa(
        "keptar/album",
        vec![
            foto("keptar/album/a.jpg", 1, 1),
            foto("keptar/album/b.jpg", 2, 2),
            foto("keptar/album/c.jpg", 3, 3),
        ],
    )];
    for mappa in regi.iter().cloned() {
        allapot.hozzaad(mappa, 3);
    }
    allapot.nezett = Some(1);
    let uj = vec![mappa(
        "keptar/album",
        vec![
            foto("keptar/album/a.jpg", 1, 1),
            foto("keptar/album/c.jpg", 3, 3),
        ],
    )];
    let valtozasok = Valtozasok {
        megszunt_kepek: vec![PathBuf::from("keptar/album/b.jpg")],
        ..Valtozasok::default()
    };

    let alkalmazas =
        valtozas_alkalmaz::alkalmaz(&mut allapot, &mut Kijeloles::uj(), &valtozasok, &uj);

    assert_eq!(allapot.nezett, Some(1));
    assert_eq!(
        alkalmazas.nezo,
        NezoEredmeny::Ujratoltendo {
            id: 1,
            foto: foto("keptar/album/c.jpg", 3, 3),
        }
    );
}

#[test]
fn az_ervenytelen_nezett_index_torleskor_kiuritendo_nezokepet_jelez() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    let regi = mappa(
        "keptar/album",
        vec![
            foto("keptar/album/a.jpg", 1, 1),
            foto("keptar/album/b.jpg", 2, 2),
        ],
    );
    allapot.hozzaad(regi, 2);
    allapot.nezett = Some(1);
    let uj = vec![mappa(
        "keptar/album",
        vec![foto("keptar/album/a.jpg", 1, 1)],
    )];
    let valtozasok = Valtozasok {
        megszunt_kepek: vec![PathBuf::from("keptar/album/b.jpg")],
        ..Valtozasok::default()
    };

    let alkalmazas =
        valtozas_alkalmaz::alkalmaz(&mut allapot, &mut Kijeloles::uj(), &valtozasok, &uj);

    assert_eq!(allapot.nezett, Some(1));
    assert_eq!(alkalmazas.nezo, NezoEredmeny::Kiuritendo { id: 1 });
}

#[test]
fn modosult_kepnel_a_kijeloles_a_futtatott_picasapy_kimenetet_adja() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    allapot.hozzaad(
        mappa(
            "/picasapy-meres/album",
            vec![
                foto("/picasapy-meres/album/a.jpg", 1, 1),
                foto("/picasapy-meres/album/b.jpg", 2, 2),
                foto("/picasapy-meres/album/c.jpg", 3, 3),
            ],
        ),
        3,
    );
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(1, false, false, None);
    let uj = vec![mappa(
        "/picasapy-meres/album",
        vec![
            foto("/picasapy-meres/album/a.jpg", 1, 1),
            foto("/picasapy-meres/album/b.jpg", 20, 20),
            foto("/picasapy-meres/album/c.jpg", 3, 3),
        ],
    )];
    let valtozasok = Valtozasok {
        modosult_kepek: vec![PathBuf::from("/picasapy-meres/album/b.jpg")],
        ..Valtozasok::default()
    };

    let alkalmazas = valtozas_alkalmaz::alkalmaz(&mut allapot, &mut kijeloles, &valtozasok, &uj);

    assert!(alkalmazas.racs_frissult);
    let mut tabla = String::new();
    rogzits(&mut tabla, "modosult_kep_kijelolese", &kijeloles);
    assert_eq!(tabla.as_bytes(), PICASAPY_MODOSULT_MERES.as_bytes());
}

#[test]
fn a_kiesett_nezett_index_ujra_megno_listanal_betolti_az_uj_kepet() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    allapot.hozzaad(
        mappa(
            "keptar/album",
            vec![
                foto("keptar/album/a.jpg", 1, 1),
                foto("keptar/album/b.jpg", 2, 2),
            ],
        ),
        2,
    );
    allapot.nezett = Some(1);

    let elso = valtozas_alkalmaz::alkalmaz(
        &mut allapot,
        &mut Kijeloles::uj(),
        &Valtozasok {
            megszunt_kepek: vec![PathBuf::from("keptar/album/b.jpg")],
            ..Valtozasok::default()
        },
        &[mappa(
            "keptar/album",
            vec![foto("keptar/album/a.jpg", 1, 1)],
        )],
    );
    assert_eq!(elso.nezo, NezoEredmeny::Kiuritendo { id: 1 });
    assert_eq!(allapot.nezett, Some(1));

    let masodik = valtozas_alkalmaz::alkalmaz(
        &mut allapot,
        &mut Kijeloles::uj(),
        &Valtozasok {
            uj_kepek: vec![PathBuf::from("keptar/album/c.jpg")],
            ..Valtozasok::default()
        },
        &[mappa(
            "keptar/album",
            vec![
                foto("keptar/album/a.jpg", 1, 1),
                foto("keptar/album/c.jpg", 3, 3),
            ],
        )],
    );
    assert_eq!(allapot.nezett, Some(1));
    assert_eq!(
        masodik.nezo,
        NezoEredmeny::Ujratoltendo {
            id: 1,
            foto: foto("keptar/album/c.jpg", 3, 3),
        }
    );
}

#[test]
fn a_nezett_kep_elotti_kep_torlese_elmozdult_indexen_ujratolt_vagy_kiurit() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    allapot.hozzaad(
        mappa(
            "keptar/album",
            vec![
                foto("keptar/album/a.jpg", 1, 1),
                foto("keptar/album/b.jpg", 2, 2),
                foto("keptar/album/c.jpg", 3, 3),
            ],
        ),
        3,
    );
    allapot.nezett = Some(1);

    let eltolodott = valtozas_alkalmaz::alkalmaz(
        &mut allapot,
        &mut Kijeloles::uj(),
        &Valtozasok {
            megszunt_kepek: vec![PathBuf::from("keptar/album/a.jpg")],
            ..Valtozasok::default()
        },
        &[mappa(
            "keptar/album",
            vec![
                foto("keptar/album/b.jpg", 2, 2),
                foto("keptar/album/c.jpg", 3, 3),
            ],
        )],
    );
    assert_eq!(allapot.nezett, Some(0));
    assert_eq!(allapot.fotok[0].ut, PathBuf::from("keptar/album/b.jpg"));
    assert_eq!(eltolodott.nezo, NezoEredmeny::Valtozatlan);

    allapot.nezett = Some(1);
    let kiesett = valtozas_alkalmaz::alkalmaz(
        &mut allapot,
        &mut Kijeloles::uj(),
        &Valtozasok {
            megszunt_kepek: vec![PathBuf::from("keptar/album/b.jpg")],
            ..Valtozasok::default()
        },
        &[mappa(
            "keptar/album",
            vec![foto("keptar/album/c.jpg", 3, 3)],
        )],
    );
    assert_eq!(allapot.nezett, Some(0));
    assert_eq!(allapot.fotok[0].ut, PathBuf::from("keptar/album/c.jpg"));
    assert_eq!(kiesett.nezo, NezoEredmeny::Valtozatlan);
}

#[test]
fn a_nezett_foto_csak_valtozaskor_toltodik_ujra() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    let regi = [
        mappa("keptar/album", vec![foto("keptar/album/a.jpg", 1, 1)]),
        mappa("keptar/masik", vec![foto("keptar/masik/b.jpg", 2, 2)]),
    ];
    for mappa in regi.iter().cloned() {
        allapot.hozzaad(mappa, 1);
    }
    allapot.nezett = Some(0);
    let uj = vec![
        mappa("keptar/album", vec![foto("keptar/album/a.jpg", 1, 1)]),
        mappa(
            "keptar/masik",
            vec![
                foto("keptar/masik/b.jpg", 2, 2),
                foto("keptar/masik/c.jpg", 3, 3),
            ],
        ),
    ];
    let valtozasok = Valtozasok {
        uj_kepek: vec![PathBuf::from("keptar/masik/c.jpg")],
        ..Valtozasok::default()
    };

    let alkalmazas =
        valtozas_alkalmaz::alkalmaz(&mut allapot, &mut Kijeloles::uj(), &valtozasok, &uj);

    assert_eq!(alkalmazas.nezo, NezoEredmeny::Valtozatlan);
    assert_eq!(allapot.nezett, Some(0));

    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut modosult_allapot = Allapot::uj(2, Arc::clone(&munkak));
    let regi = [mappa(
        "keptar/album",
        vec![
            foto("keptar/album/a.jpg", 1, 1),
            foto("keptar/album/b.jpg", 2, 2),
        ],
    )];
    for mappa in regi.iter().cloned() {
        modosult_allapot.hozzaad(mappa, 2);
    }
    modosult_allapot.nezett = Some(0);
    let uj = vec![mappa(
        "keptar/album",
        vec![
            foto("keptar/album/a.jpg", 10, 10),
            foto("keptar/album/b.jpg", 2, 2),
        ],
    )];
    let valtozasok = Valtozasok {
        modosult_kepek: vec![PathBuf::from("keptar/album/a.jpg")],
        ..Valtozasok::default()
    };

    let alkalmazas = valtozas_alkalmaz::alkalmaz(
        &mut modosult_allapot,
        &mut Kijeloles::uj(),
        &valtozasok,
        &uj,
    );

    assert_eq!(
        alkalmazas.nezo,
        NezoEredmeny::Ujratoltendo {
            id: 0,
            foto: foto("keptar/album/a.jpg", 10, 10),
        }
    );
}

#[test]
fn a_nyitott_nezo_harom_allapotahoz_a_felulet_helyes_muveletet_valasztja() {
    let minta = foto("keptar/album/a.jpg", 10, 10);
    assert_eq!(
        valtozas_alkalmaz::feluleti_nezo_dontes(&NezoEredmeny::Valtozatlan, true),
        NezoTeendo::NemTeendo
    );
    assert_eq!(
        valtozas_alkalmaz::feluleti_nezo_dontes(
            &NezoEredmeny::Ujratoltendo {
                id: 0,
                foto: minta.clone(),
            },
            true,
        ),
        NezoTeendo::Ujratoltes
    );
    assert_eq!(
        valtozas_alkalmaz::feluleti_nezo_dontes(&NezoEredmeny::Kiuritendo { id: 0 }, true),
        NezoTeendo::Kiurites
    );
    assert_eq!(
        valtozas_alkalmaz::feluleti_nezo_dontes(&NezoEredmeny::Valtozatlan, false),
        NezoTeendo::NemTeendo
    );
    assert_eq!(
        valtozas_alkalmaz::feluleti_nezo_dontes(
            &NezoEredmeny::Ujratoltendo { id: 0, foto: minta },
            false,
        ),
        NezoTeendo::NemTeendo
    );
    assert_eq!(
        valtozas_alkalmaz::feluleti_nezo_dontes(&NezoEredmeny::Kiuritendo { id: 0 }, false),
        NezoTeendo::NemTeendo
    );
}

#[test]
fn az_oldalsav_a_teljes_bejaras_friss_mappaszamait_kapja() {
    let mappak = vec![
        mappa("keptar/egy", vec![foto("keptar/egy/a.jpg", 1, 1)]),
        mappa(
            "keptar/ketto",
            vec![
                foto("keptar/ketto/b.jpg", 2, 2),
                foto("keptar/ketto/c.jpg", 3, 3),
            ],
        ),
    ];

    let adatok = valtozas_alkalmaz::oldalsav_adatok(&mappak);

    assert_eq!(adatok.len(), 2);
    assert_eq!(adatok[0].nev.to_string(), "egy");
    assert_eq!(adatok[0].db, 1);
    assert_eq!(adatok[1].nev.to_string(), "ketto");
    assert_eq!(adatok[1].db, 2);
}

#[test]
fn a_hatterben_beszurt_kep_utan_a_kijeloles_ugyanazon_a_fajlon_marad_135() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    let regi = [
        foto("keptar/album/a.jpg", 1, 1),
        foto("keptar/album/b.jpg", 2, 2),
    ];
    allapot.hozzaad(mappa("keptar/album", regi.to_vec()), 2);
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(1, false, false, None);

    let uj = vec![mappa(
        "keptar/album",
        vec![
            foto("keptar/album/0.jpg", 9, 9),
            foto("keptar/album/a.jpg", 1, 1),
            foto("keptar/album/b.jpg", 2, 2),
        ],
    )];
    let valtozasok = Valtozasok {
        uj_kepek: vec![PathBuf::from("keptar/album/0.jpg")],
        ..Valtozasok::default()
    };
    valtozas_alkalmaz::alkalmaz(&mut allapot, &mut kijeloles, &valtozasok, &uj);

    // a kijelölt sorszámon ugyanaz a fájl áll, tehát a rá épülő művelet is azt éri
    assert_eq!(kijeloles.kijelolt(), [2]);
    assert_eq!(kijeloles.kurzor(), Some(2));
    assert_eq!(
        allapot.fotok.get(2).map(|foto| foto.ut.as_path()),
        Some(Path::new("keptar/album/b.jpg"))
    );
}
