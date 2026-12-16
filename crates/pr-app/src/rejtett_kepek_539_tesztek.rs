//! A sikertelen indexfrissítés utáni kapcsolás és az indulás előtti kattintás tesztjei (#539).

use crate::albumok_olvasas::AlbumForras;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet::Kezelo;
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::gyujtemeny_jelszo::{Jelszo, Lenyomat};
use crate::munkasok::{Eredmeny, InduloBeallitas};
use crate::ures_allapot::tesztek::probaablak;
use slint::{ComponentHandle, Model, PhysicalSize};
use std::time::{Duration, Instant};

#[test]
fn sikertelen_indexfrissites_utan_a_kapcsolo_nem_fedi_fel_a_csak_iniben_rejtett_mappat(
) -> Result<(), String> {
    let alap = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("pr-539-sikertelen-index-{}", std::process::id()));
    if alap.exists() {
        std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;
    }
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    let lathato = keptar.join("01-lathato");
    let titkos = keptar.join("02-titkos");
    std::fs::create_dir_all(&lathato).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&titkos).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    std::fs::write(lathato.join("a.jpg"), b"kep").map_err(|h| h.to_string())?;
    std::fs::write(titkos.join("b.jpg"), b"kep").map_err(|h| h.to_string())?;

    // 1. Az induló index még láthatóként ismeri a 02-titkos mappát.
    let mappak = pr_scan::fa_beolvas(&keptar);
    let _ = AlbumForras::uj(&gyorstar).olvas(&mappak);

    // 2. Később a lemezen csak a .picasa.ini-ben lesz rejtett a 02-titkos mappa,
    // az indexfrissítés viszont sikertelen (a régi index.sqlite marad).
    std::fs::write(
        titkos.join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n",
    )
    .map_err(|h| h.to_string())?;

    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mut kezelo = Kezelo::teszt_uj(
        &app,
        keptar.clone(),
        gyorstar.clone(),
        Default::default(),
        Vec::new(),
    );
    let rendezesi_sorok = crate::oldalsav::rendezesi_sorok_mappakbol(&mappak);
    kezelo.egy_eredmeny(&app, Eredmeny::NezetAdat { rendezesi_sorok });
    kezelo.egy_eredmeny(
        &app,
        Eredmeny::Indulo(Ok(crate::munkasok::InduloAdat {
            mappak,
            arc_kesz_kulcsok: Default::default(),
        })),
    );
    while !kezelo.kesz_az_indulas() {
        kezelo.kepernyokep_utem(&app);
    }
    // Az induláskor (pl. index nélküli visszaesésből) a felület ismeri a rejtett mappát.
    let rejtett_halmaz = std::collections::HashSet::from([titkos.clone()]);
    let rejtett_kep = std::collections::HashSet::from([titkos.join("b.jpg")]);
    kezelo.allapot.borrow_mut().rejtett_adatok_beallit(
        rejtett_kep.clone(),
        std::collections::HashSet::new(),
    );
    kezelo.modell.ujraepit();
    kezelo.oldalsav_kezelo.borrow_mut().rejtett_adatok_beallit(
        &app,
        rejtett_halmaz,
        rejtett_kep,
    );
    assert_eq!(app.get_mappak().row_count(), 1);
    assert_eq!(kezelo.allapot.borrow().lathato_db(), 1);

    // 3. Bekapcsolás, várakozás a háttér-újraolvasásra, majd kikapcsolás.
    app.invoke_nezet_menu_valasztva("menuViewHidden".into());
    let hatarido = Instant::now() + Duration::from_secs(3);
    while Instant::now() < hatarido {
        kezelo.utem(&app);
        if app
            .global::<RejtettJelszoAllapot>()
            .get_rejtettek_latszanak()
            && app.get_mappak().row_count() >= 3
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let varakozas = Instant::now() + Duration::from_millis(400);
    while Instant::now() < varakozas {
        kezelo.utem(&app);
        std::thread::sleep(Duration::from_millis(20));
    }

    app.invoke_nezet_menu_valasztva("menuViewHidden".into());
    let varakozas_ki = Instant::now() + Duration::from_millis(400);
    while Instant::now() < varakozas_ki {
        kezelo.utem(&app);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak());
    assert_eq!(
        app.get_mappak().row_count(),
        1,
        "sikertelen indexfrissítés után a kikapcsolt nézetben láthatóvá vált a csak .picasa.ini-ben rejtett mappa"
    );
    assert_eq!(kezelo.allapot.borrow().lathato_db(), 1);

    let _ = BeallitasIro::indit(gyorstar);
    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}

#[test]
fn indulo_beallitas_elotti_kattintas_tarolt_jelszoval_nem_kapcsolja_be_a_rejtetteket(
) -> Result<(), String> {
    let alap = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("pr-539-indulo-kattintas-{}", std::process::id()));
    if alap.exists() {
        std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;
    }
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;

    let lenyomat = Lenyomat::picasa(&Jelszo::uj("titok"));
    std::fs::write(
        gyorstar.join(beallitas_tar::BEALLITAS_FAJL),
        format!(
            "view/showHidden=false\nview/hiddenPasswordHash={}\n",
            lenyomat.szoveg()
        ),
    )
    .map_err(|h| h.to_string())?;

    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, keptar, gyorstar.clone());

    // Az InduloBeallitas megérkezése előtt kattintanak a Rejtett képek menüpontra.
    app.invoke_nezet_menu_valasztva("menuViewHidden".into());
    kezelo.utem(&app);

    let rejtett = app.global::<RejtettJelszoAllapot>();
    assert!(
        !rejtett.get_rejtettek_latszanak(),
        "az induló beállítások betöltése előtt a kapcsoló jelszó nélkül bekapcsolt"
    );
    assert!(!rejtett.get_nyitva());

    // A beállítások megérkezése után már a jelszókapun át működik.
    let indulo = InduloBeallitas {
        tarolt: beallitas_tar::beolvas(&gyorstar),
        ..InduloBeallitas::default()
    };
    kezelo.egy_eredmeny(&app, Eredmeny::InduloBeallitas(indulo));
    assert!(!rejtett.get_rejtettek_latszanak());

    app.invoke_nezet_menu_valasztva("menuViewHidden".into());
    kezelo.utem(&app);
    assert!(rejtett.get_nyitva());
    assert!(!rejtett.get_rejtettek_latszanak());

    let _ = std::fs::remove_dir_all(&alap);
    Ok(())
}
