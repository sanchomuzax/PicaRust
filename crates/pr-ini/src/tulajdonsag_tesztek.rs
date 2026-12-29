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

const MEGLEVO: &str = "[Picasa]\r\nname=x\r\ndate=45485.000000\r\nusemusic=1\r\n\
                       music=/zene/regi.mp3\r\nlocation=Balaton\r\n";

#[test]
fn a_meglevo_mappa_mezoi_a_picasapy_alakjaban_irodnak() -> std::io::Result<()> {
    let ut = mappa("meglevo")?;
    fs::write(ut.join(".picasa.ini"), MEGLEVO)?;

    mappa_helyszin_ir(&ut, "Tihany")?;
    mappa_datum_ir(&ut, "2024-07-15")?;
    mappa_zene_ir(&ut, true, "/zene/uj.mp3")?;

    assert_eq!(
        fs::read_to_string(ut.join(".picasa.ini"))?,
        "[Picasa]\r\nname=x\r\ndate=45488.000000\r\nusemusic=1\r\n\
         music=/zene/uj.mp3\r\nlocation=Tihany\r\n"
    );
    assert!(
        ut.join(".picasa.ini.bak").is_file(),
        "a PicasaPy menti a régit"
    );
    fs::remove_dir_all(&ut)
}

#[test]
fn az_ures_ertek_es_a_kikapcsolt_zene_torli_a_kulcsot() -> std::io::Result<()> {
    let ut = mappa("torles")?;
    fs::write(ut.join(".picasa.ini"), MEGLEVO)?;

    mappa_helyszin_ir(&ut, "")?;
    mappa_datum_ir(&ut, "")?;
    mappa_zene_ir(&ut, false, "")?;

    assert_eq!(
        fs::read_to_string(ut.join(".picasa.ini"))?,
        "[Picasa]\r\nname=x\r\n"
    );
    fs::remove_dir_all(&ut)
}

#[test]
fn a_nev_csak_elteresnel_irodik() -> std::io::Result<()> {
    let ut = mappa("nev")?;
    fs::write(ut.join(".picasa.ini"), MEGLEVO)?;

    mappa_nevet_ir(&ut, "x")?;
    assert!(
        !ut.join(".picasa.ini.bak").exists(),
        "egyező névnél nincs írás"
    );

    mappa_nevet_ir(&ut, "y")?;
    let tartalom = fs::read_to_string(ut.join(".picasa.ini"))?;
    assert!(
        tartalom.starts_with("[Picasa]\r\nname=y\r\n"),
        "{tartalom:?}"
    );
    fs::remove_dir_all(&ut)
}

#[test]
fn ini_nelkul_a_torles_nem_hoz_letre_fajlt() -> std::io::Result<()> {
    let ut = mappa("nincs-ini")?;

    mappa_helyszin_ir(&ut, "")?;
    mappa_datum_ir(&ut, "")?;
    mappa_zene_ir(&ut, false, "")?;

    assert!(!ut.join(".picasa.ini").exists());
    fs::remove_dir_all(&ut)
}

/// A PicasaPy mappazene-próbái (#4448) valós fájlon: a zene
/// írása minden más ini-adatot megőriz, kikapcsoláskor a fájlnév marad,
/// a csupa szóköz fájlnév törli a régi zenét.
#[test]
fn a_mappa_zene_kikapcsolaskor_megmarad_ures_fajlnevnel_torlodik() -> std::io::Result<()> {
    let ut = mappa("zene")?;
    fs::write(
        ut.join(".picasa.ini"),
        "[Picasa]\r\ndescription=Nyári képek\r\n\r\n[kep.jpg]\r\ncaption=Naplemente\r\n",
    )?;

    mappa_zene_ir(&ut, true, "/zenek/tavasz.mp3")?;
    let tartalom = fs::read_to_string(ut.join(".picasa.ini"))?;
    assert!(tartalom.contains("usemusic=1\r\n"), "{tartalom:?}");
    assert!(
        tartalom.contains("music=/zenek/tavasz.mp3\r\n"),
        "{tartalom:?}"
    );
    assert!(tartalom.contains("description=Nyári képek"), "{tartalom:?}");
    assert!(tartalom.contains("caption=Naplemente"), "{tartalom:?}");

    mappa_zene_ir(&ut, false, "/zenek/tavasz.mp3")?;
    let tartalom = fs::read_to_string(ut.join(".picasa.ini"))?;
    assert!(!tartalom.contains("usemusic="), "{tartalom:?}");
    assert!(
        tartalom.contains("music=/zenek/tavasz.mp3\r\n"),
        "{tartalom:?}"
    );
    assert!(tartalom.contains("description=Nyári képek"), "{tartalom:?}");
    assert!(tartalom.contains("caption=Naplemente"), "{tartalom:?}");

    mappa_zene_ir(&ut, true, "  ")?;
    let tartalom = fs::read_to_string(ut.join(".picasa.ini"))?;
    assert!(tartalom.contains("usemusic=1\r\n"), "{tartalom:?}");
    assert!(
        !tartalom.lines().any(|sor| sor.starts_with("music=")),
        "{tartalom:?}"
    );
    assert!(tartalom.contains("description=Nyári képek"), "{tartalom:?}");
    assert!(tartalom.contains("caption=Naplemente"), "{tartalom:?}");
    fs::remove_dir_all(&ut)
}
