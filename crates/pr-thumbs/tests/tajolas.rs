//! A bélyegkép az EXIF-tájolás szerint forgatva készül (#399). Az elvárt méret és irány a
//! futtatott PicasaPy-ból való (`tajolas_meres.py`).

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use image::RgbImage;
use pr_thumbs::belyegkep::{betolt_vagy_keszit, Pixelek};

include!("data/tajolas_picasapy_meres.rs");

/// A két JPEG-kódoló színátfolyása ennyit térhet el csatornánként (a 40x30-as mintán mérve 15).
/// A két legközelebbi mintaszín 60-ra van egymástól, így a negyedek sorrendje egyértelmű marad.
const SZIN_TURES: u8 = 24;

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
            .join(".tmp")
            .join(format!("pr-thumbs-{nev}-{}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn hexbol(szoveg: &str) -> Result<Vec<u8>, String> {
    (0..szoveg.len())
        .step_by(2)
        .map(|i| {
            let par = szoveg.get(i..i + 2).ok_or("paratlan hexa adat")?;
            u8::from_str_radix(par, 16).map_err(|hiba| hiba.to_string())
        })
        .collect()
}

fn mintat_ir(mappa: &Path, sor: &MeresSor) -> Result<PathBuf, String> {
    let (_, hexa) = ALAPOK
        .iter()
        .find(|(nev, _)| *nev == sor.alap)
        .ok_or_else(|| format!("nincs alapkep: {}", sor.alap))?;
    let mut adat = hexbol(hexa)?;
    let exif = hexbol(sor.exif_hexa)?;
    adat.splice(sor.hely..sor.hely, exif);
    let ut = mappa.join(format!("{}.{}", sor.eset, sor.kiterjesztes));
    fs::write(&ut, adat).map_err(|hiba| hiba.to_string())?;
    Ok(ut)
}

/// A négy negyed közepének színe: bal felső, jobb felső, bal alsó, jobb alsó.
fn negyedek(kep: &Pixelek) -> Result<[[u8; 3]; 4], String> {
    let mut ki = [[0_u8; 3]; 4];
    for (sorszam, szin) in ki.iter_mut().enumerate() {
        let x = kep.szel * (1 + 2 * (sorszam as u32 % 2)) / 4;
        let y = kep.mag * (1 + 2 * (sorszam as u32 / 2)) / 4;
        let eltolas = ((y * kep.szel + x) * 3) as usize;
        let pont = kep
            .rgb
            .get(eltolas..eltolas + 3)
            .ok_or("a keppont a kepen kivul van")?;
        szin.copy_from_slice(pont);
    }
    Ok(ki)
}

fn elteresek(sor: &MeresSor, kep: &Pixelek, honnan: &str) -> Result<Option<String>, String> {
    if (kep.szel, kep.mag) != (sor.szelesseg, sor.magassag) {
        return Ok(Some(format!(
            "{} ({honnan}): meret {}x{}, PicasaPy {}x{}",
            sor.eset, kep.szel, kep.mag, sor.szelesseg, sor.magassag
        )));
    }
    let kapott = negyedek(kep)?;
    let egyezik = kapott
        .iter()
        .flatten()
        .zip(sor.negyedek.iter().flatten())
        .all(|(a, b)| a.abs_diff(*b) <= SZIN_TURES);
    Ok((!egyezik).then(|| {
        format!(
            "{} ({honnan}): negyedek {kapott:?}, PicasaPy {:?}",
            sor.eset, sor.negyedek
        )
    }))
}

/// A #399 előtti gyorstárkulcs: útvonal, méret, módosítási idő, változatszám nélkül.
fn forgatas_elotti_gyorstar_ut(gyorstar: &Path, ut: &Path, meret: u64, mtime_ns: i128) -> PathBuf {
    let mut h = DefaultHasher::new();
    ut.hash(&mut h);
    meret.hash(&mut h);
    mtime_ns.hash(&mut h);
    gyorstar
        .join("belyegkep")
        .join(format!("{:016x}.jpg", h.finish()))
}

/// A korábbi program forgatatlanul mentett bélyegképe nem kerülhet elő a gyorstárból.
#[test]
fn a_forgatas_elotti_gyorstarbejegyzes_nem_kerul_elo() -> Result<(), String> {
    let mappa = TesztMappa::uj("regi-gyorstar")?;
    let gyorstar = mappa.0.join("gyorstar");
    let sor = MERES
        .iter()
        .find(|sor| sor.eset == "nagy_6")
        .ok_or("nincs nagy_6 eset")?;
    let ut = mintat_ir(&mappa.0, sor)?;
    let regi = forgatas_elotti_gyorstar_ut(&gyorstar, &ut, 1, 1);
    fs::create_dir_all(regi.parent().ok_or("nincs szulomappa")?)
        .map_err(|hiba| hiba.to_string())?;
    RgbImage::new(144, 108)
        .save(&regi)
        .map_err(|hiba| hiba.to_string())?;

    let kep = betolt_vagy_keszit(&ut, 1, 1, &gyorstar, |_| {})?;

    assert_eq!((kep.szel, kep.mag), (sor.szelesseg, sor.magassag));
    Ok(())
}

/// Mind a nyolc tájolás: JPEG (kicsinyített és kicsinyítetlen), szürke JPEG, PNG és a peremesetek.
/// A frissen készült és a gyorstárból visszaolvasott bélyegkép is a PicasaPy-éval egyező.
#[test]
fn a_belyegkep_merete_es_iranya_a_picasapy_szerinti_minden_tajolasra() -> Result<(), String> {
    let mappa = TesztMappa::uj("tajolas")?;
    let gyorstar = mappa.0.join("gyorstar");
    let mut hibak = Vec::new();
    for sor in MERES {
        let ut = mintat_ir(&mappa.0, sor)?;
        for honnan in ["friss", "gyorstarbol"] {
            let kep = betolt_vagy_keszit(&ut, 1, 1, &gyorstar, |_| {})?;
            hibak.extend(elteresek(sor, &kep, honnan)?);
        }
    }
    assert!(hibak.is_empty(), "\n{}", hibak.join("\n"));
    Ok(())
}
