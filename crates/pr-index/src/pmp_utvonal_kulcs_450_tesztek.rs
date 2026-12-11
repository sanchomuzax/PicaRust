use std::cell::Cell;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use super::{halozati_mountok, tavoli_meghajtok_lekerdezese};
use super::{
    path_key, path_key_kulcs, path_key_with, szeles_szakaszokat_alakit, windows_kulcs_szakasz,
    windows_ut_halozati_e, Halozat,
};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn mappa() -> Result<TesztMappa, String> {
    let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?
        .join(".tmp");
    fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
    let cel = gyoker.join(format!("pmp-450-path-{}-{sorszam}", std::process::id()));
    fs::create_dir(&cel).map_err(|hiba| hiba.to_string())?;
    Ok(TesztMappa(cel))
}

/// A várt kulcs a vizsgált függvénytől függetlenül: Windowson kisbetűs és visszaperjeles.
fn vart_kulcs(ut: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(ut.display().to_string().to_lowercase().replace('/', "\\"))
    } else {
        ut.to_path_buf()
    }
}

/// A feloldás meghívását figyeli; a hálózati útra a kulcsképzés nem hívhatja.
fn feloldast_hiv(ut: &Path, windows_e: bool, halozat: &Halozat<'_>) -> (bool, PathBuf) {
    let meghivva = Cell::new(false);
    let kulcs = path_key_with(ut, windows_e, halozat, |bemenet| {
        meghivva.set(true);
        Ok::<_, io::Error>(bemenet.to_path_buf())
    });
    (meghivva.get(), kulcs)
}

#[test]
fn pmp_450_nemletezo_path_key_pontjai() -> Result<(), String> {
    let mappa = mappa()?;
    let bemenet = mappa.0.join("hianyzik").join("..").join("Album");
    let cwd = std::env::current_dir().map_err(|hiba| hiba.to_string())?;
    let relative = PathBuf::from(format!("pmp-450-rel-{}", std::process::id()))
        .join("..")
        .join("Album");

    assert_eq!(path_key(&bemenet), vart_kulcs(&mappa.0.join("Album")));
    assert_eq!(path_key(Path::new("")), PathBuf::new());
    assert_eq!(path_key(Path::new(".")), vart_kulcs(&cwd));
    assert_eq!(path_key(&relative), vart_kulcs(&cwd.join("Album")));
    Ok(())
}

#[cfg(unix)]
#[test]
fn pmp_450_a_nemletezo_utvegi_resz_feloldja_a_lemezo_szintaktikus_linket() -> Result<(), String> {
    let mappa = mappa()?;
    let cel = mappa.0.join("cel");
    fs::create_dir(&cel).map_err(|hiba| hiba.to_string())?;
    let link = mappa.0.join("link");
    std::os::unix::fs::symlink(&cel, &link).map_err(|hiba| hiba.to_string())?;
    let bemenet = link.join("hianyzik").join("..").join("Album");

    assert_eq!(path_key(&bemenet), cel.join("Album"));
    Ok(())
}

/// Az elvárt kulcsok a PicasaPy 3.12 `path_key` futtatásából valók (`GY` = a próbamappa).
#[cfg(unix)]
#[test]
fn pmp_450_a_logo_link_celjat_a_picasapy_szerint_koveti() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    let mappa = mappa()?;
    let gy = &mappa.0;
    let link = |cel: &Path, nev: &str| symlink(cel, gy.join(nev)).map_err(|hiba| hiba.to_string());
    link(Path::new("nincs/cel"), "logo_rel")?;
    link(&gy.join("masik").join("cel"), "logo_abs")?;
    fs::create_dir(gy.join("al")).map_err(|hiba| hiba.to_string())?;
    link(Path::new("../szomszed"), "al/logo_fel")?;
    link(Path::new("logo_rel"), "lanc")?;

    for (bemenet, vart) in [
        ("logo_rel", "nincs/cel"),
        ("logo_rel/tovabbi", "nincs/cel/tovabbi"),
        ("logo_abs", "masik/cel"),
        ("al/logo_fel", "szomszed"),
        ("lanc/x", "nincs/cel/x"),
        ("logo_rel/../y", "nincs/y"),
    ] {
        assert_eq!(path_key(&gy.join(bemenet)), gy.join(vart), "{bemenet}");
    }
    Ok(())
}

/// A PicasaPy a hurokra `RuntimeError`-t ad; itt a kulcsképzés nem akad el és nem omlik össze,
/// a szövegesen feloldott utat adja.
#[cfg(unix)]
#[test]
fn pmp_450_a_hurkos_link_nem_akasztja_meg_a_kulcskepzest() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    let mappa = mappa()?;
    let gy = &mappa.0;
    let link = |cel: &str, nev: &str| symlink(cel, gy.join(nev)).map_err(|hiba| hiba.to_string());
    link("hurok_b", "hurok_a")?;
    link("hurok_a", "hurok_b")?;
    link("onmaga/onmaga", "onmaga")?;

    for bemenet in ["hurok_a", "hurok_a/x", "onmaga"] {
        assert_eq!(path_key(&gy.join(bemenet)), gy.join(bemenet), "{bemenet}");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn pmp_450_a_nem_utf8_nevu_mappak_kulcsa_nem_esik_egybe() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let mappa = mappa()?;
    let egyik = mappa.0.join(OsStr::from_bytes(b"kep-\xff"));
    let masik = mappa.0.join(OsStr::from_bytes(b"kep-\xfe"));
    fs::create_dir(&egyik).map_err(|hiba| hiba.to_string())?;
    fs::create_dir(&masik).map_err(|hiba| hiba.to_string())?;

    assert_eq!(path_key(&egyik), egyik);
    assert_eq!(path_key(&masik), masik);
    // a windowsos (kisbetűsítő) kulcsalak sem moshatja össze őket
    assert_ne!(
        path_key_kulcs(egyik.clone(), true),
        path_key_kulcs(masik.clone(), true)
    );
    Ok(())
}

/// A Windows 16 bites nevein a pár nélküli helyettesítő a kulcsban is megmarad.
#[test]
fn pmp_450_a_par_nelkuli_helyettesito_nem_mosodik_ossze_a_windowsos_kulcsban() {
    let kulcs = |egyseg: u16| {
        let mut egysegek: Vec<u16> = r"\\?\C:\Kep-".encode_utf16().collect();
        egysegek.push(egyseg);
        egysegek.extend("/A".encode_utf16());
        szeles_szakaszokat_alakit(egysegek, windows_kulcs_szakasz)
    };
    let mut vart: Vec<u16> = r"c:\kep-".encode_utf16().collect();
    vart.push(0xD800);
    vart.extend(r"\a".encode_utf16());

    assert_eq!(kulcs(0xD800), vart);
    assert_ne!(kulcs(0xD800), kulcs(0xD801));
}

#[test]
fn pmp_450_a_windowsos_path_key_eltavolitja_a_canonicalize_kiterjesztett_elotagat() {
    let kulcs = path_key_kulcs(PathBuf::from(r"\\?\C:\Photos\Album"), true);

    assert_eq!(kulcs, PathBuf::from(r"c:\photos\album"));
}

#[test]
fn pmp_450_a_windows_path_key_kisbetusit_de_nem_casefoldol() {
    let kulcs = path_key_kulcs(PathBuf::from(r"\\?\C:\Photos\Straße"), true);

    assert_eq!(kulcs, PathBuf::from(r"c:\photos\straße"));
}

#[test]
fn pmp_450_a_halozati_path_key_nem_hiv_feloldast() {
    let meghajtok = HashSet::from(['Z']);
    let halozat = Halozat {
        mountok: &[],
        tavoli_meghajtok: Some(&meghajtok),
    };

    for halozati in [r"\\NAS\megosztas\album", r"Z:\album", "//NAS/megosztas/x"] {
        let (meghivva, _) = feloldast_hiv(Path::new(halozati), true, &halozat);
        assert!(!meghivva, "{halozati}");
    }
    let (meghivva, _) = feloldast_hiv(Path::new(r"C:\kepek"), true, &halozat);
    assert!(meghivva);
}

/// A PicasaPy-ban sikertelen `QueryDosDeviceW` után a meghajtó nem hálózati.
#[test]
fn pmp_450_a_sikertelen_meghajtolekerdezes_utan_a_betujeles_ut_helyi() {
    let halozat = Halozat {
        mountok: &[],
        tavoli_meghajtok: None,
    };

    assert!(!windows_ut_halozati_e(r"Z:\album", None));
    assert!(windows_ut_halozati_e(r"\\NAS\megosztas", None));
    let (meghivva, _) = feloldast_hiv(Path::new(r"Z:\album"), true, &halozat);
    assert!(meghivva);
}

#[cfg(unix)]
const MOUNT_TABLA: &str = "\
/dev/root / ext4 rw,relatime 0 0\n\
szerver:/export /mnt/pmp450 nfs4 rw,relatime 0 0\n\
//nas/foto /mnt/pmp\\040szokoz cifs rw 0 0\n\
tmpfs /mnt/helyi tmpfs rw 0 0\n";

#[cfg(unix)]
#[test]
fn pmp_450_a_linux_halozati_mount_alatti_ut_nem_hiv_feloldast() {
    let mountok = halozati_mountok(MOUNT_TABLA);
    assert_eq!(
        mountok,
        [
            PathBuf::from("/mnt/pmp450"),
            PathBuf::from("/mnt/pmp szokoz")
        ]
    );
    let halozat = Halozat {
        mountok: &mountok,
        tavoli_meghajtok: None,
    };

    let (meghivva, kulcs) = feloldast_hiv(Path::new("/mnt/pmp450/a/../b"), false, &halozat);
    assert!(!meghivva);
    assert_eq!(kulcs, PathBuf::from("/mnt/pmp450/b"));
    let (meghivva, _) = feloldast_hiv(Path::new("/mnt/pmp szokoz/x"), false, &halozat);
    assert!(!meghivva);
    let (meghivva, _) = feloldast_hiv(Path::new("/mnt/helyi/x"), false, &halozat);
    assert!(meghivva);
}

/// A PicasaPy `fajlrendszer_gyoker` mérése `/mnt/pmp450` hálózati mounttal (3.12): a
/// `normpath(abspath())` utáni alakot veti össze, a pontosan két kezdő perjel megmarad.
#[cfg(unix)]
#[test]
fn pmp_450_a_mount_osszevetes_elott_a_picasapy_szerint_normalizal() {
    let mountok = halozati_mountok(MOUNT_TABLA);
    let halozat = Halozat {
        mountok: &mountok,
        tavoli_meghajtok: None,
    };

    for (ut, halozati) in [
        ("/tmp/../mnt/pmp450/x", true),
        ("/mnt/pmp450/../helyi", false),
        ("/mnt/pmp450", true),
        ("/mnt/pmp450/./x", true),
        ("/mnt//pmp450/x", true),
        ("//mnt/pmp450/x", false),
        ("///mnt/pmp450/x", true),
        ("/mnt/pmp450x/y", false),
        ("/../mnt/pmp450/x", true),
    ] {
        let (meghivva, _) = feloldast_hiv(Path::new(ut), false, &halozat);
        assert_eq!(!meghivva, halozati, "{ut}");
    }
}

#[cfg(unix)]
#[test]
fn pmp_450_a_meghajtolekerdezes_idokorlat_utan_feladja() {
    let mut parancs = Command::new("sleep");
    parancs.arg("20");
    let kezdet = Instant::now();

    let meghajtok = tavoli_meghajtok_lekerdezese(parancs, Duration::from_millis(200));

    assert_eq!(meghajtok, None);
    assert!(
        kezdet.elapsed() < Duration::from_secs(10),
        "{:?}",
        kezdet.elapsed()
    );
}

#[cfg(unix)]
#[test]
fn pmp_450_a_meghajtolekerdezes_a_sikeres_kimenet_betuit_adja() {
    let mut parancs = Command::new("printf");
    parancs.arg("z\\r\\nY\\r\\n");
    let hosszu = Duration::from_secs(10);

    assert_eq!(
        tavoli_meghajtok_lekerdezese(parancs, hosszu),
        Some(HashSet::from(['Z', 'Y']))
    );
    assert_eq!(
        tavoli_meghajtok_lekerdezese(Command::new("false"), hosszu),
        None
    );
}
