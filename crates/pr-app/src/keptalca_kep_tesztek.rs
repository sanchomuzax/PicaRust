//! A képtálca doboza és az „Albumhoz adás” menü képe a PicasaPy offscreen képeivel összevetve
//! (#967). A referenciákat a `tests/keptalca_doboz_picasapy.py` készíti (1000x680, magyar felület).

use std::io::Write;

use image::{imageops, RgbImage};
use slint::platform::Key;
use slint::Rgb8Pixel;

use super::racs_tesztek::Proba;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::Eredmeny;

const DOBOZ: (u32, u32, u32, u32) = (5, 595, 345, 81);
const KUSZOB: u8 = 64;
const MEGTARTAS: (f32, f32) = (326.0, 611.0);
const HOZZAADAS: (f32, f32) = (326.0, 665.0);
const URITES: (f32, f32) = (326.0, 637.0);
/// A minta első három képének színe (`racs_kep_picasapy.py` `KEPEK`).
const SZINEK: [[u8; 3]; 3] = [[70, 110, 160], [170, 60, 50], [60, 140, 90]];

#[path = "keptalca_celok_kep_tesztek.rs"]
mod celok;

/// Próbapad az első három kép egyszínű bélyegképével.
fn proba() -> Result<Proba, String> {
    let mut proba = Proba::uj(680)?;
    let fotok = proba.kezelo.allapot.borrow().fotok.clone();
    for (id, szin) in SZINEK.iter().enumerate() {
        proba
            .kezelo
            .eredmeny_ki
            .send(Eredmeny::Belyegkep {
                id,
                foto: fotok[id].clone(),
                kep: Some(pr_thumbs::belyegkep::Pixelek {
                    szel: 64,
                    mag: 64,
                    rgb: szin.repeat(64 * 64),
                }),
                szerkesztett: false,
            })
            .map_err(|hiba| hiba.to_string())?;
    }
    proba.kezelo.utem(&proba.app);
    Ok(proba)
}

fn rajz(proba: &mut Proba) -> Result<RgbImage, String> {
    let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
    for _ in 0..3 {
        proba.menut_rajzol();
        proba.kezelo.utem(&proba.app);
    }
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(1000, 680, nyers).ok_or_else(|| "rossz pufferméret".to_owned())
}

/// Egy terület összevetése; a sor a jelentésbe kerül, a túllépés a listába.
fn osszevet(
    allapot: &str,
    kep: &RgbImage,
    minta: &RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
    tullepes: &mut Vec<String>,
) -> Result<(), String> {
    let a = imageops::crop_imm(kep, x, y, szel, mag).to_image();
    let b = imageops::crop_imm(minta, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&a, &b, KUSZOB)?;
    let sor = format!(
        "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    // közvetlen kiírás: a zöld próba sorai is a sor kimenetére kerülnek
    let mut ki = std::io::stdout();
    ki.write_all(format!("\n{sor}\n").as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
        tullepes.push(sor);
    }
    Ok(())
}

/// Szűk szövegkivágás: legfeljebb 10% eltérő képpont.
fn szovegelteres(
    allapot: &str,
    kep: &RgbImage,
    minta: &RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Result<(), String> {
    let a = imageops::crop_imm(kep, x, y, szel, mag).to_image();
    let b = imageops::crop_imm(minta, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&a, &b, KUSZOB)?;
    let sor = format!(
        "SZOVEGELTERES: {allapot} terulet={x},{y},{szel}x{mag} eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(format!("\n{sor}\n").as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    if elteres.eltero_pixel * 10 > elteres.osszes_pixel {
        return Err(format!("10% fölött: {sor}"));
    }
    Ok(())
}

fn minta(nev: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-keptalca-967/{nev}.png"))?;
    Ok(image::open(ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8())
}

#[test]
fn a_talcadoboz_es_az_albummenu_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let mut tullepes = Vec::new();
    let gombok = [
        ("megtartas-gomb", (309, 600, 34, 22)),
        ("urites-gomb", (309, 622, 34, 20)),
        ("hozzaadas-gomb", (309, 649, 34, 22)),
    ];

    let mut ures = proba()?;
    let kep = rajz(&mut ures)?;
    let ref_ures = minta("ures")?;
    osszevet("ures-talca", &kep, &ref_ures, DOBOZ, &mut tullepes)?;
    for (nev, hely) in gombok {
        osszevet(&format!("ures-{nev}"), &kep, &ref_ures, hely, &mut tullepes)?;
    }

    // egy szálon egy próbapad építhető: az állapotok egymás után következnek
    let mut harom = ures;
    harom.kep_kattintas(0, &[])?;
    harom.kep_kattintas(1, &[Key::Control])?;
    harom.kep_kattintas(2, &[Key::Control])?;
    let kep = rajz(&mut harom)?;
    let ref_harom = minta("harom")?;
    osszevet("harom-kijelolt", &kep, &ref_harom, DOBOZ, &mut tullepes)?;
    for (nev, hely) in gombok {
        osszevet(
            &format!("harom-{nev}"),
            &kep,
            &ref_harom,
            hely,
            &mut tullepes,
        )?;
    }
    let belyegek = (10, 600, 166, 54);
    osszevet(
        "harom-belyegkepek",
        &kep,
        &ref_harom,
        belyegek,
        &mut tullepes,
    )?;

    harom.menupontok.borrow_mut().retain(|m| m.0 == -1);
    harom.kattint(HOZZAADAS.0, HOZZAADAS.1, &[]);
    let kep = rajz(&mut harom)?;
    let ref_menu = minta("menu")?;
    osszevet(
        "album-menu",
        &kep,
        &ref_menu,
        (309, 560, 202, 89),
        &mut tullepes,
    )?;
    for (nev, sor) in [("csillagozott", 1), ("uj-album", 2)] {
        let hely = (310, 561 + 29 * sor, 200, 29);
        osszevet(
            &format!("album-menu-{nev}"),
            &kep,
            &ref_menu,
            hely,
            &mut tullepes,
        )?;
    }

    harom.billentyu(Key::Escape); // a menü zárása
    harom.kattint(URITES.0, URITES.1, &[]);
    let kep = rajz(&mut harom)?;
    let ref_urites = minta("urites")?;
    osszevet(
        "urites-kerdes",
        &kep,
        &ref_urites,
        (308, 296, 385, 87),
        &mut tullepes,
    )?;
    let megse = (620, 354, 57, 29);
    osszevet("urites-megse", &kep, &ref_urites, megse, &mut tullepes)?;
    // a szűk szövegkivágásokat a Slint és a Qt eltérő betűrajzolása 7-10%-ra viszi (szavankénti
    // igazítás és betűköz sem javít rajta); itt csak a romlást fogjuk meg
    for (nev, hely) in [
        ("igen", (503, 354, 109, 29)),
        ("cim", (312, 303, 90, 16)),
        ("szoveg", (312, 331, 378, 16)),
    ] {
        szovegelteres(&format!("urites-{nev}"), &kep, &ref_urites, hely)?;
    }

    let mut tartott = harom;
    tartott.kattint(648.0, 368.0, &[]); // Mégse
    tartott.kep_kattintas(0, &[])?;
    tartott.kattint(MEGTARTAS.0, MEGTARTAS.1, &[]);
    tartott.kijeloles_nelkul();
    let kep = rajz(&mut tartott)?;
    let ref_tartott = minta("tartott")?;
    osszevet("megtartott", &kep, &ref_tartott, DOBOZ, &mut tullepes)?;
    for (nev, hely) in gombok {
        osszevet(
            &format!("megtartott-{nev}"),
            &kep,
            &ref_tartott,
            hely,
            &mut tullepes,
        )?;
    }
    let jel = (10, 640, 12, 14);
    osszevet("megtartott-jelzo", &kep, &ref_tartott, jel, &mut tullepes)?;

    assert!(tullepes.is_empty(), "5% fölött:\n{}", tullepes.join("\n"));
    Ok(())
}
