//! A linkelt importálási célmappa OK-kori feloldása és mentése (#1100).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use slint::{ComponentHandle, SharedString};

use super::beallitasok_874_kornyezet::Kornyezet;
use super::beallitasok_felulet_tesztek::{
    kattint, varj_feltetelre, varj_ini_feltetelre, DialogGeometria,
};
use super::bekot_kezelo_valasztoval;
use crate::beallitas_tar;
use crate::felulet_generalt::{BeallitasokAllapot, HibasavAllapot, ImportalasAllapot};

const KULCS_CEL: &str = "import/defaultdestination";

fn mappa(p: &Kornyezet, nev: &str) -> Result<PathBuf, String> {
    let ut = p.munka.0.join(nev);
    fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
    Ok(ut)
}

fn szoveg(ut: &Path) -> SharedString {
    ut.to_string_lossy().into_owned().into()
}

fn figyelt_mappak(gyorstar: &Path) -> Vec<PathBuf> {
    fs::read(gyorstar.join("watchedfolders.txt"))
        .ok()
        .and_then(|bajtok| pr_scan::watched::read_watched_folders(&bajtok).ok())
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect()
}

fn vart_alak(app: &crate::felulet_generalt::AppWindow, gyorstar: &Path, vart: &Path) -> bool {
    let b = app.global::<BeallitasokAllapot>();
    b.get_import_cel() == szoveg(vart)
        && b.get_p_import_cel() == szoveg(vart)
        && app.global::<ImportalasAllapot>().get_cel_utvonal() == szoveg(vart)
        && figyelt_mappak(&p.gyorstar).contains(&vart.to_path_buf())
}

fn regi_marad(p: &mut Kornyezet, cel: SharedString) -> Result<(), String> {
    let regi = p
        .app
        .global::<BeallitasokAllapot>()
        .get_import_cel()
        .to_string();
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    p.app.global::<BeallitasokAllapot>().set_p_import_cel(cel);
    kattint(&p.ablak, geo.ok());
    varj_feltetelre(
        "a régi cél marad",
        || p.kezelo.utem(&p.app),
        || {
            let b = p.app.global::<BeallitasokAllapot>();
            b.get_import_cel().as_str() == regi && b.get_p_import_cel().as_str() == regi
        },
    )?;
    assert_eq!(beallitas_tar::ertek(&p.gyorstar, KULCS_CEL), None);
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_ok_a_linkelt_celmappat_feloldva_menti_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("link-mentes")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    p.app
        .global::<BeallitasokAllapot>()
        .set_p_import_cel(szoveg(&link));
    kattint(&p.ablak, geo.ok());
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    varj_ini_feltetelre(&p.gyorstar, "a feloldott cél mentése", |ut| {
        beallitas_tar::ertek(ut, KULCS_CEL).as_deref() == Some(vart.to_string_lossy().as_ref())
    })?;
    varj_feltetelre(
        "a feloldott cél mindenhol",
        || p.kezelo.utem(&p.app),
        || vart_alak(&p.app, &p.gyorstar, &vart),
    )?;
    assert!(!figyelt_mappak(&p.gyorstar).contains(&link));
    Ok(())
}

#[test]
fn a_nem_letezo_celmappa_helyett_a_regi_marad_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("nem-letezo")?;
    let hianyzo = p.munka.0.join("Hianyzo");
    regi_marad(&mut p, szoveg(&hianyzo))
}

#[cfg(unix)]
#[test]
fn a_torott_link_helyett_a_regi_marad_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("torott-link")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(p.munka.0.join("Hianyzo"), &link).map_err(|h| h.to_string())?;
    regi_marad(&mut p, szoveg(&link))
}

#[cfg(unix)]
#[test]
fn a_nem_utf8_cel_nem_torzul_1100() -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let mut p = Kornyezet::uj("nem-utf8")?;
    let rossz = p.munka.0.join(std::ffi::OsStr::from_bytes(b"Rossz\xff"));
    fs::create_dir_all(&rossz).map_err(|h| h.to_string())?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&rossz, &link).map_err(|h| h.to_string())?;
    regi_marad(&mut p, szoveg(&link))?;
    let sav = p.app.global::<HibasavAllapot>().get_szoveg().to_string();
    assert!(sav.contains("nem menthető"), "jelzés: {sav}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_sortoreses_feloldott_cel_nem_mentodik_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("sortores")?;
    let rossz = mappa(&p, "Rossz\nNev")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&rossz, &link).map_err(|h| h.to_string())?;
    regi_marad(&mut p, szoveg(&link))?;
    let sav = p.app.global::<HibasavAllapot>().get_szoveg().to_string();
    assert!(sav.contains("sortörést"), "jelzés: {sav}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_tallozas_utani_celvaltas_az_ok_kor_szamit_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("valtas")?;
    let elso = mappa(&p, "Valodi")?;
    let masodik = mappa(&p, "Valodi2")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&elso, &link).map_err(|h| h.to_string())?;
    let valasztott = link.clone();
    p.orzo = bekot_kezelo_valasztoval(
        &p.app,
        &p.kezelo,
        Arc::new(move |_| Ok(Some(valasztott.clone()))),
    );
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    varj_feltetelre(
        "a tallózott cél a mezőben",
        || p.kezelo.utem(&p.app),
        || p.app.global::<BeallitasokAllapot>().get_p_import_cel() == szoveg(&link),
    )?;
    fs::remove_file(&link).map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(&masodik, &link).map_err(|h| h.to_string())?;
    kattint(&p.ablak, geo.ok());
    let vart = fs::canonicalize(&masodik).map_err(|h| h.to_string())?;
    varj_ini_feltetelre(&p.gyorstar, "az új cél mentése", |ut| {
        beallitas_tar::ertek(ut, KULCS_CEL).as_deref() == Some(vart.to_string_lossy().as_ref())
    })?;
    varj_feltetelre(
        "az új cél mindenhol",
        || p.kezelo.utem(&p.app),
        || vart_alak(&p.app, &p.gyorstar, &vart),
    )
}

#[cfg(unix)]
#[test]
fn a_keson_erkezo_linkelt_mappa_is_feloldva_mentodik_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("kesoi-link")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    let (kuld, fogad) = mpsc::channel::<PathBuf>();
    let fogad = Mutex::new(fogad);
    p.orzo = bekot_kezelo_valasztoval(
        &p.app,
        &p.kezelo,
        Arc::new(move |_| {
            fogad
                .lock()
                .map_err(|h| h.to_string())?
                .recv_timeout(Duration::from_secs(20))
                .map(Some)
                .map_err(|h| h.to_string())
        }),
    );
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    kattint(&p.ablak, geo.ok());
    kuld.send(link.clone()).map_err(|h| h.to_string())?;
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    varj_ini_feltetelre(&p.gyorstar, "a késői feloldott cél mentése", |ut| {
        beallitas_tar::ertek(ut, KULCS_CEL).as_deref() == Some(vart.to_string_lossy().as_ref())
    })?;
    varj_feltetelre(
        "a késői feloldott cél mindenhol",
        || p.kezelo.utem(&p.app),
        || vart_alak(&p.app, &p.gyorstar, &vart),
    )?;
    assert!(!figyelt_mappak(&p.gyorstar).contains(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_ket_ok_sorban_ment_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("ket-ok")?;
    let elso = mappa(&p, "Valodi")?;
    let masodik = mappa(&p, "Valodi2")?;
    let link1 = p.munka.0.join("Link1");
    let link2 = p.munka.0.join("Link2");
    std::os::unix::fs::symlink(&elso, &link1).map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(&masodik, &link2).map_err(|h| h.to_string())?;
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    p.nyit();
    p.app
        .global::<BeallitasokAllapot>()
        .set_p_import_cel(szoveg(&link1));
    kattint(&p.ablak, geo.ok());
    p.nyit();
    p.app
        .global::<BeallitasokAllapot>()
        .set_p_import_cel(szoveg(&link2));
    kattint(&p.ablak, geo.ok());
    let vart = fs::canonicalize(&masodik).map_err(|h| h.to_string())?;
    varj_ini_feltetelre(&p.gyorstar, "a második cél mentése", |ut| {
        beallitas_tar::ertek(ut, KULCS_CEL).as_deref() == Some(vart.to_string_lossy().as_ref())
    })?;
    varj_feltetelre(
        "a második cél mindenhol",
        || p.kezelo.utem(&p.app),
        || vart_alak(&p.app, &p.gyorstar, &vart),
    )
}

#[cfg(unix)]
#[test]
fn az_azonos_feloldott_cel_nem_kerul_figyelesbe_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("azonos-cel")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    p.nyit();
    p.app
        .global::<BeallitasokAllapot>()
        .set_p_import_cel(szoveg(&valodi));
    kattint(&p.ablak, geo.ok());
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    varj_feltetelre(
        "az első cél mindenhol",
        || p.kezelo.utem(&p.app),
        || vart_alak(&p.app, &p.gyorstar, &vart),
    )?;
    fs::remove_file(p.gyorstar.join("watchedfolders.txt")).map_err(|h| h.to_string())?;
    p.nyit();
    p.app
        .global::<BeallitasokAllapot>()
        .set_p_import_cel(szoveg(&link));
    kattint(&p.ablak, geo.ok());
    varj_feltetelre(
        "az azonos cél visszaáll",
        || p.kezelo.utem(&p.app),
        || p.app.global::<BeallitasokAllapot>().get_import_cel() == szoveg(&vart),
    )?;
    p.porget(Duration::from_millis(500));
    assert!(
        figyelt_mappak(&p.gyorstar).is_empty(),
        "az azonos feloldott cél újra figyelésbe került"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_fuggo_celmentest_a_kilepes_bevarja_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("kilepes")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    if let Some(iro) = p.kezelo.oldalsav_kezelo.borrow().iro.clone() {
        iro.kesleltet(Duration::from_millis(600));
    }
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    p.app
        .global::<BeallitasokAllapot>()
        .set_p_import_cel(szoveg(&link));
    kattint(&p.ablak, geo.ok());
    // az őrző eldobása a kilépés: a függő mentésnek be kell befejeződnie
    drop(std::mem::replace(
        &mut p.orzo,
        bekot_kezelo_valasztoval(&p.app, &p.kezelo, Arc::new(|_| Ok(None))),
    ));
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    assert_eq!(
        beallitas_tar::ertek(&p.gyorstar, KULCS_CEL).as_deref(),
        Some(vart.to_string_lossy().as_ref()),
        "a függő cél mentése nem fejeződött be kilépéskor"
    );
    Ok(())
}
