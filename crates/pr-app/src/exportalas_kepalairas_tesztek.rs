//! A képaláírás és a kulcsszavak átvitele a célmappa ini-jébe (#738), a PicasaPy
//! írása szerint.

use super::*;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Tar(PathBuf);

impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let gyoker = std::env::temp_dir().join(format!(
            "pr-exp-kepalairas-{nev}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(gyoker.join("forras")).map_err(|e| e.to_string())?;
        fs::create_dir_all(gyoker.join("cel")).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }

    fn kep(&self, nev: &str) -> Result<PathBuf, String> {
        let ut = self.0.join("forras").join(nev);
        image::RgbImage::from_pixel(32, 24, image::Rgb([30, 120, 200]))
            .save(&ut)
            .map_err(|e| e.to_string())?;
        Ok(ut)
    }

    fn forras_ini(&self, tartalom: &str) -> Result<(), String> {
        fs::write(self.0.join("forras").join(".picasa.ini"), tartalom).map_err(|e| e.to_string())
    }

    fn cel_ini(&self) -> Option<String> {
        fs::read_to_string(self.0.join("cel").join(".picasa.ini")).ok()
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn elem(forras: PathBuf) -> Elem {
    Elem {
        forras,
        taken_at_override: None,
    }
}

#[test]
fn a_kepalairas_es_a_kulcsszavak_a_celfajl_neve_ala_kerulnek() -> Result<(), String> {
    let tar = Tar::uj("sorszam")?;
    let a = tar.kep("a.jpg")?;
    let b = tar.kep("b.jpg")?;
    tar.forras_ini(
        "[a.jpg]\r\ncaption=Tópart este\r\nkeywords=tó,naplemente\r\n\
         [b.jpg]\r\ncaption=\r\nkeywords=hegy\r\n",
    )?;
    let beallitasok = Beallitasok {
        sorszamozas: true,
        ..Beallitasok::default()
    };
    let jelentes = exportal(&[elem(a), elem(b)], &tar.0.join("cel"), &beallitasok);
    assert_eq!(jelentes.kesz.len(), 2, "hibák: {:?}", jelentes.okok);
    let ini = tar.cel_ini().ok_or("nem keletkezett ini a célmappában")?;
    assert!(ini.contains("[1-a.jpg]"), "ini: {ini}");
    assert!(ini.contains("caption=Tópart este"), "ini: {ini}");
    assert!(ini.contains("keywords=tó,naplemente"), "ini: {ini}");
    assert!(ini.contains("[2-b.jpg]"), "ini: {ini}");
    assert!(ini.contains("keywords=hegy"), "ini: {ini}");
    // az üres képaláírás nem kerül át, ahogy a PicasaPy sem írja ki
    assert_eq!(ini.matches("caption=").count(), 1, "ini: {ini}");
    Ok(())
}

#[test]
fn adat_nelkul_nem_keletkezik_ini_a_celmappaban() -> Result<(), String> {
    let tar = Tar::uj("ures")?;
    let a = tar.kep("a.jpg")?;
    tar.forras_ini("[a.jpg]\r\nstar=yes\r\n")?;
    let jelentes = exportal(&[elem(a)], &tar.0.join("cel"), &Beallitasok::default());
    assert_eq!(jelentes.kesz.len(), 1, "hibák: {:?}", jelentes.okok);
    assert!(tar.cel_ini().is_none(), "ini keletkezett adat nélkül");
    Ok(())
}

#[test]
fn a_hibas_elem_nem_csusztatja_el_a_parositast_es_a_regi_szakasz_megmarad() -> Result<(), String> {
    let tar = Tar::uj("hibas")?;
    let a = tar.kep("a.jpg")?;
    let hianyzo = tar.0.join("forras").join("hianyzo.jpg");
    let c = tar.kep("c.jpg")?;
    tar.forras_ini(
        "[a.jpg]\r\ncaption=Első\r\n[hianyzo.jpg]\r\ncaption=Hiányzó\r\n\
         [c.jpg]\r\ncaption=Harmadik\r\n",
    )?;
    fs::write(
        tar.0.join("cel").join(".picasa.ini"),
        "[regi.jpg]\r\ncaption=Régi kép\r\n",
    )
    .map_err(|e| e.to_string())?;
    let jelentes = exportal(
        &[elem(a), elem(hianyzo), elem(c)],
        &tar.0.join("cel"),
        &Beallitasok::default(),
    );
    assert_eq!(jelentes.kesz.len(), 2, "hibák: {:?}", jelentes.okok);
    assert_eq!(jelentes.hibas.len(), 1);
    let ini = tar.cel_ini().ok_or("nem keletkezett ini a célmappában")?;
    assert!(ini.contains("[a.jpg]"), "ini: {ini}");
    assert!(ini.contains("caption=Első"), "ini: {ini}");
    assert!(ini.contains("[c.jpg]"), "ini: {ini}");
    assert!(ini.contains("caption=Harmadik"), "ini: {ini}");
    assert!(!ini.contains("Hiányzó"), "ini: {ini}");
    assert!(ini.contains("caption=Régi kép"), "ini: {ini}");
    Ok(())
}
