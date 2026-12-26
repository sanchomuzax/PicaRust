//! A 702-es Windows formátum- és nézőkijelölési maradékpróbái.

use super::*;
use crate::athelyezes::tesztek::{ir, Tar};
use crate::felulet::racs_tesztek::Proba;
use crate::racsmodell::Allapot;
use slint::platform::Key;
use slint::ComponentHandle;
use std::time::Duration;

#[test]
fn windows_minta_megtartja_a_neveket_es_a_picasapy_masodperc_szabalyt() {
    for (minta, datum, vart) in [
        ("dd-MMM-yy", true, "dd-MMM-yyyy"),
        ("ddd, MMMM d, yy", true, "ddd, MMMM d, yyyy"),
        ("H'h'mm", false, "H'h'mm'ss"),
        ("H:mm", false, "H:mm:ss"),
    ] {
        assert_eq!(
            datum::windows_minta(minta, datum, ".", ":").as_deref(),
            Some(vart),
            "{minta}"
        );
    }
}

#[test]
fn windows_minta_kezel_aposztrofokat_es_elutasitja_a_hibasat() {
    for (minta, vart) in [
        (r"H\'h\'mm", "H''h''mm'ss"),
        ("H''mm", "H''mm'ss"),
        ("H' \" 'mm", "H' \" 'mm'ss"),
    ] {
        assert_eq!(
            datum::windows_minta(minta, false, ".", ":").as_deref(),
            Some(vart),
            "{minta}"
        );
    }
    for (minta, datum) in [("dd-QQQ-yyyy", true), ("H'mm", false), ("H\\", false)] {
        assert_eq!(
            datum::windows_minta(minta, datum, ".", ":"),
            None,
            "{minta}"
        );
    }
}

#[test]
fn windows_rovid_neves_mintaja_helyi_neveket_ir_ki() -> Result<(), String> {
    let honap_rovid = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .map(str::to_owned)
    .to_vec();
    let honap_hosszu = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ]
    .map(str::to_owned)
    .to_vec();
    let hetnap_rovid = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
        .map(str::to_owned)
        .to_vec();
    let hetnap_hosszu = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ]
    .map(str::to_owned)
    .to_vec();
    let beallitas = |datum: &str| {
        datum::windows_beallitas(datum::WindowsMinta {
            datum: datum.to_owned(),
            ido: "H:mm".to_owned(),
            datum_elvalaszto: "-".to_owned(),
            ido_elvalaszto: ".".to_owned(),
            delelott: "AM".to_owned(),
            delutan: "PM".to_owned(),
            honap_rovid: honap_rovid.clone(),
            honap_hosszu: honap_hosszu.clone(),
            honap_rovid_ragozott: vec![],
            honap_hosszu_ragozott: vec![],
            hetnap_rovid: hetnap_rovid.clone(),
            hetnap_hosszu: hetnap_hosszu.clone(),
        })
        .ok_or_else(|| "a dátum- és időminta olvashatatlan".to_owned())
    };
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas("dd-MMM-yy")?),
        "01-Aug-2004 14.30.45"
    );
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &beallitas("ddd, MMMM d, yy")?),
        "Sun, August 1, 2004 14.30.45"
    );
    Ok(())
}

#[test]
fn hibas_ido_csak_a_ervenyes_datumot_adja_vissza() {
    let minta = datum::beallitas("en_US");
    for iso in [
        "2004-08-01T25:30:45",
        "2004-08-01T14:30:45+24:00",
        "2004-08-01T14:30:",
    ] {
        assert_eq!(
            datum::datum_utotag_beallitassal(iso, &minta),
            "8-1-2004",
            "{iso}"
        );
    }
    assert_eq!(datum::datum_utotag("2004-02-30", "en_US"), "2004-02-30");
}

#[test]
fn windows_idezes_es_betus_elvalaszto_teljes_uton() -> Result<(), String> {
    let minta = |datum: &str, ido: &str, datum_elv: &str, ido_elv: &str| {
        datum::windows_beallitas(datum::WindowsMinta {
            datum: datum.to_owned(),
            ido: ido.to_owned(),
            datum_elvalaszto: datum_elv.to_owned(),
            ido_elvalaszto: ido_elv.to_owned(),
            delelott: "AM".to_owned(),
            delutan: "PM".to_owned(),
            honap_rovid: vec![],
            honap_hosszu: vec![],
            honap_rovid_ragozott: vec![],
            honap_hosszu_ragozott: vec![],
            hetnap_rovid: vec![],
            hetnap_hosszu: vec![],
        })
    };
    let egy = minta(r"dd\'MM\'yy", r"H'a\'b'mm", ".", ":")
        .ok_or_else(|| "a szökő aposztrófos minta olvashatatlan".to_owned())?;
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &egy),
        "01'08'2004 14a'b30ss"
    );
    let dupla = minta("dd''MM''yy", "H''mm", ".", ":")
        .ok_or_else(|| "a dupla aposztrófos minta olvashatatlan".to_owned())?;
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &dupla),
        "01'08'2004 14'30ss"
    );
    let betus = minta("d/M/yy", "H:mm", " de ", "h")
        .ok_or_else(|| "a betűs elválasztós minta olvashatatlan".to_owned())?;
    assert_eq!(
        datum::datum_utotag_beallitassal("2004-08-01T14:30:45", &betus),
        "1 de 8 de 2004 14h30h45"
    );
    assert_eq!(datum::windows_minta("", true, ".", ":"), None);
    assert!(minta("", "H:mm", ".", ":").is_none());
    assert!(minta("yyyy-MM-dd", "", ".", ":").is_none());
    assert!(minta("dd-QQQ-yyyy", "H:mm", ".", ":").is_none());
    Ok(())
}

#[test]
fn a_szomszedos_idezett_szakaszok_kozott_nincs_aposztrof() {
    for (minta, vart) in [
        (r"H\h\ mm", "H'h 'mm"),
        (r#"H'h'"x"mm"#, "H'hx'mm"),
        (r"H'h'\'mm", "H'h'''mm"),
        (r#"H"'"'x'mm"#, "H'''x'mm"),
    ] {
        let kesz = datum::windows_minta(minta, false, "/", ":").unwrap_or_default();
        assert!(kesz.starts_with(vart), "{minta}: {kesz}");
    }
}

/// Egy mappa képei a rácsban, valódi beolvasással és figyelővel.
pub(super) fn keptar(tar: &Tar, nevek: &[&str]) -> Result<(Proba, std::path::PathBuf), String> {
    let (lib, gyorstar) = (tar.mappa("Képtár")?, tar.mappa("gyorstar")?);
    let forras = lib.join("Mappa");
    for nev in nevek {
        ir(&forras.join(nev), nev.as_bytes())?;
    }
    let mut p = Proba::uj(680)?;
    let munkak = std::sync::Arc::clone(&p.kezelo.munkak);
    *p.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    p.kezelo.modell.ujraepit();
    p.kezelo.indulo = crate::felulet::InduloAllapot::default();
    p.kezelo.gyorstar = Some(gyorstar.clone());
    p.kezelo.olvasd_be(&gyorstar, &[lib], true);
    p.kezelo.varj_indulora(&p.app, Duration::from_secs(20))?;
    utemek(&mut p, 3);
    rajzol(&p);
    Ok((p, forras))
}

pub(super) fn sorszam(p: &Proba, ut: &std::path::Path) -> Option<usize> {
    let allapot = p.kezelo.allapot.borrow();
    allapot.fotok.iter().position(|foto| foto.ut == ut)
}

/// A nézőben átnevezi a megadott képet, majd a rács frissülése előtt leüti a billentyűt.
fn nezobeli_atnevezes_utan(
    p: &mut Proba,
    regi: &std::path::Path,
    uj: &std::path::Path,
    gomb: Key,
) -> Result<(), String> {
    let id = sorszam(p, regi).ok_or("nincs a rácsban")?;
    p.kep_kattintas(id, &[])?;
    p.app.invoke_kep_megnyitva(i32::try_from(id).unwrap_or(0));
    utemek(p, 3);
    billentyu(p, Key::F2.into());
    lap_var(p, AthelyezesLap::Atnevezes)?;
    for karakter in ["z", "z"] {
        billentyu(p, karakter.into());
    }
    // a háttér eredményei addig várnak, így a rács a gép sebességétől függetlenül régi marad
    let (_ki, ures) = std::sync::mpsc::channel();
    let hatter = std::mem::replace(&mut p.kezelo.be, ures);
    p.kattint(524.0, 397.0, &[]);
    let atnevezve = var(p, "az átnevezés vége", |p| {
        !p.kezelo.athelyezes.kijeloles_celok.is_empty()
    });
    if atnevezve.is_ok() {
        assert!(sorszam(p, regi).is_some(), "a rács már frissült");
        billentyu(p, gomb.into());
        utemek(p, 1);
    }
    p.kezelo.be = hatter;
    atnevezve?;
    // a figyelő közben a régi és az új nevet együtt is jelezheti: a kijelölés a régi eltűnésekor vált
    var(p, "az új név a régi helyén a rácsban", |p| {
        sorszam(p, uj).is_some() && sorszam(p, regi).is_none()
    })?;
    utemek(p, 5);
    assert_eq!(
        p.kezelo.allapot.borrow().kijelolt_utak(),
        [uj.to_path_buf()],
        "a rács kijelölése nem követte az új nevet"
    );
    Ok(())
}

#[test]
fn az_atnevezes_utan_bezart_nezo_nem_nyilik_ujra() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-702-bezart")?;
    let (mut p, forras) = keptar(&tar, &["a.jpg", "b.jpg", "c.jpg"])?;
    let (regi, uj) = (forras.join("a.jpg"), forras.join("zz.jpg"));
    nezobeli_atnevezes_utan(&mut p, &regi, &uj, Key::Escape)?;
    assert!(!p.app.get_nezo_nyitva(), "a bezárt néző újranyílt");
    Ok(())
}

#[test]
fn az_atnevezes_utan_lapozott_nezo_nem_ugrik_vissza() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-702-lapozott")?;
    let (mut p, forras) = keptar(&tar, &["a.jpg", "b.jpg", "c.jpg"])?;
    let (regi, uj) = (forras.join("a.jpg"), forras.join("zz.jpg"));
    nezobeli_atnevezes_utan(&mut p, &regi, &uj, Key::RightArrow)?;
    assert!(p.app.get_nezo_nyitva());
    assert!(
        p.app.get_nezo_cim().ends_with("b.jpg"),
        "a néző elugrott a lapozott képről: {}",
        p.app.get_nezo_cim()
    );
    Ok(())
}

#[test]
fn a_racs_sorrendje_reszleges_hiba_es_nezo_kijeloles_a_feluleten() -> Result<(), String> {
    let tar = Tar::uj("atnevezes-702-felulet")?;
    let (lib, gyorstar) = (tar.mappa("Képtár")?, tar.mappa("gyorstar")?);
    let forras = lib.join("Mappa");
    for (nev, adat) in [
        ("a.jpg", b"a".as_slice()),
        ("b.jpg", b"b"),
        ("c.jpg", b"c"),
        ("d.jpg", b"d"),
        ("e.png", b"e"),
    ] {
        ir(&forras.join(nev), adat)?;
    }
    ir(
        &forras.join(".picasa.ini"),
        b"[vege.jpg]\r\ncaption=idegen\r\n",
    )?;
    let mut p = Proba::uj(680)?;
    let munkak = std::sync::Arc::clone(&p.kezelo.munkak);
    *p.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    p.kezelo.modell.ujraepit();
    p.kezelo.indulo = crate::felulet::InduloAllapot::default();
    p.kezelo.gyorstar = Some(gyorstar.clone());
    p.kezelo.olvasd_be(&gyorstar, &[lib], true);
    p.kezelo.varj_indulora(&p.app, Duration::from_secs(20))?;
    utemek(&mut p, 3);
    rajzol(&p);
    let id = |p: &Proba, nev: &str| {
        let allapot = p.kezelo.allapot.borrow();
        allapot
            .fotok
            .iter()
            .position(|foto| foto.ut == forras.join(nev))
            .ok_or_else(|| format!("nincs a rácsban: {nev}"))
    };
    // fordított sorrendű kijelölés: a sorszámozás mégis a rács sorrendjét követi
    p.kep_kattintas(id(&p, "c.jpg")?, &[])?;
    p.kep_kattintas(id(&p, "a.jpg")?, &[Key::Control])?;
    utemek(&mut p, 2);
    billentyu(&mut p, Key::F2.into());
    lap_var(&mut p, AthelyezesLap::Atnevezes)?;
    for karakter in ["e", "l", "s", "o"] {
        billentyu(&mut p, karakter.into());
    }
    p.kattint(524.0, 397.0, &[]);
    var(&mut p, "az első köteg átnevezése", |_| {
        forras.join("elso.jpg").exists() && forras.join("elso-001.jpg").exists()
    })?;
    assert_eq!(
        std::fs::read(forras.join("elso.jpg")).map_err(|h| h.to_string())?,
        b"a"
    );
    assert_eq!(
        std::fs::read(forras.join("elso-001.jpg")).map_err(|h| h.to_string())?,
        b"c"
    );
    var(&mut p, "a rács sorrendű kijelölés visszaáll", |p| {
        let Ok(elso) = id(p, "elso.jpg") else {
            return false;
        };
        let Ok(masodik) = id(p, "elso-001.jpg") else {
            return false;
        };
        p.kezelo.allapot.borrow().kijelolt_utak()
            == [forras.join("elso-001.jpg"), forras.join("elso.jpg")]
            && p.kezelo.kijeloles.kijelolt() == [elso.min(masodik), elso.max(masodik)]
    })?;
    // részleges köteghiba: b.jpg árva ini-szakasz miatt kimarad, e.png átneveződik
    p.kep_kattintas(id(&p, "b.jpg")?, &[])?;
    p.kep_kattintas(id(&p, "e.png")?, &[Key::Control])?;
    utemek(&mut p, 2);
    billentyu(&mut p, Key::F2.into());
    lap_var(&mut p, AthelyezesLap::Atnevezes)?;
    for karakter in ["v", "e", "g", "e"] {
        billentyu(&mut p, karakter.into());
    }
    p.kattint(524.0, 397.0, &[]);
    var(&mut p, "a részleges hiba sávja", |p| {
        p.app
            .global::<crate::HibasavAllapot>()
            .get_szoveg()
            .contains("Kihagyva: b.jpg")
            && forras.join("vege.png").exists()
    })?;
    var(&mut p, "a részleges hiba kijelölése", |p| {
        p.kezelo.allapot.borrow().kijelolt_utak() == [forras.join("b.jpg"), forras.join("vege.png")]
    })?;
    // a nézőben a kijelölt b.jpg (0. index) átnevezésekor a régi indexre csúszó d.jpg nem marad kijelölve
    p.kep_kattintas(id(&p, "b.jpg")?, &[])?;
    p.app
        .invoke_kep_megnyitva(i32::try_from(id(&p, "b.jpg")?).unwrap_or(0));
    utemek(&mut p, 3);
    billentyu(&mut p, Key::F2.into());
    lap_var(&mut p, AthelyezesLap::Atnevezes)?;
    for karakter in ["z", "z"] {
        billentyu(&mut p, karakter.into());
    }
    p.kattint(524.0, 397.0, &[]);
    var(&mut p, "a nézőben átnevezett zz.jpg", |p| {
        let allapot = p.kezelo.allapot.borrow();
        forras.join("zz.jpg").exists()
            && allapot
                .nezett
                .and_then(|id| allapot.fotok.get(id))
                .is_some_and(|foto| foto.ut == forras.join("zz.jpg"))
    })?;
    var(
        &mut p,
        "a nézőbeli átrendeződés utáni kijelölés",
        |p| {
            let Ok(zz) = id(p, "zz.jpg") else {
                return false;
            };
            p.kezelo.kijeloles.kijelolt() == [zz]
                && p.kezelo.allapot.borrow().kijelolt_utak() == [forras.join("zz.jpg")]
        },
    )?;
    Ok(())
}
