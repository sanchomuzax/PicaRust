use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use super::wordhash_kihagyott_naplo;

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mappa() -> Result<TesztMappa, String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .join(".tmp");
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    let cel = gyoker.join(format!("pmp-450-app-{}-{sorszam}", std::process::id()));
    fs::create_dir(&cel).map_err(|hiba| hiba.to_string())?;
    Ok(TesztMappa(cel))
}

fn szoveg_oszlop(ertekek: &[&[u8]]) -> Result<Vec<u8>, String> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&0_u16.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&0_u16.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(
        &u32::try_from(ertekek.len())
            .map_err(|hiba| hiba.to_string())?
            .to_le_bytes(),
    );
    for ertek in ertekek {
        adat.extend_from_slice(ertek);
        adat.push(0);
    }
    Ok(adat)
}

fn db3_a_kihagyott_wordhash_sorhoz(mappa: &TesztMappa) -> Result<(), String> {
    let mut index = Vec::new();
    index.extend_from_slice(&0x4046_6666_u32.to_le_bytes());
    index.extend_from_slice(&1_u32.to_le_bytes());
    index.extend_from_slice(b"Z:\\mappa");
    index.push(0);
    let mut farok = [0_u8; 30];
    farok[26..30].copy_from_slice(&u32::MAX.to_le_bytes());
    index.extend_from_slice(&farok);
    fs::write(mappa.0.join("thumbindex.db"), index).map_err(|hiba| hiba.to_string())?;
    fs::write(
        mappa.0.join("imagedata_caption.pmp"),
        szoveg_oszlop(&[b""])?,
    )
    .map_err(|hiba| hiba.to_string())?;

    let token = b"]album:hiba\0";
    let mut wordhash = Vec::new();
    wordhash.extend_from_slice(&1.6_f32.to_le_bytes());
    wordhash.extend_from_slice(&0_u32.to_le_bytes());
    wordhash.extend_from_slice(&1_u32.to_le_bytes());
    wordhash.extend_from_slice(&0x10000_u32.to_le_bytes());
    wordhash.extend_from_slice(
        &u32::try_from(token.len())
            .map_err(|hiba| hiba.to_string())?
            .to_le_bytes(),
    );
    wordhash.extend_from_slice(token);
    wordhash.resize(20 + 0x10000, 0);
    wordhash.extend_from_slice(&1_u32.to_le_bytes());
    wordhash.extend_from_slice(&0_u32.to_le_bytes());
    wordhash.extend_from_slice(&1_u32.to_le_bytes());
    wordhash.extend_from_slice(&1_u32.to_le_bytes());
    fs::write(mappa.0.join("wordhash.dat"), wordhash).map_err(|hiba| hiba.to_string())?;

    let mut category = Vec::new();
    category.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    category.extend_from_slice(&0x01_u16.to_le_bytes());
    category.extend_from_slice(&0x1332_u16.to_le_bytes());
    category.extend_from_slice(&2_u32.to_le_bytes());
    category.extend_from_slice(&0x01_u16.to_le_bytes());
    category.extend_from_slice(&0x1332_u16.to_le_bytes());
    category.extend_from_slice(&1_u32.to_le_bytes());
    category.extend_from_slice(&0_u32.to_le_bytes());
    fs::write(mappa.0.join("albumdata_category.pmp"), category).map_err(|hiba| hiba.to_string())?;
    fs::write(
        mappa.0.join("albumdata_token.pmp"),
        szoveg_oszlop(&[b"]album:hiba"])?,
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(())
}

#[test]
fn pmp_450_a_wordhash_kihagyott_darabszama_naplosorba_kerul() {
    let mut sorok = Vec::new();
    wordhash_kihagyott_naplo(1, |sor| sorok.push(sor.to_string()));

    assert_eq!(sorok, ["Picasa-import: wordhash_kihagyott=1"]);
}

#[test]
fn pmp_450_wordhash_import_public_child() -> Result<(), String> {
    let (Ok(db3), Ok(index)) = (
        std::env::var("PICARUST_450_WORDHASH_DB3_CHILD"),
        std::env::var("PICARUST_450_WORDHASH_INDEX_CHILD"),
    ) else {
        return Ok(());
    };
    let muvelet = super::Muvelet::KeziAdatAtvetel(db3);
    if super::picasa_adatimport_futtatasa(&muvelet, &[], std::path::Path::new(&index), &|_| {})?
        .is_none()
    {
        return Err("az import nem indult el".to_string());
    }
    Ok(())
}

#[test]
fn pmp_450_a_wordhash_kihagyas_a_valodi_importbol_naplozodik() -> Result<(), String> {
    let db3 = mappa()?;
    db3_a_kihagyott_wordhash_sorhoz(&db3)?;
    let index = db3.0.join("index.db");
    let kimenet = Command::new(std::env::current_exe().map_err(|hiba| hiba.to_string())?)
        .arg("pmp_450_wordhash_import_public_child")
        .arg("--nocapture")
        .env("PICARUST_450_WORDHASH_DB3_CHILD", &db3.0)
        .env("PICARUST_450_WORDHASH_INDEX_CHILD", &index)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    let stderr = String::from_utf8_lossy(&kimenet.stderr);

    if !kimenet.status.success() {
        return Err(format!("a gyermekteszt hibával állt le: {stderr}"));
    }
    assert!(
        stderr.contains("Picasa-import: wordhash_kihagyott=1"),
        "{stderr}"
    );
    Ok(())
}
