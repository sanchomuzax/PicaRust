//! A tálcacsúszka és a Nézet menü indexképméretének mentése, majd induláskori visszaállítása (#542).

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize};

use super::Proba;
use super::super::mappalista_felulet_tesztek::TesztGyorstar;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::InduloBeallitas;
use crate::MenuAllapot;

const KULCS_BELYEGMERET: &str = "view/thumbScale";
const MAGASSAGOK: [u32; 3] = [675, 680, 685];
const CSUSZKA_UJRAINDITAS_ENV: &str = "PICARUST_542_CSUSZKA_UJRAINDITAS";
const MENU_UJRAINDITAS_ENV: &str = "PICARUST_542_MENU_UJRAINDITAS";

fn ujrainditas_folyamat(
    gyorstar: &Path,
    tesztnev: &str,
    valtozo: &str,
) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|hiba| hiba.to_string())?;
    let eredmeny = Command::new(exe)
        .args(["--exact", tesztnev])
        .env(valtozo, gyorstar)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    if eredmeny.status.success() {
        Ok(())
    } else {
        Err(format!(
            "újraindítási tesztfolyamat hibázott: {}{}",
            String::from_utf8_lossy(&eredmeny.stdout),
            String::from_utf8_lossy(&eredmeny.stderr)
        ))
    }
}

fn indulo_ertek(proba: &mut Proba, gyorstar: &Path) {
    let tarolt = beallitas_tar::beolvas(gyorstar);
    let indulo = InduloBeallitas {
        tarolt,
        ..InduloBeallitas::default()
    };
    super::super::racs_felulet::alkalmaz_indulo_beallitas(
        &mut proba.kezelo,
        &proba.app,
        indulo,
    );
}

fn huzas(proba: &mut Proba, magassag: u32, cel_x: f32) {
    proba
        .ablak
        .set_size(PhysicalSize::new(1000, magassag));
    let y = magassag as f32 - 74.0;
    let ablak = proba.app.window();
    let hely = LogicalPosition::new(649.0, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Left,
    });
    let cel = LogicalPosition::new(cel_x, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: cel });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: cel,
        button: PointerEventButton::Left,
    });
    proba.kezelo.utem(&proba.app);
}

fn mentett_meret(gyorstar: &Path) -> Result<String, String> {
    let tartalom = std::fs::read_to_string(gyorstar.join(beallitas_tar::BEALLITAS_FAJL))
        .map_err(|hiba| hiba.to_string())?;
    tartalom
        .lines()
        .find_map(|sor| sor.strip_prefix(&format!("{KULCS_BELYEGMERET}=")))
        .map(str::to_owned)
        .ok_or_else(|| "hiányzik a mentett bélyegképméret".to_owned())
}

fn mentest_megvar(proba: &Proba) -> Result<(), String> {
    let ok = proba.kezelo.oldalsav_kezelo.borrow();
    let iro = ok.iro.as_ref().ok_or("hiányzik a beállításíró")?;
    iro.varj_hataridovel(Duration::from_secs(5))
        .then_some(())
        .ok_or_else(|| "nem készült el időben a háttérbeli beállításmentés".to_owned())
}

fn menu_kattintasi_pontok(proba: &mut Proba) -> Result<((f32, f32), (f32, f32), (f32, f32)), String> {
    let cim_sor = {
        proba
            .app
            .global::<MenuAllapot>()
            .get_cimek()
            .iter()
            .position(|cim| cim.azonosito == "menuView")
            .ok_or_else(|| "nincs Nézet főmenü".to_owned())?
    };

    proba.menupontok.borrow_mut().clear();
    proba.menut_rajzol();
    let fejlec = proba
        .menupontok
        .borrow()
        .iter()
        .find(|(panel, sor, ..)| *panel == -1 && *sor == cim_sor as i32)
        .copied()
        .ok_or_else(|| "nem rajzolódott ki a Nézet főmenü".to_owned())?;
    let fejlec_pont = (fejlec.2 + fejlec.4 / 2.0, fejlec.3 + fejlec.5 / 2.0);
    proba.kattint(fejlec_pont.0, fejlec_pont.1, &[]);

    proba.menupontok.borrow_mut().clear();
    proba.menut_rajzol();
    let (panel_sor, panelek) = {
        let menu = proba.app.global::<MenuAllapot>();
        let panel_sor = menu
            .get_cimek()
            .row_data(cim_sor)
            .ok_or_else(|| "nincs Nézet menüpanel".to_owned())?
            .panel;
        (panel_sor, menu.get_panelek())
    };
    let tetel_pont = |azonosito: &str| -> Result<(f32, f32), String> {
        let item_sor = panelek
            .row_data(panel_sor as usize)
            .and_then(|adat| {
                adat.tetelek
                    .iter()
                    .position(|tetel| tetel.azonosito == azonosito)
            })
            .ok_or_else(|| format!("nincs {azonosito} menütétel"))?;
        let pont = proba
            .menupontok
            .borrow()
            .iter()
            .find(|(rajzolt_panel, sor, ..)| {
                *rajzolt_panel == panel_sor && *sor == item_sor as i32
            })
            .copied()
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} menütétel"))?;
        Ok((pont.2 + pont.4 / 2.0, pont.3 + pont.5 / 2.0))
    };

    Ok((
        fejlec_pont,
        tetel_pont("menuViewSmallThumbnails")?,
        tetel_pont("menuViewNormalThumbnails")?,
    ))
}

#[test]
fn a_csuszka_huzasa_hatterben_ment_es_ujrainditas_utan_visszaallitja_a_meretet(
) -> Result<(), String> {
    if let Some(gyorstar) = std::env::var_os(CSUSZKA_UJRAINDITAS_ENV) {
        let gyorstar = Path::new(&gyorstar);
        let mut proba = Proba::uj(680)?;
        indulo_ertek(&mut proba, gyorstar);
        assert_eq!(proba.app.get_cella_meret(), 227.0);
        return Ok(());
    }

    let gyorstar = TesztGyorstar::uj("542-csuszka")?;
    beallitas_tar::kiir(
        &gyorstar.0,
        &[(KULCS_BELYEGMERET, TaroltErtek::Szoveg("144".to_owned()))],
    )?;
    let iro = BeallitasIro::indit(gyorstar.0.clone());
    iro.kesleltet(Duration::from_secs(5));
    let mut proba = Proba::uj_beallitassal(680, Some(iro))?;

    for magassag in MAGASSAGOK {
        proba.app.set_cella_meret(144.0);
        proba.kezelo.atmeretezes(&proba.app);
        huzas(&mut proba, magassag, 700.0);
        assert_eq!(proba.app.get_cella_meret(), 227.0, "ablakmagasság={magassag}");
        assert_eq!(
            mentett_meret(&gyorstar.0)?,
            "144",
            "a felület eseményszála nem írhatja a beállításfájlt"
        );
    }

    mentest_megvar(&proba)?;
    assert_eq!(mentett_meret(&gyorstar.0)?, "227");
    drop(proba);
    ujrainditas_folyamat(
        &gyorstar.0,
        "felulet::racs_tesztek::indexkep_meret::a_csuszka_huzasa_hatterben_ment_es_ujrainditas_utan_visszaallitja_a_meretet",
        CSUSZKA_UJRAINDITAS_ENV,
    )
}

#[test]
fn a_nezet_menu_kis_es_normal_merete_mentodik_es_visszaall(
) -> Result<(), String> {
    if let Some(gyorstar) = std::env::var_os(MENU_UJRAINDITAS_ENV) {
        let gyorstar = Path::new(&gyorstar);
        let mut proba = Proba::uj(680)?;
        indulo_ertek(&mut proba, gyorstar);
        assert_eq!(proba.app.get_cella_meret(), 144.0);
        return Ok(());
    }

    let gyorstar = TesztGyorstar::uj("542-menu")?;
    let mut proba = Proba::uj_beallitassal(
        MAGASSAGOK[0],
        Some(BeallitasIro::indit(gyorstar.0.clone())),
    )?;
    let (fejlec, kis, normal) = menu_kattintasi_pontok(&mut proba)?;

    for (index, magassag) in MAGASSAGOK.into_iter().enumerate() {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        if index > 0 {
            proba.kattint(fejlec.0, fejlec.1, &[]);
        }
        proba.kattint(kis.0, kis.1, &[]);
        proba.kezelo.utem(&proba.app);
        assert_eq!(proba.app.get_cella_meret(), 96.0, "Kis, ablakmagasság={magassag}");
        proba.kattint(fejlec.0, fejlec.1, &[]);
        proba.kattint(normal.0, normal.1, &[]);
        proba.kezelo.utem(&proba.app);
        assert_eq!(
            proba.app.get_cella_meret(),
            144.0,
            "Normál, ablakmagasság={magassag}"
        );
    }

    mentest_megvar(&proba)?;
    assert_eq!(mentett_meret(&gyorstar.0)?, "144");
    drop(proba);
    ujrainditas_folyamat(
        &gyorstar.0,
        "felulet::racs_tesztek::indexkep_meret::a_nezet_menu_kis_es_normal_merete_mentodik_es_visszaall",
        MENU_UJRAINDITAS_ENV,
    )
}

#[test]
fn hianyzo_hibas_es_tartomanyon_kivuli_erteknel_a_meret_144() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("542-hibas")?;
    let mut proba = Proba::uj(680)?;
    for ertek in [None, Some("hibás"), Some("999")] {
        let fajl = gyorstar.0.join(beallitas_tar::BEALLITAS_FAJL);
        if let Some(ertek) = ertek {
            std::fs::write(&fajl, format!("{KULCS_BELYEGMERET}={ertek}\n"))
                .map_err(|hiba| hiba.to_string())?;
        } else if fajl.exists() {
            std::fs::remove_file(&fajl).map_err(|hiba| hiba.to_string())?;
        }

        proba.app.set_cella_meret(200.0);
        proba.kezelo.atmeretezes(&proba.app);
        indulo_ertek(&mut proba, &gyorstar.0);
        assert_eq!(proba.app.get_cella_meret(), 144.0, "tárolt érték={ertek:?}");
    }
    Ok(())
}
