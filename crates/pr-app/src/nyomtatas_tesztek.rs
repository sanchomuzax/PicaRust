//! A PDF nyomtatási eredményének próbái a PicasaPy által mért A4-lappal.

use super::{pdf_iras, Illesztes, Meret};
use image::{Rgb, RgbImage};
use std::fs;
use std::path::Path;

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
    assert!(
        pdf.contains("-496.500 24.000 1588.000 794.000 cm /I0 Do Q\nQ\n"),
        "a kitöltő kép a PicasaPy szerint a nyomtatható területre vágódik"
    );
    fs::remove_dir_all(&munkamappa).map_err(|hiba| hiba.to_string())?;
    Ok(())
}
