//! A Visszaállítás és a Mentés visszavonása lemezállapot-próbái (#873).

use crate::mentes_masolat::eredeti::kep_mentese;
use super::super::{
    eredeti_elerheto, eredeti_visszaallitasa, kulso_valtozas,
    utolso_mentes_visszavonasa, utolso_mentes_visszavonhato, Hiba,
};
use super::super::Pont;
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

#[test]
fn az_utolso_mentes_visszavonasa_visszahozza_a_kepet_es_a_szerkeszteseket() -> Eredmeny {
    let mappa = mappa("undo")?;
    let ut = kep_es_ini(
        &mappa,
        "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\nflipped=flipped(1)\nstar=yes\n",
    )?;
    let kep_mentes_elott = jo(fs::read(&ut))?;
    jo(kep_mentese(&ut))?;
    assert!(utolso_mentes_visszavonhato(&ut));
    assert_ne!(jo(fs::read(&ut))?, kep_mentes_elott);

    jo(utolso_mentes_visszavonasa(&ut))?;

    assert_eq!(jo(fs::read(&ut))?, kep_mentes_elott);
    let ini = szakasz(&mappa)?;
    assert!(ini.contains("filters=sepia=1;"), "{ini}");
    assert!(ini.contains("rotate=rotate(1)"), "{ini}");
    assert!(ini.contains("flipped=flipped(1)"), "{ini}");
    assert!(ini.contains("star=yes"), "{ini}");
    assert!(!eredeti_elerheto(&ut), "az első mentés visszavonása után nincs eredeti");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_visszaallitas_az_elso_eredetit_adja_es_torli_a_szerkeszteseket() -> Eredmeny {
    let mappa = mappa("revert")?;
    let ut = kep_es_ini(
        &mappa,
        "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\nflipped=flipped(1)\nstar=yes\n",
    )?;
    let eredeti = jo(fs::read(&ut))?;
    jo(kep_mentese(&ut))?;
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nfilters=bw=1;\ncrop=rect64(20002000e000e000)\nstar=yes\n",
    ))?;

    assert!(eredeti_elerheto(&ut));
    jo(eredeti_visszaallitasa(&ut))?;

    assert_eq!(jo(fs::read(&ut))?, eredeti);
    let ini = szakasz(&mappa)?;
    assert!(!ini.contains("filters="), "{ini}");
    assert!(!ini.contains("crop="), "{ini}");
    assert!(!ini.contains("rotate="), "{ini}");
    assert!(!ini.contains("flipped="), "{ini}");
    assert!(ini.contains("star=yes"), "{ini}");
    assert!(mappa.join(".picasaoriginals/kep.jpg").is_file());
    assert!(!kulso_valtozas(&ut), "a visszaállított eredeti nem külső változás");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_mentes_ota_kivulrol_modositott_kepet_felismeri() -> Eredmeny {
    let mappa = mappa("kulso")?;
    let ut = kep_es_ini(&mappa, "[kep.jpg]\nfilters=sepia=1;\n")?;
    jo(kep_mentese(&ut))?;
    assert!(!kulso_valtozas(&ut));
    jo(fs::write(&ut, b"egy masik program irta at"))?;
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

    assert_eq!(eredeti_visszaallitasa(&ut), Err(Hiba::Lemez(10)));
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
        "[kep.jpg]\r\nfilters=sepia=1;\r\nstar=yes\r\nforeign=érték\r\n",
    )?;
    jo(kep_mentese(&ut))?;
    let mostani = jo(fs::read(&ut))?;
    let eredeti = jo(fs::read(mappa.join(".picasaoriginals/kep.jpg")))?;
    let ini = jo(fs::read(mappa.join(".picasa.ini")))?;

    let eredmeny = super::eredeti_visszaallitasa_pontokkal(&ut, &|pont| {
        if pont == Pont::Csere {
            Err(std::io::Error::other("szándékos visszaállítási hiba"))
        } else {
            Ok(())
        }
    });

    assert!(eredmeny.is_err());
    assert_eq!(jo(fs::read(&ut))?, mostani);
    assert_eq!(jo(fs::read(mappa.join(".picasaoriginals/kep.jpg")))?, eredeti);
    assert_eq!(jo(fs::read(mappa.join(".picasa.ini")))?, ini);
    assert!(ini.windows(b"foreign=\xc3\xa9rt\xc3\xa9k\r\n".len()).any(|s| {
        s == b"foreign=\xc3\xa9rt\xc3\xa9k\r\n"
    }));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}
