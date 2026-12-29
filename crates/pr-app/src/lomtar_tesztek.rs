use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{
    freedesktop_kukaba, freedesktop_visszaallit, freedesktop_visszaallit_muveletekkel,
    kep_elobb_kukaba, kep_kukaba, kep_kukaba_sorrenddel, masik_fajlrendszerre_atmasol,
    tranzakcios_kukaba,
};
use crate::athelyezes::Muveletek;

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker
            .join(".tmp")
            .join(format!("pr-lomtar-{nev}-{}-{sorszam}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_kukaba_torles_elviszi_a_kepet_a_kiseroket_es_meghagyja_a_kep_ini_szakaszat(
) -> Result<(), String> {
    let alap = TesztMappa::uj("teljes")?;
    let mappa = alap.join("Mappa szóköz");
    let kuka = alap.join("Kuka");
    let orig = mappa.join("Originals");
    let picasa_orig = mappa.join(".picasaoriginals");
    let snap = picasa_orig.join(".picasapy-snapshots");
    for d in [&mappa, &kuka, &orig, &snap] {
        fs::create_dir_all(d).map_err(|h| h.to_string())?;
    }

    let kep = mappa.join("nyári kép.jpg");
    let kep_orig = orig.join("nyári kép.jpg");
    let kep_picasa_orig = picasa_orig.join("nyári kép.jpg");
    let kep_snap = snap.join("nyári kép.1.jpg");
    fs::write(&kep, b"kep-adat").map_err(|h| h.to_string())?;
    fs::write(&kep_orig, b"orig-adat").map_err(|h| h.to_string())?;
    fs::write(&kep_picasa_orig, b"picasa-orig").map_err(|h| h.to_string())?;
    fs::write(&kep_snap, b"snap-adat").map_err(|h| h.to_string())?;
    fs::write(
        mappa.join(".picasa.ini"),
        "[nyári kép.jpg]\r\nstar=yes\r\n[marado.jpg]\r\ncaption=Marad\r\n",
    )
    .map_err(|h| h.to_string())?;
    fs::write(orig.join(".picasa.ini"), "[nyári kép.jpg]\r\nstar=yes\r\n")
        .map_err(|h| h.to_string())?;

    let eredmeny = kep_kukaba(&kep, Some(&kuka))?;
    assert_eq!(eredmeny.utolagos_hiba, None);
    assert!(!kep.exists());
    assert!(!kep_orig.exists());
    assert!(!kep_picasa_orig.exists());
    assert!(!kep_snap.exists());

    let kuka_ut = eredmeny.kuka_ut.ok_or("hiányzó kuka_ut")?;
    assert_eq!(fs::read(&kuka_ut).map_err(|h| h.to_string())?, b"kep-adat");

    let fajlnev = kuka_ut
        .file_name()
        .ok_or("hiányzó fájlnév")?
        .to_string_lossy();
    let info_ut = kuka.join("info").join(format!("{fajlnev}.trashinfo"));
    let info = fs::read_to_string(&info_ut).map_err(|h| h.to_string())?;
    assert!(info.starts_with("[Trash Info]\nPath="), "{info}");
    assert!(info.contains("DeletionDate="), "{info}");
    assert!(info.contains("%20"), "{info}");

    let ini_maradt = fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(
        ini_maradt.contains("[nyári kép.jpg]\r\nstar=yes"),
        "{ini_maradt}"
    );
    assert!(ini_maradt.contains("[marado.jpg]"), "{ini_maradt}");
    let orig_ini = fs::read_to_string(orig.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(!orig_ini.contains("nyári kép.jpg"), "{orig_ini}");
    Ok(())
}

#[test]
fn az_azonos_nevu_torlesek_egyedi_trashinfo_nevet_kapnak() -> Result<(), String> {
    let alap = TesztMappa::uj("utkozes")?;
    let kuka = alap.join("Kuka");
    let m1 = alap.join("m1");
    let m2 = alap.join("m2");
    for d in [&kuka, &m1, &m2] {
        fs::create_dir_all(d).map_err(|h| h.to_string())?;
    }
    let f1 = m1.join("foto.jpg");
    let f2 = m2.join("foto.jpg");
    fs::write(&f1, b"elso").map_err(|h| h.to_string())?;
    fs::write(&f2, b"masodik").map_err(|h| h.to_string())?;

    let k1 = kep_kukaba(&f1, Some(&kuka))?.kuka_ut.ok_or("hiányzik k1")?;
    let k2 = kep_kukaba(&f2, Some(&kuka))?.kuka_ut.ok_or("hiányzik k2")?;
    assert_ne!(k1, k2);
    assert_eq!(fs::read(&k1).map_err(|h| h.to_string())?, b"elso");
    assert_eq!(fs::read(&k2).map_err(|h| h.to_string())?, b"masodik");
    assert!(kuka.join("info").join("foto.jpg.trashinfo").is_file());
    assert!(kuka.join("info").join("foto_1.jpg.trashinfo").is_file());
    Ok(())
}

#[test]
fn a_hianyzo_kep_torlese_hibat_ad_es_nem_hagy_trashinfot() -> Result<(), String> {
    let alap = TesztMappa::uj("hianyzo")?;
    let kuka = alap.join("Kuka");
    fs::create_dir_all(&kuka).map_err(|h| h.to_string())?;
    let nincs = alap.join("nincs.jpg");
    assert!(kep_kukaba(&nincs, Some(&kuka)).is_err());
    let info_mappa = kuka.join("info");
    if info_mappa.exists() {
        assert_eq!(
            fs::read_dir(&info_mappa)
                .map_err(|h| h.to_string())?
                .count(),
            0
        );
    }
    Ok(())
}

#[test]
fn kiserohiba_eseten_a_kep_es_minden_kisero_a_helyen_marad() -> Result<(), String> {
    let alap = TesztMappa::uj("kisero-hiba")?;
    let kep = alap.join("kep.jpg");
    let kiserok = [
        alap.join("a-eredeti.jpg"),
        alap.join("b-eredeti.jpg"),
        alap.join("c-eredeti.jpg"),
    ];
    let kuka = alap.join("Kuka");
    fs::create_dir_all(&kuka).map_err(|h| h.to_string())?;
    fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    for (sorszam, kisero) in kiserok.iter().enumerate() {
        fs::write(kisero, format!("kisero-{sorszam}")).map_err(|h| h.to_string())?;
    }

    let mut probaltak = Vec::new();
    let eredmeny = tranzakcios_kukaba(
        &kep,
        &kiserok,
        |forras| {
            probaltak.push(forras.to_path_buf());
            if forras == kiserok[1].as_path() {
                return Err("szimulált kísérőhiba".to_owned());
            }
            freedesktop_kukaba(forras, &kuka).map_err(|h| h.to_string())
        },
        |forras, kuka_ut| freedesktop_visszaallit(forras, kuka_ut).map_err(|h| h.to_string()),
    );

    let hiba = match eredmeny {
        Err(hiba) => hiba,
        Ok(_) => return Err("a szimulált kísérőhiba sikeres törlés lett".to_owned()),
    };
    assert!(hiba.contains(&kiserok[1].display().to_string()), "{hiba}");
    assert_eq!(probaltak, kiserok[..2].to_vec());
    assert!(kep.is_file(), "a fő kép a kukába került");
    for kisero in &kiserok {
        assert!(
            kisero.is_file(),
            "a kísérő nem állt vissza: {}",
            kisero.display()
        );
    }
    for mappa in [kuka.join("files"), kuka.join("info")] {
        assert_eq!(fs::read_dir(mappa).map_err(|h| h.to_string())?.count(), 0);
    }
    Ok(())
}

#[test]
fn a_kep_hibaja_utan_ket_kisero_tartalma_is_visszaall() -> Result<(), String> {
    let alap = TesztMappa::uj("kep-hiba-visszaallitas")?;
    let kuka = alap.join("Kuka");
    let kep = alap.join("kep.jpg");
    let kiserok = [alap.join("a.jpg"), alap.join("b.jpg")];
    fs::create_dir_all(&kuka).map_err(|h| h.to_string())?;
    fs::write(&kep, b"kep-eredeti").map_err(|h| h.to_string())?;
    fs::write(&kiserok[0], b"elso-kisero").map_err(|h| h.to_string())?;
    fs::write(&kiserok[1], b"masodik-kisero").map_err(|h| h.to_string())?;

    let mut probaltak = Vec::new();
    let eredmeny = kep_kukaba_sorrenddel(
        &kep,
        &kiserok,
        true,
        |forras| {
            probaltak.push(forras.to_path_buf());
            if forras == kep {
                return Err("szimulált képhiba".to_owned());
            }
            freedesktop_kukaba(forras, &kuka)
                .map(Some)
                .map_err(|h| h.to_string())
        },
        |forras, kuka_ut| freedesktop_visszaallit(forras, kuka_ut).map_err(|h| h.to_string()),
    );

    let hiba = match eredmeny {
        Err(hiba) => hiba,
        Ok(_) => return Err("a szimulált képhiba sikeres törlés lett".to_owned()),
    };
    assert!(hiba.contains(&kep.display().to_string()), "{hiba}");
    assert_eq!(probaltak, vec![kiserok[0].clone(), kiserok[1].clone(), kep]);
    assert_eq!(
        fs::read(&kiserok[0]).map_err(|h| h.to_string())?,
        b"elso-kisero"
    );
    assert_eq!(
        fs::read(&kiserok[1]).map_err(|h| h.to_string())?,
        b"masodik-kisero"
    );
    assert_eq!(
        fs::read(alap.join("kep.jpg")).map_err(|h| h.to_string())?,
        b"kep-eredeti"
    );
    for mappa in [kuka.join("files"), kuka.join("info")] {
        assert_eq!(fs::read_dir(mappa).map_err(|h| h.to_string())?.count(), 0);
    }
    Ok(())
}

#[test]
fn sikertelen_visszaallitas_megnevezi_a_ket_helyet_es_a_mentesi_figyelmeztetest(
) -> Result<(), String> {
    let kep = PathBuf::from("fotok/kep.jpg");
    let visszaallithato = PathBuf::from("fotok/Originals/kep.jpg");
    let visszaallitas_hibas = PathBuf::from("fotok/.picasaoriginals/kep.jpg");
    let kukahely = PathBuf::from("kuka/files/kep.jpg");
    let kukahely_hibas = PathBuf::from("kuka/files/kep_1.jpg");
    let eredmeny = tranzakcios_kukaba(
        &kep,
        &[visszaallithato.clone(), visszaallitas_hibas.clone()],
        |forras| {
            if forras == kep {
                Err("szimulált képhiba".to_owned())
            } else if forras == visszaallitas_hibas {
                Ok(kukahely_hibas.clone())
            } else {
                Ok(kukahely.clone())
            }
        },
        |eredeti, _| {
            if eredeti == visszaallitas_hibas {
                Err("szimulált visszaállítási hiba".to_owned())
            } else {
                Ok(())
            }
        },
    );
    let hiba = match eredmeny {
        Err(hiba) => hiba,
        Ok(_) => return Err("a visszaállítási hibát elnyelte".to_owned()),
    };
    assert!(hiba.contains("fotok/.picasaoriginals/kep.jpg"), "{hiba}");
    assert!(hiba.contains("kuka/files/kep_1.jpg"), "{hiba}");
    assert!(hiba.contains("A kép nem került a lomtárba"), "{hiba}");
    assert!(hiba.contains("ne mentsd újra a képet"), "{hiba}");
    // az indok is kell: az újramentés a szerkesztett állapotot tenné eredetivé
    assert!(hiba.contains("szerkesztett állapot"), "{hiba}");
    assert!(hiba.contains("elveszne"), "{hiba}");
    Ok(())
}

#[test]
fn visszaallitaskor_utkozes_nem_irja_felul_a_celfajlt() -> Result<(), String> {
    let alap = TesztMappa::uj("visszaallitas-utkozes")?;
    let kuka = alap.join("Kuka");
    let files = kuka.join("files");
    let info = kuka.join("info");
    let cel = alap.join("kep.jpg");
    let kuka_fajl = files.join("kep.jpg");
    fs::create_dir_all(&files).map_err(|h| h.to_string())?;
    fs::create_dir_all(&info).map_err(|h| h.to_string())?;
    fs::write(&cel, b"kozben-letrejott").map_err(|h| h.to_string())?;
    fs::write(&kuka_fajl, b"torolt-eredeti").map_err(|h| h.to_string())?;
    fs::write(info.join("kep.jpg.trashinfo"), b"info").map_err(|h| h.to_string())?;

    assert!(freedesktop_visszaallit(&cel, &kuka_fajl).is_err());
    assert_eq!(
        fs::read(&cel).map_err(|h| h.to_string())?,
        b"kozben-letrejott"
    );
    assert_eq!(
        fs::read(&kuka_fajl).map_err(|h| h.to_string())?,
        b"torolt-eredeti"
    );
    assert!(info.join("kep.jpg.trashinfo").is_file());
    Ok(())
}

/// Kemény link nélküli fájlrendszer (FAT, exFAT) és eszközhatár: a link lépés mindig hibázik.
fn link_nelkul() -> Muveletek {
    Muveletek {
        kot: |_, _| Err(std::io::Error::from(std::io::ErrorKind::Unsupported)),
        ..Muveletek::valodi()
    }
}

/// Csak a lomtár és a kép közötti fájlrendszer-határ: a célmappán belüli link sikerül.
fn eszkozhatar() -> Muveletek {
    Muveletek {
        kot: |forras, cel| {
            if lomtarbeli_e(forras) {
                return Err(std::io::Error::from(std::io::ErrorKind::CrossesDevices));
            }
            fs::hard_link(forras, cel)
        },
        ..Muveletek::valodi()
    }
}

fn lomtarbeli_e(ut: &Path) -> bool {
    ut.parent().and_then(Path::file_name) == Some(std::ffi::OsStr::new("files"))
}

/// Lomtárbeli példány egy próbakukában, a hozzá tartozó `.trashinfo` fájllal.
fn kukazott_fajl(alap: &Path, tartalom: &[u8]) -> Result<PathBuf, String> {
    let files = alap.join("Kuka").join("files");
    let info = alap.join("Kuka").join("info");
    fs::create_dir_all(&files).map_err(|h| h.to_string())?;
    fs::create_dir_all(&info).map_err(|h| h.to_string())?;
    let fajl = files.join("kep.jpg");
    fs::write(&fajl, tartalom).map_err(|h| h.to_string())?;
    fs::write(info.join("kep.jpg.trashinfo"), b"info").map_err(|h| h.to_string())?;
    Ok(fajl)
}

/// Jól felismerhető, régi módosítási időt állít be, és visszaadja.
fn regi_idot_allit(ut: &Path) -> Result<SystemTime, String> {
    let ido = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    fs::OpenOptions::new()
        .write(true)
        .open(ut)
        .and_then(|fajl| fajl.set_modified(ido))
        .map_err(|h| h.to_string())?;
    Ok(ido)
}

fn modositva(ut: &Path) -> Result<SystemTime, String> {
    fs::metadata(ut)
        .and_then(|adat| adat.modified())
        .map_err(|h| h.to_string())
}

fn elemszam(mappa: &Path) -> Result<usize, String> {
    Ok(fs::read_dir(mappa).map_err(|h| h.to_string())?.count())
}

#[test]
fn visszaallitas_masolas_hibajanak_csonk_resze_nem_kerul_a_celnev_alatt() -> Result<(), String> {
    let alap = TesztMappa::uj("visszaallitas-csonk-masolas")?;
    let forras = kukazott_fajl(&alap, b"teljes-eredeti")?;
    let cel = alap.join("vissza").join("cel.jpg");
    let muveletek = Muveletek {
        masol: |_, cel| {
            fs::write(cel, b"csonk-masolat")?;
            Err(std::io::Error::other("szimulált másolási hiba"))
        },
        ..link_nelkul()
    };

    assert!(freedesktop_visszaallit_muveletekkel(&cel, &forras, &muveletek).is_err());
    assert!(!cel.exists(), "a csonka másolat a végleges néven maradt");
    assert_eq!(elemszam(&alap.join("vissza"))?, 0, "ideiglenes fájl maradt");
    assert_eq!(
        fs::read(&forras).map_err(|h| h.to_string())?,
        b"teljes-eredeti"
    );
    Ok(())
}

#[test]
fn kemeny_link_nelkuli_meghajton_is_visszakerul_a_fajl() -> Result<(), String> {
    let alap = TesztMappa::uj("visszaallitas-link-nelkul")?;
    let forras = kukazott_fajl(&alap, b"teljes-eredeti")?;
    let cel = alap.join("vissza").join("cel.jpg");

    freedesktop_visszaallit_muveletekkel(&cel, &forras, &link_nelkul())
        .map_err(|h| h.to_string())?;

    assert_eq!(
        fs::read(&cel).map_err(|h| h.to_string())?,
        b"teljes-eredeti"
    );
    assert!(!forras.exists(), "a lomtárbeli példány megmaradt");
    assert_eq!(elemszam(&alap.join("vissza"))?, 1, "ideiglenes fájl maradt");
    assert_eq!(elemszam(&alap.join("Kuka").join("info"))?, 0);
    Ok(())
}

#[test]
fn ha_a_lomtarbeli_peldany_nem_torolheto_a_cel_visszavonodik() -> Result<(), String> {
    // a linkes és a másolásos úton is
    for (sorszam, alapmuveletek) in [Muveletek::valodi(), link_nelkul()].into_iter().enumerate() {
        let alap = TesztMappa::uj(&format!("visszaallitas-visszavonas-{sorszam}"))?;
        let forras = kukazott_fajl(&alap, b"eredeti")?;
        let cel = alap.join("vissza").join("cel.jpg");
        let muveletek = Muveletek {
            torol: |ut| {
                if lomtarbeli_e(ut) {
                    return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
                }
                fs::remove_file(ut)
            },
            ..alapmuveletek
        };

        assert!(freedesktop_visszaallit_muveletekkel(&cel, &forras, &muveletek).is_err());
        assert!(!cel.exists(), "{sorszam}: a cél a hiba ellenére megmaradt");
        assert_eq!(fs::read(&forras).map_err(|h| h.to_string())?, b"eredeti");
        assert_eq!(elemszam(&alap.join("Kuka").join("info"))?, 1);
    }
    Ok(())
}

#[test]
fn a_masolassal_visszaallitott_fajl_megorzi_az_idejet_es_a_jogait() -> Result<(), String> {
    let alap = TesztMappa::uj("visszaallitas-metaadat")?;
    let forras = kukazott_fajl(&alap, b"eredeti")?;
    let ido = regi_idot_allit(&forras)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&forras, fs::Permissions::from_mode(0o640))
            .map_err(|h| h.to_string())?;
    }
    let cel = alap.join("cel.jpg");

    freedesktop_visszaallit_muveletekkel(&cel, &forras, &eszkozhatar())
        .map_err(|h| h.to_string())?;

    assert_eq!(modositva(&cel)?, ido);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let adat = fs::metadata(&cel).map_err(|h| h.to_string())?;
        assert_eq!(adat.permissions().mode() & 0o777, 0o640);
    }
    Ok(())
}

#[test]
fn a_masik_fajlrendszerre_vitt_peldany_megorzi_az_idot() -> Result<(), String> {
    let alap = TesztMappa::uj("kukaba-metaadat")?;
    let forras = alap.join("kep.jpg");
    let cel = alap.join("kuka.jpg");
    fs::write(&forras, b"eredeti").map_err(|h| h.to_string())?;
    let ido = regi_idot_allit(&forras)?;

    masik_fajlrendszerre_atmasol(&forras, &cel).map_err(|h| h.to_string())?;

    assert!(!forras.exists());
    assert_eq!(fs::read(&cel).map_err(|h| h.to_string())?, b"eredeti");
    assert_eq!(modositva(&cel)?, ido);
    Ok(())
}

#[test]
fn a_lomtarba_masolas_hibaja_torli_a_felkesz_masolatot() -> Result<(), String> {
    let alap = TesztMappa::uj("lomtar-felkesz-masolat")?;
    let forras = alap.join("kep.jpg");
    let cel = alap.join("kuka.jpg");
    fs::write(&forras, b"kep-eredeti").map_err(|h| h.to_string())?;
    let muveletek = Muveletek {
        masol: |_, cel| {
            fs::write(cel, b"felkesz-masolat")?;
            Err(std::io::Error::other("szimulált megszakadó másolás"))
        },
        ..Muveletek::valodi()
    };

    assert!(super::masik_fajlrendszerre_atmasol_muveletekkel(&forras, &cel, &muveletek).is_err());
    assert!(
        forras.is_file(),
        "a forrás a másolási hiba után is maradjon meg"
    );
    assert!(!cel.exists(), "a félkész lomtármásolat ott maradt");
    Ok(())
}

#[test]
fn visszaallitas_letrehozza_a_hianyzova_valt_szulo_mappat() -> Result<(), String> {
    let alap = TesztMappa::uj("visszaallitas-hianyzo-szulo")?;
    let kuka = alap.join("Kuka");
    let files = kuka.join("files");
    let info = kuka.join("info");
    let szulo = alap.join("eltunt").join("alkonyvtar");
    let cel = szulo.join("kep.jpg");
    let kuka_fajl = files.join("kep.jpg");
    fs::create_dir_all(&files).map_err(|h| h.to_string())?;
    fs::create_dir_all(&info).map_err(|h| h.to_string())?;
    fs::write(&kuka_fajl, b"eredeti").map_err(|h| h.to_string())?;
    fs::write(info.join("kep.jpg.trashinfo"), b"info").map_err(|h| h.to_string())?;

    freedesktop_visszaallit(&cel, &kuka_fajl).map_err(|h| h.to_string())?;
    assert_eq!(fs::read(cel).map_err(|h| h.to_string())?, b"eredeti");
    Ok(())
}

#[test]
fn a_trashinfo_torlesi_hibaja_nem_hibas_visszaallitas() -> Result<(), String> {
    let alap = TesztMappa::uj("trashinfo-torlesi-hiba")?;
    let kuka = alap.join("Kuka");
    let files = kuka.join("files");
    let info = kuka.join("info");
    let cel = alap.join("kep.jpg");
    let kuka_fajl = files.join("kep.jpg");
    fs::create_dir_all(&files).map_err(|h| h.to_string())?;
    fs::create_dir_all(info.join("kep.jpg.trashinfo")).map_err(|h| h.to_string())?;
    fs::write(&kuka_fajl, b"eredeti").map_err(|h| h.to_string())?;

    freedesktop_visszaallit(&cel, &kuka_fajl).map_err(|h| h.to_string())?;
    assert_eq!(fs::read(cel).map_err(|h| h.to_string())?, b"eredeti");
    Ok(())
}

#[test]
fn uresre_fogyott_kisero_mappak_torolve_nem_ures_mappa_megmarad() -> Result<(), String> {
    let alap = TesztMappa::uj("ures-kisero-mappak")?;
    let mappa = alap.join("fotok");
    let originals = mappa.join("Originals");
    let snapshots = originals.join(".picasapy-snapshots");
    let picasaoriginals = mappa.join(".picasaoriginals");
    let kuka = alap.join("Kuka");
    fs::create_dir_all(&snapshots).map_err(|h| h.to_string())?;
    fs::create_dir_all(&picasaoriginals).map_err(|h| h.to_string())?;
    fs::create_dir_all(&kuka).map_err(|h| h.to_string())?;
    let kep = mappa.join("kep.jpg");
    fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    fs::write(originals.join("kep.jpg"), b"eredeti").map_err(|h| h.to_string())?;
    fs::write(snapshots.join("kep.1.jpg"), b"pillanatkep").map_err(|h| h.to_string())?;
    fs::write(picasaoriginals.join("masik.jpg"), b"masik-kep").map_err(|h| h.to_string())?;

    kep_kukaba(&kep, Some(&kuka))?;
    assert!(!originals.exists(), "az üres Originals mappa ott maradt");
    assert!(!snapshots.exists(), "az üres pillanatkép-mappa ott maradt");
    assert!(picasaoriginals.is_dir(), "a nem üres mappa eltűnt");
    assert!(picasaoriginals.join("masik.jpg").is_file());
    Ok(())
}

#[test]
fn a_kukaba_bekotese_valasztja_a_rendszer_szerinti_sorrendet() -> Result<(), String> {
    assert!(super::visszaallithato_sorrend(true, true));
    assert!(super::visszaallithato_sorrend(false, false));
    assert!(!super::visszaallithato_sorrend(false, true));

    let kep = PathBuf::from("kep.jpg");
    let kiserok = [PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
    for (visszaallithato, vart) in [
        (
            true,
            vec![kiserok[0].clone(), kiserok[1].clone(), kep.clone()],
        ),
        (
            false,
            vec![kep.clone(), kiserok[0].clone(), kiserok[1].clone()],
        ),
    ] {
        let mut probaltak = Vec::new();
        kep_kukaba_sorrenddel(
            &kep,
            &kiserok,
            visszaallithato,
            |forras| {
                probaltak.push(forras.to_path_buf());
                Ok(Some(forras.with_extension("kukaban")))
            },
            |_, _| Ok(()),
        )?;
        assert_eq!(probaltak, vart);
    }
    Ok(())
}

/// A windowsos sorrend: onnan nincs visszaállítás, ezért a bukott kép kísérőihez nem nyúlhat.
#[test]
fn a_kep_elobb_sorrend_kephibanal_a_kiserokhoz_nem_nyul() {
    let kep = PathBuf::from("kep.jpg");
    let kiserok = [PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
    let mut probaltak = Vec::new();
    let eredmeny = kep_elobb_kukaba(&kep, &kiserok, |forras| {
        probaltak.push(forras.to_path_buf());
        Err::<(), _>("szimulált képhiba".to_owned())
    });
    assert_eq!(eredmeny, Err("kep.jpg: szimulált képhiba".to_owned()));
    assert_eq!(probaltak, vec![kep]);
}

#[test]
fn a_kep_elobb_sorrend_megnevezi_az_ott_maradt_kiserot() -> Result<(), String> {
    let kep = PathBuf::from("kep.jpg");
    let kiserok = [PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
    let mut probaltak = Vec::new();
    let ((), elvitt, hibak) = kep_elobb_kukaba(&kep, &kiserok, |forras| {
        probaltak.push(forras.to_path_buf());
        if forras == kiserok[0].as_path() {
            return Err("szimulált kísérőhiba".to_owned());
        }
        Ok(())
    })?;
    assert_eq!(elvitt, vec![kiserok[1].clone()]);
    assert_eq!(probaltak, vec![kep, kiserok[0].clone(), kiserok[1].clone()]);
    assert_eq!(hibak.len(), 1);
    for vart in [
        "a.jpg",
        "szimulált kísérőhiba",
        "A kép törlődött",
        "idegen kép",
        "kézzel kell törölni",
    ] {
        assert!(hibak[0].contains(vart), "{vart}: {}", hibak[0]);
    }
    Ok(())
}

#[test]
fn a_windowsos_kiserohibak_egy_uzenetben_es_a_megmaradt_szakaszokkal_ternek_vissza(
) -> Result<(), String> {
    let alap = TesztMappa::uj("windows-kisero-uzenet")?;
    let mappa = alap.join("fotok");
    let eredetik = mappa.join("Originals");
    fs::create_dir_all(&eredetik).map_err(|h| h.to_string())?;
    let kep = mappa.join("kep.jpg");
    let kiserok = [
        eredetik.join("kep.jpg"),
        eredetik.join("kep.1.jpg"),
        eredetik.join("kep.2.jpg"),
    ];
    fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    for (sorszam, kisero) in kiserok.iter().enumerate() {
        fs::write(kisero, format!("kisero-{sorszam}")).map_err(|h| h.to_string())?;
    }
    let ini = eredetik.join(".picasa.ini");
    fs::write(
        &ini,
        "[kep.jpg]\nstar=yes\n[kep.1.jpg]\ncaption=Elso\n[kep.2.jpg]\nrotate=90\n",
    )
    .map_err(|h| h.to_string())?;

    let (_, elvitt, mut hibak) = kep_kukaba_sorrenddel(
        &kep,
        &kiserok,
        false,
        |forras| {
            if forras == kep || forras == kiserok[2] {
                fs::remove_file(forras).map_err(|h| h.to_string())?;
                Ok(None)
            } else {
                Err("szimulált kísérőhiba".to_owned())
            }
        },
        |_, _| Ok(()),
    )?;
    assert_eq!(elvitt, vec![kiserok[2].clone()]);
    assert_eq!(
        hibak.len(),
        1,
        "a felhasználó egy üzenetet kapjon: {hibak:?}"
    );
    let uzenet = super::kiserok_kukazas_utan(&kep, &elvitt, &mut hibak)
        .ok_or("a megmaradt kísérőkről hiányzik a felhasználói üzenet")?;
    assert!(uzenet.contains("kep.jpg"), "{uzenet}");
    assert!(uzenet.contains("kep.1.jpg"), "{uzenet}");
    assert!(uzenet.contains("kézzel kell törölni"), "{uzenet}");

    assert!(kiserok[0].is_file());
    assert!(kiserok[1].is_file());
    assert!(!kiserok[2].exists());
    let ini_tartalom = fs::read_to_string(ini).map_err(|h| h.to_string())?;
    assert!(
        ini_tartalom.contains("[kep.jpg]\nstar=yes"),
        "{ini_tartalom}"
    );
    assert!(
        ini_tartalom.contains("[kep.1.jpg]\ncaption=Elso"),
        "{ini_tartalom}"
    );
    assert!(!ini_tartalom.contains("[kep.2.jpg]"), "{ini_tartalom}");
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn kep_kukaba_a_valodi_jogosultsagi_hibat_megnevezi_es_helyben_hagyja_a_kepet() -> Result<(), String>
{
    let alap = TesztMappa::uj("valodi-jogosultsagi-hiba")?;
    let kuka = alap.join("Kuka");
    fs::create_dir_all(&kuka).map_err(|h| h.to_string())?;
    let kep = Path::new("/proc/self/mounts");
    assert!(kep.is_file(), "a Linux jogosultsági próba forrása hiányzik");

    let eredmeny = kep_kukaba(kep, Some(&kuka));

    let hiba = match eredmeny {
        Err(hiba) => hiba,
        Ok(_) => return Err("a procfs-fájlt a lomtárba helyezte a program".to_owned()),
    };
    assert!(hiba.contains(&kep.display().to_string()), "{hiba}");
    assert!(hiba.contains("A kép nem került a lomtárba"), "{hiba}");
    assert!(
        kep.is_file(),
        "a forrás a jogosultsági hiba után is elérhető"
    );
    for mappa in [kuka.join("files"), kuka.join("info")] {
        if mappa.exists() {
            assert_eq!(elemszam(&mappa)?, 0, "{mappa:?}: félkész lomtárbejegyzés");
        }
    }
    Ok(())
}

#[test]
fn a_kep_elobb_sorrend_a_hibas_kepet_is_megnevezi() -> Result<(), String> {
    let kep = PathBuf::from("mappa/kep.jpg");
    let eredmeny = kep_elobb_kukaba(&kep, &[], |_| Err::<(), _>("szimulált képhiba".to_owned()));
    let hiba = match eredmeny {
        Err(hiba) => hiba,
        Ok(_) => return Err("a képhiba sikeres törlés lett".to_owned()),
    };
    assert!(hiba.contains("mappa/kep.jpg"), "{hiba}");
    Ok(())
}

/// Törlés után az azonos nevű új kép nem örökli az idegen eredetit, és a számozott
/// nevű másik kép eredetijét sem viszi el a törlés.
#[test]
fn az_uj_azonos_nevu_kep_nem_orokol_idegen_eredetit() -> Result<(), String> {
    let alap = TesztMappa::uj("orokles")?;
    let mappa = alap.join("kepek");
    let eredetik = mappa.join("Originals");
    fs::create_dir_all(&eredetik).map_err(|h| h.to_string())?;
    let kep = mappa.join("a.jpg");
    let masik = mappa.join("a.2.jpg");
    fs::write(&kep, b"szerkesztett").map_err(|h| h.to_string())?;
    fs::write(&masik, b"masik-kep").map_err(|h| h.to_string())?;
    fs::write(eredetik.join("a.jpg"), b"regi-eredeti").map_err(|h| h.to_string())?;
    fs::write(eredetik.join("a.1.jpg"), b"pillanatkep").map_err(|h| h.to_string())?;
    fs::write(eredetik.join("a.2.jpg"), b"masik-eredetije").map_err(|h| h.to_string())?;

    kep_kukaba(&kep, Some(&alap.join("kuka")))?;

    assert!(!eredetik.join("a.jpg").exists(), "az eredeti ott maradt");
    assert!(!eredetik.join("a.1.jpg").exists(), "a pillanatkép ott maradt");
    assert_eq!(
        fs::read(eredetik.join("a.2.jpg")).map_err(|h| h.to_string())?,
        b"masik-eredetije"
    );
    fs::write(&kep, b"vadonatuj").map_err(|h| h.to_string())?;
    let orokolt = crate::athelyezes::kisero::kiserok(&kep).map_err(|h| h.to_string())?;
    assert!(orokolt.is_empty(), "az új kép idegen eredetit örökölt");
    Ok(())
}

#[path = "lomtar_torles_megerosites_tesztek.rs"]
mod torles_megerosites;
