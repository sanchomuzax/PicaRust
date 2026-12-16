//! Az új mappa ini-mezőinek próbái (#548), ideiglenes mappán.

use std::fs;
use std::path::PathBuf;

use super::*;

fn mappa(nev: &str) -> std::io::Result<PathBuf> {
    let ut = std::env::temp_dir().join(format!("pr-ini-tulaj-{nev}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&ut);
    fs::create_dir_all(&ut)?;
    Ok(ut)
}

#[test]
fn a_datum_ole_napszamkent_a_tobbi_mezo_a_picasapy_sorrendjeben_kerul_be() -> std::io::Result<()> {
    let ut = mappa("mind")?;
    mappa_tulajdonsagok_ir(
        &ut,
        &MappaTulajdonsagok {
            datum: "2024-07-15".to_owned(),
            zene_be: true,
            zene: "zene.mp3".to_owned(),
            hely: "Tihany".to_owned(),
            leiras: "Nyári\nkirándulás".to_owned(),
        },
    )?;

    assert_eq!(
        fs::read_to_string(ut.join(".picasa.ini"))?,
        "[Picasa]\r\ndate=45488.000000\r\nusemusic=1\r\nmusic=zene.mp3\r\nlocation=Tihany\r\ndescription=Nyári kirándulás\r\n"
    );
    fs::remove_dir_all(&ut)
}

#[test]
fn minden_sortores_helyere_egy_szokoz_kerul() -> std::io::Result<()> {
    let ut = mappa("sortores")?;
    mappa_tulajdonsagok_ir(
        &ut,
        &MappaTulajdonsagok {
            leiras: "egy\r\nkettő\nhárom\rnégy".to_owned(),
            hely: "\r\n".to_owned(),
            ..MappaTulajdonsagok::default()
        },
    )?;

    assert_eq!(
        fs::read_to_string(ut.join(".picasa.ini"))?,
        "[Picasa]\r\ndescription=egy kettő három négy\r\n"
    );
    fs::remove_dir_all(&ut)
}

#[test]
fn ures_mezoknel_nem_keletkezik_ini() -> std::io::Result<()> {
    let ut = mappa("ures")?;
    mappa_tulajdonsagok_ir(
        &ut,
        &MappaTulajdonsagok {
            datum: "nem datum".to_owned(),
            hely: "   ".to_owned(),
            ..MappaTulajdonsagok::default()
        },
    )?;

    assert!(!ut.join(".picasa.ini").exists());
    fs::remove_dir_all(&ut)
}
