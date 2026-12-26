//! A rejtett nézet mappalistabeli darabszámai és csoportja (#461).

use super::{proba, rejtett_menupont_kattintasa, Torles};
use crate::munkasok::Eredmeny;
use slint::Model;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn kepfajl(mappa: &Path, nev: &str) -> Result<(), String> {
    std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    std::fs::write(mappa.join(nev), b"tesztkep").map_err(|hiba| hiba.to_string())
}

fn mappasor(proba: &super::Proba, ut: &Path) -> Option<crate::MappaElem> {
    let mappak = proba.app.get_mappak();
    (0..mappak.row_count())
        .filter_map(|index| mappak.row_data(index))
        .find(|sor| sor.fajta.as_str() == "folder" && Path::new(sor.ut.as_str()) == ut)
}

fn minta_betoltese(
    proba: &mut super::Proba,
    gyoker: &Path,
) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let keptar = gyoker.join("keptar");
    let lathato = keptar.join("2024-nyar");
    let rejtett = keptar.join("2025-tel");
    for nev in [
        "kep-0.jpg",
        "kep-1.jpg",
        "kep-2.jpg",
        "kep-3.jpg",
        "kep-4.jpg",
    ] {
        kepfajl(&lathato, nev)?;
    }
    for nev in ["rejtett-0.jpg", "rejtett-1.jpg"] {
        kepfajl(&rejtett, nev)?;
    }
    std::fs::write(lathato.join(".picasa.ini"), "[kep-0.jpg]\nhidden=yes\n")
        .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        rejtett.join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let index = gyoker.join("index");
    let mappak = pr_scan::fa_beolvas(&keptar);
    let (rendezesi_sorok, lista, _) =
        crate::albumok_olvasas::AlbumForras::uj(&index).olvas(&mappak);
    proba.kezelo.gyorstar = Some(index);
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(lista, None));
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::NezetAdat { rendezesi_sorok });
    Ok((keptar, lathato, rejtett))
}

#[test]
fn a_rejtett_kepek_kikapcsolasakor_a_mappaszam_es_a_fejlec_db_is_csokken() -> Result<(), String> {
    let (mut proba, gyorstar) = proba()?;
    let _tak = Torles(&gyorstar);
    let (keptar, lathato, rejtett) = minta_betoltese(&mut proba, &gyorstar)?;

    let lathato_sor = mappasor(&proba, &lathato).ok_or("hiányzik a látható mappasor")?;
    assert_eq!(
        lathato_sor.db, 4,
        "kikapcsolva csak a látható képek számítanak"
    );
    assert_eq!(
        proba.app.get_mappafejlec_kiirt().as_str(),
        "Alapértelmezett nézet (1)"
    );

    rejtett_menupont_kattintasa(&mut proba)?;
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.kezelo.utem(&proba.app);
        if mappasor(&proba, &lathato).is_some_and(|sor| sor.db == 5)
            && proba.app.get_mappafejlec_kiirt().as_str() == "Alapértelmezett nézet (2)"
        {
            break;
        }
        if Instant::now() >= hatarido {
            return Err(format!(
                "bekapcsolva nem lett 5 kép és 2 mappa: sor={:?}, fejléc={}",
                mappasor(&proba, &lathato).map(|sor| sor.db),
                proba.app.get_mappafejlec_kiirt()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(mappasor(&proba, &rejtett).is_some());

    let mappak = pr_scan::fa_beolvas(&keptar);
    proba.kezelo.mappakezelo_valtozas(
        &proba.app,
        crate::mappakezelo_felulet::Valtozas::BeolvasottMappak(mappak),
    );
    assert_eq!(mappasor(&proba, &lathato).map(|sor| sor.db), Some(5));
    assert_eq!(
        proba.app.get_mappafejlec_kiirt().as_str(),
        "Alapértelmezett nézet (2)"
    );

    rejtett_menupont_kattintasa(&mut proba)?;
    let hatarido = Instant::now() + Duration::from_secs(3);
    loop {
        proba.kezelo.utem(&proba.app);
        if mappasor(&proba, &lathato).is_some_and(|sor| sor.db == 4)
            && proba.app.get_mappafejlec_kiirt().as_str() == "Alapértelmezett nézet (1)"
        {
            break;
        }
        if Instant::now() >= hatarido {
            return Err("a mappafigyelő után kikapcsolva 4 képnek kell maradnia".to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

#[test]
fn a_rejtett_mappak_kulon_fejlec_alatt_a_lista_vegere_kerulnek() -> Result<(), String> {
    let (mut proba, gyorstar) = proba()?;
    let _tak = Torles(&gyorstar);
    let (_, lathato, rejtett) = minta_betoltese(&mut proba, &gyorstar)?;
    rejtett_menupont_kattintasa(&mut proba)?;

    let sorok = || {
        let mappak = proba.app.get_mappak();
        (0..mappak.row_count())
            .filter_map(|index| mappak.row_data(index))
            .map(|sor| format!("{}:{}", sor.fajta, sor.nev))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sorok(),
        [
            "folder:2024-nyar",
            "hidden:Rejtett mappák",
            "folder:2025-tel",
        ]
    );
    assert!(mappasor(&proba, &lathato).is_some());
    assert!(mappasor(&proba, &rejtett).is_some());

    for menu in [
        "menuViewSortByName",
        "menuViewSortBySize",
        "menuViewSortByRecent",
        "menuViewSortReverse",
    ] {
        proba.app.invoke_nezet_menu_valasztva(menu.into());
        proba.kezelo.utem(&proba.app);
        let sorok = sorok();
        assert_eq!(
            sorok.get(sorok.len().saturating_sub(2)).map(String::as_str),
            Some("hidden:Rejtett mappák"),
            "{menu}: {sorok:?}"
        );
        assert_eq!(
            sorok.last().map(String::as_str),
            Some("folder:2025-tel"),
            "{menu}: {sorok:?}"
        );
    }

    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewTreeView".into());
    proba.kezelo.utem(&proba.app);
    // a rejtett mappák csoportja a fanézet alján is megvan (#904), a mappa a fában is
    let fa = sorok();
    assert_eq!(
        fa[fa.len().saturating_sub(2)..],
        ["hidden:Rejtett mappák", "folder:2025-tel"],
        "{fa:?}"
    );
    assert!(mappasor(&proba, &rejtett).is_some());
    Ok(())
}
