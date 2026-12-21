//! A #625 első indítási ablaka a PicasaPy-referenciához mérve.

use std::io::Write;

use image::{imageops, RgbImage};

use super::*;

fn puffer_kepe(puffer: &[Rgb8Pixel], magassag: usize) -> Result<RgbImage, String> {
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(SZELES as u32, magassag as u32, nyers)
        .ok_or_else(|| "a képpuffer mérete nem egyezik az ablakéval".to_owned())
}

fn merj_terulet(
    nev: &str,
    picarust: &RgbImage,
    picasapy: &RgbImage,
    teglalap: (u32, u32, u32, u32, u32),
) -> Eredmeny {
    let (x, y, py_y, szelesseg, magassag) = teglalap;
    let pr = imageops::crop_imm(picarust, x, y, szelesseg, magassag).to_image();
    let py = imageops::crop_imm(picasapy, x, py_y, szelesseg, magassag).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&pr, &py, 64)?;
    let sor = format!(
        "FELULETHUSEG: elsoinditas-{nev} terulet={x},{y},{szelesseg}x{magassag} kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if elteres.eltero_arany() > 0.05 {
        Err(format!(
            "az első indítás {nev} területe 5% fölött tér el: {}/{} ({:.2}%)",
            elteres.eltero_pixel,
            elteres.osszes_pixel,
            elteres.eltero_arany() * 100.0
        ))
    } else {
        Ok(())
    }
}

#[test]
fn elso_inditas_felulethusege_nevteruleten_kivul_5px_eltolassal_is_egyezik() -> Eredmeny {
    let py_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-elso-inditas/picasapy-tiszta.png",
    )?;
    let picasapy = image::open(&py_ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", py_ut.display()))?
        .into_rgb8();
    let gep = Gep::uj("felulethuseg-625")?;
    let mut pad = Pad::indit(&gep)?;
    pad.megnyilasig()?;

    for magassag in [MAGAS - 5, MAGAS, MAGAS + 5] {
        let puffer = pad.rajz_magassaggal(magassag);
        let picarust = puffer_kepe(&puffer, magassag)?;
        let ablak = pad.elem("ablak")?;
        let elso = pad.elem("elso")?;
        let megnyugtatas = pad.elem("megnyugtatas")?;
        let eltol = ((MAGAS as f32 - magassag as f32) / 2.0).round() as i32;
        let x = (ablak.x + 6.0).round() as u32;
        let y = elso.y.round() as u32;
        let py_y = i64::from(y) + i64::from(eltol);
        let tartalom_magassag = (megnyugtatas.y - elso.y).round() as u32;
        let py_y = u32::try_from(py_y).map_err(|hiba| hiba.to_string())?;
        merj_terulet(
            &format!("valasztasok-{magassag}px"),
            &picarust,
            &picasapy,
            (x, y, py_y, 600, tartalom_magassag),
        )?;
    }
    Ok(())
}
