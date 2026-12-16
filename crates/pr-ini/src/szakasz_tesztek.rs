//! Egy kép szakaszának átvitele két `.picasa.ini` között (#548).

use std::fs;
use std::path::PathBuf;

use crate::iras::{szakasz_atvitel, van_szakasz};

struct Mappak {
    gyoker: PathBuf,
    forras: PathBuf,
    cel: PathBuf,
}

impl Mappak {
    fn uj(nev: &str) -> std::io::Result<Self> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-ini-szakasz-{nev}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        let forras = gyoker.join("forrás mappa");
        let cel = gyoker.join("cél mappa");
        fs::create_dir_all(&forras)?;
        fs::create_dir_all(&cel)?;
        Ok(Self {
            forras: forras.join(".picasa.ini"),
            cel: cel.join(".picasa.ini"),
            gyoker,
        })
    }
}

impl Drop for Mappak {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.gyoker);
    }
}

#[test]
fn a_szakasz_atmegy_es_a_tobbi_sor_bajtra_megmarad() -> std::io::Result<()> {
    let m = Mappak::uj("bajtra")?;
    fs::write(
        &m.forras,
        "[Picasa]\r\nname=Nyaralás\r\n[a.jpg]\r\nstar=yes\r\ncaption=Tópart\r\nismeretlen=x\r\n[b.jpg]\nrotate=rotate(1)\r\n",
    )?;
    fs::write(
        &m.cel,
        "; megjegyzés\r\n[Picasa]\r\nname=Cél\r\n[c.jpg]\r\nstar=yes\r\n",
    )?;

    assert!(van_szakasz(&m.forras, "a.jpg")?);
    assert!(szakasz_atvitel(&m.forras, &m.cel, "a.jpg", "a.jpg").is_ok_and(|volt| volt));

    assert_eq!(
        fs::read_to_string(&m.forras)?,
        "[Picasa]\r\nname=Nyaralás\r\n[b.jpg]\nrotate=rotate(1)\r\n"
    );
    assert_eq!(
        fs::read_to_string(&m.cel)?,
        "; megjegyzés\r\n[Picasa]\r\nname=Cél\r\n[c.jpg]\r\nstar=yes\r\n[a.jpg]\r\nstar=yes\r\ncaption=Tópart\r\nismeretlen=x\r\n"
    );
    Ok(())
}

#[test]
fn uj_neven_a_fejlec_is_az_uj_nev() -> std::io::Result<()> {
    let m = Mappak::uj("atnevez")?;
    fs::write(&m.forras, "[a.jpg]\r\nstar=yes\r\n")?;
    fs::write(&m.cel, "[a.jpg]\r\ncaption=másik kép\r\n")?;

    assert!(szakasz_atvitel(&m.forras, &m.cel, "a.jpg", "a-1.jpg").is_ok_and(|volt| volt));

    assert_eq!(
        fs::read_to_string(&m.cel)?,
        "[a.jpg]\r\ncaption=másik kép\r\n[a-1.jpg]\r\nstar=yes\r\n"
    );
    assert_eq!(fs::read_to_string(&m.forras)?, "");
    Ok(())
}

#[test]
fn hianyzo_szakasznal_semmi_nem_irodik() -> std::io::Result<()> {
    let m = Mappak::uj("hianyzo")?;
    fs::write(&m.forras, "[b.jpg]\r\nstar=yes\r\n")?;

    assert!(!van_szakasz(&m.forras, "a.jpg")?);
    assert!(szakasz_atvitel(&m.forras, &m.cel, "a.jpg", "a.jpg").is_ok_and(|volt| !volt));

    assert!(!m.cel.exists(), "a célban nem keletkezhet üres ini");
    assert_eq!(fs::read_to_string(&m.forras)?, "[b.jpg]\r\nstar=yes\r\n");
    assert!(!m.forras.with_file_name(".picasa.ini.bak").exists());
    Ok(())
}

#[test]
fn a_cel_lezaratlan_utolso_sora_nem_ragad_az_uj_fejlechez() -> std::io::Result<()> {
    let m = Mappak::uj("lezaratlan")?;
    fs::write(&m.forras, "[a.jpg]\r\nstar=yes")?;
    fs::write(&m.cel, "[Picasa]\nname=Cél")?;

    assert!(szakasz_atvitel(&m.forras, &m.cel, "a.jpg", "a.jpg").is_ok_and(|volt| volt));

    assert_eq!(
        fs::read_to_string(&m.cel)?,
        "[Picasa]\nname=Cél\n[a.jpg]\r\nstar=yes"
    );
    Ok(())
}

#[test]
fn a_latin1_forras_ekezete_az_utf8_celban_is_olvashato() -> std::io::Result<()> {
    let m = Mappak::uj("latin1")?;
    fs::write(&m.forras, b"[a.jpg]\r\ncaption=\xc1rv\xedz\r\n")?;
    fs::write(&m.cel, "[Picasa]\r\nname=Őrség\r\n")?;

    assert!(szakasz_atvitel(&m.forras, &m.cel, "a.jpg", "a.jpg").is_ok_and(|volt| volt));

    assert_eq!(
        fs::read_to_string(&m.cel)?,
        "[Picasa]\r\nname=Őrség\r\n[a.jpg]\r\ncaption=Árvíz\r\n"
    );
    Ok(())
}
