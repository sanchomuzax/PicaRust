//! Az ürülő gyökér mintái a PicasaPy futtatott kimenete ellen (#282).
//!
//! A mérce a `tests/valtozas_meres.py`; a mintalista annak a `_Minta` listájával azonos.

use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::{self, TryRecvError};

#[cfg(unix)]
use super::EngedelyVisszaallito;
use super::{mappafigyelo_lepes, Eredmeny, TesztMappa};

pub const PICASAPY_URES_GYOKER_MERES: &str = r###"gyoker_egyetlen_nem_kep_fajllal|1|1|kep.jpg
gyoker_egyetlen_ures_mappaval|1|1|kep.jpg
gyoker_csak_picasa_ini|1|0|
gyoker_csak_regi_picasa_ini|1|0|
kiurult_almappa_csak_inivel|1|0|
rejtett_mappa_csak_inivel|1|1|kep.jpg
"###;

/// Ezek a sorok csak unixon mérhetők: Windowson a mode-0 mappa olvasható marad, ezért ott sem a
/// mérő nem írja ki, sem a teszt nem várja őket.
#[cfg(unix)]
pub const PICASAPY_OLVASHATATLAN_MERES: &str = r###"gyoker_olvashatatlan_almappaval|1|1|kep.jpg
olvashatatlan_almappa_kepes_testverrel|3|2|testver.jpg,zart.jpg
gyoker_ini_es_olvashatatlan_almappa|2|1|zart.jpg
"###;

/// Egy ürülő gyökér minta: az `album/kep.jpg` törlése utáni állapot.
#[derive(Clone, Copy)]
struct Minta {
    nev: &'static str,
    /// Az első bejárás előtt létrehozott további képek.
    kepek: &'static [&'static str],
    /// Az album törlése után létrehozott üres mappák és fájlok.
    mappak: &'static [&'static str],
    fajlok: &'static [&'static str],
    /// Az olvashatatlanná (mode 0) tett almappa.
    zart: Option<&'static str>,
}

const URES_MINTA: Minta = Minta {
    nev: "",
    kepek: &[],
    mappak: &[],
    fajlok: &[],
    zart: None,
};

const URES_GYOKER_MINTAK: [Minta; 6] = [
    Minta {
        nev: "gyoker_egyetlen_nem_kep_fajllal",
        fajlok: &["jegyzet.txt"],
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_egyetlen_ures_mappaval",
        mappak: &["ures"],
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_csak_picasa_ini",
        fajlok: &[".picasa.ini"],
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_csak_regi_picasa_ini",
        fajlok: &["Picasa.ini"],
        ..URES_MINTA
    },
    Minta {
        nev: "kiurult_almappa_csak_inivel",
        fajlok: &["album/.picasa.ini"],
        ..URES_MINTA
    },
    Minta {
        nev: "rejtett_mappa_csak_inivel",
        fajlok: &[".picasaoriginals/.picasa.ini"],
        ..URES_MINTA
    },
];

#[cfg(unix)]
const OLVASHATATLAN_MINTAK: [Minta; 3] = [
    Minta {
        nev: "gyoker_olvashatatlan_almappaval",
        zart: Some("olvashatatlan"),
        ..URES_MINTA
    },
    Minta {
        nev: "olvashatatlan_almappa_kepes_testverrel",
        kepek: &["testver/testver.jpg", "zart/zart.jpg"],
        zart: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_ini_es_olvashatatlan_almappa",
        kepek: &["zart/zart.jpg"],
        fajlok: &[".picasa.ini"],
        zart: Some("zart"),
        ..URES_MINTA
    },
];

fn fajlt_ir(ut: &Path, tartalom: &[u8]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::write(ut, tartalom).map_err(|hiba| hiba.to_string())
}

#[cfg(unix)]
fn jogokat_allit(ut: &Path, mod_: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(ut, std::fs::Permissions::from_mode(mod_))
        .map_err(|hiba| hiba.to_string())
}

/// Mode-0 mappát készít; a visszaadott őr bukáskor is visszaállítja a jogokat.
#[cfg(unix)]
fn olvashatatlanna_tesz(mappa: &Path) -> Result<EngedelyVisszaallito, String> {
    std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    jogokat_allit(mappa, 0o000)?;
    Ok(EngedelyVisszaallito {
        ut: mappa.to_path_buf(),
        mod_: 0o755,
    })
}

#[cfg(not(unix))]
fn olvashatatlanna_tesz(mappa: &Path) -> Result<(), String> {
    Err(format!(
        "az olvashatatlan mappás minta csak unixon mérhető: {}",
        mappa.display()
    ))
}

/// Lefuttat egy mintát az `alap` mappában, és a mérő sorával azonos alakú sort ad.
fn minta_sora(minta: &Minta, alap: &Path) -> Result<String, String> {
    let gyoker = alap.join("keptar");
    let album = gyoker.join("album");
    let kep = album.join("kep.jpg");
    fajlt_ir(&kep, b"kep")?;
    for nev in minta.kepek {
        fajlt_ir(&gyoker.join(nev), b"kep")?;
    }
    let mut elozo = pr_scan::fa_beolvas_hibaval(&gyoker).mappak;
    let kezdo_db: usize = elozo.iter().map(|mappa| mappa.fotok.len()).sum();

    std::fs::remove_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    for nev in minta.mappak {
        std::fs::create_dir_all(gyoker.join(nev)).map_err(|hiba| hiba.to_string())?;
    }
    for nev in minta.fajlok {
        fajlt_ir(&gyoker.join(nev), b"[Picasa]\n")?;
    }
    let _orzo = minta
        .zart
        .map(|nev| olvashatatlanna_tesz(&gyoker.join(nev)))
        .transpose()?;

    let (ki, be) = mpsc::channel();
    let valtozott = mappafigyelo_lepes(&gyoker, &mut elozo, &mut HashSet::new(), &ki)
        .ok_or_else(|| "a mappafigyelő leállt".to_string())?;
    if valtozott {
        let Ok(Eredmeny::Valtozasok { valtozasok, mappak }) = be.try_recv() else {
            return Err(format!("{}: hiányzik a változáslista", minta.nev));
        };
        assert!(valtozasok.megszunt_kepek.contains(&kep), "{}", minta.nev);
        assert_eq!(mappak, elozo, "{}", minta.nev);
    } else {
        assert!(
            matches!(be.try_recv(), Err(TryRecvError::Empty)),
            "{}",
            minta.nev
        );
    }

    let nevek = elozo
        .iter()
        .flat_map(|mappa| mappa.fotok.iter())
        .filter_map(|foto| foto.ut.file_name())
        .map(|fajlnev| fajlnev.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert_eq!(valtozott, nevek.len() != kezdo_db, "{}", minta.nev);
    Ok(format!(
        "{}|{kezdo_db}|{}|{}\n",
        minta.nev,
        nevek.len(),
        nevek.join(",")
    ))
}

fn tablat_merek(mintak: &[Minta], alap: &Path) -> Result<String, String> {
    mintak
        .iter()
        .map(|minta| minta_sora(minta, &alap.join(minta.nev)))
        .collect()
}

#[test]
fn a_picasapy_ures_gyoker_kimenete_egyezik() -> Result<(), String> {
    let alap = TesztMappa::uj()?;
    assert_eq!(
        tablat_merek(&URES_GYOKER_MINTAK, &alap)?,
        PICASAPY_URES_GYOKER_MERES
    );
    Ok(())
}

/// A gyerekfolyamatnak átadott munkamappa környezeti változója.
#[cfg(unix)]
const JOGTALAN_ALAP: &str = "PICARUST_JOGTALAN_ALAP";

/// Igaz, ha a mode-0 mappa ennek a folyamatnak tényleg olvashatatlan (rootnak nem az).
#[cfg(unix)]
fn chmod_tilt(alap: &Path) -> Result<bool, String> {
    let proba = alap.join("proba");
    let orzo = olvashatatlanna_tesz(&proba)?;
    let tilt = std::fs::read_dir(&proba).is_err();
    drop(orzo);
    std::fs::remove_dir(&proba).map_err(|hiba| hiba.to_string())?;
    Ok(tilt)
}

/// A megnevezett tesztet uid/gid 65534-es gyerekfolyamatban futtatja az `alap` mappában, hogy
/// a bejárás rootként futtatott tesztsorban is valódi olvasási hibát kapjon.
#[cfg(unix)]
fn jogtalan_gyerekben(alap: &Path, teszt: &str) -> Result<(), String> {
    use std::os::unix::process::CommandExt;

    let szulo = alap
        .parent()
        .ok_or_else(|| format!("a munkamappának nincs szülője: {}", alap.display()))?;
    jogokat_allit(szulo, 0o755)?;
    jogokat_allit(alap, 0o777)?;
    let exe = std::env::current_exe().map_err(|hiba| hiba.to_string())?;
    let kimenet = std::process::Command::new(exe)
        .arg(teszt)
        .env(JOGTALAN_ALAP, alap)
        .uid(65534)
        .gid(65534)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    let stdout = String::from_utf8_lossy(&kimenet.stdout);
    // A "1 passed" nélküli siker azt jelentené, hogy a szűrő egyetlen tesztet sem talált.
    if kimenet.status.success() && stdout.contains("1 passed") {
        return Ok(());
    }
    Err(format!(
        "a jogtalan gyerekfolyamat elbukott (stdout: {stdout}, stderr: {})",
        String::from_utf8_lossy(&kimenet.stderr)
    ))
}

#[cfg(unix)]
fn olvashatatlan_tablat_vet_ossze(alap: &Path) -> Result<(), String> {
    assert_eq!(
        tablat_merek(&OLVASHATATLAN_MINTAK, alap)?,
        PICASAPY_OLVASHATATLAN_MERES
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_picasapy_olvashatatlan_almappa_kimenete_egyezik() -> Result<(), String> {
    if let Some(alap) = std::env::var_os(JOGTALAN_ALAP) {
        let alap = Path::new(&alap);
        assert!(
            chmod_tilt(alap)?,
            "a gyerekfolyamat is olvassa a mode-0 mappát"
        );
        return olvashatatlan_tablat_vet_ossze(alap);
    }
    let alap = TesztMappa::uj()?;
    if chmod_tilt(&alap)? {
        olvashatatlan_tablat_vet_ossze(&alap)
    } else {
        jogtalan_gyerekben(&alap, "a_picasapy_olvashatatlan_almappa_kimenete_egyezik")
    }
}
