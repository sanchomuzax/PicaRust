//! A db3-átvétel lemezes futtatója: egy írás mappánként, száraz futásnál nincs fájlérintés.

use std::fs;
use std::path::{Path, PathBuf};

use pr_ini::db3_atvetel::{AtvetelJelentes, Db3Arc, Db3Foto};
use pr_ini::db3_futtato::mappakat_atvesz;

struct Proba(PathBuf);

impl Proba {
    fn uj(nev: &str) -> Result<Self, String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs munkafa")?
            .join(".tmp")
            .join(format!("pr-ini-db3-{nev}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ut);
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for Proba {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn foto(nev: &str) -> Db3Foto {
    Db3Foto {
        nev: nev.to_owned(),
        kulcsszavak: vec!["tópart".to_owned()],
        szelesseg: Some(47.4979),
        hosszusag: Some(19.0402),
        arcok: vec![Db3Arc {
            rect: "1234567890abcdef".to_owned(),
            nev: "Kiss Anna".to_owned(),
        }],
        ..Db3Foto::default()
    }
}

#[test]
fn az_elso_futas_ir_a_masodik_csak_kihagyottat_szamol_es_nem_nyul_a_fajlhoz() -> Result<(), String>
{
    let proba = Proba::uj("ketto")?;
    let csoportok = vec![(proba.0.clone(), vec![foto("a.jpg"), foto("b.jpg")])];

    let elso = mappakat_atvesz(&csoportok).map_err(|h| h.to_string())?;
    assert_eq!(
        elso,
        AtvetelJelentes {
            mappak: 1,
            sorrend: 0,
            kulcsszo: 2,
            hely: 2,
            arc: 2,
            kihagyott: 0
        }
    );
    let ini = proba.0.join(".picasa.ini");
    let szoveg = fs::read_to_string(&ini).map_err(|h| h.to_string())?;
    assert!(szoveg.contains("keywords=tópart"), "{szoveg}");
    assert!(szoveg.contains("geotag=47.497900,19.040200"), "{szoveg}");
    assert!(szoveg.contains("frversion=1.5"), "{szoveg}");
    assert_eq!(szoveg.matches("[Contacts2]").count(), 1, "{szoveg}");

    let bajtok = fs::read(&ini).map_err(|h| h.to_string())?;
    let mtime = fs::metadata(&ini)
        .and_then(|m| m.modified())
        .map_err(|h| h.to_string())?;
    let masodik = mappakat_atvesz(&csoportok).map_err(|h| h.to_string())?;
    assert_eq!(
        masodik,
        AtvetelJelentes {
            kihagyott: 2,
            ..AtvetelJelentes::default()
        }
    );
    assert_eq!(fs::read(&ini).map_err(|h| h.to_string())?, bajtok);
    assert_eq!(
        fs::metadata(&ini)
            .and_then(|m| m.modified())
            .map_err(|h| h.to_string())?,
        mtime
    );
    Ok(())
}

#[test]
fn a_nem_letezo_mappat_nem_hozza_letre() -> Result<(), String> {
    let proba = Proba::uj("nincs")?;
    let nincs = proba.0.join("nincs-ilyen");

    let jelentes =
        mappakat_atvesz(&[(nincs.clone(), vec![foto("a.jpg")])]).map_err(|h| h.to_string())?;

    assert_eq!(jelentes, AtvetelJelentes::default());
    assert!(!nincs.exists());
    Ok(())
}

#[test]
fn a_meglevo_ini_vedett_ertekei_megmaradnak_es_biztonsagi_mentes_keszul() -> Result<(), String> {
    let proba = Proba::uj("meglevo")?;
    let ini = proba.0.join(".picasa.ini");
    fs::write(&ini, "[a.jpg]\r\nkeywords=regi\r\n").map_err(|h| h.to_string())?;

    let jelentes =
        mappakat_atvesz(&[(proba.0.clone(), vec![foto("a.jpg")])]).map_err(|h| h.to_string())?;

    assert_eq!(jelentes.mappak, 1);
    assert_eq!(
        (
            jelentes.kulcsszo,
            jelentes.hely,
            jelentes.arc,
            jelentes.kihagyott
        ),
        (0, 1, 1, 1)
    );
    let szoveg = fs::read_to_string(&ini).map_err(|h| h.to_string())?;
    assert!(szoveg.contains("keywords=regi"), "{szoveg}");
    assert!(!szoveg.contains("tópart"), "{szoveg}");
    assert_eq!(
        fs::read_to_string(proba.0.join(".picasa.ini.bak")).map_err(|h| h.to_string())?,
        "[a.jpg]\r\nkeywords=regi\r\n"
    );
    Ok(())
}
