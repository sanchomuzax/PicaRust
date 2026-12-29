//! A linkelt importálási célmappa OK-kori feloldása és mentése (#1100).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, SharedString};

use super::beallitasok_874_kornyezet::Kornyezet;
use super::beallitasok_felulet_tesztek::{
    kattint, varj_feltetelre, varj_ini_feltetelre, DialogGeometria,
};
use super::{bekot_kezelo_feloldoval, bekot_kezelo_valasztoval, CelFeloldo, MappaValaszto};
use crate::beallitas_tar;
// a hibasávot csak a linket használó próbák nézik; Windowson különben nem használt import lenne
#[cfg(unix)]
use crate::felulet_generalt::HibasavAllapot;
use crate::felulet_generalt::{AppWindow, BeallitasokAllapot, ImportalasAllapot};
use crate::menusor_felulet::{vegrehajt, Parancs};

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

/// A párbeszéd elfogadott célmezője.
fn elfogadott_cel(app: &AppWindow) -> SharedString {
    app.global::<BeallitasokAllapot>().get_import_cel()
}

/// A párbeszédben látszó célmező.
fn mezo(app: &AppWindow) -> SharedString {
    app.global::<BeallitasokAllapot>().get_p_import_cel()
}

fn mezobe(app: &AppWindow, ertek: SharedString) {
    app.global::<BeallitasokAllapot>().set_p_import_cel(ertek);
}

/// Az Importálás panel célja.
fn importalo_cel(app: &AppWindow) -> SharedString {
    app.global::<ImportalasAllapot>().get_cel_utvonal()
}

fn mentett(gyorstar: &Path) -> Option<String> {
    beallitas_tar::ertek(gyorstar, KULCS_CEL)
}

fn mentett_e(gyorstar: &Path, vart: &Path) -> bool {
    mentett(gyorstar).as_deref() == Some(vart.to_string_lossy().as_ref())
}

fn vart_alak(app: &AppWindow, gyorstar: &Path, vart: &Path) -> bool {
    elfogadott_cel(app) == szoveg(vart)
        && mezo(app) == szoveg(vart)
        && importalo_cel(app) == szoveg(vart)
        && figyelt_mappak(gyorstar).contains(&vart.to_path_buf())
}

/// Megvárja, hogy a `vart` cél mentve, a mezőkben, az importálóban és a figyeltek közt legyen.
fn varj_celra(p: &mut Kornyezet, mit: &str, vart: &Path) -> Result<(), String> {
    varj_ini_feltetelre(&p.gyorstar, mit, |ut| mentett_e(ut, vart))?;
    varj_feltetelre(
        mit,
        || p.kezelo.utem(&p.app),
        || vart_alak(&p.app, &p.gyorstar, vart),
    )
    .map_err(|hiba| {
        format!(
            "{hiba}; elfogadott={}, mező={}, importáló={}, figyelt={:?}",
            elfogadott_cel(&p.app),
            mezo(&p.app),
            importalo_cel(&p.app),
            figyelt_mappak(&p.gyorstar)
        )
    })
}

/// Frissen nyitott ablakban a `cel` kerül a mezőbe, majd OK.
fn ok_cellal(p: &mut Kornyezet, cel: SharedString) {
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    mezobe(&p.app, cel);
    kattint(&p.ablak, geo.ok());
}

/// Olyan feloldó, amely minden kérésnél megáll, amíg a próba engedélyt nem küld: így a két
/// OK, az újranyitás és a kilépés valódi átfedésben próbálható.
fn kapus_feloldo() -> (CelFeloldo, mpsc::Sender<()>) {
    let (engedj, engedely) = mpsc::channel::<()>();
    let engedely = Mutex::new(engedely);
    let feloldo: CelFeloldo = Arc::new(move |ut: &Path| {
        // az időkorlát csak a próba elakadása ellen van
        if let Ok(engedely) = engedely.lock() {
            let _ = engedely.recv_timeout(Duration::from_secs(20));
        }
        crate::munkasok::figyelt_gyokerek::feloldott_szoveg(ut)
    });
    (feloldo, engedj)
}

/// A célfeloldást kézi engedélyhez köti.
fn kapuzott(p: &mut Kornyezet, valaszto: MappaValaszto) -> mpsc::Sender<()> {
    let (feloldo, engedj) = kapus_feloldo();
    p.orzo = bekot_kezelo_feloldoval(&p.app, &p.kezelo, valaszto, feloldo);
    engedj
}

fn engedelyez(engedj: &mpsc::Sender<()>) -> Result<(), String> {
    engedj.send(()).map_err(|h| h.to_string())
}

/// A Tallózás mégse: a mező marad.
fn nincs_valasztas() -> MappaValaszto {
    Arc::new(|_| Ok(None))
}

/// A Tallózás mindig ezt a mappát adja.
fn allando_valaszto(ut: PathBuf) -> MappaValaszto {
    Arc::new(move |_| Ok(Some(ut.clone())))
}

/// A Tallózás addig vár, amíg a próba el nem küldi a választott mappát.
fn kapus_valaszto() -> (MappaValaszto, mpsc::Sender<PathBuf>) {
    let (kuld, fogad) = mpsc::channel::<PathBuf>();
    let fogad = Mutex::new(fogad);
    let valaszto: MappaValaszto = Arc::new(move |_| {
        fogad
            .lock()
            .map_err(|h| h.to_string())?
            .recv_timeout(Duration::from_secs(20))
            .map(Some)
            .map_err(|h| h.to_string())
    });
    (valaszto, kuld)
}

/// Az OK a `cel`-lal: a mentett érték, a mezők, az importáló célja és a figyelt mappák is a
/// régiek maradnak.
fn regi_marad(p: &mut Kornyezet, cel: SharedString) -> Result<(), String> {
    p.nyit();
    let regi = elfogadott_cel(&p.app);
    let importalo = importalo_cel(&p.app);
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    mezobe(&p.app, cel);
    kattint(&p.ablak, geo.ok());
    assert_eq!(
        importalo_cel(&p.app),
        importalo,
        "az importáló a feloldatlan célt kapta"
    );
    varj_feltetelre(
        "a régi cél marad",
        || p.kezelo.utem(&p.app),
        || elfogadott_cel(&p.app) == regi && mezo(&p.app) == regi,
    )?;
    p.porget(Duration::from_millis(500));
    assert_eq!(mentett(&p.gyorstar), None);
    assert_eq!(
        importalo_cel(&p.app),
        importalo,
        "sikertelen kérés után az importáló célja a régi"
    );
    assert!(
        figyelt_mappak(&p.gyorstar).is_empty(),
        "a sikertelen cél figyelésbe került"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_ok_a_linkelt_celmappat_feloldva_menti_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("link-mentes")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    ok_cellal(&mut p, szoveg(&link));
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    varj_celra(&mut p, "a feloldott cél mindenhol", &vart)?;
    assert!(!figyelt_mappak(&p.gyorstar).contains(&link));
    Ok(())
}

#[test]
fn a_nem_letezo_celmappa_helyett_a_regi_marad_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("nem-letezo")?;
    let hianyzo = p.munka.0.join("Hianyzo");
    regi_marad(&mut p, szoveg(&hianyzo))
}

#[test]
fn az_ures_cel_nem_mentodik_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("ures-cel")?;
    regi_marad(&mut p, SharedString::default())
}

#[cfg(unix)]
#[test]
fn a_torott_link_helyett_a_regi_marad_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("torott-link")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(p.munka.0.join("Hianyzo"), &link).map_err(|h| h.to_string())?;
    regi_marad(&mut p, szoveg(&link))
}

/// A nem UTF-8 nevű mappa csak Linuxon hozható létre.
#[cfg(target_os = "linux")]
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
    assert!(
        !sav.contains("tallózás"),
        "az OK jelzése tallózásról szól: {sav}"
    );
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
fn az_importalo_csak_a_sikeres_valasz_utan_kap_celt_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("importalo-var")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    let engedj = kapuzott(&mut p, nincs_valasztas());
    p.nyit();
    let elozo = importalo_cel(&p.app);
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    mezobe(&p.app, szoveg(&link));
    kattint(&p.ablak, geo.ok());
    assert_eq!(importalo_cel(&p.app), elozo, "az OK-kor már átíródott");
    p.porget(Duration::from_millis(200));
    assert_eq!(importalo_cel(&p.app), elozo, "válasz előtt átíródott");
    assert!(figyelt_mappak(&p.gyorstar).is_empty());
    engedelyez(&engedj)?;
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    varj_celra(&mut p, "a válasz utáni cél", &vart)
}

#[test]
fn a_kesoi_valasz_nem_kapcsolja_vissza_a_masodpeldanyt_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("masodpeldany")?;
    let cel = mappa(&p, "Valodi")?;
    let engedj = kapuzott(&mut p, nincs_valasztas());
    ok_cellal(&mut p, szoveg(&cel));
    // a második OK csak a jelölőt kapcsolja ki, az első cél még függőben van
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    p.app
        .global::<BeallitasokAllapot>()
        .set_p_masodpeldany(false);
    kattint(&p.ablak, geo.ok());
    let kizarva = |app: &AppWindow| app.global::<ImportalasAllapot>().get_masodpeldany_kizarva();
    assert!(!kizarva(&p.app), "az OK nem kapcsolta ki");
    engedelyez(&engedj)?;
    varj_celra(&mut p, "a késői válasz", &cel)?;
    assert!(
        !kizarva(&p.app),
        "a késői válasz visszakapcsolta a másodpéldány-szűrést"
    );
    Ok(())
}

#[test]
fn a_fuggo_cel_alatt_az_ujranyitas_olvasasa_nem_hozza_vissza_a_regit_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("regi-olvasas")?;
    let cel = mappa(&p, "Uj")?;
    let engedj = kapuzott(&mut p, nincs_valasztas());
    ok_cellal(&mut p, szoveg(&cel));
    // ütem nélkül nyit: a még régi ini-t látó olvasás és a feloldás válasza egyszerre vár
    vegrehajt(&p.app, Parancs::Beallitasok, &|| {});
    std::thread::sleep(Duration::from_millis(700));
    engedelyez(&engedj)?;
    std::thread::sleep(Duration::from_millis(700));
    p.porget(Duration::from_millis(300));
    assert_eq!(elfogadott_cel(&p.app), szoveg(&cel));
    assert_eq!(mezo(&p.app), szoveg(&cel));
    assert_eq!(importalo_cel(&p.app), szoveg(&cel));
    Ok(())
}

#[test]
fn az_ujranyitott_ablakban_valasztott_mappat_a_valasz_nem_irja_at_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("valasztott-mezo")?;
    let regi = mappa(&p, "Regi")?;
    let uj = mappa(&p, "Uj")?;
    let engedj = kapuzott(&mut p, allando_valaszto(regi.clone()));
    engedelyez(&engedj)?;
    ok_cellal(&mut p, szoveg(&regi));
    varj_celra(&mut p, "a kiinduló cél", &regi)?;
    ok_cellal(&mut p, szoveg(&uj));
    // az újranyitott ablak a függő célt mutatja, a felhasználó visszaválasztja a régit
    p.nyit();
    assert_eq!(mezo(&p.app), szoveg(&uj));
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    varj_feltetelre(
        "a tallózott mappa a mezőben",
        || p.kezelo.utem(&p.app),
        || mezo(&p.app) == szoveg(&regi),
    )?;
    engedelyez(&engedj)?;
    varj_feltetelre(
        "a válasz feldolgozása",
        || p.kezelo.utem(&p.app),
        || importalo_cel(&p.app) == szoveg(&uj) && figyelt_mappak(&p.gyorstar).contains(&uj),
    )?;
    assert_eq!(
        mezo(&p.app),
        szoveg(&regi),
        "a válasz átírta a felhasználó választását"
    );
    // a választás az OK-val érvényes is lesz
    kattint(&p.ablak, geo.ok());
    engedelyez(&engedj)?;
    varj_ini_feltetelre(&p.gyorstar, "a visszaválasztott cél", |ut| {
        mentett_e(ut, &regi)
    })?;
    varj_feltetelre(
        "a visszaválasztott cél az importálóban",
        || p.kezelo.utem(&p.app),
        || importalo_cel(&p.app) == szoveg(&regi),
    )
}

#[cfg(unix)]
#[test]
fn a_tallozas_utani_celvaltas_az_ok_kor_szamit_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("valtas")?;
    let elso = mappa(&p, "Valodi")?;
    let masodik = mappa(&p, "Valodi2")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&elso, &link).map_err(|h| h.to_string())?;
    p.orzo = bekot_kezelo_valasztoval(&p.app, &p.kezelo, allando_valaszto(link.clone()));
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    varj_feltetelre(
        "a tallózott cél a mezőben",
        || p.kezelo.utem(&p.app),
        || mezo(&p.app) == szoveg(&link),
    )?;
    fs::remove_file(&link).map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(&masodik, &link).map_err(|h| h.to_string())?;
    kattint(&p.ablak, geo.ok());
    let vart = fs::canonicalize(&masodik).map_err(|h| h.to_string())?;
    varj_celra(&mut p, "az új cél mindenhol", &vart)
}

#[cfg(unix)]
#[test]
fn a_keson_erkezo_linkelt_mappa_is_feloldva_mentodik_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("kesoi-link")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    let (valaszto, kuld) = kapus_valaszto();
    p.orzo = bekot_kezelo_valasztoval(&p.app, &p.kezelo, valaszto);
    p.nyit();
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    kattint(&p.ablak, geo.ok());
    kuld.send(link.clone()).map_err(|h| h.to_string())?;
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    varj_celra(&mut p, "a késői feloldott cél mindenhol", &vart)?;
    assert!(!figyelt_mappak(&p.gyorstar).contains(&link));
    Ok(())
}

#[test]
fn a_kesoi_sikertelen_tallozas_utan_a_regi_marad_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("kesoi-hibas")?;
    let hianyzo = p.munka.0.join("Hianyzo");
    let (valaszto, kuld) = kapus_valaszto();
    let engedj = kapuzott(&mut p, valaszto);
    p.nyit();
    let regi = elfogadott_cel(&p.app);
    let importalo = importalo_cel(&p.app);
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    kattint(&p.ablak, geo.tallozas());
    kattint(&p.ablak, geo.ok());
    kuld.send(hianyzo.clone()).map_err(|h| h.to_string())?;
    varj_feltetelre(
        "a késő választás megjött",
        || p.kezelo.utem(&p.app),
        || elfogadott_cel(&p.app) == szoveg(&hianyzo),
    )?;
    assert_eq!(
        importalo_cel(&p.app),
        importalo,
        "az importáló a feloldatlan célt kapta"
    );
    engedelyez(&engedj)?;
    varj_feltetelre(
        "a régi cél visszaáll",
        || p.kezelo.utem(&p.app),
        || elfogadott_cel(&p.app) == regi && mezo(&p.app) == regi,
    )?;
    p.porget(Duration::from_millis(300));
    assert_eq!(mentett(&p.gyorstar), None);
    assert_eq!(importalo_cel(&p.app), importalo);
    assert!(figyelt_mappak(&p.gyorstar).is_empty());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_ket_ok_atfedesben_sorban_ment_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("ket-ok")?;
    let elso = mappa(&p, "Valodi")?;
    let masodik = mappa(&p, "Valodi2")?;
    let link1 = p.munka.0.join("Link1");
    let link2 = p.munka.0.join("Link2");
    std::os::unix::fs::symlink(&elso, &link1).map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(&masodik, &link2).map_err(|h| h.to_string())?;
    let engedj = kapuzott(&mut p, nincs_valasztas());
    p.nyit();
    let elozo = importalo_cel(&p.app);
    ok_cellal(&mut p, szoveg(&link1));
    ok_cellal(&mut p, szoveg(&link2));
    // egyik kérés sem ért véget: a két OK valóban átfedte egymást
    assert_eq!(mentett(&p.gyorstar), None);
    assert_eq!(importalo_cel(&p.app), elozo);
    engedelyez(&engedj)?;
    engedelyez(&engedj)?;
    let vart = fs::canonicalize(&masodik).map_err(|h| h.to_string())?;
    varj_celra(&mut p, "a második cél mindenhol", &vart)
}

#[cfg(unix)]
#[test]
fn a_valasz_elott_visszavalasztott_regi_cel_marad_ervenyben_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("vissza")?;
    let regi = mappa(&p, "Regi")?;
    let masik = mappa(&p, "Masik")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&masik, &link).map_err(|h| h.to_string())?;
    let engedj = kapuzott(&mut p, nincs_valasztas());
    engedelyez(&engedj)?;
    ok_cellal(&mut p, szoveg(&regi));
    varj_celra(&mut p, "a kiinduló cél", &regi)?;
    ok_cellal(&mut p, szoveg(&link));
    assert_eq!(
        importalo_cel(&p.app),
        szoveg(&regi),
        "válasz előtt átíródott"
    );
    ok_cellal(&mut p, szoveg(&regi));
    engedelyez(&engedj)?;
    engedelyez(&engedj)?;
    // az első válasz a figyelt mappákról látszik, a második utána jön
    let feloldott = fs::canonicalize(&masik).map_err(|h| h.to_string())?;
    varj_feltetelre(
        "a köztes cél feldolgozása",
        || p.kezelo.utem(&p.app),
        || figyelt_mappak(&p.gyorstar).contains(&feloldott),
    )?;
    p.porget(Duration::from_millis(600));
    assert!(mentett_e(&p.gyorstar, &regi));
    assert_eq!(elfogadott_cel(&p.app), szoveg(&regi));
    assert_eq!(importalo_cel(&p.app), szoveg(&regi));
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_azonos_feloldott_cel_nem_kerul_figyelesbe_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("azonos-cel")?;
    let valodi = mappa(&p, "Valodi")?;
    let link = p.munka.0.join("Link");
    std::os::unix::fs::symlink(&valodi, &link).map_err(|h| h.to_string())?;
    ok_cellal(&mut p, szoveg(&valodi));
    let vart = fs::canonicalize(&valodi).map_err(|h| h.to_string())?;
    varj_celra(&mut p, "az első cél mindenhol", &vart)?;
    fs::remove_file(p.gyorstar.join("watchedfolders.txt")).map_err(|h| h.to_string())?;
    ok_cellal(&mut p, szoveg(&link));
    varj_feltetelre(
        "az azonos cél visszaáll",
        || p.kezelo.utem(&p.app),
        || elfogadott_cel(&p.app) == szoveg(&vart),
    )?;
    p.porget(Duration::from_millis(500));
    assert!(
        figyelt_mappak(&p.gyorstar).is_empty(),
        "az azonos feloldott cél újra figyelésbe került"
    );
    Ok(())
}

#[test]
fn a_fuggo_celmentest_a_kilepes_bevarja_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("kilepes")?;
    let cel = mappa(&p, "Valodi")?;
    p.nyit();
    // a késleltetés a megnyitás olvasása után áll sorba, az OK mentése elé
    if let Some(iro) = p.kezelo.oldalsav_kezelo.borrow().iro.clone() {
        iro.kesleltet(Duration::from_millis(600));
    }
    let geo = DialogGeometria::az_ablakban(&p.ablak);
    mezobe(&p.app, szoveg(&cel));
    kattint(&p.ablak, geo.ok());
    // az őrző eldobása a kilépés: a függő mentésnek be kell befejeződnie
    let uj = bekot_kezelo_valasztoval(&p.app, &p.kezelo, nincs_valasztas());
    drop(std::mem::replace(&mut p.orzo, uj));
    assert!(
        mentett_e(&p.gyorstar, &cel),
        "a függő cél mentése nem fejeződött be kilépéskor"
    );
    Ok(())
}

#[test]
fn a_kilepes_az_elakadt_celfeloldast_nem_varja_vegig_1100() -> Result<(), String> {
    let mut p = Kornyezet::uj("elakadt")?;
    let cel = mappa(&p, "Valodi")?;
    let engedj = kapuzott(&mut p, nincs_valasztas());
    ok_cellal(&mut p, szoveg(&cel));
    let uj = bekot_kezelo_valasztoval(&p.app, &p.kezelo, nincs_valasztas());
    let regi = std::mem::replace(&mut p.orzo, uj);
    let kezdet = Instant::now();
    drop(regi);
    let eltelt = kezdet.elapsed();
    assert!(
        eltelt >= Duration::from_secs(4) && eltelt < Duration::from_secs(12),
        "a kilépés várakozása: {eltelt:?}"
    );
    assert_eq!(mentett(&p.gyorstar), None);
    engedelyez(&engedj)
}
