//! Parancssori beállítások.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

// Forrás mindkét határhoz: PicasaPy TrayTopRow.qml:483.
pub(crate) const MIN_BELYEGMERET: u16 = 72;
pub(crate) const MAX_BELYEGMERET: u16 = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct KepernyokepBeallitas {
    pub kimenet: PathBuf,
    pub szelesseg: u32,
    pub magassag: u32,
    pub aktiv_mappa: Option<usize>,
    pub allapot: Option<String>,
    pub nezo_id: Option<usize>,
    /// A keresőmezőbe írt szó (#355).
    pub kereses: Option<String>,
    pub kijelolt: Option<usize>,
    pub cella_meret: u16,
    pub felirat_mod: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Beallitas {
    pub gyoker: PathBuf,
    /// A fájlkezelőtől kapott kép, amelyet indulás után közvetlenül meg kell nyitni.
    pub(crate) gyorsnezo_kep: Option<PathBuf>,
    /// A fájlkezelőtől kapott képek, a parancssori sorrendben.
    pub(crate) gyorsnezo_kepek: Vec<PathBuf>,
    /// Igaz, ha a gyökeret parancssorban adták meg. Csak a kapcsoló jelenlétét jelzi: hogy a mappa
    /// létezik-e, és így elnyomja-e az első indítási kérdést, az indulás dönti el (lemezművelet).
    pub(crate) gyoker_megadva: bool,
    pub modell: PathBuf,
    pub gyorstar: PathBuf,
    pub onteszt_kep: Option<PathBuf>,
    pub kepernyokep: Option<KepernyokepBeallitas>,
    pub felirat_mod: String,
    pub(crate) felirat_mod_kapcsolo: bool,
    /// A `--kepernyokep` képén lenyitva látszó főmenü (`menuView` vagy `Nézet`), helyi menü
    /// (`photoContextMenu`, `folderContextMenu`), Társítás-nézet (`contextMenuOpenWithMenu`,
    /// `openWithDialog`, `fileOpsErrorDialog`) vagy Picasa importpárbeszéd (`picasa-offer`, `picasa-data`).
    pub kepernyokep_menu: Option<String>,
    /// A `--kepernyokep` képen nyitva látszó Mappakezelő.
    pub kepernyokep_mappakezelo: bool,
}

impl Beallitas {
    pub fn ertelmez<I: IntoIterator<Item = String>>(argumentumok: I) -> Result<Self, String> {
        Self::ertelmez_os(argumentumok.into_iter().map(OsString::from))
    }

    pub(crate) fn ertelmez_os<I: IntoIterator<Item = OsString>>(
        argumentumok: I,
    ) -> Result<Self, String> {
        let mut gyoker = kornyezeti_mappa("USERPROFILE").join("Pictures");
        let mut gyoker_megadva = false;
        let mut inditasi_utak = Vec::new();
        let mut gyorstar = None;
        let mut modell = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|m| m.join("yunet.onnx")))
            .unwrap_or_else(|| PathBuf::from("yunet.onnx"));
        let mut onteszt_kep = None;
        let mut kepernyokep_ut = None;
        let mut meret = None;
        let mut aktiv_mappa = None;
        let mut allapot = None;
        let mut nezo_id = None;
        let mut kereses = None;
        let mut kijelolt = None;
        let mut cella_meret = None;
        let mut felirat_mod = crate::belyegfelirat::ALAPMOD.to_string();
        let mut felirat_mod_kapcsolo = false;
        let mut kepernyokep_menu = None;
        let mut kepernyokep_mappakezelo = false;
        let mut sor = argumentumok.into_iter();
        while let Some(argumentum) = sor.next() {
            let Some(kapcsolo) = argumentum.to_str() else {
                inditasi_utak.push(PathBuf::from(argumentum));
                continue;
            };
            if !kapcsolo.starts_with('-') {
                inditasi_utak.push(PathBuf::from(argumentum));
                continue;
            }
            let kapcsolo = kapcsolo.to_owned();
            if kapcsolo == "--mappakezelo" {
                kepernyokep_mappakezelo = true;
                continue;
            }
            let ertek = sor
                .next()
                .ok_or_else(|| format!("hianyzik a(z) {kapcsolo} erteke"))?;
            match kapcsolo.as_str() {
                "--gyoker" | "--kepek" => {
                    gyoker = PathBuf::from(ertek);
                    gyoker_megadva = true;
                }
                "--modell" => modell = PathBuf::from(ertek),
                "--gyorstar" => gyorstar = Some(PathBuf::from(ertek)),
                "--onteszt" => onteszt_kep = Some(PathBuf::from(ertek)),
                "--kepernyokep" => kepernyokep_ut = Some(PathBuf::from(ertek)),
                "--meret" => {
                    let ertek = szoveges_argumentum(&kapcsolo, &ertek)?;
                    meret = Some(meretet_ertelmez(ertek)?);
                }
                "--aktiv-mappa" => {
                    let ertek = szoveges_argumentum(&kapcsolo, &ertek)?;
                    aktiv_mappa = Some(indexet_ertelmez(&kapcsolo, ertek)?);
                }
                "--allapot" => {
                    allapot = Some(szoveges_argumentum(&kapcsolo, &ertek)?.to_owned());
                }
                "--nezo" => {
                    let ertek = szoveges_argumentum(&kapcsolo, &ertek)?;
                    nezo_id = Some(indexet_ertelmez(&kapcsolo, ertek)?);
                }
                "--kereses" => {
                    kereses = Some(szoveges_argumentum(&kapcsolo, &ertek)?.to_owned());
                }
                "--kijelolt" => {
                    let ertek = szoveges_argumentum(&kapcsolo, &ertek)?;
                    kijelolt = Some(indexet_ertelmez(&kapcsolo, ertek)?);
                }
                "--cella-meret" => {
                    let ertek = szoveges_argumentum(&kapcsolo, &ertek)?;
                    cella_meret = Some(belyegmeretet_ertelmez(ertek)?);
                }
                "--felirat-mod" => {
                    let ertek = szoveges_argumentum(&kapcsolo, &ertek)?.to_owned();
                    if !crate::belyegfelirat::MODOK.contains(&ertek.as_str()) {
                        return Err(format!("ismeretlen bélyegfelirat-mód: {ertek}"));
                    }
                    felirat_mod = ertek;
                    felirat_mod_kapcsolo = true;
                }
                "--menu" => {
                    kepernyokep_menu = Some(szoveges_argumentum(&kapcsolo, &ertek)?.to_owned());
                }
                _ => return Err(format!("ismeretlen kapcsolo: {kapcsolo}")),
            }
        }
        let alap = std::env::current_dir().unwrap_or_default();
        let (gyorsnezo_kep, inditott_mappa) = inditasi_celok(&inditasi_utak, &alap);
        let (inditott_kepek, _) = inditasi_celok_reszletes(&inditasi_utak, &alap);
        if gyorsnezo_kep.is_none() {
            if let Some(mappa) = inditott_mappa {
                gyoker = mappa;
                gyoker_megadva = true;
            }
        }
        let gyorstar = match gyorstar {
            Some(ut) => ut,
            None => alap_gyorstar()?,
        };
        let kepernyokep = kepernyokep_ut.map(|kimenet| {
            let (szelesseg, magassag) = meret.unwrap_or((1000, 680));
            KepernyokepBeallitas {
                kimenet,
                szelesseg,
                magassag,
                aktiv_mappa,
                allapot,
                nezo_id,
                kereses,
                kijelolt,
                cella_meret: cella_meret.unwrap_or(144),
                felirat_mod: felirat_mod.clone(),
            }
        });
        Ok(Self {
            gyoker,
            gyorsnezo_kep,
            gyorsnezo_kepek: inditott_kepek,
            gyoker_megadva,
            modell,
            gyorstar,
            onteszt_kep,
            kepernyokep,
            felirat_mod,
            felirat_mod_kapcsolo,
            kepernyokep_menu,
            kepernyokep_mappakezelo,
        })
    }
}

pub(crate) fn inditasi_celok(
    utak: &[PathBuf],
    alap: &std::path::Path,
) -> (Option<PathBuf>, Option<PathBuf>) {
    let (kepek, mappak) = inditasi_celok_reszletes(utak, alap);
    (kepek.into_iter().next(), mappak.into_iter().next())
}

fn inditasi_celok_reszletes(
    utak: &[PathBuf],
    alap: &std::path::Path,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut kepek: Vec<PathBuf> = Vec::new();
    let mut mappak: Vec<PathBuf> = Vec::new();
    for nyers in utak {
        let helyi = nyers
            .to_str()
            .and_then(|szoveg| szoveg.strip_prefix("file:"))
            .map(|maradek| PathBuf::from(crate::fajlmuveletek::url_helyi_utja(maradek)))
            .unwrap_or_else(|| nyers.clone());
        let helyi = windows_file_url_utja(&helyi);
        let ut = if helyi.is_absolute() {
            helyi
        } else {
            alap.join(helyi)
        };
        // A parancssori abszolút alak maradjon meg, a PicasaPy sem követi a fájllinket.
        let ut = inditasi_utvonal(&ut);
        if ut.is_dir() {
            if !mappak
                .iter()
                .any(|bent| azonos_ut(bent, &ut, cfg!(windows)))
            {
                mappak.push(ut);
            }
        } else if ut.is_file()
            && pr_scan::fajltipusok::media_fajta(&ut) == Some(pr_scan::fajltipusok::Fajta::Foto)
            && !kepek.iter().any(|bent| azonos_ut(bent, &ut, cfg!(windows)))
        {
            kepek.push(ut);
        }
    }
    (kepek, mappak)
}

/// Ugyanaz a fájl-e a két út. Windowson a kis- és nagybetű nem számít, mint a PicasaPy
/// `os.path.normcase` kulcsánál.
pub(crate) fn azonos_ut(egyik: &Path, masik: &Path, kisnagy_mindegy: bool) -> bool {
    egyik == masik
        || kisnagy_mindegy
            && matches!(
                (egyik.to_str(), masik.to_str()),
                (Some(egyik), Some(masik)) if egyik.to_lowercase() == masik.to_lowercase()
            )
}

fn szoveges_argumentum<'a>(kapcsolo: &str, ertek: &'a OsString) -> Result<&'a str, String> {
    ertek
        .to_str()
        .ok_or_else(|| format!("a {kapcsolo} értékének UTF-8 szövegnek kell lennie"))
}

fn windows_file_url_utja(ut: &Path) -> PathBuf {
    let Some(szoveg) = ut.to_str() else {
        return ut.to_path_buf();
    };
    if cfg!(windows)
        && szoveg.as_bytes().first() == Some(&b'/')
        && szoveg.as_bytes().get(2) == Some(&b':')
    {
        PathBuf::from(&szoveg[1..])
    } else {
        ut.to_path_buf()
    }
}

/// Az indítási cél `\\?\` előtag nélkül, a `.` és `..` részeket szövegesen feloldva: nem olvas
/// lemezt és nem követ linket, ahogy a PicasaPy `os.path.abspath`-a.
pub(crate) fn inditasi_utvonal(ut: &Path) -> PathBuf {
    let mut feloldott = PathBuf::new();
    for resz in elotag_nelkul(ut).components() {
        match resz {
            Component::CurDir => {}
            // a gyökér fölé nincs hová lépni, a `pop` ott nem tesz semmit
            Component::ParentDir => {
                feloldott.pop();
            }
            egyeb => feloldott.push(egyeb),
        }
    }
    feloldott
}

/// A Windows `\\?\` előtagja nélkül: a program többi útja enélkül áll.
fn elotag_nelkul(ut: &Path) -> PathBuf {
    if let Some(szoveg) = ut.to_str() {
        if let Some(maradek) = szoveg.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{maradek}"));
        }
        if let Some(maradek) = szoveg.strip_prefix(r"\\?\") {
            return PathBuf::from(maradek);
        }
    }
    ut.to_path_buf()
}

fn meretet_ertelmez(ertek: &str) -> Result<(u32, u32), String> {
    let (szel, mag) = ertek
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("hibas meretformatum (elvart SZxM): {ertek}"))?;
    let szelesseg = szel
        .parse::<u32>()
        .map_err(|_| format!("hibas szelesseg a --meret kapcsoloban: {ertek}"))?;
    let magassag = mag
        .parse::<u32>()
        .map_err(|_| format!("hibas magassag a --meret kapcsoloban: {ertek}"))?;
    if szelesseg == 0 || magassag == 0 {
        return Err(format!("a meret nem lehet nulla: {ertek}"));
    }
    Ok((szelesseg, magassag))
}

fn indexet_ertelmez(kapcsolo: &str, ertek: &str) -> Result<usize, String> {
    ertek
        .parse::<usize>()
        .map_err(|_| format!("hibas sorszam a {kapcsolo} kapcsoloban: {ertek}"))
}

fn belyegmeretet_ertelmez(ertek: &str) -> Result<u16, String> {
    let meret = ertek
        .parse::<u16>()
        .map_err(|_| format!("hibás bélyegképméret: {ertek}"))?;
    if !(MIN_BELYEGMERET..=MAX_BELYEGMERET).contains(&meret) {
        return Err(format!(
            "a bélyegképméret {} és {} közé essen: {ertek}",
            MIN_BELYEGMERET, MAX_BELYEGMERET
        ));
    }
    Ok(meret)
}

fn alap_gyorstar() -> Result<PathBuf, String> {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    let helyi_adat = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let xdg_adat = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    felhasznaloi_adatmappa(std::env::consts::OS, home, helyi_adat, xdg_adat)
}

fn felhasznaloi_adatmappa(
    operacios_rendszer: &str,
    home: Option<PathBuf>,
    helyi_adat: Option<PathBuf>,
    xdg_adat: Option<PathBuf>,
) -> Result<PathBuf, String> {
    let gyoker = match operacios_rendszer {
        "windows" => helyi_adat.or_else(|| home.map(|ut| ut.join("AppData").join("Local"))),
        "macos" => home.map(|ut| ut.join("Library").join("Application Support")),
        "linux" | "android" => xdg_adat
            .filter(|ut| ut.is_absolute())
            .or_else(|| home.map(|ut| ut.join(".local").join("share"))),
        _ => home.map(|ut| ut.join(".local").join("share")),
    };
    match gyoker {
        Some(ut) => Ok(ut.join("PicaRustProba")),
        None => Err("nem található felhasználói adatmappa".to_string()),
    }
}

fn kornyezeti_mappa(nev: &str) -> PathBuf {
    std::env::var_os(nev)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_megadott_ertekek_ervenyesulnek() -> Result<(), String> {
        let b = Beallitas::ertelmez(args(&["--gyoker", "kepek", "--modell", "m.onnx"]))?;
        assert_eq!(b.gyoker, PathBuf::from("kepek"));
        assert_eq!(b.modell, PathBuf::from("m.onnx"));
        assert_eq!(b.onteszt_kep, None);
        assert_eq!(b.felirat_mod, crate::belyegfelirat::ALAPMOD);
        assert!(!b.felirat_mod_kapcsolo);
        Ok(())
    }

    #[test]
    fn csak_a_parancssori_gyoker_szamit_megadottnak() -> Result<(), String> {
        for kapcsolo in ["--gyoker", "--kepek"] {
            assert!(Beallitas::ertelmez(args(&[kapcsolo, "kepek"]))?.gyoker_megadva);
        }
        assert!(!Beallitas::ertelmez(args(&["--modell", "m.onnx"]))?.gyoker_megadva);
        Ok(())
    }

    #[test]
    fn a_hianyzo_ertek_es_az_ismeretlen_kapcsolo_hiba() {
        assert!(Beallitas::ertelmez(args(&["--gyoker"])).is_err());
        assert!(Beallitas::ertelmez(args(&["--valami", "x"])).is_err());
    }

    #[test]
    fn gyorsitotar_nem_a_keptarban() -> Result<(), String> {
        let beallitas = Beallitas::ertelmez(args(&["--gyoker", "Képek próba/árvíztűrő"]))?;
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .ok_or_else(|| "hiányzik a felhasználói mappa".to_string())?;
        let adatmappa = if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("AppData").join("Local"))
        } else if cfg!(target_os = "macos") {
            home.join("Library").join("Application Support")
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local").join("share"))
        };
        assert!(
            beallitas.gyorstar.starts_with(&adatmappa),
            "a gyorsítótár nem a felhasználói adatmappa alatt van: {}",
            beallitas.gyorstar.display()
        );
        assert!(
            !beallitas.gyorstar.starts_with(&beallitas.gyoker),
            "a gyorsítótár a képtár alá került: {}",
            beallitas.gyorstar.display()
        );
        Ok(())
    }

    #[test]
    fn linuxon_az_xdg_adatmappat_hasznalja() -> Result<(), String> {
        // a szabály abszolút útvonalat kér; ami az egyik rendszeren abszolút, a másikon nem az
        let xdg = if cfg!(windows) {
            PathBuf::from(r"C:\adat")
        } else {
            PathBuf::from("/adat")
        };
        let gyorstar = felhasznaloi_adatmappa(
            "linux",
            Some(PathBuf::from("felhasznalo")),
            None,
            Some(xdg.clone()),
        )?;
        assert_eq!(gyorstar, xdg.join("PicaRustProba"));
        Ok(())
    }

    #[test]
    fn kepernyokep_kapcsolok_es_meret_ertelmezese() -> Result<(), String> {
        let b = Beallitas::ertelmez(args(&[
            "--kepernyokep",
            "kimenet.png",
            "--meret",
            "1280x800",
            "--kepek",
            "keptar",
            "--aktiv-mappa",
            "1",
            "--allapot",
            "Keszen all",
            "--nezo",
            "2",
            "--mappakezelo",
            "--kereses",
            "tenger",
            "--kijelolt",
            "4",
            "--cella-meret",
            "256",
            "--felirat-mod",
            "filename",
        ]))?;
        assert!(b.kepernyokep_mappakezelo);
        assert_eq!(b.gyoker, PathBuf::from("keptar"));
        assert!(b.felirat_mod_kapcsolo);
        assert_eq!(
            b.kepernyokep,
            Some(KepernyokepBeallitas {
                kimenet: PathBuf::from("kimenet.png"),
                szelesseg: 1280,
                magassag: 800,
                aktiv_mappa: Some(1),
                allapot: Some("Keszen all".to_string()),
                nezo_id: Some(2),
                kereses: Some("tenger".to_string()),
                kijelolt: Some(4),
                cella_meret: 256,
                felirat_mod: "filename".to_string(),
            })
        );
        Ok(())
    }

    #[test]
    fn hibas_meret_vagy_index_hibat_ad() {
        assert!(Beallitas::ertelmez(args(&["--meret", "0x800"])).is_err());
        assert!(Beallitas::ertelmez(args(&["--meret", "1280"])).is_err());
        assert!(Beallitas::ertelmez(args(&["--meret", "axb"])).is_err());
        assert!(Beallitas::ertelmez(args(&["--aktiv-mappa", "nem-szam"])).is_err());
        assert!(Beallitas::ertelmez(args(&["--nezo", "-1"])).is_err());
        assert!(Beallitas::ertelmez(args(&["--cella-meret", "71"])).is_err());
        assert!(Beallitas::ertelmez(args(&["--cella-meret", "257"])).is_err());
        assert!(Beallitas::ertelmez(args(&["--felirat-mod", "nem-letezik"])).is_err());
    }
}
