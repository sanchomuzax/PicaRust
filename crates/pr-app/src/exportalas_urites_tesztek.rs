//! A célmappa ürítésének próbái (#738): a meglévő tartalom csak érvényes beállítás után törlődik,
//! forrásképet pedig soha nem törölhet az ürítés.

use super::*;
use std::fs;

/// Friss próbamappa benne a célmappával és annak egy régi fájljával.
fn elokeszit(nev: &str) -> Result<(PathBuf, PathBuf), String> {
    let gyoker = std::env::temp_dir().join(format!("pr-urites-738-{nev}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&gyoker);
    let cel = gyoker.join("cel");
    fs::create_dir_all(&cel).map_err(|h| h.to_string())?;
    fs::write(cel.join("regi.jpg"), "régi").map_err(|h| h.to_string())?;
    Ok((gyoker, cel))
}

fn forraskep(ut: &Path) -> Result<(), String> {
    image::RgbImage::from_pixel(32, 24, image::Rgb([200, 30, 30]))
        .save(ut)
        .map_err(|h| h.to_string())
}

fn urites_exporttal(forras: PathBuf, cel: &Path, b: &Beallitasok) -> Jelentes {
    exportal_indexbol_haladassal(vec![forras], None, cel, b, true, &mut |_, _| {}, |_| {})
}

#[test]
fn hibas_beallitas_mellett_a_meglevo_cel_tartalma_erintetlen() -> Result<(), String> {
    let (gyoker, cel) = elokeszit("hibas")?;
    let forras = gyoker.join("a.jpg");
    forraskep(&forras)?;
    let b = Beallitasok {
        max_meret: Some(0),
        ..Beallitasok::default()
    };
    let jelentes = urites_exporttal(forras, &cel, &b);
    assert!(jelentes.kesz.is_empty());
    assert_eq!(jelentes.hiba_fajta, "write");
    assert!(cel.join("regi.jpg").is_file(), "a régi tartalom törlődött");
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn a_celmappaban_levo_forraskep_miatt_nincs_urites() -> Result<(), String> {
    let (gyoker, cel) = elokeszit("forras")?;
    let forras = cel.join("a.jpg");
    forraskep(&forras)?;
    let jelentes = urites_exporttal(forras.clone(), &cel, &Beallitasok::default());
    assert!(jelentes.kesz.is_empty());
    assert_eq!(jelentes.hiba_fajta, "forras");
    assert!(forras.is_file(), "a forráskép törlődött");
    assert!(cel.join("regi.jpg").is_file());
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
