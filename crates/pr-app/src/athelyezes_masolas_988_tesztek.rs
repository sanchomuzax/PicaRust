//! A vágólapos másolás és kivágás visszagörgetése (#988), kényszerített hibával.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::super::*;
use super::{ir, terv, Eredmeny, Tar};
use crate::fajlmuveletek::UtkozesHazirend;

/// A forráskép, a megőrzött eredetije és mindkettő ini-szakasza, plusz a felhasználó üres célja.
fn minta(nev: &str) -> Result<(Tar, PathBuf, PathBuf), String> {
    let tar = Tar::uj(nev)?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    let kep = forras.join("a.jpg");
    ir(&kep, b"kep")?;
    ir(&forras.join("Originals/a.jpg"), b"eredeti")?;
    ir(&forras.join(".picasa.ini"), b"[a.jpg]\r\nstar=yes\r\n")?;
    ir(
        &forras.join("Originals/.picasa.ini"),
        b"[a.jpg]\r\nfilters=enhance=1;\r\n",
    )?;
    Ok((tar, kep, cel))
}

/// A mappa közvetlen bejegyzéseinek nevei.
fn tartalom(mappa: &Path) -> Result<Vec<String>, String> {
    let mut nevek = fs::read_dir(mappa)
        .map_err(|e| format!("{}: {e}", mappa.display()))?
        .map(|elem| elem.map(|elem| elem.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    nevek.sort();
    Ok(nevek)
}

fn hibas_masolo() -> Muveletek {
    Muveletek {
        // a kísérő másolásakor félbeszakad: a célfájl egy része már a lemezen van
        masol: |forras, cel| {
            if forras.to_string_lossy().contains("Originals") {
                fs::write(cel, b"fel")?;
                return Err(io::Error::other("elfogyott a hely"));
            }
            fs::copy(forras, cel).map(|_| ())
        },
        ..Muveletek::valodi()
    }
}

#[test]
fn a_bukott_masolas_utan_a_felhasznalo_ures_celmappaja_megmarad() -> Eredmeny {
    let (_tar, kep, cel) = minta("988-celmappa")?;

    let eredmeny = kep_masolasa(&kep, &cel.join("a.jpg"), &hibas_masolo());

    assert!(eredmeny.is_err(), "a kényszerített hiba jusson vissza");
    assert!(cel.is_dir(), "a meglévő célmappát soha nem törölheti");
    assert_eq!(
        tartalom(&cel)?,
        Vec::<String>::new(),
        "sem félkész célfájl, sem a kísérőnek létrehozott mappa nem maradhat"
    );
    assert!(kep.is_file(), "a forrás érintetlen");
    Ok(())
}

#[test]
fn a_bukott_masolas_a_meglevo_ures_kisero_mappat_sem_torli() -> Eredmeny {
    let (_tar, kep, cel) = minta("988-kisero-mappa")?;
    fs::create_dir(cel.join("Originals")).map_err(|e| e.to_string())?;

    assert!(kep_masolasa(&kep, &cel.join("a.jpg"), &hibas_masolo()).is_err());

    assert_eq!(tartalom(&cel)?, vec!["Originals".to_owned()]);
    assert_eq!(tartalom(&cel.join("Originals"))?, Vec::<String>::new());
    Ok(())
}

#[test]
#[cfg(target_os = "linux")]
fn kiserok_nelkul_sem_tunik_el_a_felhasznalo_ures_celmappaja() -> Eredmeny {
    let tar = Tar::uj("988-ures-cel")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    let kep = forras.join("a.jpg");
    ir(&kep, b"kep")?;
    // rendes fájlnak látszik, de az olvasása rootként is elbukik
    std::os::unix::fs::symlink("/proc/self/mem", forras.join(".picasa.ini"))
        .map_err(|e| e.to_string())?;

    let eredmeny = kep_masolasa(&kep, &cel.join("a.jpg"), &Muveletek::valodi());

    assert!(eredmeny.is_err(), "az olvashatatlan ini hibát ad");
    assert!(cel.is_dir(), "a felhasználó célmappája megmarad");
    assert_eq!(tartalom(&cel)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn az_ini_hiba_a_mar_atirt_szakaszt_is_visszavonja() -> Eredmeny {
    let (_tar, kep, cel) = minta("988-ini-vissza")?;
    let elozo: &[u8] = b"[Picasa]\r\nname=Cel\r\n";
    ir(&cel.join(".picasa.ini"), elozo)?;
    // a kísérő ini-je helyén mappa áll, ezért a második szakasz írása elbukik
    fs::create_dir_all(cel.join("Originals/.picasa.ini")).map_err(|e| e.to_string())?;

    let eredmeny = kep_masolasa(&kep, &cel.join("a.jpg"), &Muveletek::valodi());

    assert!(eredmeny.is_err(), "az ini hibája jusson vissza");
    assert_eq!(
        fs::read(cel.join(".picasa.ini")).map_err(|e| e.to_string())?,
        elozo,
        "a cél ini-je a másolás előtti bájtjait kapja vissza"
    );
    assert!(!cel.join("a.jpg").exists(), "a másolt kép visszavonódik");
    assert!(!cel.join("Originals/a.jpg").exists());
    assert!(cel.join("Originals").is_dir(), "a meglévő mappa marad");
    assert!(kep.is_file());
    Ok(())
}

#[test]
fn a_bukott_masolas_a_maga_szulte_ini_t_eltunteti() -> Eredmeny {
    let (_tar, kep, cel) = minta("988-uj-ini")?;
    fs::create_dir_all(cel.join("Originals/.picasa.ini")).map_err(|e| e.to_string())?;

    assert!(kep_masolasa(&kep, &cel.join("a.jpg"), &Muveletek::valodi()).is_err());

    assert_eq!(
        tartalom(&cel)?,
        vec!["Originals".to_owned()],
        "a most született .picasa.ini nem maradhat a célban"
    );
    Ok(())
}

#[test]
fn a_bukott_kivagas_utan_az_eredeti_megmarad() -> Eredmeny {
    let (_tar, kep, cel) = minta("988-kivagas")?;
    let terv = terv(vec![kep.clone()], &cel, UtkozesHazirend::Atnevezes)?;
    let muveletek = Muveletek {
        kot: |_, _| Err(io::Error::other("nincs hardlink")),
        masol: |_, _| Err(io::Error::other("elfogyott a hely")),
        ..Muveletek::valodi()
    };

    let eredmeny = vegrehajt(&terv, &muveletek, &mut |_, _| {});

    assert_eq!(eredmeny.hibas.len(), 1, "{:?}", eredmeny.hibas);
    assert_eq!(fs::read(&kep).map_err(|e| e.to_string())?, b"kep");
    assert_eq!(
        fs::read(kep.with_file_name("Originals").join("a.jpg")).map_err(|e| e.to_string())?,
        b"eredeti"
    );
    assert!(!cel.join("a.jpg").exists());
    assert!(cel.is_dir());
    Ok(())
}

#[test]
fn foglalt_kiseronel_semmi_nem_masolodik_es_semmi_nem_irodik_felul() -> Eredmeny {
    let (_tar, kep, cel) = minta("988-foglalt")?;
    ir(&cel.join("Originals/a.jpg"), b"masik eredeti")?;

    let eredmeny = kep_masolasa(&kep, &cel.join("a.jpg"), &Muveletek::valodi());

    assert!(
        eredmeny
            .as_ref()
            .is_err_and(|hiba| hiba.contains("foglalt")),
        "{eredmeny:?}"
    );
    assert_eq!(tartalom(&cel)?, ["Originals"]);
    assert_eq!(
        fs::read(cel.join("Originals/a.jpg")).map_err(|e| e.to_string())?,
        b"masik eredeti"
    );
    Ok(())
}

/// A célban álló árva megőrzött eredetit a kísérő nélküli kép másolata nem
/// fogadja örökbe: a másolat új néven érkezik, az árva eredeti sértetlen marad.
#[test]
fn arva_eredeti_mellett_a_masolat_potnevet_kap_es_nem_orokol() -> Eredmeny {
    let tar = Tar::uj("988-arva")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    let kep = forras.join("a.jpg");
    ir(&kep, b"uj kep")?;
    ir(&forras.join(".picasa.ini"), b"[a.jpg]\r\nstar=yes\r\n")?;
    ir(&cel.join("Originals/a.jpg"), b"idegen eredeti")?;

    let bemenet = bemenet_beolvas(vec![kep.clone()], &cel).map_err(|e| e.to_string())?;
    let terv = crate::fajlmuveletek::tervez_muveletet(
        crate::fajlmuveletek::MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &bemenet,
        false,
    );
    let eredmeny = vegrehajt(&terv, &Muveletek::valodi(), &mut |_, _| {});

    assert!(eredmeny.hibas.is_empty(), "{:?}", eredmeny.hibas);
    assert_eq!(eredmeny.kesz, vec![(kep.clone(), cel.join("a-1.jpg"))]);
    assert_eq!(
        fs::read(cel.join("a-1.jpg")).map_err(|e| e.to_string())?,
        b"uj kep"
    );
    assert!(!cel.join("a.jpg").exists());
    assert_eq!(
        fs::read(cel.join("Originals/a.jpg")).map_err(|e| e.to_string())?,
        b"idegen eredeti"
    );
    assert_eq!(fs::read(&kep).map_err(|e| e.to_string())?, b"uj kep");
    assert_eq!(
        fs::read(cel.join(".picasa.ini")).map_err(|e| e.to_string())?,
        b"[a-1.jpg]\r\nstar=yes\r\n"
    );
    Ok(())
}

/// Csak régi `Picasa.ini` esetén a másolás és az áthelyezés is viszi a
/// bejegyzést az új `.picasa.ini` fájlba, a régi fájl bájtra változatlan marad.
#[test]
fn regi_picasa_ini_eseten_a_masolas_es_az_athelyezes_viszi_a_bejegyzest() -> Eredmeny {
    let regi: &[u8] = b"[a.jpg]\r\nstar=yes\r\ncaption=regi felirat\r\n\r\n[b.jpg]\r\nstar=yes\r\n";
    let tar = Tar::uj("988-regi-ini")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    let kep = forras.join("a.jpg");
    ir(&kep, b"kep")?;
    ir(&forras.join("Picasa.ini"), regi)?;

    let bemenet = bemenet_beolvas(vec![kep.clone()], &cel).map_err(|e| e.to_string())?;
    let masolas_terve = crate::fajlmuveletek::tervez_muveletet(
        crate::fajlmuveletek::MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &bemenet,
        false,
    );
    let eredmeny = vegrehajt(&masolas_terve, &Muveletek::valodi(), &mut |_, _| {});

    assert!(eredmeny.hibas.is_empty(), "{:?}", eredmeny.hibas);
    let cel_ini = fs::read_to_string(cel.join(".picasa.ini")).map_err(|e| e.to_string())?;
    assert!(cel_ini.contains("caption=regi felirat"), "{cel_ini}");
    assert_eq!(
        fs::read(forras.join("Picasa.ini")).map_err(|e| e.to_string())?,
        regi
    );

    let masik = tar.mappa("masik")?;
    let athelyezes_terve = terv(vec![kep.clone()], &masik, UtkozesHazirend::Atnevezes)?;
    let eredmeny = vegrehajt(&athelyezes_terve, &Muveletek::valodi(), &mut |_, _| {});

    assert!(eredmeny.hibas.is_empty(), "{:?}", eredmeny.hibas);
    assert!(!kep.exists());
    let cel_ini = fs::read_to_string(masik.join(".picasa.ini")).map_err(|e| e.to_string())?;
    assert!(cel_ini.contains("caption=regi felirat"), "{cel_ini}");
    assert_eq!(
        fs::read(forras.join("Picasa.ini")).map_err(|e| e.to_string())?,
        regi
    );
    Ok(())
}

/// Albumba tartozó kép másolásakor a cél csak az `albums=` hivatkozást kapja
/// meg, az album leírása a forrásban marad, és a forrásmappa átnevezése után
/// is mindkét kép szakaszában ott áll a hivatkozás.
#[test]
fn albumos_kep_masolasa_a_hivatkozast_viszi_a_leiras_nelkul() -> Eredmeny {
    let tar = Tar::uj("988-album")?;
    let forras = tar.mappa("Album A")?;
    let cel = tar.mappa("Album B")?;
    let kep = forras.join("a.jpg");
    ir(&kep, b"kep")?;
    ir(
        &forras.join(".picasa.ini"),
        b"[.album:alb-988]\r\nname=Album\r\ntoken=<redacted>\r\n[a.jpg]\r\nalbums=alb-988\r\n",
    )?;
    ir(&cel.join(".picasa.ini"), b"[b.jpg]\r\nstar=yes\r\n")?;

    let bemenet = bemenet_beolvas(vec![kep.clone()], &cel).map_err(|e| e.to_string())?;
    let terv = crate::fajlmuveletek::tervez_muveletet(
        crate::fajlmuveletek::MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &bemenet,
        false,
    );
    let eredmeny = vegrehajt(&terv, &Muveletek::valodi(), &mut |_, _| {});

    assert!(eredmeny.hibas.is_empty(), "{:?}", eredmeny.hibas);
    let cel_ini = fs::read_to_string(cel.join(".picasa.ini")).map_err(|e| e.to_string())?;
    assert!(cel_ini.contains("albums=alb-988"), "{cel_ini}");
    assert!(!cel_ini.contains("[.album:alb-988]"), "{cel_ini}");

    let atnevezett = tar.gyoker.join("Atnevezett");
    fs::rename(&forras, &atnevezett).map_err(|e| e.to_string())?;
    let forras_ini =
        fs::read_to_string(atnevezett.join(".picasa.ini")).map_err(|e| e.to_string())?;
    assert!(forras_ini.contains("[.album:alb-988]"), "{forras_ini}");
    assert!(forras_ini.contains("albums=alb-988"), "{forras_ini}");
    assert!(cel.join("a.jpg").is_file());
    Ok(())
}
