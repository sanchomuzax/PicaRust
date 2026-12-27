//! A képaláírás mentése a PicasaPy `setCaption` útja szerint (#610): JPEG-nél IPTC, egyébként
//! `.picasa.ini`. Az elvárt bájtok és sorok a PicasaPy futásából valók
//! (`referencia/picasapy-kepalairas/meres.txt`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{csere_ujraprobalva, felirat_mentese, felirat_mentese_maijal};
use crate::kepernyokep::racs_tesztek::TesztMappa;

/// Fejlécében ép JPEG a PicasaPy író mintáiból (`pr-meta` `iras_tesztek.rs`).
const ALAP_JPEG: &[u8] = &[
    0xff, 0xd8, 0xff, 0xe0, 0, 4, b'A', b'B', 0xff, 0xe1, 0, 4, b'C', b'D', 0xff, 0xdb, 0, 3, b'Q',
    0xff, 0xda, 0, 2, b'k', b'e', b'p', 0xff, 0xd9,
];

fn mappa(nev: &str) -> Result<TesztMappa, String> {
    TesztMappa::uj(nev)
}

fn fajl(mappa: &Path, nev: &str, tartalom: &[u8]) -> Result<PathBuf, String> {
    let ut = mappa.join(nev);
    fs::write(&ut, tartalom).map_err(|h| h.to_string())?;
    Ok(ut)
}

/// Az ini szövege, a `backuphash` értéke nélkül.
fn ini(mappa: &Path) -> String {
    let szoveg = fs::read_to_string(mappa.join(".picasa.ini")).unwrap_or_default();
    szoveg
        .lines()
        .map(|sor| match sor.split_once("backuphash=") {
            Some(("", _)) => "backuphash=N",
            _ => sor,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn kepalairas_jpegnel_iptcbe_megy_az_iniben_csak_a_backuphash() -> Result<(), String> {
    let alap = mappa("610-jpeg")?;
    let ut = fajl(&alap.0, "a.jpg", ALAP_JPEG)?;
    felirat_mentese(&ut, "Árvíztűrő").map_err(|h| h.to_string())?;
    let bajtok = fs::read(&ut).map_err(|h| h.to_string())?;
    assert_eq!(
        Some(bajtok),
        pr_index::iptc::felirat_beirva(ALAP_JPEG, "Árvíztűrő")
    );
    assert_eq!(ini(&alap.0), "[a.jpg]\nbackuphash=N");

    felirat_mentese(&ut, "").map_err(|h| h.to_string())?;
    assert_eq!(fs::read(&ut).map_err(|h| h.to_string())?, ALAP_JPEG);
    assert_eq!(ini(&alap.0), "[a.jpg]\nbackuphash=N");
    Ok(())
}

#[test]
fn kepalairas_irasvedett_jpegnel_az_inibe_megy() -> Result<(), String> {
    let alap = mappa("610-vedett")?;
    let ut = fajl(&alap.0, "d.jpg", ALAP_JPEG)?;
    let mut jogok = fs::metadata(&ut).map_err(|h| h.to_string())?.permissions();
    jogok.set_readonly(true);
    fs::set_permissions(&ut, jogok).map_err(|h| h.to_string())?;
    felirat_mentese(&ut, "védett felirat").map_err(|h| h.to_string())?;
    assert_eq!(fs::read(&ut).map_err(|h| h.to_string())?, ALAP_JPEG);
    assert_eq!(
        ini(&alap.0),
        "[d.jpg]\ncaption=védett felirat\nbackuphash=N"
    );
    Ok(())
}

#[test]
fn kepalairas_png_nel_es_hibas_jpegnel_az_ini_kulcs_ir_es_torol() -> Result<(), String> {
    let alap = mappa("610-png")?;
    fajl(
        &alap.0,
        ".picasa.ini",
        "[c.png]\r\ncaption=Régi felirat\r\n[e.jpg]\r\nstar=yes\r\n".as_bytes(),
    )?;
    let png = fajl(&alap.0, "c.png", b"\x89PNG")?;
    felirat_mentese(&png, "PNG felirat").map_err(|h| h.to_string())?;
    assert_eq!(
        ini(&alap.0),
        "[c.png]\ncaption=PNG felirat\nbackuphash=N\n[e.jpg]\nstar=yes"
    );
    felirat_mentese(&png, "").map_err(|h| h.to_string())?;
    assert_eq!(ini(&alap.0), "[c.png]\nbackuphash=N\n[e.jpg]\nstar=yes");

    let hibas = fajl(&alap.0, "e.jpg", b"nem jpeg")?;
    felirat_mentese(&hibas, "ini felirat\r\nkét sorban").map_err(|h| h.to_string())?;
    assert_eq!(fs::read(&hibas).map_err(|h| h.to_string())?, b"nem jpeg");
    assert_eq!(
        ini(&alap.0),
        "[c.png]\nbackuphash=N\n[e.jpg]\nstar=yes\ncaption=ini felirat két sorban\nbackuphash=N"
    );
    Ok(())
}

/// A csere `hibas` darab `hiba` után sikerül; a visszaadott érték: hívások, várakozások (ms).
fn csere_proba(hibas: u32, hiba: io::ErrorKind) -> (io::Result<()>, u32, Vec<u128>) {
    let mut hivas = 0;
    let mut varakozasok = Vec::new();
    let eredmeny = csere_ujraprobalva(
        || {
            hivas += 1;
            if hivas <= hibas {
                Err(io::Error::from(hiba))
            } else {
                Ok(())
            }
        },
        |ido| varakozasok.push(ido.as_millis()),
    );
    (eredmeny, hivas, varakozasok)
}

#[test]
fn kepalairas_zarolt_cserenel_rovid_ujraprobalas() {
    // PicasaPy `_replace_temp`: négy újrapróba, 50 ms-os lépcsőben
    let (eredmeny, hivas, varakozasok) = csere_proba(2, io::ErrorKind::PermissionDenied);
    assert!(eredmeny.is_ok());
    assert_eq!((hivas, varakozasok), (3, vec![50, 100]));
}

#[test]
fn kepalairas_tartos_zarolasnal_ot_probalkozas_utan_hibat_ad() {
    let (eredmeny, hivas, varakozasok) = csere_proba(u32::MAX, io::ErrorKind::PermissionDenied);
    assert!(eredmeny.is_err());
    assert_eq!((hivas, varakozasok), (5, vec![50, 100, 150, 200]));
}

#[test]
fn kepalairas_nem_zarolasi_hibanal_nincs_ujraprobalas() {
    let (eredmeny, hivas, varakozasok) = csere_proba(u32::MAX, io::ErrorKind::NotFound);
    assert!(eredmeny.is_err());
    assert_eq!((hivas, varakozasok), (1, Vec::new()));
}

/// Valódi, dekódolható JPEG: ennek a feliratát az olvasó is elfogadja.
fn valodi_jpeg() -> Result<Vec<u8>, String> {
    let mut puffer = io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::new(8, 8))
        .write_to(&mut puffer, image::ImageFormat::Jpeg)
        .map_err(|h| h.to_string())?;
    Ok(puffer.into_inner())
}

/// A fájl módosítási idejét régire teszi, hogy egy későbbi írás látszódjon rajta.
fn regire_allit(ut: &Path) -> Result<std::time::SystemTime, String> {
    let regi = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let fajl = fs::OpenOptions::new()
        .write(true)
        .open(ut)
        .map_err(|h| h.to_string())?;
    fajl.set_times(fs::FileTimes::new().set_modified(regi))
        .map_err(|h| h.to_string())?;
    Ok(regi)
}

fn modositva(ut: &Path) -> Result<std::time::SystemTime, String> {
    fs::metadata(ut)
        .and_then(|adat| adat.modified())
        .map_err(|h| h.to_string())
}

#[test]
fn kepalairas_valtozatlan_szovegnel_sem_a_kepet_sem_az_init_nem_irja() -> Result<(), String> {
    // A PicasaPy 7027-es próbájának J5 pontja, bájtokkal és módosítási idővel.
    let alap = mappa("1026-valtozatlan")?;
    let ut = fajl(&alap.0, "a.jpg", &valodi_jpeg()?)?;
    felirat_mentese(&ut, "Nyaralás").map_err(|h| h.to_string())?;
    let kep_bajtok = fs::read(&ut).map_err(|h| h.to_string())?;
    let ini_ut = alap.0.join(".picasa.ini");
    let ini_bajtok = fs::read(&ini_ut).map_err(|h| h.to_string())?;
    let kep_regi = regire_allit(&ut)?;
    let ini_regi = regire_allit(&ini_ut)?;
    let _ = fs::remove_file(alap.0.join(".picasa.ini.bak"));

    felirat_mentese(&ut, "Nyaralás").map_err(|h| h.to_string())?;
    felirat_mentese(&ut, "  Nyaralás \n").map_err(|h| h.to_string())?;

    assert_eq!(fs::read(&ut).map_err(|h| h.to_string())?, kep_bajtok);
    assert_eq!(fs::read(&ini_ut).map_err(|h| h.to_string())?, ini_bajtok);
    assert_eq!(modositva(&ut)?, kep_regi, "a képfájl újra íródott");
    assert_eq!(modositva(&ini_ut)?, ini_regi, "az ini újra íródott");
    assert!(!alap.0.join(".picasa.ini.bak").exists());
    Ok(())
}

#[test]
fn kepalairas_felirat_nelkul_az_ures_szoveg_sem_ir() -> Result<(), String> {
    let alap = mappa("1026-ures")?;
    let ut = fajl(&alap.0, "a.jpg", &valodi_jpeg()?)?;
    let kep_regi = regire_allit(&ut)?;

    felirat_mentese(&ut, "").map_err(|h| h.to_string())?;
    felirat_mentese(&ut, "   ").map_err(|h| h.to_string())?;

    assert_eq!(fs::read(&ut).map_err(|h| h.to_string())?, valodi_jpeg()?);
    assert_eq!(modositva(&ut)?, kep_regi, "a képfájl újra íródott");
    assert!(!alap.0.join(".picasa.ini").exists());
    Ok(())
}

#[test]
fn kepalairas_ini_feliratnal_a_valtozatlan_szoveg_nem_ir_init() -> Result<(), String> {
    let alap = mappa("1026-ini")?;
    fajl(
        &alap.0,
        ".picasa.ini",
        "[c.png]\r\ncaption=PNG felirat\r\n".as_bytes(),
    )?;
    let png = fajl(&alap.0, "c.png", b"\x89PNG")?;
    let ini_ut = alap.0.join(".picasa.ini");
    let ini_bajtok = fs::read(&ini_ut).map_err(|h| h.to_string())?;
    let ini_regi = regire_allit(&ini_ut)?;

    felirat_mentese(&png, "  PNG felirat ").map_err(|h| h.to_string())?;

    assert_eq!(fs::read(&ini_ut).map_err(|h| h.to_string())?, ini_bajtok);
    assert_eq!(modositva(&ini_ut)?, ini_regi, "az ini újra íródott");
    assert!(!alap.0.join(".picasa.ini.bak").exists());
    Ok(())
}

#[test]
fn kepalairas_irasvedett_jpegnel_a_visszairt_szoveg_az_inibe_megy() -> Result<(), String> {
    // Írásvédett JPEG-nél az ini a cél: az A, B, A visszaírás nem veszhet el.
    let alap = mappa("1026-vedett-aba")?;
    let ut = fajl(&alap.0, "d.jpg", &valodi_jpeg()?)?;
    felirat_mentese(&ut, "Alma").map_err(|h| h.to_string())?;
    let mut jogok = fs::metadata(&ut).map_err(|h| h.to_string())?.permissions();
    jogok.set_readonly(true);
    fs::set_permissions(&ut, jogok).map_err(|h| h.to_string())?;

    felirat_mentese(&ut, "Béla").map_err(|h| h.to_string())?;
    assert_eq!(ini(&alap.0), "[d.jpg]\nbackuphash=N\ncaption=Béla");
    felirat_mentese(&ut, "Alma").map_err(|h| h.to_string())?;
    assert_eq!(ini(&alap.0), "[d.jpg]\nbackuphash=N\ncaption=Alma");
    let bajtok = fs::read(&ut).map_err(|h| h.to_string())?;
    assert_eq!(
        pr_index::iptc::olvas(&bajtok).felirat.as_deref(),
        Some("Alma")
    );
    Ok(())
}

#[test]
fn kepalairas_hibas_ini_mellett_is_iptcbe_ir() -> Result<(), String> {
    // Az ini helyén mappa áll: az IPTC íródik, az ini hibája nem marad csendben.
    let alap = mappa("1026-hibas-ini")?;
    fs::create_dir(alap.0.join(".picasa.ini")).map_err(|h| h.to_string())?;
    let ut = fajl(&alap.0, "a.jpg", &valodi_jpeg()?)?;

    let eredmeny = felirat_mentese(&ut, "Friss felirat");

    assert!(eredmeny.is_err());
    let bajtok = fs::read(&ut).map_err(|h| h.to_string())?;
    let felirat = pr_index::iptc::olvas(&bajtok).felirat;
    assert_eq!(felirat.as_deref(), Some("Friss felirat"));
    Ok(())
}

#[test]
fn kepalairas_atmeneti_olvasasi_hiba_utan_a_torles_sem_marad_el() -> Result<(), String> {
    // Ismeretlen mai feliratnál az üres szöveg sem egyezés, a törlés landol.
    let alap = mappa("1026-atmeneti-torles")?;
    fajl(
        &alap.0,
        ".picasa.ini",
        "[c.png]\r\ncaption=Régi felirat\r\n".as_bytes(),
    )?;
    let png = fajl(&alap.0, "c.png", b"\x89PNG")?;

    felirat_mentese_maijal(&png, "", |_, _, _| None).map_err(|h| h.to_string())?;

    assert_eq!(ini(&alap.0), "[c.png]\nbackuphash=N");
    Ok(())
}
