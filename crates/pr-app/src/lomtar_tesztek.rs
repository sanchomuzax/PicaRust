use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{
    freedesktop_kukaba, freedesktop_visszaallit, kep_elobb_kukaba, kep_kukaba, tranzakcios_kukaba,
};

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

    assert!(
        eredmeny.is_err(),
        "a szimulált kísérőhiba sikeres törlés lett"
    );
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
    assert_eq!(eredmeny, Err("szimulált képhiba".to_owned()));
    assert_eq!(probaltak, vec![kep]);
}

#[test]
fn a_kep_elobb_sorrend_megnevezi_az_ott_maradt_kiserot() {
    let kep = PathBuf::from("kep.jpg");
    let kiserok = [PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
    let mut probaltak = Vec::new();
    let eredmeny = kep_elobb_kukaba(&kep, &kiserok, |forras| {
        probaltak.push(forras.to_path_buf());
        if forras == kiserok[0].as_path() {
            return Err("szimulált kísérőhiba".to_owned());
        }
        Ok(())
    });
    let hibak = vec!["a.jpg: szimulált kísérőhiba".to_owned()];
    assert_eq!(eredmeny, Ok(((), vec![kiserok[1].clone()], hibak)));
    assert_eq!(probaltak, vec![kep, kiserok[0].clone(), kiserok[1].clone()]);
}
