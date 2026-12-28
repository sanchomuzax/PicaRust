//! A billentyűvel léptetett rácskijelölés képe a PicasaPy képe mellett (#1023).
//! A két kivágást a `racs_billentyu_kep_picasapy.py` készíti, hiányuk bukás.

use std::io::Write;

use image::RgbImage;

use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};

const TERULET: [u32; 4] = [280, 240, 530, 132];
const KUSZOB: u8 = 64;
const HATAR: f64 = 0.01;
const ELSO_KEP: (f32, f32) = (360.0, 300.0);
const SEMLEGES_HELY: (f32, f32) = (640.0, 480.0);

fn kivagas(ablak: &MinimalSoftwareWindow) -> Result<RgbImage, String> {
    let bajtok = rajz(ablak)
        .iter()
        .flat_map(|p| [p.r, p.g, p.b])
        .collect::<Vec<u8>>();
    let magas = u32::try_from(bajtok.len() / 3000).map_err(|h| h.to_string())?;
    let kep = RgbImage::from_raw(1000, magas, bajtok).ok_or("hibás képméret")?;
    let [x, y, szel, mag] = TERULET;
    Ok(image::imageops::crop_imm(&kep, x, y, szel, mag).to_image())
}

/// Megvárja, amíg a bélyegképek betöltődnek, és a rajz fél másodpercig nem változik.
fn allo_kep(p: &mut Proba) -> Result<RgbImage, String> {
    let hatarido = Instant::now() + VARAKOZAS;
    let mut elozo = kivagas(&p.ablak)?;
    let mut egyezik = 0;
    while egyezik < 10 && Instant::now() < hatarido {
        std::thread::sleep(Duration::from_millis(50));
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let uj = kivagas(&p.ablak)?;
        egyezik = if uj == elozo { egyezik + 1 } else { 0 };
        elozo = uj;
    }
    Ok(elozo)
}

fn referencia(nev: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-racs-billentyu/{nev}.png"))?;
    Ok(image::open(&ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ut.display()))?
        .into_rgb8())
}

#[test]
fn a_nyil_es_a_shift_nyil_kijelolese_a_picasapyval_egyezik() -> Result<(), String> {
    let mut p = Proba::uj("racs-billentyu-kep")?;
    let gyorstar = p._mappa.0.join("gyorstar");
    munkasok::indit_belyegkep_szalak(1, &p.kezelo.munkak, p.kezelo.eredmeny_kuldo(), &gyorstar);
    allo_kep(&mut p)?;
    p.kattint(ELSO_KEP);
    let (x, y) = SEMLEGES_HELY;
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(x, y),
    });
    let elotte = allo_kep(&mut p)?;

    p.billentyu(Key::RightArrow.into());
    p.app.window().dispatch_event(WindowEvent::KeyPressed {
        text: Key::Shift.into(),
    });
    p.billentyu(Key::RightArrow.into());
    p.app.window().dispatch_event(WindowEvent::KeyReleased {
        text: Key::Shift.into(),
    });
    let utana = allo_kep(&mut p)?;

    let [x, y, szel, mag] = TERULET;
    for (nev, kep, masik) in [("elotte", &elotte, &utana), ("utana", &utana, &elotte)] {
        let minta = referencia(nev)?;
        let e = kepek_osszevetese(kep, &minta, KUSZOB)?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: racs-billentyu-{nev} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
            e.eltero_pixel, e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        // ellenpróba: a másik kijelölés képe nem férhet bele a határba
        let rossz = kepek_osszevetese(masik, &minta, KUSZOB)?;
        assert!(
            e.eltero_arany() <= HATAR && rossz.eltero_arany() > HATAR,
            "{nev}: eltérés {}/{}, ellenpróba {}",
            e.eltero_pixel,
            e.osszes_pixel,
            rossz.eltero_pixel
        );
    }
    Ok(())
}
