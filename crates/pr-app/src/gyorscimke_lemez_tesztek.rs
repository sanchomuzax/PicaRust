//! A gyorscímke-modell lemezmentességének igazolása (#331: "a modell lemezre nem ír (teszt
//! igazolja)"). Két, egymást kiegészítő vizsgálat:
//!
//! - a forrásvizsgálat a közvetett utakat zárja ki: a modell fájljai csak egymást és a
//!   szabványkönyvtár három moduljának elemeit érhetik el, a program többi részéhez és külső
//!   csomaghoz nincs útjuk;
//! - a viselkedési próba a mért mintákon futó műveleti teszteket elkülönített
//!   gyerekfolyamatban hajtja végre: az üres munka-, saját, beállítás- és ideiglenes mappákban
//!   utána sem lehet semmi, Linuxon pedig a futtató szál írásai sem nőhetnek, bármilyen
//!   útvonalra mennének.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{cimkelista_tesztek, parbeszed_tesztek};

/// A modell gyökérfájlja; ebben a `super` már a program gyökere volna.
const GYOKER_FORRAS: &str = "gyorscimke_beallitas.rs";

/// A modell forrásfájljai; új almodul ide is felkerül (a teszt ellenőrzi).
const MODELL_FORRASOK: [(&str, &str); 4] = [
    (GYOKER_FORRAS, include_str!("gyorscimke_beallitas.rs")),
    (
        "gyorscimke_cimkelista.rs",
        include_str!("gyorscimke_cimkelista.rs"),
    ),
    (
        "gyorscimke_parbeszed.rs",
        include_str!("gyorscimke_parbeszed.rs"),
    ),
    ("gyorscimke_szoveg.rs", include_str!("gyorscimke_szoveg.rs")),
];

/// A modell a szabványkönyvtárból csak ezeket éri el, így lemezhez sem juthat.
const ENGEDETT_STD: [&str; 3] = ["array::", "cmp::", "collections::"];

/// Mellékút a modellből kifelé: a program többi modulja, külső csomag, más fájl beemelése és a
/// szabványkönyvtár átnevezése.
const TILTOTT: [&str; 9] = [
    "pr_",
    "crate::",
    "extern crate",
    "include!",
    "std::{",
    "std as",
    "slint",
    "thread_priority",
    "image::",
];

/// Az almodulok csak egy szintet léphetnek fel, a modell gyökeréig (a térközök nélküli
/// forrásban keresve).
const TILTOTT_FELLEPES: [&str; 4] = ["super::super", "{super", ",super", "self::super"];

/// A viselkedési próba gyerekfolyamatának jelzése.
const GYEREK_JEL: &str = "PICARUST_GYORSCIMKE_LEMEZPROBA";
const GYEREK_TESZT: &str = "a_lemezproba_gyereke_vegigfuttatja_a_modell_muveleteit";
const MUNKAMAPPA: &str = "munka";

/// A gyerekfolyamat saját, beállítás- és ideiglenes mappáit kijelölő környezeti változók.
const MAPPA_VALTOZOK: [&str; 11] = [
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "TMPDIR",
    "TMP",
    "TEMP",
];

#[test]
fn a_modell_nem_ir_lemezre_mert_nem_er_el_fajlkezelest() {
    for (nev, forras) in MODELL_FORRASOK {
        for (hely, _) in forras.match_indices("std::") {
            let folytatas = &forras[hely + "std::".len()..];
            assert!(
                ENGEDETT_STD
                    .iter()
                    .any(|modul| folytatas.starts_with(modul)),
                "{nev}: tiltott szabványkönyvtári elérés: {:?}",
                folytatas.lines().next()
            );
        }
        for tiltott in TILTOTT {
            assert!(!forras.contains(tiltott), "{nev}: {tiltott}");
        }
    }
}

#[test]
fn a_modell_a_sajat_gyokeren_kivulre_nem_hivatkozik() {
    for (nev, forras) in MODELL_FORRASOK {
        let tomor: String = forras.split_whitespace().collect();
        if nev == GYOKER_FORRAS {
            assert!(!tomor.contains("super"), "{nev}: super");
            continue;
        }
        for tiltott in TILTOTT_FELLEPES {
            assert!(!tomor.contains(tiltott), "{nev}: {tiltott}");
        }
    }
}

#[test]
fn a_lemezmentesseg_vizsgalata_minden_almodult_lefed() {
    let almodulok: Vec<&str> = MODELL_FORRASOK
        .iter()
        .flat_map(|(_, forras)| forras.split("#[path = \"").skip(1))
        .filter_map(|resz| resz.split('"').next())
        .filter(|nev| !nev.ends_with("tesztek.rs"))
        .collect();
    assert_eq!(almodulok.len(), MODELL_FORRASOK.len() - 1);
    for almodul in almodulok {
        assert!(
            MODELL_FORRASOK.iter().any(|(nev, _)| *nev == almodul),
            "{almodul} kimaradt a lemezmentesség vizsgálatából"
        );
    }
}

/// A próba ideiglenes mappája; a végén törlődik.
struct ProbaMappa(PathBuf);

impl ProbaMappa {
    fn uj() -> Result<Self, String> {
        let nev = format!("picarust-gyorscimke-lemez-{}", std::process::id());
        let mappa = Self(std::env::temp_dir().join(nev));
        let _ = std::fs::remove_dir_all(&mappa.0);
        for al in mappanevek() {
            std::fs::create_dir_all(mappa.0.join(al)).map_err(|hiba| hiba.to_string())?;
        }
        Ok(mappa)
    }
}

impl Drop for ProbaMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mappanevek() -> impl Iterator<Item = &'static str> {
    std::iter::once(MUNKAMAPPA).chain(MAPPA_VALTOZOK)
}

/// A mappa teljes tartalma a gyökérhez képesti útvonalakkal, rendezve.
fn tartalom(gyoker: &Path) -> Result<Vec<PathBuf>, String> {
    let mut talalt = Vec::new();
    let mut hatra = vec![gyoker.to_path_buf()];
    while let Some(mappa) = hatra.pop() {
        for bejegyzes in std::fs::read_dir(&mappa).map_err(|hiba| hiba.to_string())? {
            let ut = bejegyzes.map_err(|hiba| hiba.to_string())?.path();
            if ut.is_dir() {
                hatra.push(ut.clone());
            }
            let relativ = ut.strip_prefix(gyoker).map_err(|hiba| hiba.to_string())?;
            talalt.push(relativ.to_path_buf());
        }
    }
    talalt.sort();
    Ok(talalt)
}

/// A modell műveleteit a mért mintákon bejáró tesztek: betöltés, legutóbbiak, áttelepítés,
/// jelöltek, a beállító lépései és lezárása, a címkelista lépései.
fn a_modell_muveletei() -> Result<(), String> {
    super::a_betoltes_egyezik_a_meressel_a_spec_szerinti_gombokkal();
    super::a_legutobbiak_frissitese_egyezik_a_meressel()?;
    super::a_regi_tartos_kitoltes_attelepitese_egyezik_a_meressel()?;
    parbeszed_tesztek::a_jeloltek_egyeznek_a_meressel_es_a_spec_foglalasi_szabalyaval();
    parbeszed_tesztek::a_beallito_lepesei_es_a_lezaras_egyeznek_a_meressel();
    cimkelista_tesztek::a_cimkelista_lepesei_egyeznek_a_meressel()
}

/// A futtató szál kiírt bájtjai és írási hívásai (`/proc/thread-self/io`).
#[cfg(target_os = "linux")]
fn irasszamlalo() -> Result<(u64, u64), String> {
    let adat = std::fs::read_to_string("/proc/thread-self/io").map_err(|hiba| hiba.to_string())?;
    let ertek = |nev: &str| -> Result<u64, String> {
        adat.lines()
            .find_map(|sor| sor.strip_prefix(nev))
            .and_then(|maradek| maradek.trim().parse().ok())
            .ok_or_else(|| format!("hiányzó számláló: {nev}"))
    };
    Ok((ertek("wchar:")?, ertek("syscw:")?))
}

#[cfg(target_os = "linux")]
fn irasmentesen(muveletek: fn() -> Result<(), String>) -> Result<(), String> {
    // próbaírás: a számláló ebben a környezetben tényleg lát
    let proba_elott = irasszamlalo()?;
    std::fs::write("kontroll", b"x")
        .and_then(|()| std::fs::remove_file("kontroll"))
        .map_err(|hiba| hiba.to_string())?;
    assert_ne!(irasszamlalo()?, proba_elott, "az írásszámláló nem lát");

    let elotte = irasszamlalo()?;
    muveletek()?;
    assert_eq!(irasszamlalo()?, elotte, "a modell egy művelete írt");
    Ok(())
}

/// Linuxon kívül nincs írásszámláló: ott a mappák üressége az igazolás.
#[cfg(not(target_os = "linux"))]
fn irasmentesen(muveletek: fn() -> Result<(), String>) -> Result<(), String> {
    muveletek()
}

/// Csak a viselkedési próba gyerekfolyamatában dolgozik.
#[test]
fn a_lemezproba_gyereke_vegigfuttatja_a_modell_muveleteit() -> Result<(), String> {
    if std::env::var_os(GYEREK_JEL).is_none() {
        return Ok(());
    }
    irasmentesen(a_modell_muveletei)
}

#[test]
fn a_modell_muveletei_nem_hagynak_nyomot_a_lemezen() -> Result<(), String> {
    let proba = ProbaMappa::uj()?;
    let program = std::env::current_exe().map_err(|hiba| hiba.to_string())?;
    let mut parancs = Command::new(program);
    parancs
        .arg(GYEREK_TESZT)
        .env(GYEREK_JEL, "1")
        .current_dir(proba.0.join(MUNKAMAPPA));
    for nev in MAPPA_VALTOZOK {
        parancs.env(nev, proba.0.join(nev));
    }
    let kimenet = parancs.output().map_err(|hiba| hiba.to_string())?;
    let stdout = String::from_utf8_lossy(&kimenet.stdout);
    // az "1 passed" nélküli siker azt jelentené, hogy a szűrő egyetlen tesztet sem talált
    assert!(
        kimenet.status.success() && stdout.contains("1 passed"),
        "a lemezpróba gyereke elbukott:\n{stdout}\n{}",
        String::from_utf8_lossy(&kimenet.stderr)
    );
    let mut vart: Vec<PathBuf> = mappanevek().map(PathBuf::from).collect();
    vart.sort();
    assert_eq!(tartalom(&proba.0)?, vart);
    Ok(())
}
