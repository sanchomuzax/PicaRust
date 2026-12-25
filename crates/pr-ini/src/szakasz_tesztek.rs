//! Egy kép szakaszának átvitele két `.picasa.ini` között (#548).

use std::fs;
use std::path::PathBuf;

use crate::iras::{
    kulon_szakaszok, szakasz_atvitel, szakasz_atvitel_vagy_semmi, van_szakasz, SzakaszHiba,
};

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
fn a_csak_betuben_eltero_nev_a_kep_sajat_szakasza_amig_nincs_kulon_szakasza() -> std::io::Result<()>
{
    let m = Mappak::uj("betu")?;
    fs::write(&m.forras, "[kep.jpg]\r\nstar=yes\r\n")?;
    assert!(!kulon_szakaszok(&m.forras, "kep.jpg", "Kep.jpg")?);
    fs::write(&m.forras, "[kep.jpg]\r\nstar=yes\r\n[Kep.jpg]\r\n")?;
    assert!(kulon_szakaszok(&m.forras, "kep.jpg", "Kep.jpg")?);
    assert!(!kulon_szakaszok(&m.forras, "kep.jpg", "nincs.jpg")?);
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

#[test]
fn celirasi_hibanal_a_forras_bajtra_megmarad_es_a_ket_hiba_uzenete_elter() -> std::io::Result<()> {
    let eredeti = "; megjegyzés\r\n[a.jpg]\r\nstar=yes\r\n[b.jpg]\nrotate=rotate(1)";
    // a cél ini-je helyén mappa áll: a célírás bukik el
    let cel_bukik = Mappak::uj("celiras")?;
    fs::write(&cel_bukik.forras, eredeti)?;
    fs::create_dir(&cel_bukik.cel)?;

    let elso = szakasz_atvitel(&cel_bukik.forras, &cel_bukik.cel, "a.jpg", "a.jpg");

    assert!(matches!(elso, Err(SzakaszHiba::CelIras(_))), "{elso:?}");
    assert_eq!(fs::read(&cel_bukik.forras)?, eredeti.as_bytes());

    // a forrás biztonsági mentése helyén mappa áll: a forrásból törlés bukik el
    let torles_bukik = Mappak::uj("forrastorles")?;
    fs::write(&torles_bukik.forras, eredeti)?;
    fs::create_dir(torles_bukik.forras.with_file_name(".picasa.ini.bak"))?;

    let masodik = szakasz_atvitel(&torles_bukik.forras, &torles_bukik.cel, "a.jpg", "a.jpg");

    assert!(
        matches!(masodik, Err(SzakaszHiba::ForrasTorles(_))),
        "{masodik:?}"
    );
    assert_eq!(fs::read(&torles_bukik.forras)?, eredeti.as_bytes());
    let (Err(elso), Err(masodik)) = (elso, masodik) else {
        return Err(std::io::Error::other("mindkettő hiba kellene"));
    };
    assert!(elso.to_string().starts_with("a célmappa"), "{elso}");
    assert!(
        masodik.to_string().starts_with("a forrásmappa"),
        "{masodik}"
    );
    Ok(())
}

#[test]
fn a_regi_picasa_ini_mindket_oldalon_valtozatlan_es_uj_picasa_ini_keszul() -> std::io::Result<()> {
    let m = Mappak::uj("regi")?;
    let forras_regi = m.forras.with_file_name("Picasa.ini");
    let cel_regi = m.cel.with_file_name("Picasa.ini");
    let forras_tartalom =
        "[Picasa]\r\nname=Forrás\r\n[a.jpg]\r\nstar=yes\r\n[b.jpg]\r\nrotate=rotate(1)\r\n";
    let cel_tartalom = "[Picasa]\r\nname=Cél\r\n[c.jpg]\r\nstar=yes\r\n";
    fs::write(&forras_regi, forras_tartalom)?;
    fs::write(&cel_regi, cel_tartalom)?;

    assert!(szakasz_atvitel(&m.forras, &m.cel, "a.jpg", "a.jpg").is_ok_and(|volt| volt));

    assert_eq!(
        fs::read_to_string(&m.forras)?,
        "[Picasa]\r\nname=Forrás\r\n[b.jpg]\r\nrotate=rotate(1)\r\n"
    );
    assert_eq!(
        fs::read_to_string(&m.cel)?,
        format!("{cel_tartalom}[a.jpg]\r\nstar=yes\r\n")
    );
    assert_eq!(fs::read_to_string(&forras_regi)?, forras_tartalom);
    assert_eq!(fs::read_to_string(&cel_regi)?, cel_tartalom);
    Ok(())
}

#[test]
fn az_atnevezett_szakasz_a_helyen_marad_es_a_bak_az_eredeti() -> std::io::Result<()> {
    let m = Mappak::uj("helyben")?;
    let eredeti = "[a.jpg]\r\nstar=yes\r\n[b.jpg]\r\nrotate=rotate(1)\r\n";
    fs::write(&m.forras, eredeti)?;
    assert!(szakasz_atvitel(&m.forras, &m.forras, "a.jpg", "nyár.jpg").is_ok_and(|volt| volt));
    assert_eq!(
        fs::read_to_string(&m.forras)?,
        "[nyár.jpg]\r\nstar=yes\r\n[b.jpg]\r\nrotate=rotate(1)\r\n"
    );
    assert_eq!(
        fs::read_to_string(m.forras.with_file_name(".picasa.ini.bak"))?,
        eredeti
    );
    // a cél néven álló másik szakasz ütközést jelez, nem esik ki csendben,
    // a kis- és nagybetűs alak is ütközik
    fs::write(&m.forras, eredeti)?;
    assert!(szakasz_atvitel(&m.forras, &m.forras, "a.jpg", "B.JPG").is_err());
    assert_eq!(fs::read_to_string(&m.forras)?, eredeti);
    // a megőrzött eredetik ini-jében a célnéven álló árva szakasz kiesik, az átnevezés megtörténik
    assert!(
        szakasz_atvitel_vagy_semmi(&m.forras, &m.forras, "a.jpg", "b.jpg").is_ok_and(|volt| volt)
    );
    assert_eq!(fs::read_to_string(&m.forras)?, "[b.jpg]\r\nstar=yes\r\n");
    // a saját szakasz kis- és nagybetűs átírása nem árva
    assert!(
        szakasz_atvitel_vagy_semmi(&m.forras, &m.forras, "b.jpg", "B.jpg").is_ok_and(|volt| volt)
    );
    assert_eq!(fs::read_to_string(&m.forras)?, "[B.jpg]\r\nstar=yes\r\n");
    Ok(())
}
