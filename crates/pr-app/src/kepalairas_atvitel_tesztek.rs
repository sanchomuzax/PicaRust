//! A késve kiírt felirat átvitelének próbái (#922): szakaszonként olvassák vissza az ini-t.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;

use super::{felirat_atvitele, FeliratKoveto};
use crate::kepalairas_mentes::FeliratIro;
use crate::kepernyokep::racs_tesztek::TesztMappa;

/// Fejlécében ép JPEG, az IPTC-író elfogadja.
const JPEG: &[u8] = &[
    0xff, 0xd8, 0xff, 0xe0, 0, 4, b'A', b'B', 0xff, 0xe1, 0, 4, b'C', b'D', 0xff, 0xdb, 0, 3, b'Q',
    0xff, 0xda, 0, 2, b'k', b'e', b'p', 0xff, 0xd9,
];

/// Az átnevezés utáni állapot: az új néven áll a fájl, a régin nincs.
fn atnevezve(nev: &str, kit: &str, ini: &str) -> Result<(TesztMappa, PathBuf, PathBuf), String> {
    let mappa = TesztMappa::uj(nev)?;
    let regi = mappa.0.join(format!("regi.{kit}"));
    let uj = mappa.0.join(format!("uj.{kit}"));
    fs::write(&uj, JPEG).map_err(|hiba| hiba.to_string())?;
    fs::write(mappa.0.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
    Ok((mappa, regi, uj))
}

fn ertek(mappa: &Path, szakasz: &str, kulcs: &str) -> Option<String> {
    pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini"))
        .ok()?
        .section(szakasz)?
        .get(kulcs)
        .map(str::to_owned)
}

fn van_szakasz(mappa: &Path, szakasz: &str) -> bool {
    pr_ini::iras::van_szakasz(&mappa.join(".picasa.ini"), szakasz).unwrap_or(false)
}

fn atvisz(regi: &Path, uj: &Path, szoveg: &str) -> Result<(), String> {
    felirat_atvitele(regi, uj, szoveg).map_err(|hiba| hiba.to_string())
}

#[test]
fn foglalt_celnal_a_felirat_az_uj_szakaszba_kerul_a_tobbi_kulcs_a_regiben_marad(
) -> Result<(), String> {
    let (mappa, regi, uj) = atnevezve(
        "922-atvitel-foglalt",
        "png",
        "[regi.png]\ncaption=Új felirat\nbackuphash=1\nrotate=rotate(1)\n[uj.png]\nstar=yes\ncaption=Régi felirat\n",
    )?;
    atvisz(&regi, &uj, "Új felirat")?;
    let m = mappa.0.as_path();
    assert_eq!(ertek(m, "uj.png", "caption").as_deref(), Some("Új felirat"));
    assert_eq!(ertek(m, "uj.png", "star").as_deref(), Some("yes"));
    assert!(ertek(m, "uj.png", "backuphash").is_some());
    assert_eq!(ertek(m, "uj.png", "rotate"), None);
    assert_eq!(ertek(m, "regi.png", "rotate").as_deref(), Some("rotate(1)"));
    assert_eq!(ertek(m, "regi.png", "caption"), None);
    assert_eq!(ertek(m, "regi.png", "backuphash"), None);
    Ok(())
}

#[test]
fn nem_foglalt_celnal_az_egesz_szakasz_atkerul() -> Result<(), String> {
    let (mappa, regi, uj) = atnevezve(
        "922-atvitel-szabad",
        "png",
        "[regi.png]\ncaption=Felirat\nbackuphash=1\nrotate=rotate(1)\n",
    )?;
    atvisz(&regi, &uj, "Felirat")?;
    let m = mappa.0.as_path();
    assert_eq!(ertek(m, "uj.png", "caption").as_deref(), Some("Felirat"));
    assert_eq!(ertek(m, "uj.png", "rotate").as_deref(), Some("rotate(1)"));
    assert!(!van_szakasz(m, "regi.png"));
    Ok(())
}

#[test]
fn a_felirat_torlese_az_uj_szakaszbol_is_torol() -> Result<(), String> {
    let (mappa, regi, uj) = atnevezve(
        "922-atvitel-torles",
        "png",
        "[regi.png]\nbackuphash=1\n[uj.png]\nstar=yes\ncaption=Régi felirat\n",
    )?;
    atvisz(&regi, &uj, "")?;
    let m = mappa.0.as_path();
    assert_eq!(ertek(m, "uj.png", "caption"), None);
    assert_eq!(ertek(m, "uj.png", "star").as_deref(), Some("yes"));
    // az üresen maradt szakasz eltűnik, különben a visszanevezést elutasítaná a program
    assert!(!van_szakasz(m, "regi.png"));
    Ok(())
}

#[test]
fn kepbe_irt_felirat_mellett_az_uj_szakasz_felirata_megmarad() -> Result<(), String> {
    let (mappa, regi, uj) = atnevezve(
        "922-atvitel-iptc",
        "jpg",
        "[regi.jpg]\nrotate=rotate(1)\n[uj.jpg]\ncaption=Megmaradó\n",
    )?;
    atvisz(&regi, &uj, "Képbe írt")?;
    let m = mappa.0.as_path();
    assert_eq!(ertek(m, "uj.jpg", "caption").as_deref(), Some("Megmaradó"));
    assert_eq!(ertek(m, "regi.jpg", "rotate").as_deref(), Some("rotate(1)"));
    let bajtok = fs::read(&uj).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        Some(bajtok),
        pr_index::iptc::felirat_beirva(JPEG, "Képbe írt")
    );
    Ok(())
}

#[test]
fn a_regi_neven_allo_masik_kep_szakasza_marad() -> Result<(), String> {
    let (mappa, regi, uj) = atnevezve(
        "922-atvitel-masik",
        "png",
        "[regi.png]\ncaption=Másik képé\n[uj.png]\nstar=yes\n",
    )?;
    fs::write(&regi, JPEG).map_err(|hiba| hiba.to_string())?;
    atvisz(&regi, &uj, "Felirat")?;
    let m = mappa.0.as_path();
    assert_eq!(
        ertek(m, "regi.png", "caption").as_deref(),
        Some("Másik képé")
    );
    assert_eq!(ertek(m, "uj.png", "caption").as_deref(), Some("Felirat"));
    Ok(())
}

#[test]
fn nem_irhato_ininel_hiba_jon_vissza() -> Result<(), String> {
    let mappa = TesztMappa::uj("922-atvitel-hiba")?;
    let uj = mappa.0.join("uj.png");
    fs::write(&uj, JPEG).map_err(|hiba| hiba.to_string())?;
    // az ini helyén mappa áll: a kiírás nem sikerülhet
    fs::create_dir(mappa.0.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert!(felirat_atvitele(&mappa.0.join("regi.png"), &uj, "Felirat").is_err());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_nem_utf8_nevu_kepnel_hiba_jon_es_az_ini_marad() -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let mappa = TesztMappa::uj("922-atvitel-nem-utf8")?;
    let eredeti = "[regi.jpg]\ncaption=Felirat\n";
    fs::write(mappa.0.join(".picasa.ini"), eredeti).map_err(|hiba| hiba.to_string())?;
    let uj = mappa.0.join(std::ffi::OsStr::from_bytes(b"rossz-\xff.jpg"));
    fs::write(&uj, JPEG).map_err(|hiba| hiba.to_string())?;
    assert!(felirat_atvitele(&mappa.0.join("regi.jpg"), &uj, "Felirat").is_err());
    let utana = fs::read_to_string(mappa.0.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    assert_eq!(utana, eredeti);
    Ok(())
}

/// Késve, a régi néven kiírt felirat, követővel és író szállal. Az író eldobása megvárja a
/// sorát, így utána a lemez végleges.
struct Keses {
    mappa: TesztMappa,
    regi: PathBuf,
    uj: PathBuf,
    koveto: FeliratKoveto,
    iro: Rc<FeliratIro>,
}

fn keses(nev: &str) -> Result<Keses, String> {
    let (mappa, regi, uj) = atnevezve(
        nev,
        "png",
        "[regi.png]\ncaption=Késő\nbackuphash=1\n[uj.png]\nstar=yes\n",
    )?;
    let (ki, _be) = mpsc::channel();
    let iro = Rc::new(FeliratIro::indit(ki));
    let mut koveto = FeliratKoveto::default();
    koveto.iro_beallit(Rc::downgrade(&iro));
    Ok(Keses {
        mappa,
        regi,
        uj,
        koveto,
        iro,
    })
}

fn atment(mappa: &Path) {
    assert_eq!(ertek(mappa, "uj.png", "caption").as_deref(), Some("Késő"));
    assert_eq!(ertek(mappa, "uj.png", "star").as_deref(), Some("yes"));
    assert!(!van_szakasz(mappa, "regi.png"));
}

fn maradt(mappa: &Path) {
    assert_eq!(ertek(mappa, "regi.png", "caption").as_deref(), Some("Késő"));
    assert_eq!(ertek(mappa, "uj.png", "caption"), None);
}

#[test]
fn a_mentes_eredmenye_a_parbeszed_eredmenye_elott_is_atvisz() -> Result<(), String> {
    let mut k = keses("922-koveto-mentes-elobb")?;
    k.koveto.atnevezes_indul(std::slice::from_ref(&k.regi));
    k.koveto.mentes_lefutott(&k.regi, "Késő", true, &[]);
    k.koveto.atnevezes_kesz(&[(k.regi.clone(), k.uj.clone())]);
    drop(k.iro);
    atment(&k.mappa.0);
    Ok(())
}

#[test]
fn a_parbeszed_eredmenye_utan_erkezo_mentes_is_atvisz() -> Result<(), String> {
    let mut k = keses("922-koveto-atnevezes-elobb")?;
    k.koveto.atnevezes_indul(std::slice::from_ref(&k.regi));
    k.koveto.atnevezes_kesz(&[(k.regi.clone(), k.uj.clone())]);
    k.koveto.mentes_lefutott(&k.regi, "Késő", true, &[]);
    drop(k.iro);
    atment(&k.mappa.0);
    Ok(())
}

#[test]
fn sajat_parbeszed_nelkul_az_eltunt_kep_felirata_nem_kerul_at() -> Result<(), String> {
    let mut k = keses("922-koveto-kulso")?;
    let kulso = [(k.regi.clone(), k.uj.clone())];
    k.koveto.mentes_lefutott(&k.regi, "Késő", true, &kulso);
    k.koveto.mentes_lefutott(&k.regi, "Késő", true, &[]);
    // egy későbbi saját átnevezés sem kapja fel
    k.koveto.atnevezes_kesz(&kulso);
    drop(k.iro);
    maradt(&k.mappa.0);
    Ok(())
}

#[test]
fn a_keresekor_mar_latott_atnevezes_nem_visz_at() -> Result<(), String> {
    let mut k = keses("922-koveto-latott")?;
    let parok = [(k.regi.clone(), k.uj.clone())];
    k.koveto.atnevezes_kesz(&parok);
    // a mentés kérésekor a lista már az új nevet mutatta: a régi néven másik kép volt
    k.koveto.mentes_lefutott(&k.regi, "Késő", true, &parok);
    drop(k.iro);
    maradt(&k.mappa.0);
    Ok(())
}

#[test]
fn a_korabbi_parbeszedbol_maradt_mentes_nem_kerul_at() -> Result<(), String> {
    let mut k = keses("922-koveto-elavult")?;
    // Mégse-vel zárt párbeszéd alatt érkező eredmény, majd új párbeszéd ugyanarra az útvonalra
    k.koveto.atnevezes_indul(std::slice::from_ref(&k.regi));
    k.koveto.mentes_lefutott(&k.regi, "Késő", true, &[]);
    k.koveto.atnevezes_indul(std::slice::from_ref(&k.regi));
    k.koveto.atnevezes_kesz(&[(k.regi.clone(), k.uj.clone())]);
    drop(k.iro);
    maradt(&k.mappa.0);
    Ok(())
}
