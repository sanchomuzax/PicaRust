//! A végleges törlés esetei a PicasaPy próbái szerint:
//! a kép a kísérőivel együtt megy, a maradt kísérőket a hiba kimondja, és a
//! könyvelés csak az elment kísérők szakaszát törli.

use std::fs;
use std::path::{Path, PathBuf};

use super::{kep_kukaba_windows_kerdezett, KukabaHiba};

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut =
            std::env::temp_dir().join(format!("pr-lomtar-vegleges-{nev}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ut);
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ir(ut: &Path, tartalom: &[u8]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
    }
    fs::write(ut, tartalom).map_err(|hiba| hiba.to_string())
}

/// A végleges törlés útja: a rendszerkuka elutasítja a képet, a
/// felhasználó a végleges törlést hagyja jóvá.
fn veglegesen_torol(kep: &Path, kiserok: &[PathBuf]) -> Result<super::KepTorlesEredmeny, String> {
    kep_kukaba_windows_kerdezett(kep, kiserok, |_| Err(KukabaHiba::Azonnali), |_| true)?
        .ok_or_else(|| "a végleges törlés nem futott le".to_owned())
}

#[test]
fn a_vegleges_torles_viszi_az_eredetit_es_a_pillanatkepet() -> Result<(), String> {
    let alap = TesztMappa::uj("teljes")?;
    let mappa = alap.0.join("kepek");
    let eredetik = mappa.join("Originals");
    let kep = mappa.join("a.jpg");
    let masik = mappa.join("b.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&masik, b"masik-kep")?;
    ir(&eredetik.join("a.jpg"), b"erintetlen")?;
    ir(&eredetik.join("a.1.jpg"), b"pillanatkep")?;
    ir(&eredetik.join("b.jpg"), b"b-eredetije")?;

    let eredmeny = veglegesen_torol(&kep, &[eredetik.join("a.jpg"), eredetik.join("a.1.jpg")])?;

    assert_eq!(eredmeny.utolagos_hiba, None);
    assert!(!kep.exists(), "a kép ott maradt");
    assert!(!eredetik.join("a.jpg").exists(), "az eredeti árva maradt");
    assert!(
        !eredetik.join("a.1.jpg").exists(),
        "a pillanatkép árva maradt"
    );
    assert_eq!(
        fs::read(eredetik.join("b.jpg")).map_err(|hiba| hiba.to_string())?,
        b"b-eredetije",
        "a másik kép eredetije megváltozott"
    );
    assert!(eredetik.is_dir(), "a másik eredetijével a mappa is eltűnt");

    // Az azonos nevű új kép nem örökli az idegen eredetit.
    ir(&kep, b"vadonatuj-kep")?;
    let orokolt = crate::athelyezes::kisero::kiserok(&kep).map_err(|hiba| hiba.to_string())?;
    assert!(orokolt.is_empty(), "az új kép idegen eredetit örökölt");

    // Eredeti nélküli kép is törölhető véglegesen.
    let eredmeny = veglegesen_torol(&masik, &[])?;
    assert_eq!(eredmeny.utolagos_hiba, None);
    assert!(!masik.exists(), "az eredeti nélküli kép ott maradt");
    Ok(())
}

#[test]
fn a_vegleges_torles_maradt_kiserot_kimond_es_a_konyvelese_marad() -> Result<(), String> {
    let alap = TesztMappa::uj("maradt")?;
    let mappa = alap.0.join("kepek");
    let eredetik = mappa.join("Originals");
    let kep = mappa.join("a.jpg");
    let eredeti = eredetik.join("a.jpg");
    let pillanatkep = eredetik.join("a.1.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&eredeti, b"erintetlen")?;
    // A pillanatkép helyén mappa áll: fájlként nem törölhető, ott marad.
    fs::create_dir_all(&pillanatkep).map_err(|hiba| hiba.to_string())?;
    ir(
        &eredetik.join(".picasa.ini"),
        b"[a.jpg]\nfilters=redeye=1;\n[a.1.jpg]\nfilters=crop64=1;\n",
    )?;

    let eredmeny = veglegesen_torol(&kep, &[eredeti.clone(), pillanatkep.clone()])?;

    assert!(!kep.exists(), "a kép ott maradt");
    assert!(!eredeti.exists(), "az eredeti ott maradt");
    assert!(pillanatkep.exists(), "a nem törölhető pillanatkép eltűnt");
    let hiba = eredmeny
        .utolagos_hiba
        .ok_or_else(|| "a maradt kísérő hibája hiányzik".to_owned())?;
    assert!(
        hiba.contains(&pillanatkep.display().to_string()),
        "a hiba nem nevezi meg, mi maradt ott: {hiba}"
    );
    assert!(
        hiba.contains("idegen"),
        "a hiba nem mondja ki a veszélyt, hogy az új kép örökli: {hiba}"
    );
    // A könyvelés csak az elment kísérők szakaszát törli: az ott maradt pillanatkép
    // szakasza megmarad, az elment eredetié törlődik.
    let ini = fs::read_to_string(eredetik.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(
        !ini.contains("[a.jpg]"),
        "az elment kísérő szakasza maradt: {ini}"
    );
    assert!(
        ini.contains("[a.1.jpg]"),
        "az ott maradt kísérő szakasza eltűnt: {ini}"
    );
    Ok(())
}
