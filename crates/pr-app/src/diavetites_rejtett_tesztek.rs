//! A gyűjtemény-diavetítés rejtett képek kapcsolójának tesztje (#539).

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{mpsc, Arc};

use slint::{ComponentHandle, VecModel};

use super::super::probapad::Proba;
use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumMappaAdat};
use crate::diavetites_felulet::bekot;
use crate::feladat::Sorban;
use crate::felulet::oldalsav_felulet::OldalsavKezelo;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::racsmodell::Allapot;
use crate::tipusok::{Foto, Mappa};
use crate::DiavetitesAllapot;

#[test]
fn a_gyujtemeny_diavetitese_koveti_a_rejtett_kepek_kapcsolot() -> Result<(), String> {
    let proba = Proba::uj()?;
    let munkak = Arc::new(Sorban::uj());
    let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::clone(&munkak))));
    let nyilt_ut = PathBuf::from("keptar/nyilt");
    let titkos_ut = PathBuf::from("keptar/titkos");
    let nyilt_a = nyilt_ut.join("a.jpg");
    let nyilt_rejtett = nyilt_ut.join("sajat_rejtett.jpg");
    let titkos_r = titkos_ut.join("r.jpg");

    let mappak = vec![
        Mappa {
            ut: nyilt_ut.clone(),
            nev: "nyilt".to_string(),
            fotok: vec![
                Foto {
                    ut: nyilt_a.clone(),
                    meret: 10,
                    mtime_ns: 1,
                },
                Foto {
                    ut: nyilt_rejtett.clone(),
                    meret: 10,
                    mtime_ns: 2,
                },
            ],
        },
        Mappa {
            ut: titkos_ut.clone(),
            nev: "titkos".to_string(),
            fotok: vec![Foto {
                ut: titkos_r.clone(),
                meret: 10,
                mtime_ns: 3,
            }],
        },
    ];
    for m in &mappak {
        let db = m.fotok.len();
        allapot.borrow_mut().hozzaad(m.clone(), db);
    }

    let mappalista = Rc::new(VecModel::default());
    let mut ok = OldalsavKezelo::uj(
        &TaroltBeallitas::default(),
        mappalista,
        RendszerMappak::default(),
        Vec::new(),
        None,
    );
    let album_adat = vec![
        AlbumMappaAdat {
            albumok: vec![AlbumDefinicio::uj("alb-kozos", Some("Közös"))],
            fotok: vec![
                AlbumFotoAdat {
                    ut: nyilt_a.clone(),
                    modositva_ns: 1,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    album_tokenek: vec!["alb-kozos".to_string()],
                    albumorder: None,
                },
                AlbumFotoAdat {
                    ut: nyilt_rejtett.clone(),
                    modositva_ns: 2,
                    felvetel_mp: None,
                    kezi_datum_mp: None,
                    csillagos: false,
                    album_tokenek: vec!["alb-kozos".to_string()],
                    albumorder: None,
                },
            ],
        },
        AlbumMappaAdat {
            albumok: Vec::new(),
            fotok: vec![AlbumFotoAdat {
                ut: titkos_r.clone(),
                modositva_ns: 3,
                felvetel_mp: None,
                kezi_datum_mp: None,
                csillagos: false,
                album_tokenek: vec!["alb-kozos".to_string()],
                albumorder: None,
            }],
        },
    ];
    let lista = albumlista::osszeallit(&album_adat, 0)
        .rejtettekkel(HashSet::from([nyilt_rejtett.clone()]))
        .rejtett_mappakkal(
            HashSet::from([titkos_ut.clone()]),
            HashSet::from([titkos_r.clone()]),
        );
    allapot
        .borrow_mut()
        .rejtett_adatok_beallit(lista.rejtettek().clone(), lista.sajat_rejtettek().clone());
    ok.alkalmaz_mappak(&proba.app, &mappak);
    ok.albumok.alkalmaz(&proba.app, lista.clone());
    ok.rejtett_adatok_beallit(
        &proba.app,
        lista.rejtett_mappak().clone(),
        lista.rejtettek().clone(),
    );
    let oldalsav = Rc::new(RefCell::new(ok));

    let (ki, _be) = mpsc::channel();
    let _kezelo = bekot(&proba.app, &allapot, Some(&oldalsav), &ki);
    let dia = proba.app.global::<DiavetitesAllapot>();

    // Kikapcsolt Rejtett képek: sem a rejtett mappa, sem az albumban lévő rejtett képek nem mennek.
    dia.invoke_idorend_indits(
        format!("folder:{}", titkos_ut.display()).into(),
        "titkos".into(),
        false,
    );
    assert!(!dia.get_nyitva());

    dia.invoke_idorend_indits(
        format!("folder:{}", nyilt_ut.display()).into(),
        "nyilt".into(),
        false,
    );
    assert!(dia.get_nyitva());
    assert_eq!(dia.get_darab(), 1);
    dia.invoke_kilepes();

    dia.invoke_idorend_indits("album:alb-kozos".into(), "Közös".into(), false);
    assert!(dia.get_nyitva());
    assert_eq!(dia.get_darab(), 1);
    dia.invoke_kilepes();

    // Bekapcsolt Rejtett képek: a rejtett mappa képe megy mappagyűjteményként és albumban is,
    // míg az egyenként rejtett kép az Időrendből továbbra is kimarad.
    allapot.borrow_mut().rejtettek_latszanak(true);
    oldalsav.borrow_mut().rejtettek_latszanak(&proba.app, true);

    dia.invoke_idorend_indits(
        format!("folder:{}", titkos_ut.display()).into(),
        "titkos".into(),
        false,
    );
    assert!(
        dia.get_nyitva(),
        "bekapcsolva a rejtett mappa gyűjtemény-diavetítése nem indult el"
    );
    assert_eq!(dia.get_darab(), 1);
    dia.invoke_kilepes();

    dia.invoke_idorend_indits("album:alb-kozos".into(), "Közös".into(), false);
    assert!(dia.get_nyitva());
    assert_eq!(
        dia.get_darab(),
        2,
        "bekapcsolva az albumgyűjtemény-diavetítésnek a rejtett mappa képét is vinnie kell"
    );
    dia.invoke_kilepes();

    Ok(())
}

#[test]
fn a_kikapcsolt_fajltipus_a_diavetites_kepsoraban_sem_szerepel_1003() -> Result<(), String> {
    let proba = Proba::uj()?;
    let munkak = Arc::new(Sorban::uj());
    let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::clone(&munkak))));
    let mappa_ut = PathBuf::from("keptar").join("vegyes");
    let utak = ["a.jpg", "b.png", "c.gif"].map(|nev| mappa_ut.join(nev));
    let mappak = vec![Mappa {
        ut: mappa_ut.clone(),
        nev: "vegyes".to_string(),
        fotok: utak
            .iter()
            .map(|ut| Foto {
                ut: ut.clone(),
                meret: 10,
                mtime_ns: 1,
            })
            .collect(),
    }];
    allapot.borrow_mut().hozzaad(mappak[0].clone(), 3);
    let album = AlbumMappaAdat {
        albumok: vec![AlbumDefinicio::uj("alb-vegyes", Some("Vegyes"))],
        fotok: utak
            .iter()
            .map(|ut| AlbumFotoAdat {
                ut: ut.clone(),
                modositva_ns: 1,
                felvetel_mp: None,
                kezi_datum_mp: None,
                csillagos: false,
                album_tokenek: vec!["alb-vegyes".to_string()],
                albumorder: None,
            })
            .collect(),
    };
    let mut ok = OldalsavKezelo::uj(
        &TaroltBeallitas::default(),
        Rc::new(VecModel::default()),
        RendszerMappak::default(),
        Vec::new(),
        None,
    );
    ok.alkalmaz_mappak(&proba.app, &mappak);
    ok.albumok
        .alkalmaz(&proba.app, albumlista::osszeallit(&[album], 0));
    let kikapcsolt = vec![pr_scan::fajltipusok::Csoport::Png];
    assert!(ok.fajltipusok_beallit(kikapcsolt.clone()));
    assert!(allapot
        .borrow_mut()
        .fajltipusok_beallit(kikapcsolt)
        .is_some());
    let oldalsav = Rc::new(RefCell::new(ok));

    let (ki, _be) = mpsc::channel();
    let _kezelo = bekot(&proba.app, &allapot, Some(&oldalsav), &ki);
    let dia = proba.app.global::<DiavetitesAllapot>();
    // a fájlnév-felirattal a teljes képsor leolvasható léptetve
    let kepsor = || -> Vec<String> {
        while dia.get_felirat_mod() != "filename" {
            dia.invoke_felirat_mod_leptet();
        }
        (0..dia.get_darab())
            .map(|_| {
                let nev = dia.get_felirat().to_string();
                dia.invoke_kovetkezo();
                nev
            })
            .collect()
    };
    let vart = ["a.jpg", "c.gif"];

    // az albumból indított diavetítés
    dia.invoke_idorend_indits("album:alb-vegyes".into(), "Vegyes".into(), false);
    assert!(dia.get_nyitva());
    assert_eq!(kepsor(), vart);
    dia.invoke_kilepes();

    // a mappagyűjtemény diavetítése
    dia.invoke_idorend_indits(
        format!("folder:{}", mappa_ut.display()).into(),
        "vegyes".into(),
        false,
    );
    assert!(dia.get_nyitva());
    assert_eq!(kepsor(), vart);
    dia.invoke_kilepes();

    // a sima indítás a rács képeiből
    dia.invoke_indits();
    assert!(dia.get_nyitva());
    assert_eq!(kepsor(), vart);
    dia.invoke_kilepes();
    Ok(())
}
