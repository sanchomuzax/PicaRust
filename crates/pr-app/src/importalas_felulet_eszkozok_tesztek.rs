//! A csatolt meghajtók felderítésének próbái (#629): a Linux csatolási pontjai, a `DCIM` mappa
//! felismerése és a Windows meghajtólistájának szűrése.

use std::fs;
use std::path::{Path, PathBuf};

use super::*;

struct Mappa(PathBuf);

impl Mappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let egyedi = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let gyoker = std::env::temp_dir().join(format!("picarust-eszkoz-{nev}-{egyedi}"));
        fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for Mappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A Windows tallózó mindhárom szűrője a PicasaPy-é; a "Kép- és filmfájlok" minden ismert
/// nyers és videóformátumot mutat, a "Képfájlok" videót nem.
#[test]
fn a_windows_fajlszuro_minden_ismert_formatumot_mutat_685() {
    let szuro = windows_fajlszuro();
    let mezok: Vec<&str> = szuro.split('|').collect();
    assert_eq!(mezok.len(), 6, "{szuro}");
    assert_eq!(
        [mezok[0], mezok[2], mezok[4]],
        ["Kép- és filmfájlok", "Képfájlok", "Minden fájl (*.*)"]
    );
    let mintak: Vec<&str> = mezok[1].split(';').collect();
    let csoportok =
        pr_scan::fajltipusok::kikapcsolt_kiterjesztesek(&pr_scan::fajltipusok::CSOPORTOK);
    for kiterjesztes in csoportok
        .iter()
        .map(String::as_str)
        .chain([".jpg", ".jpeg", ".jpe"])
    {
        let minta = format!("*{kiterjesztes}");
        assert!(
            mintak.contains(&minta.as_str()),
            "{minta} hiányzik: {szuro}"
        );
    }
    let kepek: Vec<&str> = mezok[3].split(';').collect();
    assert!(kepek.contains(&"*.nef") && kepek.contains(&"*.jpg"));
    assert!(!kepek.contains(&"*.mp4") && !kepek.contains(&"*.mov"));
    assert_eq!(mezok[5], "*.*");
}

/// A `DCIM` mappa neve kis- és nagybetűtől függetlenül számít; az ilyen nevű fájl nem mappa.
#[test]
fn a_dcim_mappa_kis_es_nagybetutol_fuggetlenul_szamit_a_fajl_nem() -> Result<(), String> {
    let tar = Mappa::uj("dcim")?;
    let kisbetus = tar.0.join("kisbetus");
    let fajlos = tar.0.join("fajlos");
    let ures = tar.0.join("ures");
    fs::create_dir_all(kisbetus.join("dcim")).map_err(|e| e.to_string())?;
    fs::create_dir_all(&fajlos).map_err(|e| e.to_string())?;
    fs::write(fajlos.join("DCIM"), b"nem mappa").map_err(|e| e.to_string())?;
    fs::create_dir_all(ures.join("Kepek")).map_err(|e| e.to_string())?;

    assert!(van_dcim_mappa(&kisbetus));
    assert!(!van_dcim_mappa(&fajlos));
    assert!(!van_dcim_mappa(&ures));
    assert!(!van_dcim_mappa(&tar.0.join("nincs-ilyen")));
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn csatolas(pont: &str, tipus: &str) -> String {
    format!("36 25 8:17 / {pont} rw,nosuid,nodev shared:1 - {tipus} /dev/sdb1 rw\n")
}

/// Csak a `/media` és a `/run/media` alatti csatolási pont forrás; maga a két gyökér, a hasonló
/// nevű más mappa és a rendszer többi kötete nem.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn csak_a_media_alatti_csatolasi_pont_forras() {
    let mountinfo = [
        csatolas("/", "ext4"),
        csatolas("/home", "ext4"),
        csatolas("/media", "tmpfs"),
        csatolas("/run/media", "tmpfs"),
        csatolas("/mediatar/lemez", "ext4"),
        csatolas("/run/media/anna/KAMERA", "vfat"),
        csatolas("/media/anna/PENDRIVE", "exfat"),
    ]
    .concat();

    assert_eq!(
        linux_mountinfo_pontok(&mountinfo),
        vec![
            ("/media/anna/PENDRIVE".to_owned(), "PENDRIVE".to_owned()),
            ("/run/media/anna/KAMERA".to_owned(), "KAMERA".to_owned()),
        ]
    );
}

/// A csatolási pont nevében a szóköz, a tabulátor és a fordított perjel oktális alakban áll; a
/// visszafejtett útvonal és név az eredeti.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_csatolasi_pont_oktalis_jelei_visszafejtve_jelennek_meg() {
    let mountinfo = [
        csatolas("/media/anna/SD\\040KARTYA", "vfat"),
        csatolas("/media/anna/tab\\011nev", "vfat"),
        csatolas("/media/anna/per\\134jel", "vfat"),
        // a fordított perjel utáni számjegyek nem újabb oktális jel
        csatolas("/media/anna/szo\\134040veg", "vfat"),
    ]
    .concat();

    assert_eq!(
        linux_mountinfo_pontok(&mountinfo),
        vec![
            ("/media/anna/SD KARTYA".to_owned(), "SD KARTYA".to_owned()),
            ("/media/anna/per\\jel".to_owned(), "per\\jel".to_owned()),
            (
                "/media/anna/szo\\040veg".to_owned(),
                "szo\\040veg".to_owned()
            ),
            ("/media/anna/tab\tnev".to_owned(), "tab\tnev".to_owned()),
        ]
    );
}

/// A hálózati fájlrendszer a `/media` alatt sem forrás; a csonka sor kimarad, az ugyanoda
/// kétszer csatolt kötet egyszer szerepel.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_halozati_kotet_es_a_csonka_sor_kimarad_az_ismetlodes_egyszer_szerepel() {
    const HALOZATI: [&str; 8] = [
        "nfs",
        "nfs4",
        "cifs",
        "smb3",
        "smbfs",
        "sshfs",
        "fuse.sshfs",
        "davfs",
    ];
    let mut mountinfo: String = HALOZATI
        .iter()
        .enumerate()
        .map(|(sorszam, tipus)| csatolas(&format!("/media/anna/halo{sorszam}"), tipus))
        .collect();
    mountinfo.push_str("36 25 8:17 / /media/anna/CSONKA\n");
    mountinfo.push_str(&csatolas("/media/anna/KAMERA", "vfat"));
    mountinfo.push_str(&csatolas("/media/anna/KAMERA", "vfat"));

    assert_eq!(
        linux_mountinfo_pontok(&mountinfo),
        vec![("/media/anna/KAMERA".to_owned(), "KAMERA".to_owned())]
    );
}

fn dcim_a_d_es_az_e_meghajton(gyoker: &Path) -> bool {
    gyoker == Path::new("D:\\") || gyoker == Path::new("E:\\")
}

/// Windowson a cserélhető meghajtó mindig forrás, a többi helyi kötet akkor, ha a gyökerében
/// `DCIM` mappa áll (a lelet 1.5 pontja, PicasaPy `discover_windows_mounted_sources`).
#[test]
fn windowson_a_dcim_mappas_nem_cserelheto_helyi_meghajto_is_forras() {
    let kimenet = "C:\\|Fixed|Rendszer\r\nD:\\|Fixed|Adat\r\nE:\\|Removable|KAMERA\r\n\
        F:\\|Removable|\r\nG:\\|CDRom|Lemez\r\n";

    assert_eq!(
        windows_meghajto_sorok(kimenet, dcim_a_d_es_az_e_meghajton),
        vec![
            Meghajto::uj("D:\\", "Adat", true),
            Meghajto::uj("E:\\", "KAMERA", true),
            // címke nélkül a meghajtó betűjele a név; `DCIM` nélkül a forrásról nem törölhet
            Meghajto::uj("F:\\", "F:\\", false),
        ]
    );
}

/// A címkében álló elválasztójel a címke része; az üres és a hiányos sor kimarad.
#[test]
fn a_windows_meghajtosor_cimkeje_elvalasztojelet_is_tartalmazhat() {
    let kimenet = "\r\nnincs-elvalaszto\r\n|Removable|ures-ut\r\nH:\\|Removable|A|B\r\n";

    assert_eq!(
        windows_meghajto_sorok(kimenet, |_| false),
        vec![Meghajto::uj("H:\\", "A|B", false)]
    );
}
