//! A néző képe és tálcavezérlői PicasaPy képkockáihoz mérve (#965).

use super::{foto_iras, VagasProba};
use crate::felulet_generalt::{MenuAllapot, NezoNagyitasAllapot};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use image::{ImageFormat, Rgb, RgbImage};
use std::io::Write;

#[test]
fn a_nezo_illesztett_tenyleges_es_400_szazalekos_kepe_picasapyhoz_merve() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        meres(magassag)?;
    }
    Ok(())
}

fn meres(magassag: u32) -> Result<(), String> {
    let alap = TesztMappa::uj(&format!("965-picasapy-meres-{magassag}"))?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kep = RgbImage::from_pixel(320, 160, Rgb([255, 0, 0]));
    let foto = foto_iras(&mappa.join("kep.jpg"), &kep, ImageFormat::Jpeg)?;
    let mut proba = VagasProba::uj_merettel(&mappa, &[foto], 1000, magassag)?;
    if !proba.kezelo.nyiss_nezot(&proba.app, 0) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    proba.varj("a mérőkép megnyitása", |p| {
        p.kezelo.szerkeszto.borrow().eredeti().is_some()
    })?;

    let ablakmeret = proba.app.window().size();
    let kepterulet_szel = proba.app.get_nezo_kepterulet_szel().round() as u32;
    let kepterulet_mag = proba.app.get_nezo_kepterulet_mag().round() as u32;
    let kepterulet_x = ablakmeret.width - kepterulet_szel;
    let kepterulet_y = proba.app.global::<MenuAllapot>().get_magassag().round() as u32 + 60;
    let vezerlok_x = proba.app.get_nezo_nagyitas_x().round() as u32 - 110;
    let vezerlok_y = ablakmeret.height - 85;

    for (allapot, ertek) in [("illesztett", 0.0), ("tenyleges", 0.5), ("400", 1.0)] {
        proba.app.global::<NezoNagyitasAllapot>().set_ertek(ertek);
        proba.utemez();
        let kepernyo = proba.rajzol();
        let kepterulet = kivagas(&kepernyo, kepterulet_x, kepterulet_y, kepterulet_szel, kepterulet_mag);
        merosor(
            &format!("nezo-{allapot}-{magassag}"),
            (kepterulet_x, kepterulet_y, kepterulet_szel, kepterulet_mag),
            &kepterulet,
            &format!("picasapy-nezo-nagyitas-965/{magassag}-{allapot}-kep.png"),
            0,
        )?;

        let vezerlo_kep = kivagas(&kepernyo, vezerlok_x, vezerlok_y, 237, 22);
        let mut vezerlo_kep = vezerlo_kep;
        felirat_maszk(&mut vezerlo_kep);
        merosor(
            &format!("nezo-vezerlok-{allapot}-{magassag}"),
            (vezerlok_x, vezerlok_y, 237, 22),
            &vezerlo_kep,
            &format!("picasapy-nezo-nagyitas-965/{magassag}-{allapot}-vezerlok.png"),
            22 * 16,
        )?;
    }
    Ok(())
}

fn kivagas(kep: &RgbImage, x: u32, y: u32, szel: u32, mag: u32) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

fn felirat_maszk(kep: &mut RgbImage) {
    for y in 3..19 {
        for x in 44..66 {
            kep.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
}

fn merosor(
    nev: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
    sajat: &RgbImage,
    referencia: &str,
    maszkolt: usize,
) -> Result<(), String> {
    let ut = picasapy_referencia_fajl(referencia)?;
    let mut minta = image::open(&ut)
        .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
        .into_rgb8();
    if maszkolt != 0 {
        felirat_maszk(&mut minta);
    }
    let elteres = kepek_osszevetese(sajat, &minta, 64)?;
    let osszes = elteres.osszes_pixel - maszkolt;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}{}",
        elteres.eltero_pixel,
        osszes,
        if maszkolt == 0 {
            String::new()
        } else {
            format!(" maszkolt_pixel={maszkolt}")
        }
    );
    std::io::stdout()
        .write_all(format!("{sor}\n").as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if elteres.eltero_pixel * 100 > osszes * 5 {
        return Err(format!("{sor}: az eltérés több mint 5%"));
    }
    Ok(())
}
