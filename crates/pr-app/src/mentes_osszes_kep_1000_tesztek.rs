//! Az Összes szerkesztés visszavonása kérdése a PicasaPy képe mellett (#1000).
//!
//! A referenciát a `tests/osszes_visszavonas_kep_picasapy_1000.py` készíti a
//! `referencia/picasapy-osszes-visszavonas-1000/` mappába (1000x680, magyar felület, Open Sans).

use super::*;
use crate::kepernyokep::kepek_osszevetese;
use image::{imageops, Rgb};

type Terulet = (u32, u32, u32, u32);

const KUSZOB: u8 = 64;
/// A teljes ablak eltérésének határa, százalékban.
const HATAR_SZAZALEK: usize = 5;
/// A sűrű szövegű részletek határa: az élsimítás a Qt-től néhány százalékban eltér.
const RESZLET_SZAZALEK: usize = 15;

fn elteres(
    pr: &RgbImage,
    py: &RgbImage,
    (ablak_x, ablak_y): (u32, u32),
    (x, y, w, h): Terulet,
    (dx, dy): (i32, i32),
) -> Result<(usize, usize), String> {
    let (px, py_) = (
        (ablak_x + x).saturating_add_signed(dx),
        (ablak_y + y).saturating_add_signed(dy),
    );
    let rust = imageops::crop_imm(pr, px, py_, w, h).to_image();
    let minta = imageops::crop_imm(py, x, y, w, h).to_image();
    let e = kepek_osszevetese(&rust, &minta, KUSZOB)?;
    Ok((e.eltero_pixel, e.osszes_pixel))
}

/// Egy eset képe a PicasaPy-éhoz mérve: az egész ablak és a részletei (az ablakon belül).
fn meres(kep: &RgbImage, nev: &str, y: u32, sorok: &[(u32, u32)]) -> Eredmeny {
    let ut = picasapy_referencia_fajl(&format!("picasapy-osszes-visszavonas-1000/{nev}.png"))?;
    let py = jo(image::open(&ut))?.into_rgb8();
    let (w, h) = py.dimensions();
    assert_eq!((w, h), (332, 82 + 17 * sorok.len() as u32), "{nev}");
    let hely = (334, y);
    let (eltero, osszes) = elteres(kep, &py, hely, (0, 0, w, h), (0, 0))?;
    let mut ki = std::io::stdout();
    jo(writeln!(
        ki,
        "FELULETHUSEG: {nev} terulet=334,{y},{w}x{h} kuszob={KUSZOB} eltero={eltero}/{osszes}"
    ))?;
    assert!(
        eltero * 100 <= osszes * HATAR_SZAZALEK,
        "{nev}: {eltero}/{osszes}"
    );
    let mut reszletek = vec![
        ("cim".to_owned(), (6, 7, 70, 17)),
        ("igen".to_owned(), (106, h - 35, 165, 29)),
        ("nem".to_owned(), (279, h - 35, 47, 29)),
    ];
    for (i, &(sor, szeles)) in sorok.iter().enumerate().filter(|(_, (_, sz))| *sz > 0) {
        reszletek.push((format!("sor-{i}"), (6, sor, szeles, 17)));
    }
    // ellenpróba: a felirat nélküli, üres lapnál minden részlet jobban egyezik
    let ures = RgbImage::from_pixel(kep.width(), kep.height(), Rgb([234, 234, 234]));
    let mut hibak = Vec::new();
    for (resz, terulet) in reszletek {
        let (eltero, osszes) = elteres(kep, &py, hely, terulet, (0, 0))?;
        let uresen = elteres(&ures, &py, hely, terulet, (0, 0))?.0;
        jo(writeln!(
            ki,
            "RESZLET: {nev} {resz} eltero={eltero}/{osszes} uresen={uresen}"
        ))?;
        if eltero * 100 >= osszes * RESZLET_SZAZALEK || eltero * 4 >= uresen * 3 {
            hibak.push(format!("{resz}: {eltero}/{osszes}, üresen {uresen}"));
        }
        for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
            let eltolva = elteres(kep, &py, hely, terulet, (dx, dy))?.0;
            if eltolva < eltero {
                hibak.push(format!(
                    "{resz}: ({dx}, {dy}) eltolással jobb: {eltolva} < {eltero}"
                ));
            }
        }
    }
    assert!(hibak.is_empty(), "{nev}: {hibak:?}");
    Ok(())
}

/// A sorok helye és szélessége; a 0 széles sor üres.
fn sorok(kezdet: u32, szelessegek: &[u32]) -> Vec<(u32, u32)> {
    (kezdet..)
        .step_by(17)
        .zip(szelessegek.iter().copied())
        .collect()
}

#[test]
fn az_osszes_visszavonasa_kerdese_a_picasapy_kepehez_igazodik() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;redeye=1;\n[masik.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("osszes-kep", &["kep.jpg", "masik.jpg"], ini)?;
    crate::felulet::csoportos_szerkesztes_felulet::allapot_nullazasa();
    let _orzo = crate::felulet::csoportos_szerkesztes_felulet::bekot(
        &pad.proba.app,
        &pad.proba.kezelo.allapot,
        pad.proba.kezelo.felulet_ki.clone(),
        &pad.mappa.join("gyorstar"),
    );
    // (a kijelölt kép, a referencia neve, az ablak teteje, a sorok)
    let esetek = [
        (1, "osszes-visszavonas", 282, sorok(35, &[310, 262])),
        (
            0,
            "vorosszem",
            240,
            sorok(34, &[310, 262, 0, 275, 320, 195, 245]),
        ),
    ];
    for (kep, nev, y, sorai) in esetek {
        pad.proba.kep_kattintas(kep, &[])?;
        pad.var("él a menüpont", |p| {
            crate::menusor_felulet::elerheto(&p.proba.app, "menuPictureUndoAllEdits")
        })?;
        pad.proba
            .menupont_kattintas("menuPicture", "menuPictureUndoAllEdits")?;
        pad.var("megnyílt a kérdés", |p| p.lap() == 6)?;
        let kepernyo = pad.kepernyo();
        meres(&kepernyo, nev, y, &sorai)?;
        pad.billentyu(Key::Escape);
        pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    }
    Ok(())
}
