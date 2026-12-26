//! A gyorsnéző gombjainak és PicasaPy-hű eszköztárának próbái (#932).

use super::racs_tesztek::Proba;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese};
use crate::{DiavetitesAllapot, GyorsNezoAllapot, MenuAllapot};
use image::{Rgb, RgbImage};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

fn kozep(magassag: u32, alap_x: f32, alap_y: f32, szel: f32, mag: f32) -> (f32, f32) {
    (
        (800.0 - 1024.0) / 2.0 + alap_x + szel / 2.0,
        magassag as f32 - 800.0 + alap_y + mag / 2.0,
    )
}

fn varj(mit: &str, mut feltetel: impl FnMut() -> bool) -> Result<(), String> {
    let veg = Instant::now() + Duration::from_secs(3);
    while Instant::now() < veg {
        if feltetel() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("időtúllépés: {mit}"))
}

fn gyorsnezo(magassag: u32, index: usize) -> Result<(Proba, TesztMappa, PathBuf), String> {
    let mut proba = Proba::uj(magassag)?;
    proba.ablak.set_size(PhysicalSize::new(800, magassag));
    let alap = TesztMappa::uj("932-gyorsnezo")?;
    let mappa = alap.0.join("kepek");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let minta = picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        for (index, foto) in allapot.fotok.iter_mut().enumerate() {
            foto.ut = mappa.join(format!("{index}.jpg"));
            std::fs::copy(&minta, &foto.ut).map_err(|hiba| hiba.to_string())?;
        }
    }
    proba.kezelo.gyorsnezo_kep = Some(mappa.join(format!("{index}.jpg")));
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    crate::gyorsnezo_932::nyitas_keres(&mut proba.kezelo, &proba.app);
    if proba.kezelo.gyorsnezo_kep.is_some() || !proba.app.get_nezo_nyitva() {
        return Err("a tesztképet nem sikerült megnyitni".into());
    }
    proba
        .kezelo
        .varj_nagy_kepre(&proba.app, Duration::from_secs(3))?;
    Ok((proba, alap, mappa))
}

fn gombokat_ellenoriz(
    proba: &mut Proba,
    mappa: &Path,
    magassag: u32,
    iranyok: &RefCell<Vec<i32>>,
    lejatszas: &RefCell<usize>,
) -> Result<(), String> {
    proba.ablak.set_size(PhysicalSize::new(800, magassag));
    let nagyitas_elotte = proba.app.global::<GyorsNezoAllapot>().get_nagyitas();
    let zoom_plusz = kozep(magassag, 253.0, 744.0, 29.0, 19.0);
    proba.kattint(zoom_plusz.0, zoom_plusz.1, &[]);
    assert!(proba.app.global::<GyorsNezoAllapot>().get_nagyitas() > nagyitas_elotte);
    let zoom_minusz = kozep(magassag, 283.0, 744.0, 28.0, 19.0);
    proba.kattint(zoom_minusz.0, zoom_minusz.1, &[]);
    assert!(
        (proba.app.global::<GyorsNezoAllapot>().get_nagyitas() - nagyitas_elotte).abs() < 0.001
    );
    proba.app.global::<GyorsNezoAllapot>().set_nagyitas(1.25);
    let zoom_egy = kozep(magassag, 312.0, 744.0, 28.0, 19.0);
    proba.kattint(zoom_egy.0, zoom_egy.1, &[]);
    let kepmeret = proba.app.get_nezo_kep().size();
    let illesztes = (proba.app.get_nezo_kepterulet_szel() / kepmeret.width as f32)
        .min(proba.app.get_nezo_kepterulet_mag() / kepmeret.height as f32);
    let nagyitas_egy_az_egyhez = 1.0 / illesztes.max(0.001);
    let nagyitas = proba.app.global::<GyorsNezoAllapot>().get_nagyitas();
    assert!(
        (nagyitas - nagyitas_egy_az_egyhez).abs() < 0.001,
        "1:1 nagyítás: mért={nagyitas}, várt={nagyitas_egy_az_egyhez}, kép={}x{}, képterület={}x{}",
        kepmeret.width,
        kepmeret.height,
        proba.app.get_nezo_kepterulet_szel(),
        proba.app.get_nezo_kepterulet_mag()
    );

    for (x, y, szel, mag, vart) in [
        (473.0, 739.0, 29.0, 30.0, -1),
        (523.0, 738.0, 28.0, 30.0, 1),
    ] {
        let (x, y) = kozep(magassag, x, y, szel, mag);
        proba.kattint(x, y, &[]);
        assert_eq!(iranyok.borrow().last(), Some(&vart));
    }

    let lejatszas_elotte = *lejatszas.borrow();
    let jatszas = kozep(magassag, 494.0, 733.0, 39.0, 35.0);
    proba.kattint(jatszas.0, jatszas.1, &[]);
    assert_eq!(*lejatszas.borrow(), lejatszas_elotte + 1);

    let feltoltes_elott = proba.app.global::<GyorsNezoAllapot>().get_nagyitas();
    let feltoltes = kozep(magassag, 555.0, 744.0, 76.0, 19.0);
    proba.kattint(feltoltes.0, feltoltes.1, &[]);
    assert_eq!(
        feltoltes_elott,
        proba.app.global::<GyorsNezoAllapot>().get_nagyitas()
    );

    let ini = mappa.join(".picasa.ini");
    let jobb = kozep(magassag, 668.0, 744.0, 28.0, 19.0);
    proba.kattint(jobb.0, jobb.1, &[]);
    varj("a jobbra forgatás mentése", || {
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| szoveg.contains("rotate=rotate(1)"))
    })?;
    varj("a jobbra forgatás megjelenése", || {
        proba.kezelo.utem(&proba.app);
        proba.app.get_nezo_forgatas() == 1
    })?;
    let bal = kozep(magassag, 639.0, 744.0, 28.0, 19.0);
    proba.kattint(bal.0, bal.1, &[]);
    varj("a forgatások mentése", || {
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| szoveg.contains("rotate=rotate(0)"))
    })?;
    varj("a balra forgatás megjelenése", || {
        proba.kezelo.utem(&proba.app);
        proba.app.get_nezo_forgatas() == 0
    })?;

    let csillag = kozep(magassag, 702.0, 744.0, 28.0, 19.0);
    proba.kattint(csillag.0, csillag.1, &[]);
    assert!(proba.app.global::<GyorsNezoAllapot>().get_csillagos());
    varj("a csillag mentése", || {
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| szoveg.contains("star=yes"))
    })?;
    proba.kattint(csillag.0, csillag.1, &[]);
    varj("a csillag levétele", || {
        std::fs::read_to_string(&ini).is_ok_and(|szoveg| !szoveg.contains("star=yes"))
    })?;

    let tobb = kozep(magassag, 737.0, 743.0, 34.0, 21.0);
    proba.kattint(tobb.0, tobb.1, &[]);
    assert_ne!(proba.app.global::<MenuAllapot>().get_nyitott(), -1);
    proba.kattint(20.0, 20.0, &[]);
    assert_eq!(proba.app.global::<MenuAllapot>().get_nyitott(), -1);

    Ok(())
}

fn rajzol(proba: &mut Proba) -> RgbImage {
    let meret = proba.ablak.size();
    let szel = meret.width as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szel * meret.height as usize];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel);
    });
    RgbImage::from_fn(meret.width, meret.height, |x, y| {
        let pixel = puffer[y as usize * szel + x as usize];
        Rgb([pixel.r, pixel.g, pixel.b])
    })
}

fn maszkolt_eszkosav(kep: &RgbImage) -> RgbImage {
    let mut sav = image::imageops::crop_imm(kep, 140, 733, 520, 36).to_image();
    for (x, y, szel, mag) in [
        (150, 744, 12, 19),
        (178, 744, 14, 19),
        (201, 744, 26, 19),
        (263, 744, 92, 19),
        (460, 744, 48, 19),
    ] {
        for py in y..y + mag {
            for px in x..x + szel {
                sav.put_pixel(px - 140, py - 733, Rgb([255, 0, 255]));
            }
        }
    }
    sav
}

fn kiadaskep(kep: &Path) -> Result<(), String> {
    let png = std::fs::read(kep).map_err(|hiba| hiba.to_string())?;
    let hex: String = png.iter().map(|byte| format!("{byte:02x}")).collect();
    for (sorszam, darab) in hex.as_bytes().chunks(4000).enumerate() {
        let szoveg = std::str::from_utf8(darab).map_err(|hiba| hiba.to_string())?;
        let sor = format!("KIADASKEP gyorsnezo-932 {sorszam} {szoveg}\n");
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[test]
fn a_gyorsnezo_minden_gombja_kattinthato_es_a_muveleteket_inditja() -> Result<(), String> {
    let (mut proba, _alap, mappa) = gyorsnezo(795, 2)?;
    let _gyorsnezo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    crate::menusor_felulet::bekot(&proba.app);
    let iranyok = Rc::new(RefCell::new(Vec::new()));
    let kert_iranyok = Rc::clone(&iranyok);
    proba
        .app
        .on_nezo_lapozas(move |irany| kert_iranyok.borrow_mut().push(irany));
    let lejatszas = Rc::new(RefCell::new(0));
    let jelzo = Rc::clone(&lejatszas);
    proba
        .app
        .global::<DiavetitesAllapot>()
        .on_indits(move || *jelzo.borrow_mut() += 1);
    for magassag in [795, 800, 805] {
        gombokat_ellenoriz(&mut proba, &mappa, magassag, &iranyok, &lejatszas)?;
    }
    let szerkesztes = kozep(805, 351.0, 744.0, 119.0, 19.0);
    proba.kattint(szerkesztes.0, szerkesztes.1, &[]);
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_aktiv());
    assert!(!proba.app.get_nezo_nyitva());
    assert!(proba.kezelo.nyiss_nezot(&proba.app, 2));
    proba.app.global::<GyorsNezoAllapot>().set_aktiv(true);
    proba.ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    assert!(!proba.app.global::<GyorsNezoAllapot>().get_aktiv());
    assert!(!proba.app.get_nezo_nyitva());
    Ok(())
}

#[test]
fn a_gyorsnezo_eszkosavja_a_picasapy_kepehez_illeszkedik() -> Result<(), String> {
    let (mut proba, _alap, _mappa) = gyorsnezo(800, 0)?;
    let _gyorsnezo =
        crate::gyorsnezo_932::bekot(&proba.app, &proba.kezelo.allapot, &proba.kezelo.modell);
    crate::menusor_felulet::bekot(&proba.app);
    let foto = picasapy_referencia_fajl("picasapy-nezo-627/minta.jpg")?;
    let kep = image::open(foto)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let (szel, mag) = kep.dimensions();
    proba.app.set_nezo_kep(slint::Image::from_rgb8(
        SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(kep.as_raw(), szel, mag),
    ));

    let teljes = rajzol(&mut proba);
    let alap = TesztMappa::uj("932-gyorsnezo-kep")?;
    let sajat_ut = alap.0.join("gyorsnezo.png");
    let sajat_sav = alap.0.join("sajat-sav.png");
    let picasapy_sav = alap.0.join("picasapy-sav.png");
    teljes.save(&sajat_ut).map_err(|hiba| hiba.to_string())?;
    maszkolt_eszkosav(&teljes)
        .save(&sajat_sav)
        .map_err(|hiba| hiba.to_string())?;
    let referencia = picasapy_referencia_fajl("picasapy-gyorsnezo-932/gyorsnezo.png")?;
    let py = image::open(referencia)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    maszkolt_eszkosav(&py)
        .save(&picasapy_sav)
        .map_err(|hiba| hiba.to_string())?;

    let elteres = png_osszevetese(&sajat_sav, &picasapy_sav, 64)?;
    let maszkolt = (12 + 14 + 26 + 92 + 48) * 19;
    let sor = format!(
        "FELULETHUSEG: gyorsnezo-eszkoztar terulet=140,733,520x36 kuszob=64 eltero={}/{} maszkolt_pixel={maszkolt}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    kiadaskep(&sajat_ut)?;
    assert!(
        elteres.eltero_arany() <= 0.05,
        "a gyorsnéző eszköztár eltérése {:.2}%, legfeljebb 5% lehet",
        elteres.eltero_arany() * 100.0
    );
    Ok(())
}
