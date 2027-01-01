//! A PDF nyomtatási eredményének próbái a PicasaPy által mért A4-lappal.

use super::{elonezeti_meret, lapok, pdf_iras, Illesztes, Meret};
use image::{Rgb, RgbImage};
use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn a_pdf_lapszama_lapmerete_es_keppozicioja_megfelel() -> Result<(), String> {
    let munkamappa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("nyomtatas-982-{}", std::process::id()));
    fs::create_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    let forras = munkamappa.join("piros-320x160.png");
    let cel = munkamappa.join("a4-nyomat.pdf");
    RgbImage::from_pixel(320, 160, Rgb([255, 0, 0]))
        .save(&forras)
        .map_err(|hiba| hiba.to_string())?;
    pdf_iras(
        &cel,
        std::slice::from_ref(&forras),
        1,
        Meret::TeljesOldal,
        Illesztes::Lapkitolto,
    )?;
    let bajtok = fs::read(&cel).map_err(|hiba| hiba.to_string())?;
    let pdf = String::from_utf8_lossy(&bajtok);
    assert!(pdf.starts_with("%PDF-1.4"), "PDF fejléc hiányzik");
    assert!(pdf.contains("/Count 1"), "egy kijelölt képhez egy lap kell");
    assert!(
        pdf.contains("/MediaBox [0 0 595.000 842.000]"),
        "PicasaPy: A4 = 595 x 842 pont"
    );
    assert!(
        pdf.contains("24.000 24.000 547.000 794.000 re W n"),
        "PicasaPy 24 pontos nyomtatható margója hiányzik"
    );
    let matrix = pdf
        .lines()
        .find(|sor| sor.ends_with(" cm /I0 Do Q"))
        .ok_or_else(|| "a képtranszformáció hiányzik a PDF-ből".to_owned())?;
    let operandusok = matrix
        .split_whitespace()
        .skip(1)
        .take_while(|elem| *elem != "cm")
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(operandusok.len(), 6, "a cm operátornak hat operandus kell");
    for (teny, vart) in operandusok
        .iter()
        .zip([1588.0, 0.0, 0.0, 794.0, -496.5, 24.0])
    {
        assert!((teny - vart).abs() <= 0.001, "PDF mátrix: {operandusok:?}");
    }
    assert!(
        matrix.contains("1588.000 0 0 794.000 -496.500 24.000 cm"),
        "a képnek a PicasaPy mért téglalapjába kell kerülnie"
    );
    let kep_prefix = munkamappa.join("pdftoppm-olvasat");
    match Command::new("pdftoppm")
        .args(["-f", "1", "-singlefile", "-r", "20", "-png"])
        .arg(&cel)
        .arg(&kep_prefix)
        .output()
    {
        Ok(eredmeny) => {
            assert!(
                eredmeny.status.success(),
                "a pdftoppm nem tudta megnyitni a kész PDF-et: {}",
                String::from_utf8_lossy(&eredmeny.stderr)
            );
            assert!(munkamappa.join("pdftoppm-olvasat.png").is_file());
        }
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => {}
        Err(hiba) => return Err(format!("a pdftoppm indítása sikertelen: {hiba}")),
    }
    assert!(
        fs::read_dir(&munkamappa)
            .map_err(|hiba| hiba.to_string())?
            .all(
                |bejegyzes| bejegyzes.ok().is_some_and(|bejegyzes| !bejegyzes
                    .file_name()
                    .to_string_lossy()
                    .ends_with(".tmp"))
            ),
        "a kész PDF után nem maradhat ideiglenes fájl"
    );
    fs::remove_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

#[test]
fn a_fotomeret_racsai_a_picasapy_mert_lapdarabot_es_cellaalakot_adjak() {
    let esetek = [
        (Meret::TizTizenot, [1, 1, 2, 3], true),
        (Meret::TizenharomTizennyolc, [1, 1, 2, 3], true),
        (Meret::TizenotHusz, [1, 2, 3, 5], false),
        (Meret::HuszHuszonot, [1, 2, 3, 5], false),
        (Meret::TeljesOldal, [1, 2, 3, 5], false),
    ];
    for (meret, vart_lapok, cella_fekvo) in esetek {
        for (index, darab) in [1, 2, 3, 5].into_iter().enumerate() {
            let kesz = lapok(darab, 1, meret);
            assert_eq!(
                kesz.len(),
                vart_lapok[index],
                "{meret:?}, {darab} kép: PicasaPy lapszáma"
            );
        }
        if cella_fekvo {
            let elso = lapok(2, 1, meret);
            assert!(
                elso[0].helyek[0].szel > elso[0].helyek[0].mag,
                "{meret:?}: a papír álló, a cella fordul"
            );
        }
    }

    let teljes_oldalas = lapok(2, 1, Meret::HuszHuszonot);
    assert_eq!(
        teljes_oldalas.len(),
        2,
        "ha egyik cellaállás sem fér el, képenként egy A4-lap kell"
    );
    assert_eq!(
        (
            teljes_oldalas[0].helyek[0].x,
            teljes_oldalas[0].helyek[0].y,
            teljes_oldalas[0].helyek[0].szel,
            teljes_oldalas[0].helyek[0].mag
        ),
        (24.0, 24.0, 547.0, 794.0),
        "a PicasaPy 20 x 25 cm-nél teljes oldalas elrendezésre vált"
    );

    let ket_10x15 = lapok(2, 1, Meret::TizTizenot);
    let elso = ket_10x15[0].helyek[0];
    assert_eq!(
        ket_10x15.len(),
        1,
        "két 10 x 15-ös cella egy álló A4-en elfér"
    );
    for (teny, vart) in [
        (elso.x, 90.22),
        (elso.y, 458.75),
        (elso.szel, 414.57),
        (elso.mag, 283.46),
    ] {
        assert!((teny - vart).abs() <= 0.1, "PicasaPy cella: {elso:?}");
    }
    assert!(
        ket_10x15[0].helyek[0].y > ket_10x15[0].helyek[1].y,
        "a felcserélt cellák egymás alatt vannak az álló lapon"
    );
}

#[test]
fn az_elonezet_mindket_kepiranyban_megtartja_a_kep_aranyat() {
    assert_eq!(elonezeti_meret(480, 120, 360, 240), (360, 90));
    assert_eq!(elonezeti_meret(120, 480, 360, 240), (60, 240));
    assert_eq!(elonezeti_meret(120, 120, 360, 240), (240, 240));
}

#[test]
fn a_hibas_foto_kimarad_es_a_pdfben_a_tobbi_kep_megmarad() -> Result<(), String> {
    let munkamappa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("nyomtatas-982-kihagyas-{}", std::process::id()));
    fs::create_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    let jo = munkamappa.join("jo.png");
    let hibas = munkamappa.join("serult.jpg");
    let cel = munkamappa.join("reszleges.pdf");
    RgbImage::from_pixel(32, 24, Rgb([12, 34, 56]))
        .save(&jo)
        .map_err(|hiba| hiba.to_string())?;
    fs::write(&hibas, b"nem dekodolhato kep").map_err(|hiba| hiba.to_string())?;

    let eredmeny = pdf_iras(
        &cel,
        &[jo, hibas.clone()],
        1,
        Meret::TeljesOldal,
        Illesztes::TeljesKep,
    );
    let uzenet = match eredmeny {
        Err(uzenet) => uzenet,
        Ok(()) => return Err("a kimaradt fájl nevét jelezni kell".to_owned()),
    };
    assert!(uzenet.contains("serult.jpg"), "kimaradt fájl: {uzenet}");
    let bajtok = fs::read(&cel).map_err(|hiba| hiba.to_string())?;
    let pdf = String::from_utf8_lossy(&bajtok);
    assert!(
        pdf.contains("/Count 1"),
        "a jó képnek elkészült a PDF-lapja"
    );
    fs::remove_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

#[test]
fn ha_minden_foto_kimarad_nem_keletkezik_pdf() -> Result<(), String> {
    let munkamappa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("nyomtatas-982-ures-{}", std::process::id()));
    fs::create_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    let hibas = munkamappa.join("serult.jpg");
    let cel = munkamappa.join("ures.pdf");
    fs::write(&hibas, b"nem dekodolhato kep").map_err(|hiba| hiba.to_string())?;
    let eredmeny = pdf_iras(&cel, &[hibas], 1, Meret::TeljesOldal, Illesztes::TeljesKep);
    let uzenet = match eredmeny {
        Err(uzenet) => uzenet,
        Ok(()) => return Err("nyomtatható kép nélkül hibaüzenet kell".to_owned()),
    };
    assert!(uzenet.contains("Nincs nyomtatható kép"), "hiba: {uzenet}");
    assert!(!cel.exists(), "üres kimeneti fájl nem maradhat");
    fs::remove_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    Ok(())
}
