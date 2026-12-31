//! A keresés mentését megerősítő ablak a PicasaPy képe mellett (#1002).
//!
//! A referenciát a `tests/kereses_mentes_kep_picasapy_1002.py` készíti a
//! `referencia/picasapy-kereses-mentes-1002/` mappába (1000x680, magyar felület, Open Sans).

use super::*;
use crate::felulet_generalt::EszkozokAllapot;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use image::{imageops, Rgb, RgbImage};
use std::io::Write;

type Terulet = (u32, u32, u32, u32);

const KUSZOB: u8 = 64;
/// A teljes ablak eltérésének határa, százalékban.
const HATAR_SZAZALEK: usize = 5;
/// A sűrű szövegű részletek határa: az élsimítás a Qt-től néhány százalékban eltér.
const RESZLET_SZAZALEK: usize = 15;
/// Az ablak helye a főablakban (a `geometria.txt` szerint).
const ABLAK: Terulet = (334, 262, 332, 157);
/// A részletek a főablakban: az ablak 5%-ába egy elcsúszott gomb vagy sor is beleférne.
const RESZLETEK: [(&str, Terulet); 7] = [
    ("cim", (340, 269, 180, 17)),
    ("uzenet-1", (340, 296, 320, 17)),
    ("uzenet-2", (340, 313, 160, 17)),
    ("jelolo", (344, 348, 150, 18)),
    ("igen", (415, 384, 125, 29)),
    ("nem", (548, 384, 47, 29)),
    ("megse", (603, 384, 57, 29)),
];

fn kiir(sor: &str) -> Result<(), String> {
    writeln!(std::io::stdout().lock(), "{sor}").map_err(|hiba| hiba.to_string())
}

/// Az eltérő és az összes képpont a területen, a PicaRust képét `(dx, dy)`-nal eltolva; a
/// PicasaPy képe csak az ablak.
fn elteres(
    pr: &RgbImage,
    py: &RgbImage,
    (x, y, w, h): Terulet,
    (dx, dy): (i32, i32),
) -> Result<(usize, usize), String> {
    let (px, py_) = (x.saturating_add_signed(dx), y.saturating_add_signed(dy));
    let rust = imageops::crop_imm(pr, px, py_, w, h).to_image();
    let minta = imageops::crop_imm(py, x - ABLAK.0, y - ABLAK.1, w, h).to_image();
    let e = kepek_osszevetese(&rust, &minta, KUSZOB)?;
    Ok((e.eltero_pixel, e.osszes_pixel))
}

#[test]
fn a_kereses_mentes_kerdese_a_picasapy_kepehez_igazodik() -> Result<(), String> {
    let mut p = Proba::uj("eszkozok-1002-kep")?;
    p.var(&MIND)?;
    p.app
        .global::<EszkozokAllapot>()
        .set_kereses_mentes_kerdes(true);
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        rajz(&p.ablak);
    }
    let nyers = rajz(&p.ablak)
        .iter()
        .flat_map(|p| [p.r, p.g, p.b])
        .collect();
    let meret = p.ablak.size();
    let kep = RgbImage::from_raw(meret.width, meret.height, nyers).ok_or("hibás képméret")?;
    let ut = picasapy_referencia_fajl("picasapy-kereses-mentes-1002/kereses-mentes.png")?;
    let py = image::open(&ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    assert_eq!(py.dimensions(), (ABLAK.2, ABLAK.3), "más méretű referencia");
    let (eltero, osszes) = elteres(&kep, &py, ABLAK, (0, 0))?;
    let (x, y, w, h) = ABLAK;
    kiir(&format!(
        "FELULETHUSEG: kereses-mentes terulet={x},{y},{w}x{h} kuszob={KUSZOB} eltero={eltero}/{osszes}"
    ))?;
    assert!(eltero * 100 <= osszes * HATAR_SZAZALEK, "{eltero}/{osszes}");
    // ellenpróba: a felirat nélküli, üres háttérnél minden részlet jobban egyezik
    let ures = RgbImage::from_pixel(kep.width(), kep.height(), Rgb([234, 234, 234]));
    let mut hibak = Vec::new();
    for (nev, terulet) in RESZLETEK {
        let (eltero, osszes) = elteres(&kep, &py, terulet, (0, 0))?;
        let uresen = elteres(&ures, &py, terulet, (0, 0))?.0;
        kiir(&format!(
            "RESZLET: {nev} eltero={eltero}/{osszes} uresen={uresen}"
        ))?;
        if eltero * 100 >= osszes * RESZLET_SZAZALEK || eltero * 4 >= uresen * 3 {
            hibak.push(format!("{nev}: {eltero}/{osszes}, üresen {uresen}"));
        }
        for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
            if elteres(&kep, &py, terulet, (dx, dy))?.0 < eltero {
                hibak.push(format!("{nev}: ({dx}, {dy}) eltolással jobban egyezne"));
            }
        }
    }
    assert!(hibak.is_empty(), "{hibak:?}");
    Ok(())
}
