use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};

use super::*;

/// A segédprogramos másolás Windowson: a fájllista a vágólapra kerül, a kivágás jelzésével.
#[test]
fn windowson_a_segedprogram_a_fajllistat_es_a_kivagast_is_felteszi() {
    let rendszer = rendszer_programjai();
    assert_eq!(rendszer.fajl_iras.len(), 1);
    let iras = rendszer.fajl_iras[0].argumentumok.join(" ");
    assert!(iras.contains("SetFileDropList"), "{iras}");
    assert!(iras.contains("Preferred DropEffect"), "{iras}");
    assert!(iras.contains("ut16:"), "{iras}");
    assert_eq!(rendszer.fajl_olvasas.len(), 1);
    let olvasas = rendszer.fajl_olvasas[0].tartalom.argumentumok.join(" ");
    assert!(olvasas.contains("GetFileDropList"), "{olvasas}");
    assert!(olvasas.contains("ut16:"), "{olvasas}");
    assert!(!rendszer.szoveg.is_empty());
    assert!(!rendszer.kep.is_empty());
    assert!(!rendszer.urites.is_empty());
    assert!(!rendszer.url_lista);
}

/// A nem UTF-8 fájlnév kódolt alakban megy át a segédprogram felé, és ugyanaz jön vissza.
#[test]
fn a_nem_utf8_fajlnev_oda_vissza_ugyanaz() {
    // páratlan jel a névben: UTF-8 szövegként nem írható le
    let egysegek: Vec<u16> = "C:\\kepek\\"
        .encode_utf16()
        .chain([0xD800])
        .chain(".jpg".encode_utf16())
        .collect();
    let ut = PathBuf::from(OsString::from_wide(&egysegek));
    assert!(ut.to_str().is_none());
    let sor = ut_sor(&ut, false);
    assert!(sor.starts_with("ut16:"), "{sor}");
    let (utak, vagas) = fajllista(&format!("cut\n{sor}"));
    assert!(vagas);
    assert_eq!(utak.len(), 1);
    let vissza: Vec<u16> = utak[0].as_os_str().encode_wide().collect();
    assert_eq!(vissza, egysegek);
}

/// A rendes név kódolás nélkül, olvasható alakban megy át.
#[test]
fn a_rendes_fajlnev_kodolas_nelkul_megy_at() {
    let ut = PathBuf::from("C:\\kepek\\Nyari kep.jpg");
    assert_eq!(ut_sor(&ut, false), "C:\\kepek\\Nyari kep.jpg");
    let (utak, vagas) = fajllista("copy\nC:\\kepek\\Nyari kep.jpg");
    assert!(!vagas);
    assert_eq!(utak, [ut]);
}
