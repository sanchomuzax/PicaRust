use super::*;
use std::io::Write;

fn szintavolsag(pixel: &image::Rgb<u8>, alap: [u8; 3]) -> u8 {
    pixel
        .0
        .iter()
        .zip(alap)
        .map(|(kapott, vart)| kapott.abs_diff(vart))
        .max()
        .unwrap_or_default()
}

#[test]
fn a_sajat_menutetelek_kekek_es_kesleltetett_sugot_mutatnak() -> Result<(), String> {
    let proba = Proba::uj_magassag(MAGAS as u32 + 5)?;
    for magassag in [MAGAS as u32 - 5, MAGAS as u32, MAGAS as u32 + 5] {
        a_sajat_menu_magassagnal(&proba, magassag)?;
    }
    Ok(())
}

fn a_sajat_menu_magassagnal(proba: &Proba, magassag: u32) -> Result<(), String> {
    proba
        .ablak
        .set_size(slint::PhysicalSize::new(SZELES as u32, magassag));
    let eszkozok = proba.menut_nyit(6)?;
    let kiserleti = proba.keresd(&eszkozok, "menuToolsExperimental")?;
    let kiserleti_panel = proba.tetel(kiserleti.panel, kiserleti.sor)?.almenu;
    proba.sorra_kattint(&kiserleti);
    let kiserleti_sorok = proba.panel_sorai(kiserleti_panel);
    let sajat = proba.keresd(&kiserleti_sorok, "menuToolsDedupManager")?;
    let sajat_tetel = proba.tetel(sajat.panel, sajat.sor)?;
    assert!(
        sajat_tetel.sajat,
        "a saját jelölés átkerül a felületmodellbe"
    );
    assert_eq!(
        sajat_tetel.sugo.as_str(),
        "Ez a PicaRust kiegészítése - az eredeti Picasában nem volt ilyen."
    );

    let eredeti = proba.keresd(&kiserleti_sorok, "menuToolsDedup")?;
    let eredeti_tetel = proba.tetel(eredeti.panel, eredeti.sor)?;
    assert!(!eredeti_tetel.sajat);
    assert!(eredeti_tetel.sugo.is_empty());

    proba.mutat(
        sajat.x + sajat.szelesseg / 2.0,
        sajat.y + sajat.magassag / 2.0,
    );
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !proba.app.global::<MenuAllapot>().get_sajat_sugo_lathato()
        && std::time::Instant::now() < hatarido
    {
        proba.rajz();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let menualapot = proba.app.global::<MenuAllapot>();
    assert!(
        menualapot.get_sajat_sugo_lathato(),
        "a buboréksúgó megjelenik"
    );
    assert_eq!(
        menualapot.get_sajat_sugo_szoveg().as_str(),
        sajat_tetel.sugo.as_str()
    );
    assert!(
        (menualapot.get_sajat_sugo_x() - (sajat.x + sajat.szelesseg / 2.0)).abs() < 1.0,
        "a buborék a sor közepéhez igazodik"
    );
    assert!(
        (menualapot.get_sajat_sugo_y() - sajat.y).abs() < 1.0,
        "a buborék a sor felső széléhez igazodik"
    );

    let kep = proba.rajz();
    let kep_magassag = kep.len() / SZELES;
    let kijeloles = Rgb8Pixel::new(0x83, 0xa7, 0xbd);
    let bal = (sajat.x + 6.0).max(0.0) as usize;
    let jobb = (sajat.x + sajat.szelesseg).min(SZELES as f32) as usize;
    let felso = sajat.y.max(0.0) as usize;
    let also = (sajat.y + sajat.magassag).min(MAGAS as f32) as usize;
    assert!(
        (felso..also).any(|y| {
            (bal..jobb).any(|x| {
                kep.get(y * SZELES + x).is_some_and(|pixel| {
                    *pixel != kijeloles && pixel.b > pixel.r && pixel.b > pixel.g
                })
            })
        }),
        "a saját felirat kék irányú élsimított képpontot tartalmaz"
    );

    let sajat_kep = image::RgbImage::from_raw(
        SZELES as u32,
        kep_magassag as u32,
        kep.iter()
            .flat_map(|pixel| [pixel.r, pixel.g, pixel.b])
            .collect(),
    )
    .ok_or("a rajzolt menükép mérete hibás")?;
    let referencia = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-menusor-sajat/picasapy-eszkozok-kiserleti-sajat.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();
    let x = ((sajat.x + sajat.szelesseg / 2.0).round() as i32 - 190).max(0) as u32;
    let y = (sajat.y.floor() as i32 - 28).max(0) as u32;
    let szelesseg = 380;
    let terulet_magassag = 60;
    let mut rust_resz =
        image::imageops::crop_imm(&sajat_kep, x, y, szelesseg, terulet_magassag).to_image();
    let picasapy_resz =
        image::imageops::crop_imm(&referencia, x, y, szelesseg, terulet_magassag).to_image();
    let sor_x = (sajat.x.floor() as i32 - x as i32).max(0) as u32;
    let sor_y = (sajat.y.floor() as i32 - y as i32).max(0) as u32;
    let sor_jobb = ((sajat.x + sajat.szelesseg).ceil() as i32 - x as i32)
        .clamp(sor_x as i32, szelesseg as i32) as u32;
    let sor_also = ((sajat.y + sajat.magassag).ceil() as i32 - y as i32)
        .clamp(sor_y as i32, terulet_magassag as i32) as u32;
    let mut maszkolt = 0usize;
    for py in 0..terulet_magassag {
        for px in 0..szelesseg {
            let pixel = rust_resz.get_pixel(px, py);
            let py_pixel = picasapy_resz.get_pixel(px, py);
            let buborek_felirat = (4..28).contains(&py)
                && (szintavolsag(pixel, [0xf4, 0xf1, 0xe5]) > 80
                    || szintavolsag(py_pixel, [0xf4, 0xf1, 0xe5]) > 80);
            let sor_felirat = (sor_x..sor_jobb).contains(&px)
                && (sor_y..sor_also).contains(&py)
                && (szintavolsag(pixel, [0x83, 0xa7, 0xbd]) > 80
                    || szintavolsag(py_pixel, [0x83, 0xa7, 0xbd]) > 80);
            if buborek_felirat || sor_felirat {
                rust_resz.put_pixel(px, py, *py_pixel);
                maszkolt += 1;
            }
        }
    }
    let elteres = crate::kepernyokep::kepek_osszevetese(&rust_resz, &picasapy_resz, 64)?;
    let osszes = elteres.osszes_pixel - maszkolt;
    let sor = format!(
        "FELULETHUSEG: eszkozok-kiserleti-sajat-{magassag} terulet={x},{y},{szelesseg}x{terulet_magassag} kuszob=64 eltero={}/{} maszkolt_pixel={maszkolt}\n",
        elteres.eltero_pixel, osszes
    );
    std::io::stdout()
        .lock()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        elteres.eltero_pixel as f64 / osszes as f64 <= 0.05,
        "a saját tétel felülethűsége 5% fölötti: {}/{} ({:.2}%)",
        elteres.eltero_pixel,
        osszes,
        elteres.eltero_pixel as f64 / osszes as f64 * 100.0
    );
    Ok(())
}
