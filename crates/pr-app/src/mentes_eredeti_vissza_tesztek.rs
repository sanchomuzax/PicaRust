//! A Visszaállítás és a Mentés visszavonása lemezállapot-próbái (#873).

use super::super::Pont;
use super::super::{eredeti_visszaallitasa, kulso_valtozas, utolso_mentes_visszavonasa, Hiba};
use super::{pillanatkepek, van_mentett_masolat};
use crate::mentes_masolat::eredeti::kep_mentese;
use image::RgbImage;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

type Eredmeny = Result<(), String>;

fn jo<T, E: std::fmt::Debug>(eredmeny: Result<T, E>) -> Result<T, String> {
    eredmeny.map_err(|hiba| format!("{hiba:?}"))
}

fn mappa(nev: &str) -> Result<PathBuf, String> {
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!(
            "picarust-873-vissza-{nev}-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
    drop(fs::remove_dir_all(&mappa));
    jo(fs::create_dir_all(&mappa))?;
    Ok(mappa)
}

fn kep_es_ini(mappa: &Path, ini: &str) -> Result<PathBuf, String> {
    let kep = RgbImage::from_fn(32, 16, |x, y| {
        image::Rgb([(x * 7) as u8, (y * 13) as u8, 90])
    });
    let ut = mappa.join("kep.jpg");
    jo(kep.save(&ut))?;
    jo(fs::write(mappa.join(".picasa.ini"), ini))?;
    Ok(ut)
}

fn szakasz(mappa: &Path) -> Result<String, String> {
    jo(fs::read_to_string(mappa.join(".picasa.ini")))
}

/// A `kep.jpg` szakasz egy kulcsa a mappa ini-jéből.
fn ini_ertek(mappa: &Path, kulcs: &str) -> Result<Option<String>, String> {
    let dok = jo(pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")))?;
    Ok(dok
        .section("kep.jpg")
        .and_then(|szakasz| szakasz.get(kulcs))
        .map(str::to_owned))
}

#[test]
fn az_utolso_mentes_visszavonasa_visszahozza_a_kepet_es_a_szerkeszteseket() -> Eredmeny {
    let mappa = mappa("undo")?;
    let ut = kep_es_ini(
        &mappa,
        "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\nflipped=flipped(1)\nredo=x\nstar=yes\n",
    )?;
    let kep_mentes_elott = jo(fs::read(&ut))?;
    jo(kep_mentese(&ut))?;
    assert!(!jo(pillanatkepek(&ut))?.is_empty());
    assert_ne!(jo(fs::read(&ut))?, kep_mentes_elott);
    let mentett_ido = ini_ertek(&mappa.join(".picasaoriginals"), "moddate")?;

    jo(utolso_mentes_visszavonasa(&ut))?;

    assert_eq!(jo(fs::read(&ut))?, kep_mentes_elott);
    let ini = szakasz(&mappa)?;
    assert!(ini.contains("filters=sepia=1;"), "{ini}");
    assert!(ini.contains("rotate=rotate(1)"), "{ini}");
    assert!(ini.contains("flipped=flipped(1)"), "{ini}");
    assert!(ini.contains("star=yes"), "{ini}");
    // a PicasaPy a `redo` sort törli, a mentés előtti időt és új `backuphash` sort ír
    assert_eq!(ini_ertek(&mappa, "redo")?, None);
    assert_eq!(ini_ertek(&mappa, "moddate")?, mentett_ido);
    assert!(ini.contains("backuphash="), "{ini}");
    assert!(
        !van_mentett_masolat(std::slice::from_ref(&ut)),
        "az első mentés visszavonása után nincs eredeti"
    );
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_visszaallitas_az_elso_eredetit_adja_es_a_picasapy_kulcsait_torli() -> Eredmeny {
    let mappa = mappa("revert")?;
    let ut = kep_es_ini(
        &mappa,
        "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\nflipped=flipped(1)\nstar=yes\n",
    )?;
    let eredeti = jo(fs::read(&ut))?;
    jo(kep_mentese(&ut))?;
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nfilters=bw=1;\nredo=x\nrotate=rotate(2)\nflipped=flipped(1)\n\
         textactive=1\ntext=0,0;abc;\ncrop=rect64(20002000e000e000)\nmoddate=abc\n\
         backuphash=7\nstar=yes\n",
    ))?;

    assert!(van_mentett_masolat(std::slice::from_ref(&ut)));
    jo(eredeti_visszaallitasa(&ut))?;

    assert_eq!(jo(fs::read(&ut))?, eredeti);
    for kulcs in ["filters", "redo", "rotate", "flipped", "textactive"] {
        assert_eq!(ini_ertek(&mappa, kulcs)?, None, "{kulcs}");
    }
    // a PicasaPy ezeket meghagyja (mérve: `save_operations.revert`)
    for kulcs in ["crop", "text", "moddate", "backuphash", "star"] {
        assert!(ini_ertek(&mappa, kulcs)?.is_some(), "{kulcs}");
    }
    let eredetik = mappa.join(".picasaoriginals");
    for kulcs in ["filters", "rotate", "flipped"] {
        assert_eq!(ini_ertek(&eredetik, kulcs)?, None, "eredetik: {kulcs}");
    }
    assert!(ini_ertek(&eredetik, "moddate")?.is_some());
    assert!(eredetik.join("kep.jpg").is_file());
    assert!(
        !kulso_valtozas(&ut),
        "a visszaállított eredeti nem külső változás"
    );
    // a PicasaPy a Visszaállítás után elfelejti a mentés ujjlenyomatát
    jo(fs::write(&ut, "egy másik program írta át".as_bytes()))?;
    assert!(!kulso_valtozas(&ut));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_mentes_ota_kivulrol_modositott_kepet_felismeri() -> Eredmeny {
    let mappa = mappa("kulso")?;
    let ut = kep_es_ini(&mappa, "[kep.jpg]\nfilters=sepia=1;\n")?;
    jo(kep_mentese(&ut))?;
    assert!(!kulso_valtozas(&ut));
    jo(fs::write(&ut, "egy másik program írta át".as_bytes()))?;
    assert!(kulso_valtozas(&ut));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn mentetlen_kepnel_a_visszaallitas_hibazik_mentes_nelkul() -> Eredmeny {
    let mappa = mappa("nincs-eredeti")?;
    let ut = kep_es_ini(&mappa, "[kep.jpg]\nfilters=sepia=1;\n")?;
    let kep_elotte = jo(fs::read(&ut))?;
    let ini_elotte = jo(fs::read(mappa.join(".picasa.ini")))?;

    assert_eq!(eredeti_visszaallitasa(&ut), Err(Hiba::NincsEredeti));
    assert_eq!(utolso_mentes_visszavonasa(&ut), Err(Hiba::NincsMentes));
    assert_eq!(jo(fs::read(&ut))?, kep_elotte);
    assert_eq!(jo(fs::read(mappa.join(".picasa.ini")))?, ini_elotte);
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn megszakitott_visszaallitas_utan_mindket_kep_es_az_ini_megmarad() -> Eredmeny {
    let mappa = mappa("megszakitott")?;
    let ut = kep_es_ini(
        &mappa,
        "[kep.jpg]\r\nfilters=sepia=1;\r\nstar=yes\r\nidegen=érték\r\n",
    )?;
    jo(kep_mentese(&ut))?;
    let mostani = jo(fs::read(&ut))?;
    let eredeti = jo(fs::read(mappa.join(".picasaoriginals/kep.jpg")))?;
    let ini = jo(fs::read(mappa.join(".picasa.ini")))?;

    let eredmeny = super::visszaallitas_pontokkal(&ut, &|pont| {
        if pont == Pont::Csere {
            Err(std::io::Error::other("szándékos visszaállítási hiba"))
        } else {
            Ok(())
        }
    });

    assert!(eredmeny.is_err());
    assert_eq!(jo(fs::read(&ut))?, mostani);
    assert_eq!(
        jo(fs::read(mappa.join(".picasaoriginals/kep.jpg")))?,
        eredeti
    );
    assert_eq!(jo(fs::read(mappa.join(".picasa.ini")))?, ini);
    assert!(ini
        .windows(b"idegen=\xc3\xa9rt\xc3\xa9k\r\n".len())
        .any(|s| { s == b"idegen=\xc3\xa9rt\xc3\xa9k\r\n" }));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_felirat_beirasa_nem_kulso_modositas() -> Eredmeny {
    let mappa = mappa("felirat")?;
    let ut = kep_es_ini(&mappa, "[kep.jpg]\nfilters=sepia=1;\n")?;
    jo(kep_mentese(&ut))?;
    let mentett = jo(fs::read(&ut))?;
    let feliratos = pr_index::iptc::felirat_beirva(&mentett, "új felirat")
        .ok_or_else(|| "a mentett kép nem JPEG".to_string())?;
    assert_ne!(feliratos, mentett);
    jo(fs::write(&ut, &feliratos))?;

    assert!(!kulso_valtozas(&ut), "a saját feliratírás csak metaadat");

    let mut mas_kep = feliratos;
    let veg = mas_kep.len() - 3;
    mas_kep[veg] ^= 0x01;
    jo(fs::write(&ut, mas_kep))?;
    assert!(kulso_valtozas(&ut), "a képadat változása külső módosítás");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn visszavonas_utan_elfelejti_az_elozo_mentes_ujjlenyomatat() -> Eredmeny {
    let mappa = mappa("feledes")?;
    let ut = kep_es_ini(&mappa, "[kep.jpg]\nfilters=sepia=1;\n")?;
    jo(kep_mentese(&ut))?;
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nfilters=sepia=1;\n",
    ))?;
    jo(kep_mentese(&ut))?;
    jo(utolso_mentes_visszavonasa(&ut))?;

    jo(fs::write(&ut, "egy másik program írta át".as_bytes()))?;

    assert!(!kulso_valtozas(&ut));
    assert!(
        !jo(pillanatkepek(&ut))?.is_empty(),
        "az első mentés még visszavonható"
    );
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn allapot_nelkuli_mentes_visszavonasa_a_picasapy_vegallapotat_adja() -> Eredmeny {
    let mappa = mappa("picasapy-mentes")?;
    let ut = kep_es_ini(&mappa, "[kep.jpg]\nfilters=sepia=1;\n")?;
    let kep_elotte = jo(fs::read(&ut))?;
    jo(kep_mentese(&ut))?;
    // a PicasaPy és a Picasa mentése mellett nincs PicaRust-állapotfájl
    for bejegyzes in jo(fs::read_dir(
        mappa.join(".picasaoriginals/.picasapy-snapshots"),
    ))? {
        let fajl = jo(bejegyzes)?.path();
        if fajl.to_string_lossy().ends_with(".picarust-state") {
            jo(fs::remove_file(fajl))?;
        }
    }
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nrotate=rotate(1)\ncrop=rect64(1)\nmoddate=abc\nbackuphash=1\nredo=x\n",
    ))?;
    jo(fs::write(
        mappa.join(".picasaoriginals/.picasa.ini"),
        "[kep.jpg]\nfilters=sepia=1;\nmoddate=d691\ntext=0,0;abc;\ntextactive=1\n",
    ))?;

    jo(utolso_mentes_visszavonasa(&ut))?;

    assert_eq!(jo(fs::read(&ut))?, kep_elotte);
    for (kulcs, vart) in [
        ("filters", "sepia=1;"),
        ("moddate", "d691"),
        ("text", "0,0;abc;"),
        ("textactive", "1"),
        ("rotate", "rotate(1)"),
        ("crop", "rect64(1)"),
    ] {
        assert_eq!(ini_ertek(&mappa, kulcs)?.as_deref(), Some(vart), "{kulcs}");
    }
    assert_eq!(ini_ertek(&mappa, "redo")?, None);
    let eredetik = mappa.join(".picasaoriginals");
    for kulcs in ["filters", "moddate", "text", "textactive"] {
        assert_eq!(ini_ertek(&eredetik, kulcs)?, None, "eredetik: {kulcs}");
    }
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_menupont_a_picasapy_szerint_minden_eredeti_mappabeli_tonevre_aktiv() -> Eredmeny {
    let mappa = mappa("menupont")?;
    let ut = kep_es_ini(&mappa, "[kep.jpg]\n")?;
    let utak = std::slice::from_ref(&ut);
    assert!(!van_mentett_masolat(utak));
    // csak régi helyű pillanatkép van: a PicasaPy `hasSavedBackup` ettől is aktív
    jo(fs::create_dir(mappa.join(".picasaoriginals")))?;
    jo(fs::write(mappa.join(".picasaoriginals/kep.1.jpg"), b"regi"))?;
    assert!(van_mentett_masolat(utak));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn az_originals_mappaban_nem_keres_es_nem_torol_pillanatkepet() -> Eredmeny {
    let mappa = mappa("originals")?;
    let ut = kep_es_ini(&mappa, "[kep.jpg]\n")?;
    let regi = mappa.join("Originals");
    jo(fs::create_dir(&regi))?;
    jo(fs::write(regi.join("kep.1.jpg"), b"idegen pillanatkep"))?;

    assert!(jo(pillanatkepek(&ut))?.is_empty());
    assert_eq!(utolso_mentes_visszavonasa(&ut), Err(Hiba::NincsMentes));
    assert!(regi.join("kep.1.jpg").is_file());
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}
