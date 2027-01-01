//! A Geocímkék törlése kérdésének képe a futtatott PicasaPy képéhez mérve (#992).
use super::*;
use image::{Rgb, RgbImage};

/// A vizsgált részek a párbeszéden belül: név, bal, felső, szélesség, magasság.
const ABLAK_HELYE: [u32; 4] = [0, 0, 332, 191];
const RESZLETEK: [(&str, [u32; 4]); 4] = [
    ("cim", [6, 6, 116, 16]),
    ("uzenet", [4, 34, 308, 70]),
    ("jelolo", [10, 120, 148, 20]),
    ("gombok", [158, 154, 168, 34]),
];
/// A teljes ablak határa, és a sűrű szövegű részleteké: az élsimítás a Qt-től eltér. Ugyanezt
/// a két határt és az eltolásvizsgálatot használja a közös ablak másik képpróbája (#1002).
const HATAR: f64 = 0.05;
const RESZLET_HATAR: f64 = 0.15;

fn kivag(kep: &RgbImage, [x, y, szel, mag]: [u32; 4]) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

/// A kérdés kirajzolt ablaka a képernyő közepéről.
fn kerdes_kepe(proba: &Proba) -> Result<RgbImage, String> {
    let sorok = proba
        .app
        .global::<FigyelmeztetoAllapot>()
        .get_sorok()
        .row_count();
    let magas = u32::try_from(sorok).map_err(|hiba| hiba.to_string())? * 17 + 123;
    let nyers: Vec<u8> = proba
        .rajz_kep()
        .iter()
        .flat_map(|keppont| [keppont.r, keppont.g, keppont.b])
        .collect();
    let teljes = RgbImage::from_raw(1000, 680, nyers).ok_or("a kép mérete nem egyezik")?;
    Ok(kivag(
        &teljes,
        [334, 680_u32.saturating_sub(magas) / 2, 332, magas],
    ))
}

#[test]
fn a_kerdes_ablaka_a_picasapy_kepere_hasonlit() -> Result<(), String> {
    let proba = Proba::uj(INI)?;
    proba.torlesre_kattint()?;
    assert_eq!(
        proba.app.global::<FigyelmeztetoAllapot>().get_ablak(),
        ABLAK
    );
    let kep = kerdes_kepe(&proba)?;
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-geocimke-torles-992/ablak.png")?;
    let referencia = image::open(ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let [x, y, szel, mag] = ABLAK_HELYE;
    let egesz = crate::kepernyokep::kepek_osszevetese(&kep, &referencia, 64)?;
    println!(
        "FELULETHUSEG: geocimke-torles terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
        egesz.eltero_pixel, egesz.osszes_pixel
    );
    let mut hibak = Vec::new();
    if egesz.eltero_arany() >= HATAR {
        hibak.push("a teljes ablak eltér".to_owned());
    }
    for (nev, [x, y, szel, mag]) in RESZLETEK {
        let minta = kivag(&referencia, [x, y, szel, mag]);
        let meres = |rajz: &RgbImage| crate::kepernyokep::kepek_osszevetese(rajz, &minta, 64);
        let sajat = meres(&kivag(&kep, [x, y, szel, mag]))?;
        // ellenpróba: a rész tartalma nélkül a mérés bukjon
        let ures = meres(&RgbImage::from_pixel(szel, mag, Rgb([234, 234, 234])))?;
        println!(
            "RESZLET: {nev} eltero={}/{} uresen={}",
            sajat.eltero_pixel, sajat.osszes_pixel, ures.eltero_pixel
        );
        if sajat.eltero_arany() >= RESZLET_HATAR || sajat.eltero_pixel * 4 >= ures.eltero_pixel * 3
        {
            hibak.push(format!("{nev}: {}", sajat.eltero_pixel));
        }
        for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
            let hely = [
                x.saturating_add_signed(dx),
                y.saturating_add_signed(dy),
                szel,
                mag,
            ];
            let eltolt = meres(&kivag(&kep, hely))?.eltero_pixel;
            if eltolt < sajat.eltero_pixel {
                hibak.push(format!("{nev}: ({dx}, {dy}) eltolással {eltolt}"));
            }
        }
    }
    assert!(hibak.is_empty(), "{hibak:?}");
    Ok(())
}
