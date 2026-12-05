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

/// A listázható, de be nem járható (`r--`) mappa (#316). Csak unixon mérhetők.
#[cfg(unix)]
pub const PICASAPY_BEJARHATATLAN_MERES: &str = r###"bejarhatatlan_almappa_kepes_testverrel|3|1|testver.jpg
bejarhatatlan_almappa_sajat_almappaval|4|2|testver.jpg,al.jpg
bejarhatatlan_almappaban_torolt_mappa|4|2|testver.jpg,al.jpg
bejarhatatlan_almappa_inivel|3|1|testver.jpg
gyoker_ini_es_bejarhatatlan_almappa|2|0|
nevszurt_es_bejarhatatlan_almappa|2|0|
gyoker_bejarhatatlan_kepes_almappaval|2|2|kep.jpg,zart.jpg
gyoker_bejarhatatlan_csak_inis_almappaval|1|0|
linkelt_bejarhatatlan_celmappa|3|1|testver.jpg
bejarhatatlan_almappaban_linkelt_mappa|4|2|testver.jpg,kulso.jpg
bejarhatatlan_gyoker|3|3|gyoker.jpg,kep.jpg,testver.jpg
bejarhatatlan_gyoker_nevszurt_mappaval|3|2|kep.jpg,testver.jpg
"###;

/// A másik fájlrendszeren ülő üres mappa (#316): a link célja egy másik eszközön van.
#[cfg(unix)]
pub const PICASAPY_IDEGEN_ESZKOZ_MERES: &str = r###"ures_mappa_masik_fajlrendszeren|3|2|kulso.jpg,testver.jpg
ures_mappa_azonos_fajlrendszeren|3|1|testver.jpg
masik_fajlrendszeren_csak_maga_a_mappa_marad|4|2|kulso.jpg,testver.jpg
ket_link_ugyanarra_az_ures_idegen_mappara|4|3|kulso.jpg,masik.jpg,testver.jpg
gyoker_ures_idegen_mappaval|2|2|kep.jpg,kulso.jpg
gyoker_ini_es_ures_idegen_mappa|2|1|kulso.jpg
"###;

/// Csak egyes képek adata olvashatatlan (#316): `név|képek előtte|képek utána|kép:méret,...`. A
/// mérő a PicasaPy-ban három módon is előállítja a hibát (injektált `stat` hiba, törött fájllink,
/// be nem járható célmappa), és mindháromnak ezt kell adnia.
#[cfg(unix)]
pub const PICASAPY_RESZLEGES_MERES: &str = r###"friss_index_reszleges_hiba|0|3|album/a.jpg:3,album/c.jpg:3,testver/t.jpg:3
reszleges_hiba|4|4|album/a.jpg:3,album/b.jpg:3,album/c.jpg:3,testver/t.jpg:3
reszleges_hiba_uj_testverkep|4|5|album/a.jpg:3,album/b.jpg:3,album/c.jpg:3,album/d.jpg:3,testver/t.jpg:3
reszleges_hiba_atirt_testverkep|4|4|album/a.jpg:12,album/b.jpg:3,album/c.jpg:3,testver/t.jpg:3
reszleges_hiba_torolt_testverkep|4|3|album/a.jpg:3,album/b.jpg:3,testver/t.jpg:3
reszleges_hiba_atirt_hibas_kep|4|4|album/a.jpg:3,album/b.jpg:3,album/c.jpg:3,testver/t.jpg:3
reszleges_hiba_uj_hibas_kep|4|4|album/a.jpg:3,album/b.jpg:3,album/c.jpg:3,testver/t.jpg:3
reszleges_hiba_uj_almappakep|4|5|album/a.jpg:3,album/al/al.jpg:3,album/b.jpg:3,album/c.jpg:3,testver/t.jpg:3
reszleges_hiba_torolt_almappa|5|4|album/a.jpg:3,album/b.jpg:3,album/c.jpg:3,testver/t.jpg:3
teljes_hiba|4|1|testver/t.jpg:3
teljes_hiba_almappaval|5|2|album/al/al.jpg:3,testver/t.jpg:3
"###;

#[cfg(unix)]
#[path = "munkasok_nem_elerheto_tesztek.rs"]
mod nem_elerheto;

#[cfg(unix)]
#[path = "munkasok_reszleges_tesztek.rs"]
mod reszleges;

/// Link célja a mintákban: egy másik fájlrendszeren ülő, üres mappa.
#[cfg(unix)]
const IDEGEN: &str = "<idegen>";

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
    /// A listázható, de be nem járható (mode 0444, `r--`) mappa; a `.` maga a gyökér.
    bejarhatatlan: Option<&'static str>,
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
    bejarhatatlan: None,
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

/// Egy meglévő, üres mappa a `helyi` mappától eltérő fájlrendszeren. A teszt a munkafán kívül
/// nem hoz létre semmit, ezért a mérővel azonos jelöltek közül keres.
#[cfg(unix)]
fn idegen_ures_mappa(helyi: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::MetadataExt;

    const JELOLTEK: [&str; 5] = [
        "/dev/mqueue",
        "/dev/hugepages",
        "/dev/shm",
        "/run/lock",
        "/run",
    ];
    let sajat = std::fs::metadata(helyi)
        .map_err(|hiba| hiba.to_string())?
        .dev();
    JELOLTEK
        .iter()
        .map(Path::new)
        .find(|jelolt| {
            std::fs::metadata(jelolt).is_ok_and(|adat| adat.dev() != sajat)
                && std::fs::read_dir(jelolt).is_ok_and(|mut tartalom| tartalom.next().is_none())
        })
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("nincs üres mappa másik fájlrendszeren: {JELOLTEK:?}"))
}

#[cfg(unix)]
fn linkeket_keszit(gyoker: &Path, linkek: &[Link]) -> Result<(), String> {
    for (link, cel) in linkek {
        let celut = if *cel == IDEGEN {
            idegen_ures_mappa(gyoker)?
        } else {
            gyoker.join(cel)
        };
        std::os::unix::fs::symlink(celut, gyoker.join(link)).map_err(|hiba| hiba.to_string())?;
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

/// Listázható, de be nem járható (mode 0444) mappát készít a meglévő mappából; a `.` a gyökér.
#[cfg(unix)]
fn bejarhatatlanna_tesz(gyoker: &Path, nev: &str) -> Result<EngedelyVisszaallito, String> {
    // A `gyoker/.` útvonalat a be nem járható gyökéren már nem lehetne visszaállítani.
    let ut = if nev == "." {
        gyoker.to_path_buf()
    } else {
        gyoker.join(nev)
    };
    jogokat_allit(&ut, 0o444)?;
    Ok(EngedelyVisszaallito { ut, mod_: 0o755 })
}

#[cfg(not(unix))]
fn bejarhatatlanna_tesz(gyoker: &Path, nev: &str) -> Result<(), String> {
    Err(format!(
        "a be nem járható mappás minta csak unixon mérhető: {} {nev}",
        gyoker.display()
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
    let _bejarasi_orzo = minta
        .bejarhatatlan
        .map(|nev| bejarhatatlanna_tesz(&gyoker, nev))
        .transpose()?;

    let (ki, be) = mpsc::channel();
    let valtozott = mappafigyelo_lepes(&gyoker, &mut elozo, &mut HashSet::new(), &ki)
        .ok_or_else(|| "a mappafigyelő leállt".to_string())?;
    if valtozott {
        let Ok(Eredmeny::Valtozasok { valtozasok, mappak }) = be.try_recv() else {
            return Err(format!("{}: hiányzik a változáslista", minta.nev));
        };
        // A törölt album képe csak akkor marad, ha a gyökér sem járható be.
        assert_eq!(
            valtozasok.megszunt_kepek.contains(&kep),
            !kep_utak(&elozo).contains(&kep),
            "{}",
            minta.nev
        );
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
    Ok(minta_kimenete(minta.nev, kezdo_utak.len(), &utak))
}

/// A mérő sora: `név|képek előtte|képek utána|a megmaradt képek nevei`.
fn minta_kimenete(nev: &str, elotte: usize, utak: &[PathBuf]) -> String {
    let nevek = utak
        .iter()
        .filter_map(|ut| ut.file_name())
        .map(|fajlnev| fajlnev.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    format!("{nev}|{elotte}|{}|{}\n", utak.len(), nevek.join(","))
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

/// A jogosultságra épülő próbát futtatja; rootként a megnevezett tesztet jogtalan
/// gyerekfolyamatban futtatja újra.
#[cfg(unix)]
fn jogtalanul(teszt: &str, proba: impl Fn(&Path) -> Result<(), String>) -> Result<(), String> {
    if let Some(alap) = std::env::var_os(JOGTALAN_ALAP) {
        let alap = Path::new(&alap);
        assert!(
            chmod_tilt(alap)?,
            "a gyerekfolyamat is olvassa a mode-0 mappát"
        );
        return proba(alap);
    }
    let alap = TesztMappa::uj()?;
    if chmod_tilt(&alap)? {
        proba(&alap)
    } else {
        jogtalan_gyerekben(&alap, teszt)
    }
}

/// A jogosultságra épülő mintatáblát veti össze a méréssel.
#[cfg(unix)]
fn jogosultsagi_tablat_vet_ossze(teszt: &str, mintak: &[Minta], vart: &str) -> Result<(), String> {
    jogtalanul(teszt, |alap| {
        assert_eq!(tablat_merek(mintak, alap)?, vart);
        Ok(())
    })
}

#[cfg(unix)]
#[test]
fn a_picasapy_olvashatatlan_almappa_kimenete_egyezik() -> Result<(), String> {
    jogosultsagi_tablat_vet_ossze(
        "a_picasapy_olvashatatlan_almappa_kimenete_egyezik",
        &OLVASHATATLAN_MINTAK,
        PICASAPY_OLVASHATATLAN_MERES,
    )
}
