//! A gyorsnéző a program valódi indulási útján: a `futtat` bekötései hamisított gép mellett (#932).

use super::{indulas, Gep};
use crate::beallitas::Beallitas;
use crate::elso_inditas::{Kornyezet, FIGYELT_FAJL};
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::munkasok::INDEX_FAJL;
use crate::nezo_kijelzo::tesztek::kirajzol;
use crate::picasa_atvetel::UtvonalLekepzes;
use crate::picasa_atvetel_felulet::segedek::TesztPicasa;
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, ElsoInditasAllapot, GyorsNezoAllapot};
use image::Rgb;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, PhysicalSize};
use std::rc::Rc;
use std::time::{Duration, Instant};

fn varj(mit: &str, mut feltetel: impl FnMut() -> bool) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(30);
    while Instant::now() < veg {
        slint::platform::update_timers_and_animations();
        if feltetel() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("időtúllépés: {mit}"))
}

/// A hamisított gép: a Picasa adatmappája megvan, az átvételt még nem ajánlottuk fel.
pub(super) fn gep(picasa: &TesztPicasa) -> Gep {
    let home = picasa.gyoker.join("home");
    Gep {
        indulasi: Box::new(move || Kornyezet::proba(&home)),
        picasa: (picasa.kornyezet(), UtvonalLekepzes::Azonos),
    }
}

/// Egy figyelt mappa és egy nem figyelt képmappa; a beállítás a valódi parancssor-értelmezőn át.
pub(super) fn beallitas(picasa: &TesztPicasa) -> Result<Beallitas, String> {
    let [figyelt, kepek, home] = ["figyelt", "kepek", "home"].map(|al| picasa.gyoker.join(al));
    for mappa in [&figyelt, &kepek, &home] {
        std::fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
    }
    let minta = picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
    for ut in [figyelt.join("f.jpg"), kepek.join("a.jpg")] {
        std::fs::copy(&minta, ut).map_err(|h| h.to_string())?;
    }
    std::fs::write(
        picasa.gyorstar.join(FIGYELT_FAJL),
        format!("{}\n", figyelt.display()),
    )
    .map_err(|h| h.to_string())?;
    let sor = [
        kepek.join("a.jpg").display().to_string(),
        "--gyorstar".to_owned(),
        picasa.gyorstar.display().to_string(),
        "--modell".to_owned(),
        picasa.gyoker.join("nincs.onnx").display().to_string(),
    ];
    let mut beallitas = Beallitas::ertelmez(sor)?;
    beallitas.gyoker = figyelt; // a próbagép Képek mappája helyett
    Ok(beallitas)
}

/// Lefuttatja a `menet`-et az eseményhurok helyén, a teljesen bekötött programban.
fn a_programban(
    nev_beallitas: impl FnOnce(&TesztPicasa) -> Result<Beallitas, String>,
    menet: impl FnOnce(&AppWindow, &Rc<MinimalSoftwareWindow>, &TesztPicasa) -> Result<(), String>,
) -> Result<(), String> {
    let picasa = TesztPicasa::uj(false)?;
    let beallitas = nev_beallitas(&picasa)?;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(800, 800));
    let mut eredmeny = Err("az eseményhurok nem indult el".to_owned());
    indulas(&app, &beallitas, gep(&picasa), || {
        eredmeny = menet(&app, &ablak, &picasa);
        Ok(())
    })
    .map_err(|h| h.to_string())?;
    eredmeny
}

#[test]
fn a_gyorsnezo_indulasakor_nem_villan_fel_a_konyvtar() -> Result<(), String> {
    a_programban(beallitas, |app, ablak, _| {
        assert!(app.window().is_fullscreen());
        assert!(app.global::<GyorsNezoAllapot>().get_aktiv());
        // a kép még töltődik: az eszközsáv fölött csak a néző szürke háttere látszhat
        let idegen = kirajzol(ablak)
            .enumerate_pixels()
            .filter(|(_, y, pont)| *y < 650 && **pont != Rgb([128, 128, 128]))
            .count();
        assert_eq!(
            idegen, 0,
            "a könyvtár felülete látszik a kép betöltése alatt"
        );
        Ok(())
    })
}

#[test]
fn a_kikapcsolt_teljes_kepernyos_indulas_ablakban_nyitja_a_gyorsnezot() -> Result<(), String> {
    a_programban(
        |picasa| {
            std::fs::write(
                picasa.gyorstar.join(crate::beallitas_tar::BEALLITAS_FAJL),
                "ViewerFullscreenStartup=0\n",
            )
            .map_err(|h| h.to_string())?;
            beallitas(picasa)
        },
        |app, _, _| {
            assert!(
                !app.window().is_fullscreen(),
                "a kikapcsolt beállítás ellenére teljes képernyőn indult"
            );
            assert!(app.global::<GyorsNezoAllapot>().get_aktiv());
            varj("a kép megnyílása", || app.get_nezo_nyitva())?;
            assert!(!app.window().is_fullscreen());
            Ok(())
        },
    )
}

#[test]
fn az_atvetel_ajanlata_csak_a_konyvtarba_lepes_utan_jon() -> Result<(), String> {
    a_programban(beallitas, |app, _, picasa| {
        let gyorskep = app.global::<GyorsNezoAllapot>();
        assert!(app.window().is_fullscreen());
        assert!(gyorskep.get_aktiv());
        varj("a kép megnyílása", || app.get_nezo_nyitva())?;
        let veg = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < veg {
            slint::platform::update_timers_and_animations();
            assert!(
                !app.get_picasa_dialog_open(),
                "az átvétel ajánlata a gyorsnéző fölött nyílt meg"
            );
            assert!(!app.global::<ElsoInditasAllapot>().get_nyitva());
            std::thread::sleep(Duration::from_millis(10));
        }
        // a gyorsnéző ága futott: nincs indexírás
        assert!(!picasa.gyorstar.join(INDEX_FAJL).exists());

        app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        varj("az átvétel ajánlata a könyvtárban", || {
            app.get_picasa_dialog_open()
        })?;
        assert!(!app.window().is_fullscreen());
        assert!(!gyorskep.get_aktiv());
        assert!(!app.get_nezo_nyitva());
        Ok(())
    })
}
