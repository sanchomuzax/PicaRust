//! Az export szerkesztési láncának, közös szemcsefolyamának és Picasa.ini
//! olvasásának PicasaPy-összevető próbái (#788).

use super::MinosegFokozat::Normal;
use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Tar(PathBuf);

impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let gyoker =
            std::env::temp_dir().join(format!("pr-exp-lanc-{nev}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(gyoker.join("forras")).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }

    fn f(&self, nev: &str) -> PathBuf {
        self.0.join("forras").join(nev)
    }

    fn cel(&self) -> PathBuf {
        self.0.join("cel")
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fut(tar: &Tar, nevek: &[&str], cel: &Path, b: &Beallitasok) -> Jelentes {
    let elemek: Vec<Elem> = nevek
        .iter()
        .map(|nev| Elem {
            forras: tar.f(nev),
            taken_at_override: None,
        })
        .collect();
    exportal(&elemek, cel, b)
}

#[test]
fn a_szemcse_folyama_kozos_a_kepek_kozott_az_exportban() -> Result<(), String> {
    let tar = Tar::uj("szemcse-folyam")?;
    let forras_ref = picasapy_referencia_fajl("picasapy-export-lanc/forras_szemcse.png")?;
    let py1_ref = picasapy_referencia_fajl("picasapy-export-lanc/szemcse_1.jpg")?;
    let py2_ref = picasapy_referencia_fajl("picasapy-export-lanc/szemcse_2.jpg")?;
    fs::copy(&forras_ref, tar.f("szemcse_1.png")).map_err(|e| e.to_string())?;
    fs::copy(&forras_ref, tar.f("szemcse_2.png")).map_err(|e| e.to_string())?;
    fs::write(
        tar.f(".picasa.ini"),
        "[szemcse_1.png]\nfilters=grain=1;\n[szemcse_2.png]\nfilters=grain=1;\n",
    )
    .map_err(|e| e.to_string())?;

    let b = Beallitasok {
        fokozat: Normal,
        ..Default::default()
    };
    let j = fut(&tar, &["szemcse_1.png", "szemcse_2.png"], &tar.cel(), &b);
    assert!(j.hibas.is_empty(), "{:?}", j.okok);

    let rust1 = image::open(tar.cel().join("szemcse_1.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let rust2 = image::open(tar.cel().join("szemcse_2.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let egymashoz = kepek_osszevetese(&rust1, &rust2, 16)?;
    assert!(
        egymashoz.eltero_pixel > 0,
        "a két azonos bemenetű szemcsés kép azonos mintát kapott: {egymashoz:?}"
    );

    let py1 = image::open(py1_ref).map_err(|e| e.to_string())?.into_rgb8();
    let py2 = image::open(py2_ref).map_err(|e| e.to_string())?.into_rgb8();
    let e1 = kepek_osszevetese(&rust1, &py1, 24)?;
    let e2 = kepek_osszevetese(&rust2, &py2, 24)?;
    assert!(e1.eltero_arany() <= 0.01, "szemcse_1 eltérés: {e1:?}");
    assert!(e2.eltero_arany() <= 0.01, "szemcse_2 eltérés: {e2:?}");

    // kontroll: a második kép az első kép PicasaPy-mintájától jóval nagyobb arányban tér el
    let kontroll = kepek_osszevetese(&rust2, &py1, 24)?;
    assert!(
        kontroll.eltero_arany() > e2.eltero_arany() + 0.01,
        "kontroll nem válik el: e2={e2:?}, kontroll={kontroll:?}"
    );
    Ok(())
}

#[test]
fn a_picasapy_exportjaval_egyezik_a_szerkesztett_atmeretezett_es_erintetlen_export(
) -> Result<(), String> {
    let tar = Tar::uj("picasapy-export-lanc")?;
    let ini_szoveg = fs::read_to_string(picasapy_referencia_fajl("picasapy-export-lanc/ini.txt")?)
        .map_err(|e| e.to_string())?;
    for nev in [
        "forras_negyedes.png",
        "forras_fuggoleges.png",
        "forras_atmeretezett.png",
        "forras_erintetlen.jpg",
    ] {
        let ref_ut = picasapy_referencia_fajl(&format!("picasapy-export-lanc/{nev}"))?;
        fs::copy(&ref_ut, tar.f(nev)).map_err(|e| e.to_string())?;
    }
    fs::write(tar.f(".picasa.ini"), &ini_szoveg).map_err(|e| e.to_string())?;

    // érintetlen kép Automatikus fokozatban bájthűen egyezik a PicasaPy exportjával
    let cel_erintetlen = tar.0.join("cel-erintetlen");
    let j_er = fut(
        &tar,
        &["forras_erintetlen.jpg"],
        &cel_erintetlen,
        &Beallitasok::default(),
    );
    assert!(j_er.hibas.is_empty(), "{:?}", j_er.okok);
    let py_erintetlen = picasapy_referencia_fajl("picasapy-export-lanc/erintetlen.jpg")?;
    assert_eq!(
        fs::read(cel_erintetlen.join("forras_erintetlen.jpg")).map_err(|e| e.to_string())?,
        fs::read(py_erintetlen).map_err(|e| e.to_string())?
    );

    // szerkesztett (vágás + szépia + forgatás + vízszintes tükrözés) és függőleges tükrözés
    let b = Beallitasok {
        fokozat: Normal,
        ..Default::default()
    };
    let cel_szerk = tar.0.join("cel-szerk");
    let j_sz = fut(
        &tar,
        &["forras_negyedes.png", "forras_fuggoleges.png"],
        &cel_szerk,
        &b,
    );
    assert!(j_sz.hibas.is_empty(), "{:?}", j_sz.okok);

    let rust_szerk = image::open(cel_szerk.join("forras_negyedes.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let py_szerk = image::open(picasapy_referencia_fajl(
        "picasapy-export-lanc/szerkesztett.jpg",
    )?)
    .map_err(|e| e.to_string())?
    .into_rgb8();
    assert_eq!(rust_szerk.dimensions(), (48, 32));
    let e_szerk = kepek_osszevetese(&rust_szerk, &py_szerk, 16)?;
    assert!(
        e_szerk.eltero_arany() <= 0.01,
        "szerkesztett eltérés: {e_szerk:?}"
    );

    let rust_fugg = image::open(cel_szerk.join("forras_fuggoleges.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let py_fugg = image::open(picasapy_referencia_fajl(
        "picasapy-export-lanc/fuggoleges.jpg",
    )?)
    .map_err(|e| e.to_string())?
    .into_rgb8();
    let e_fugg = kepek_osszevetese(&rust_fugg, &py_fugg, 16)?;
    assert!(
        e_fugg.eltero_arany() <= 0.01,
        "függőleges tükrözés eltérés: {e_fugg:?}"
    );
    // felül az eredeti alsó kék sáv, alul az eredeti felső narancssárga sáv
    let felso = rust_fugg.get_pixel(32, 4).0;
    let also = rust_fugg.get_pixel(32, 43).0;
    assert!(felso[2] > 180 && felso[0] < 40, "felül nem kék: {felso:?}");
    assert!(also[0] > 200 && also[2] < 50, "alul nem narancs: {also:?}");

    // átméretezés szerkesztéssel együtt
    let b_meret = Beallitasok {
        max_meret: Some(100),
        fokozat: Normal,
        ..Default::default()
    };
    let cel_meret = tar.0.join("cel-meret");
    let j_m = fut(&tar, &["forras_atmeretezett.png"], &cel_meret, &b_meret);
    assert!(j_m.hibas.is_empty(), "{:?}", j_m.okok);
    let rust_meret = image::open(cel_meret.join("forras_atmeretezett.jpg"))
        .map_err(|e| e.to_string())?
        .into_rgb8();
    let py_meret = image::open(picasapy_referencia_fajl(
        "picasapy-export-lanc/atmeretezett.jpg",
    )?)
    .map_err(|e| e.to_string())?
    .into_rgb8();
    assert_eq!(rust_meret.dimensions(), (100, 67));
    let e_meret = kepek_osszevetese(&rust_meret, &py_meret, 16)?;
    assert!(
        e_meret.eltero_arany() <= 0.01,
        "átméretezett-szerkesztett eltérés: {e_meret:?}"
    );

    // Picasa.ini alapú szerkesztés (.picasa.ini nélkül)
    let tar_regi = Tar::uj("picasa-ini")?;
    for nev in ["forras_negyedes.png", "forras_fuggoleges.png"] {
        fs::copy(tar.f(nev), tar_regi.f(nev)).map_err(|e| e.to_string())?;
    }
    fs::write(tar_regi.f("Picasa.ini"), &ini_szoveg).map_err(|e| e.to_string())?;
    let j_regi = fut(
        &tar_regi,
        &["forras_negyedes.png", "forras_fuggoleges.png"],
        &tar_regi.cel(),
        &b,
    );
    assert!(j_regi.hibas.is_empty(), "{:?}", j_regi.okok);
    assert_eq!(
        fs::read(tar_regi.cel().join("forras_negyedes.jpg")).map_err(|e| e.to_string())?,
        fs::read(cel_szerk.join("forras_negyedes.jpg")).map_err(|e| e.to_string())?
    );
    assert_eq!(
        fs::read(tar_regi.cel().join("forras_fuggoleges.jpg")).map_err(|e| e.to_string())?,
        fs::read(cel_szerk.join("forras_fuggoleges.jpg")).map_err(|e| e.to_string())?
    );
    Ok(())
}
