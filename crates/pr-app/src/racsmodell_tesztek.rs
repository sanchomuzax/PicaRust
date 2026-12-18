use super::*;
use crate::feladat::Sorban;
use std::path::PathBuf;

#[test]
fn egy_mappa_utemei_egy_fejlec_alatt_maradnak() {
    let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    let (uj_mappa, elso) = allapot.hozzaad(
        Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok: vec![Foto {
                ut: "album/1.jpg".into(),
                meret: 1,
                mtime_ns: 0,
            }],
        },
        2,
    );
    let (uj_mappa_masodik, masodik) = allapot.hozzaad(
        Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok: vec![Foto {
                ut: "album/2.jpg".into(),
                meret: 2,
                mtime_ns: 0,
            }],
        },
        2,
    );

    assert!(uj_mappa);
    assert_eq!(elso.len(), 1);
    assert!(!uj_mappa_masodik);
    assert_eq!(masodik[0].0, 1);
    assert_eq!(allapot.mappak.len(), 1);
    assert_eq!(allapot.mappak[0].teljes_db, 2);
    assert_eq!(allapot.fotok.len(), 2);
}

#[test]
fn a_belyegfelirat_modja_a_sormagassagba_es_a_cellaba_is_beszamit() -> Result<(), String> {
    let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    allapot.hozzaad(
        Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok: vec![Foto {
                ut: "album/foto.jpg".into(),
                meret: 1,
                mtime_ns: 0,
            }],
        },
        1,
    );
    assert!(allapot.felirat.valaszt("filename"));

    assert_eq!(allapot.sor_magassag(), 178.0);
    let Some(cella) = allapot.sor_adat(1).and_then(|sor| sor.cellak.row_data(0)) else {
        return Err("a bélyegfeliratú cellának léteznie kell".to_string());
    };
    assert_eq!(cella.felirat.as_str(), "foto.jpg");
    assert_eq!(cella.felirat_sav, 16);
    Ok(())
}

#[test]
fn a_gyorsitotar_es_a_fuggoben_levo_belyegkepkeres_a_fotokkal_mozog() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(2, Arc::clone(&munkak));
    let regi = vec![
        Foto {
            ut: "album/a.jpg".into(),
            meret: 1,
            mtime_ns: 1,
        },
        Foto {
            ut: "album/b.jpg".into(),
            meret: 2,
            mtime_ns: 2,
        },
        Foto {
            ut: "album/c.jpg".into(),
            meret: 3,
            mtime_ns: 3,
        },
    ];
    allapot.hozzaad(
        Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok: regi.clone(),
        },
        3,
    );
    for id in [0, 2] {
        let _ = allapot.kep_erkezett(
            id,
            &regi[id],
            Some(Pixelek {
                szel: 1,
                mag: 1,
                rgb: vec![id as u8; 3],
            }),
        );
    }
    allapot.kert.insert(1);

    let uj = vec![
        Foto {
            ut: "album/0.jpg".into(),
            meret: 4,
            mtime_ns: 4,
        },
        regi[0].clone(),
        Foto {
            ut: regi[2].ut.clone(),
            meret: 30,
            mtime_ns: 30,
        },
    ];
    let mappak = [Mappa {
        ut: "album".into(),
        nev: "album".to_string(),
        fotok: uj,
    }];
    let valtozasok = Valtozasok {
        uj_kepek: vec![PathBuf::from("album/0.jpg")],
        modosult_kepek: vec![PathBuf::from("album/c.jpg")],
        ..Valtozasok::default()
    };

    let munkak = allapot.alkalmaz_valtozasok(&mappak, &valtozasok);

    assert_eq!(allapot.kep_sorrend, VecDeque::from([1]));
    assert_eq!(allapot.kert, HashSet::from([2]));
    assert!(allapot.kepek.contains_key(&1));
    assert!(!allapot.kepek.contains_key(&3));
    assert!(munkak.iter().any(|munka| munka.mutat && munka.id == 2));
    assert!(munkak.iter().any(|munka| !munka.mutat && munka.id == 0));
}

#[test]
fn a_folyamatban_levo_regi_belyegkep_eredmeny_az_uj_fotosorba_kerul() {
    let munkak = Arc::new(Sorban::<Munka>::uj());
    let mut allapot = Allapot::uj(3, Arc::clone(&munkak));
    let regi = vec![
        Foto {
            ut: "album/a.jpg".into(),
            meret: 1,
            mtime_ns: 1,
        },
        Foto {
            ut: "album/b.jpg".into(),
            meret: 2,
            mtime_ns: 2,
        },
    ];
    allapot.hozzaad(
        Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok: regi.clone(),
        },
        2,
    );
    let folyamatban = regi[1].clone();
    allapot.kert.insert(1);
    let uj = [Mappa {
        ut: "album".into(),
        nev: "album".to_string(),
        fotok: vec![
            Foto {
                ut: "album/0.jpg".into(),
                meret: 3,
                mtime_ns: 3,
            },
            regi[0].clone(),
            regi[1].clone(),
        ],
    }];
    let valtozasok = Valtozasok {
        uj_kepek: vec![PathBuf::from("album/0.jpg")],
        ..Valtozasok::default()
    };
    allapot.alkalmaz_valtozasok(&uj, &valtozasok);

    let sor = allapot.kep_erkezett(
        1,
        &folyamatban,
        Some(Pixelek {
            szel: 1,
            mag: 1,
            rgb: vec![70; 3],
        }),
    );

    assert!(sor.is_some());
    assert!(allapot.kepek.contains_key(&2));
    assert!(!allapot.kepek.contains_key(&1));
    assert!(!allapot.kert.contains(&2));
}

#[test]
fn felirat_adatok_beallit_csak_az_erintett_kepsorokat_adja_vissza() {
    let mut allapot = Allapot::uj(2, Arc::new(Sorban::uj()));
    let fotok = (0..4)
        .map(|i| Foto {
            ut: PathBuf::from(format!("album/{i}.jpg")),
            meret: 1,
            mtime_ns: 0,
        })
        .collect();
    allapot.hozzaad(
        Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok,
        },
        4,
    );
    assert!(allapot.felirat_mod_beallit("caption"));

    let mut adatok = HashMap::new();
    adatok.insert(
        OsString::from("album/3.jpg"),
        AllapotAdat {
            felirat: Some("Tópart".to_owned()),
            ..AllapotAdat::default()
        },
    );
    adatok.insert(OsString::from("album/0.jpg"), AllapotAdat::default());

    // 0: fejléc, 1: 0..2 (nem változott a megjelenített felirat), 2: 2..4 (a 3. kép változott).
    assert_eq!(allapot.felirat_adatok_beallit(adatok.clone()), vec![2]);
    assert!(allapot.felirat_adatok_beallit(adatok).is_empty());

    assert!(allapot.felirat_mod_beallit("filename"));
    let mut mas_adatok = HashMap::new();
    mas_adatok.insert(
        OsString::from("album/1.jpg"),
        AllapotAdat {
            felirat: Some("Új".to_owned()),
            ..AllapotAdat::default()
        },
    );
    assert!(allapot.felirat_adatok_beallit(mas_adatok).is_empty());
}

#[test]
fn szerkesztett_erkezett_frissiti_a_cella_sarokjelet_es_visszaadja_a_sort() {
    let mut allapot = Allapot::uj(2, Arc::new(Sorban::uj()));
    let foto = Foto {
        ut: PathBuf::from("album/a.jpg"),
        meret: 1,
        mtime_ns: 0,
    };
    allapot.hozzaad(
        Mappa {
            ut: "album".into(),
            nev: "album".to_string(),
            fotok: vec![foto.clone()],
        },
        1,
    );

    assert!(!allapot.cella(0).szerkesztett);
    assert_eq!(allapot.szerkesztett_erkezett(0, &foto, false), None);
    assert_eq!(allapot.szerkesztett_erkezett(0, &foto, true), Some(1));
    assert!(allapot.cella(0).szerkesztett);
    assert_eq!(allapot.szerkesztett_erkezett(0, &foto, true), None);
    assert_eq!(allapot.szerkesztett_erkezett(0, &foto, false), Some(1));
    assert!(!allapot.cella(0).szerkesztett);
}
