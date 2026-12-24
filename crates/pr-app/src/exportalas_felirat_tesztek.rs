//! A mentett felirat és az export (#814). A PicasaPy `export_photos` útja nem írja rá a `text=`
//! feliratot a képre, ezért a PicaRust exportja sem; a mérce a PicasaPy valódi kimenete
//! (`referencia/picasapy-export-felirat/`, `tests/export_felirat_picasapy.py`).

use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegErtek};
use std::fs;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A PicasaPy-készlet esetei: (fájlnév, méretkorlát).
const ESETEK: [(&str, Option<u32>); 5] = [
    ("sima.jpg", None),
    ("kikapcsolt.jpg", None),
    ("forgatott.jpg", None),
    ("vagott.jpg", None),
    ("atmeretezett.jpg", Some(320)),
];
/// Ezek a feliratuk ellenére bájthű másolatként mennek ki.
const MASOLATOK: [&str; 2] = ["sima.jpg", "kikapcsolt.jpg"];

struct Tar(PathBuf);

impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let gyoker =
            std::env::temp_dir().join(format!("pr-exp-felirat-{nev}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn merce_fajl(nev: &str) -> Result<PathBuf, String> {
    picasapy_referencia_fajl(&format!("picasapy-export-felirat/{nev}"))
}

/// Az ini a `text=` és `textactive=` sorok nélkül: a felirat nélküli iker mappa tartalma.
fn felirat_nelkul(ini: &str) -> String {
    ini.lines()
        .filter(|s| !s.starts_with("text=") && !s.starts_with("textactive="))
        .map(|s| format!("{s}\n"))
        .collect()
}

/// A készlet forrásképe minden eset nevén, a megadott ini-vel, majd az export.
fn exportal_keszletet(mappa: &Path, ini: &str) -> Result<Vec<PathBuf>, String> {
    let forrasmappa = mappa.join("forras");
    fs::create_dir_all(&forrasmappa).map_err(|e| e.to_string())?;
    fs::write(forrasmappa.join(".picasa.ini"), ini).map_err(|e| e.to_string())?;
    let forras = merce_fajl("forras.jpg")?;
    ESETEK
        .iter()
        .map(|&(nev, max_meret)| {
            let cel_forras = forrasmappa.join(nev);
            fs::copy(&forras, &cel_forras).map_err(|e| e.to_string())?;
            let elem = Elem {
                forras: cel_forras,
                taken_at_override: None,
            };
            let b = Beallitasok {
                max_meret,
                ..Default::default()
            };
            let mut j = exportal(&[elem], &mappa.join(format!("cel-{nev}")), &b);
            match (j.hibas.is_empty(), j.kesz.pop()) {
                (true, Some(ut)) => Ok(ut),
                _ => Err(format!("az export hibás: {nev}: {:?}", j.okok)),
            }
        })
        .collect()
}

fn rgb(ut: &Path) -> Result<RgbImage, String> {
    image::open(ut)
        .map(|k| k.into_rgb8())
        .map_err(|e| format!("{}: {e}", ut.display()))
}

#[test]
fn a_mentett_felirat_nem_kerul_az_exportalt_kepre_ahogy_a_picasapy_nal_sem() -> Result<(), String> {
    let tar = Tar::uj("kepen")?;
    let ini = fs::read_to_string(merce_fajl("ini.txt")?).map_err(|e| e.to_string())?;
    let feliratos = exportal_keszletet(&tar.0.join("feliratos"), &ini)?;
    let csupasz = exportal_keszletet(&tar.0.join("csupasz"), &felirat_nelkul(&ini))?;
    // ellenpróba: az ini-ben valódi, bekapcsolt felirat van, nem egy elrontott sor
    let dokumentum = IniDocument::parse(ini.as_bytes()).map_err(|e| e.to_string())?;
    let szakasz = dokumentum.section("forgatott.jpg").ok_or("nincs szakasz")?;
    let blokkok = match szakasz.get("text").map(SzovegErtek::ertelmez) {
        Some(SzovegErtek::Blokkok(b)) if aktiv_ertelmezese(szakasz.get("textactive")) => b,
        masik => return Err(format!("a mérce felirata nem olvasható: {masik:?}")),
    };

    for ((&(nev, _), ut), iker) in ESETEK.iter().zip(&feliratos).zip(&csupasz) {
        let kimenet = rgb(ut)?;
        let felirat_nelkuli = kepek_osszevetese(&kimenet, &rgb(iker)?, 0)?;
        assert_eq!(
            felirat_nelkuli.eltero_pixel, 0,
            "{nev}: a felirat megváltoztatta a képpontokat: {felirat_nelkuli:?}"
        );
        if MASOLATOK.contains(&nev) {
            continue;
        }
        let picasapy = rgb(&merce_fajl(nev)?)?;
        let e = kepek_osszevetese(&kimenet, &picasapy, 64)?;
        // közvetlenül a kimenetre, hogy a tesztkeret zöld futásnál se nyelje el
        let sor = format!(
            "FELULETHUSEG: export-felirat-{} terulet=0,0,{}x{} kuszob=64 eltero={}/{}\n",
            nev.trim_end_matches(".jpg"),
            e.szelesseg,
            e.magassag,
            e.eltero_pixel,
            e.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        assert!(
            e.eltero_arany() <= 0.01,
            "{nev}: eltér a PicasaPy-tól: {e:?}"
        );
        // ellenpróba: a közös rajzolóval ráírt feliratot ez az összevetés észreveszi
        let raegetett = pr_render::szoveg_rajz::felirat_rajzolas(&picasapy, &blokkok);
        let r = kepek_osszevetese(&raegetett, &picasapy, 64)?;
        assert!(
            r.eltero_pixel > 200,
            "{nev}: az összevetés vak a feliratra: {r:?}"
        );
    }
    Ok(())
}

#[test]
fn a_feliratos_szerkesztetlen_jpeg_bajthu_masolat_marad() -> Result<(), String> {
    let tar = Tar::uj("masolat")?;
    let ini = fs::read_to_string(merce_fajl("ini.txt")?).map_err(|e| e.to_string())?;
    let kimenetek = exportal_keszletet(&tar.0, &ini)?;
    let forras = fs::read(merce_fajl("forras.jpg")?).map_err(|e| e.to_string())?;
    for (&(nev, _), ut) in ESETEK.iter().zip(&kimenetek) {
        let azonos = fs::read(ut).map_err(|e| e.to_string())? == forras;
        assert_eq!(
            azonos,
            MASOLATOK.contains(&nev),
            "{nev}: a másolás és az újrakódolás nem a PicasaPy szerint dől el"
        );
    }
    Ok(())
}
