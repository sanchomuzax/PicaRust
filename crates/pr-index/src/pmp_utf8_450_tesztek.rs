use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{decode_with_warning, Utf8HibaTipus};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztFajl(PathBuf);

impl Drop for TesztFajl {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn fajl(kiterjesztes: &str) -> Result<TesztFajl, String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .join(".tmp");
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    Ok(TesztFajl(gyoker.join(format!(
        "pmp-450-utf8-{}-{sorszam}.{kiterjesztes}",
        std::process::id()
    ))))
}

fn oszlop_fejlec(tipus: u16, darab: u32) -> Vec<u8> {
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x3fcccccd_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&2_u32.to_le_bytes());
    adat.extend_from_slice(&tipus.to_le_bytes());
    adat.extend_from_slice(&0x1332_u16.to_le_bytes());
    adat.extend_from_slice(&darab.to_le_bytes());
    adat
}

#[test]
fn pmp_450_a_hibas_pmp_utf8_helyettesiteset_figyelmeztetes_kiseri() {
    let mut figyelmeztetesek = Vec::new();
    let szoveg = decode_with_warning(
        b"bad\xffvalue",
        Path::new("imagedata_caption.pmp"),
        Utf8HibaTipus::PmpErtek,
        |sor| figyelmeztetesek.push(sor.to_string()),
    );

    assert_eq!(szoveg, "bad�value");
    assert_eq!(figyelmeztetesek.len(), 1);
    assert!(figyelmeztetesek[0].contains("Nem UTF-8 érték"));
    assert!(figyelmeztetesek[0].contains("imagedata_caption.pmp"));
    assert!(figyelmeztetesek[0].contains("U+FFFD"));
    assert!(
        figyelmeztetesek[0].ends_with(r": b'bad\xffvalue'"),
        "{}",
        figyelmeztetesek[0]
    );
}

#[test]
fn pmp_450_a_hibas_thumbindex_utf8_helyettesiteset_figyelmeztetes_kiseri() {
    let mut figyelmeztetesek = Vec::new();
    let szoveg = decode_with_warning(
        b"bad\xffname",
        Path::new("thumbindex.db"),
        Utf8HibaTipus::ThumbindexNev,
        |sor| figyelmeztetesek.push(sor.to_string()),
    );

    assert_eq!(szoveg, "bad�name");
    assert_eq!(figyelmeztetesek.len(), 1);
    assert!(figyelmeztetesek[0].contains("Nem UTF-8 fájlnév"));
    assert!(figyelmeztetesek[0].contains("thumbindex.db"));
    assert!(figyelmeztetesek[0].contains("U+FFFD"));
    assert!(
        figyelmeztetesek[0].ends_with(r": b'bad\xffname'"),
        "{}",
        figyelmeztetesek[0]
    );
}

#[test]
fn pmp_450_a_naplozott_bajtok_a_python_bytes_repr_alakjat_kovetik() {
    let mut sor = String::new();
    decode_with_warning(
        b"a\"'\\\t\n\r\0\x7f\xc3 ",
        Path::new("thumbindex.db"),
        Utf8HibaTipus::ThumbindexNev,
        |uzenet| sor = uzenet.to_string(),
    );

    assert!(sor.ends_with(r#": b'a"\'\\\t\n\r\x00\x7f\xc3 '"#), "{sor}");
}

#[test]
fn pmp_450_utf8_oszlop_public_child() -> Result<(), String> {
    let Ok(path) = std::env::var("PICARUST_450_UTF8_OSZLOP_CHILD") else {
        return Ok(());
    };
    crate::pmp_column::read_pmp_column(Path::new(&path), Some("caption"))
        .map_err(|hiba| hiba.to_string())?;
    Ok(())
}

#[test]
fn pmp_450_a_pmp_oszlop_beolvasasa_tenylegesen_naplozza_a_utf8_figyelmeztetest(
) -> Result<(), String> {
    let fajl = fajl("pmp")?;
    let mut adat = oszlop_fejlec(0x00, 1);
    adat.extend_from_slice(b"bad\xffvalue\0");
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;

    let kimenet = Command::new(std::env::current_exe().map_err(|hiba| hiba.to_string())?)
        .arg("pmp_450_utf8_oszlop_public_child")
        .arg("--nocapture")
        .env("PICARUST_450_UTF8_OSZLOP_CHILD", &fajl.0)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    let stderr = String::from_utf8_lossy(&kimenet.stderr);

    if !kimenet.status.success() {
        return Err(format!("a gyermekteszt hibával állt le: {stderr}"));
    }
    assert!(stderr.contains("Nem UTF-8 érték"), "{stderr}");
    assert!(stderr.contains("U+FFFD"), "{stderr}");
    Ok(())
}

#[test]
fn pmp_450_thumbindex_utf8_public_child() -> Result<(), String> {
    let Ok(path) = std::env::var("PICARUST_450_UTF8_THUMBINDEX_CHILD") else {
        return Ok(());
    };
    crate::pmp_thumbindex::read_thumb_index(Path::new(&path)).map_err(|hiba| hiba.to_string())?;
    Ok(())
}

#[test]
fn pmp_450_a_thumbindex_beolvasasa_tenylegesen_naplozza_a_utf8_figyelmeztetest(
) -> Result<(), String> {
    let fajl = fajl("db")?;
    let mut adat = Vec::new();
    adat.extend_from_slice(&0x4046_6666_u32.to_le_bytes());
    adat.extend_from_slice(&1_u32.to_le_bytes());
    adat.extend_from_slice(b"bad\xfe");
    adat.push(0);
    adat.extend_from_slice(&[0; 26]);
    adat.extend_from_slice(&u32::MAX.to_le_bytes());
    fs::write(&fajl.0, adat).map_err(|hiba| hiba.to_string())?;

    let kimenet = Command::new(std::env::current_exe().map_err(|hiba| hiba.to_string())?)
        .arg("pmp_450_thumbindex_utf8_public_child")
        .arg("--nocapture")
        .env("PICARUST_450_UTF8_THUMBINDEX_CHILD", &fajl.0)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    let stderr = String::from_utf8_lossy(&kimenet.stderr);

    if !kimenet.status.success() {
        return Err(format!("a gyermekteszt hibával állt le: {stderr}"));
    }
    assert!(stderr.contains("Nem UTF-8 fájlnév"), "{stderr}");
    assert!(stderr.contains("U+FFFD"), "{stderr}");
    Ok(())
}
