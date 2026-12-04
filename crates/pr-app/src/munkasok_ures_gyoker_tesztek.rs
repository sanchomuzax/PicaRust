//! Az ürülő gyökér mintái a PicasaPy futtatott kimenete ellen (#282, #306).
//!
//! A mérce a `tests/valtozas_meres.py`; a mintalisták annak a `_Minta` listáival azonosak.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, TryRecvError};

#[cfg(unix)]
use super::EngedelyVisszaallito;
use super::{konyvtar, mappafigyelo_lepes, Eredmeny, TesztMappa};

pub const PICASAPY_URES_GYOKER_MERES: &str = r###"gyoker_egyetlen_nem_kep_fajllal|1|1|kep.jpg
gyoker_egyetlen_ures_mappaval|1|1|kep.jpg
gyoker_csak_picasa_ini|1|0|
gyoker_csak_regi_picasa_ini|1|0|
kiurult_almappa_csak_inivel|1|0|
rejtett_mappa_csak_inivel|1|1|kep.jpg
"###;

pub const PICASAPY_NEVSZURT_MERES: &str = r###"gyoker_csak_temp_mappaval|1|0|
gyoker_csak_originals_mappaval_keppel|1|0|
gyoker_csak_thumbs_mappaval_keppel|1|0|
ures_almappaban_nevszurt_mappa|1|0|
rejtett_mappaban_nevszurt_mappa|1|1|kep.jpg
gyoker_temp_nevu_fajllal|1|1|kep.jpg
gyoker_temp2_mappaval|1|1|kep.jpg
nevszurt_mappa_uj_kepe_nem_latszik|2|1|testver.jpg
regi_nevszurt_mappa_kepe_nem_latszik|1|0|
"###;

/// Ezek a sorok csak unixon mérhetők: Windowson a mode-0 mappa olvasható marad, ezért ott sem a
/// mérő nem írja ki, sem a teszt nem várja őket.
#[cfg(unix)]
pub const PICASAPY_OLVASHATATLAN_MERES: &str = r###"gyoker_olvashatatlan_almappaval|1|1|kep.jpg
olvashatatlan_almappa_kepes_testverrel|3|2|testver.jpg,zart.jpg
gyoker_ini_es_olvashatatlan_almappa|2|1|zart.jpg
nevszurt_es_olvashatatlan_almappa|2|1|zart.jpg
linkelt_olvashatatlan_celmappa|3|2|kulso.jpg,testver.jpg
linkelt_elerhetetlen_celut|3|2|kulso.jpg,testver.jpg
"###;

/// Csak unixon mérhetők: Windowson a szimbolikus link létrehozásához külön jog kell.
#[cfg(unix)]
pub const PICASAPY_LINK_MERES: &str = r###"uj_linkelt_almappa_keppel|1|1|kulso.jpg
uj_linkelt_almappa_csak_inivel|1|0|
uj_linkelt_ures_almappa|1|1|kep.jpg
regi_linkelt_almappa_keppel|2|1|kulso.jpg
linkelt_almappa_kiurul_ini_marad|2|0|
linkelt_almappa_torott_linkke_valik|2|2|kep.jpg,kulso.jpg
torott_linkelt_almappa_testver_mellett|3|1|testver.jpg
linkelt_almappa_linkhurokka_valik|3|2|kulso.jpg,testver.jpg
nevszurt_nevu_link_kepes_mappara|1|0|
nevszurt_nevu_torott_link|1|1|kep.jpg
rejtett_link_kepes_mappara|1|1|kep.jpg
link_nevszurt_nevu_celra|1|1|kulso.jpg
korbe_mutato_link|1|1|kep.jpg
rendszerutra_mutato_link|1|1|kep.jpg
kepfajlra_mutato_link|1|1|masolat.jpg
"###;

/// Egy szimbolikus link: (link, cél).
type Link = (&'static str, &'static str);

/// Egy ürülő gyökér minta: az `album/kep.jpg` törlése utáni állapot. Minden útvonal a képtár
/// gyökeréhez képest értendő, a `../` kezdetű a képtáron kívül van.
#[derive(Clone, Copy)]
struct Minta {
    nev: &'static str,
    /// Az első bejárás előtt létrehozott további képek.
    kepek: &'static [&'static str],
    /// Az album törlése után létrehozott üres mappák és fájlok.
    mappak: &'static [&'static str],
    fajlok: &'static [&'static str],
    /// Az olvashatatlanná (mode 0) tett mappa.
    zart: Option<&'static str>,
    /// Az első bejárás előtt, illetve a törlések után létrehozott szimbolikus linkek.
    kezdo_linkek: &'static [Link],
    linkek: &'static [Link],
    /// Az albummal együtt törölt további mappák és linkek.
    torlendo: &'static [&'static str],
}

const URES_MINTA: Minta = Minta {
    nev: "",
    kepek: &[],
    mappak: &[],
    fajlok: &[],
    zart: None,
    kezdo_linkek: &[],
    linkek: &[],
    torlendo: &[],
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

const NEVSZURT_MINTAK: [Minta; 9] = [
    Minta {
        nev: "gyoker_csak_temp_mappaval",
        mappak: &["temp"],
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_csak_originals_mappaval_keppel",
        fajlok: &["Originals/regi.jpg"],
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_csak_thumbs_mappaval_keppel",
        fajlok: &["Thumbs/kicsi.jpg"],
        ..URES_MINTA
    },
    Minta {
        nev: "ures_almappaban_nevszurt_mappa",
        mappak: &["ures/temp"],
        ..URES_MINTA
    },
    Minta {
        nev: "rejtett_mappaban_nevszurt_mappa",
        mappak: &[".rejtett/temp"],
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_temp_nevu_fajllal",
        fajlok: &["temp"],
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_temp2_mappaval",
        mappak: &["temp2"],
        ..URES_MINTA
    },
    Minta {
        nev: "nevszurt_mappa_uj_kepe_nem_latszik",
        kepek: &["testver/testver.jpg"],
        fajlok: &["temp/uj.jpg"],
        ..URES_MINTA
    },
    Minta {
        nev: "regi_nevszurt_mappa_kepe_nem_latszik",
        kepek: &["Originals/eredeti.jpg"],
        ..URES_MINTA
    },
];

/// Egy képtáron kívüli kép, és a mappájára mutató link.
#[cfg(unix)]
const KULSO_KEP: &str = "../kulso/kulso.jpg";
#[cfg(unix)]
const KULSO_LINK: &[Link] = &[("link", "../kulso")];

#[cfg(unix)]
const OLVASHATATLAN_MINTAK: [Minta; 6] = [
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
    Minta {
        nev: "nevszurt_es_olvashatatlan_almappa",
        kepek: &["zart/zart.jpg"],
        mappak: &["temp"],
        zart: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "linkelt_olvashatatlan_celmappa",
        kepek: &["testver/testver.jpg", KULSO_KEP],
        kezdo_linkek: KULSO_LINK,
        zart: Some("../kulso"),
        ..URES_MINTA
    },
    Minta {
        nev: "linkelt_elerhetetlen_celut",
        kepek: &["testver/testver.jpg", "../szulo/kulso/kulso.jpg"],
        kezdo_linkek: &[("link", "../szulo/kulso")],
        zart: Some("../szulo"),
        ..URES_MINTA
    },
];

#[cfg(unix)]
const LINK_MINTAK: [Minta; 15] = [
    Minta {
        nev: "uj_linkelt_almappa_keppel",
        kepek: &[KULSO_KEP],
        linkek: KULSO_LINK,
        ..URES_MINTA
    },
    Minta {
        nev: "uj_linkelt_almappa_csak_inivel",
        fajlok: &["../kulso/.picasa.ini"],
        linkek: KULSO_LINK,
        ..URES_MINTA
    },
    Minta {
        nev: "uj_linkelt_ures_almappa",
        mappak: &["../kulso"],
        linkek: KULSO_LINK,
        ..URES_MINTA
    },
    Minta {
        nev: "regi_linkelt_almappa_keppel",
        kepek: &[KULSO_KEP],
        kezdo_linkek: KULSO_LINK,
        ..URES_MINTA
    },
    Minta {
        nev: "linkelt_almappa_kiurul_ini_marad",
        kepek: &[KULSO_KEP],
        kezdo_linkek: KULSO_LINK,
        torlendo: &["../kulso"],
        fajlok: &["../kulso/.picasa.ini"],
        ..URES_MINTA
    },
    Minta {
        nev: "linkelt_almappa_torott_linkke_valik",
        kepek: &[KULSO_KEP],
        kezdo_linkek: KULSO_LINK,
        torlendo: &["../kulso"],
        ..URES_MINTA
    },
    Minta {
        nev: "torott_linkelt_almappa_testver_mellett",
        kepek: &["testver/testver.jpg", KULSO_KEP],
        kezdo_linkek: KULSO_LINK,
        torlendo: &["../kulso"],
        ..URES_MINTA
    },
    Minta {
        nev: "linkelt_almappa_linkhurokka_valik",
        kepek: &["testver/testver.jpg", KULSO_KEP],
        kezdo_linkek: KULSO_LINK,
        torlendo: &["link"],
        linkek: &[("link", "link")],
        ..URES_MINTA
    },
    Minta {
        nev: "nevszurt_nevu_link_kepes_mappara",
        kepek: &[KULSO_KEP],
        linkek: &[("temp", "../kulso")],
        ..URES_MINTA
    },
    Minta {
        nev: "nevszurt_nevu_torott_link",
        linkek: &[("temp", "../nincs_ilyen")],
        ..URES_MINTA
    },
    Minta {
        nev: "rejtett_link_kepes_mappara",
        kepek: &[KULSO_KEP],
        linkek: &[(".rejtett", "../kulso")],
        ..URES_MINTA
    },
    Minta {
        nev: "link_nevszurt_nevu_celra",
        kepek: &["../kulso/temp/kulso.jpg"],
        linkek: &[("link", "../kulso/temp")],
        ..URES_MINTA
    },
    Minta {
        nev: "korbe_mutato_link",
        linkek: &[("koros", ".")],
        ..URES_MINTA
    },
    Minta {
        nev: "rendszerutra_mutato_link",
        linkek: &[("rendszer", "/usr/share")],
        ..URES_MINTA
    },
    Minta {
        nev: "kepfajlra_mutato_link",
        kepek: &[KULSO_KEP],
        linkek: &[("masolat.jpg", "../kulso/kulso.jpg")],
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
fn linkeket_keszit(gyoker: &Path, linkek: &[Link]) -> Result<(), String> {
    for (link, cel) in linkek {
        std::os::unix::fs::symlink(gyoker.join(cel), gyoker.join(link))
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn linkeket_keszit(gyoker: &Path, linkek: &[Link]) -> Result<(), String> {
    if linkek.is_empty() {
        return Ok(());
    }
    Err(format!(
        "a linkes minta csak unixon mérhető: {}",
        gyoker.display()
    ))
}

/// Egy mappát a tartalmával, egy linket vagy fájlt önmagában töröl.
fn torol(ut: &Path) -> Result<(), String> {
    let adat = std::fs::symlink_metadata(ut).map_err(|hiba| hiba.to_string())?;
    if adat.is_dir() {
        std::fs::remove_dir_all(ut)
    } else {
        std::fs::remove_file(ut)
    }
    .map_err(|hiba| hiba.to_string())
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

/// A minta első bejárás előtti fája.
fn kezdo_fat_epit(minta: &Minta, gyoker: &Path) -> Result<(), String> {
    fajlt_ir(&gyoker.join("album/kep.jpg"), b"kep")?;
    for nev in minta.kepek {
        fajlt_ir(&gyoker.join(nev), b"kep")?;
    }
    linkeket_keszit(gyoker, minta.kezdo_linkek)
}

/// Az album törlése és a minta ezt követő változtatásai.
fn fat_atrendez(minta: &Minta, gyoker: &Path) -> Result<(), String> {
    for nev in std::iter::once(&"album").chain(minta.torlendo) {
        torol(&gyoker.join(nev))?;
    }
    for nev in minta.mappak {
        std::fs::create_dir_all(gyoker.join(nev)).map_err(|hiba| hiba.to_string())?;
    }
    for nev in minta.fajlok {
        fajlt_ir(&gyoker.join(nev), b"[Picasa]\n")?;
    }
    linkeket_keszit(gyoker, minta.linkek)
}

fn kep_utak(mappak: &[pr_scan::Mappa]) -> Vec<PathBuf> {
    mappak
        .iter()
        .flat_map(|mappa| mappa.fotok.iter())
        .map(|foto| foto.ut.clone())
        .collect()
}

/// Lefuttat egy mintát az `alap` mappában, és a mérő sorával azonos alakú sort ad.
fn minta_sora(minta: &Minta, alap: &Path) -> Result<String, String> {
    let gyoker = alap.join("keptar");
    let kep = gyoker.join("album").join("kep.jpg");
    kezdo_fat_epit(minta, &gyoker)?;
    let mut elozo = pr_scan::fa_beolvas_hibaval(&gyoker).mappak;
    // Az induló beolvasás és a mappafigyelő ugyanazokkal a szabályokkal jár (#306).
    assert_eq!(konyvtar::fa_beolvas(&gyoker), elozo, "{}", minta.nev);
    let kezdo_utak = kep_utak(&elozo);

    fat_atrendez(minta, &gyoker)?;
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

    let utak = kep_utak(&elozo);
    assert_eq!(valtozott, utak != kezdo_utak, "{}", minta.nev);
    let nevek = utak
        .iter()
        .filter_map(|ut| ut.file_name())
        .map(|fajlnev| fajlnev.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    Ok(format!(
        "{}|{}|{}|{}\n",
        minta.nev,
        kezdo_utak.len(),
        utak.len(),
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

#[test]
fn a_picasapy_nevszurt_almappa_kimenete_egyezik() -> Result<(), String> {
    let alap = TesztMappa::uj()?;
    assert_eq!(
        tablat_merek(&NEVSZURT_MINTAK, &alap)?,
        PICASAPY_NEVSZURT_MERES
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_picasapy_linkelt_almappa_kimenete_egyezik() -> Result<(), String> {
    let alap = TesztMappa::uj()?;
    assert_eq!(tablat_merek(&LINK_MINTAK, &alap)?, PICASAPY_LINK_MERES);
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
