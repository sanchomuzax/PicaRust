//! Fájlok kukába helyezése (freedesktop.org Trash / Windows lomtár) a kísérőikkel és azok
//! `.picasa.ini` szakaszaival együtt (`fileops/trash.py`, `fileops/photo_delete.py`).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_ini::iras::{dokumentum_frissit, van_szakasz};

use crate::athelyezes::{biztos_athelyezes, kisero, Muveletek};
use crate::fajlmuveletek::nev_bontas;
use crate::mentes_masolat::eredeti::allapottal;
use crate::oldalsav::iso_datum_ns;

#[path = "lomtar_mappa.rs"]
mod mappa;
#[cfg(test)]
pub(crate) use mappa::atnevez_kivarva;
pub(crate) use mappa::mappa_kukaba;
// a Windows-próbák a mappatörlés belső őrét és hibáját is hívják
#[cfg(all(windows, test))]
pub(crate) use mappa::{hosszu_utvonal_van, MappaHiba};

fn visszaallithato_sorrend(teszt_kuka: bool, windows: bool) -> bool {
    teszt_kuka || !windows
}

/// A kuka-törlés eredménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KepTorlesEredmeny {
    /// A kukába helyezett kép új útvonala (rendszer-kukánál `None`, ha nem freedesktop).
    pub kuka_ut: Option<PathBuf>,
    /// Ha a kép eltűnt, de egy kísérő vagy ini-szakasz visszamaradt, annak hibaüzenete.
    pub utolagos_hiba: Option<String>,
}

/// A rendszer kukázása elutasította-e a műveletet, vagy más hiba történt.
#[cfg(any(windows, test))]
#[derive(Debug)]
pub(crate) enum KukabaHiba {
    Azonnali,
    Uzenet(String),
}

#[cfg(any(windows, test))]
impl std::fmt::Display for KukabaHiba {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Azonnali => write!(f, "a fájl nem kerülhet a Kukába"),
            Self::Uzenet(uzenet) => write!(f, "{uzenet}"),
        }
    }
}

#[cfg(windows)]
fn rendszer_lomtarba(ut: &Path) -> Result<PathBuf, KukabaHiba> {
    crate::lemezen_megkeres_felulet::torles_windows::rendszer_lomtarba(ut).map_err(
        |hiba| match hiba {
            crate::lemezen_megkeres_felulet::torles_windows::TorlesHiba::Azonnali => {
                KukabaHiba::Azonnali
            }
            crate::lemezen_megkeres_felulet::torles_windows::TorlesHiba::Uzenet(uzenet) => {
                KukabaHiba::Uzenet(uzenet)
            }
        },
    )
}

/// Egy képet és kísérőit a kukába helyezi, majd törli a kísérők `.picasa.ini` szakaszait. A kép
/// saját szakasza megmarad: visszaállításkor a csillag, a felirat és a szerkesztés is visszatér.
#[cfg(test)]
pub(crate) fn kep_kukaba(
    ut: &Path,
    teszt_kuka: Option<&Path>,
) -> Result<KepTorlesEredmeny, String> {
    kep_kukaba_kerdezzel(ut, teszt_kuka, |_| false)?
        .ok_or_else(|| "a kukázást a felhasználó megszakította".to_owned())
}

/// A kukázást végzi, és csak a rendszer 15-ös válaszánál kérdezi meg a végleges törlést.
pub(crate) fn kep_kukaba_kerdezzel(
    ut: &Path,
    teszt_kuka: Option<&Path>,
    vegleges_torles_jovahagyva: impl FnMut(&Path) -> bool,
) -> Result<Option<KepTorlesEredmeny>, String> {
    #[cfg(not(windows))]
    let _ = vegleges_torles_jovahagyva;
    if !ut.is_file() {
        return Err(format!("a fájl nem található: {}", ut.display()));
    }
    let kiserok: Vec<PathBuf> = kisero::kiserok(ut)
        .map_err(|h| format!("a kísérőfájlok nem olvashatók: {h}"))?
        .into_iter()
        .flat_map(|(_, kisero_ut)| allapottal(kisero_ut))
        .collect();

    #[cfg(windows)]
    if teszt_kuka.is_none() {
        return kep_kukaba_windows_kerdezett(
            ut,
            &kiserok,
            rendszer_lomtarba,
            vegleges_torles_jovahagyva,
        );
    }

    // A Windows Lomtárából programból nem hozható vissza a fájl, ezért ott a kép megy előbb
    // (`photo_delete.py`, `_rendszer_lomtaraba`).
    let visszaallithato = visszaallithato_sorrend(teszt_kuka.is_some(), cfg!(windows));
    let (kuka_ut, elvitt, mut utolagos_hibak) = kep_kukaba_sorrenddel(
        ut,
        &kiserok,
        visszaallithato,
        |fajl| match teszt_kuka {
            Some(kuka) => freedesktop_kukaba(fajl, kuka)
                .map(Some)
                .map_err(|h| h.to_string()),
            None => rendszer_kukaba(fajl),
        },
        kukabol_visszaallit,
    )?;

    Ok(Some(KepTorlesEredmeny {
        kuka_ut,
        utolagos_hiba: kiserok_kukazas_utan(ut, &elvitt, &mut utolagos_hibak),
    }))
}

/// A Windows képtörlés ága próbaként is futtatható: az első rendszereredmény kérdés előtt
/// érkezik, a jóváhagyás után pedig a kép és a kísérői véglegesen törlődnek.
#[cfg(any(windows, test))]
pub(crate) fn kep_kukaba_windows_kerdezett(
    kep: &Path,
    kiserok: &[PathBuf],
    mut lomtarba: impl FnMut(&Path) -> Result<PathBuf, KukabaHiba>,
    mut vegleges_torles_jovahagyva: impl FnMut(&Path) -> bool,
) -> Result<Option<KepTorlesEredmeny>, String> {
    match lomtarba(kep) {
        Ok(_) => {
            let (_, elvitt, mut utolagos_hibak) = kep_elobb_kukaba(kep, kiserok, |fajl| {
                if fajl == kep {
                    Ok(())
                } else {
                    lomtarba(fajl).map(|_| ()).map_err(|hiba| hiba.to_string())
                }
            })?;
            Ok(Some(KepTorlesEredmeny {
                kuka_ut: None,
                utolagos_hiba: kiserok_kukazas_utan(kep, &elvitt, &mut utolagos_hibak),
            }))
        }
        Err(KukabaHiba::Azonnali) if vegleges_torles_jovahagyva(kep) => {
            let (_, elvitt, mut utolagos_hibak) = kep_elobb_kukaba(kep, kiserok, |fajl| {
                fs::remove_file(fajl).map_err(|hiba| hiba.to_string())
            })?;
            Ok(Some(KepTorlesEredmeny {
                kuka_ut: None,
                utolagos_hiba: kiserok_kukazas_utan(kep, &elvitt, &mut utolagos_hibak),
            }))
        }
        Err(KukabaHiba::Azonnali) => Ok(None),
        Err(KukabaHiba::Uzenet(hiba)) => Err(format!("{}: {hiba}", kep.display())),
    }
}

type KepKukabaSorrendEredmeny = (Option<PathBuf>, Vec<PathBuf>, Vec<String>);

fn kep_kukaba_sorrenddel(
    kep: &Path,
    kiserok: &[PathBuf],
    visszaallithato: bool,
    mut kukaba: impl FnMut(&Path) -> Result<Option<PathBuf>, String>,
    mut visszaallit: impl FnMut(&Path, &Path) -> Result<(), String>,
) -> Result<KepKukabaSorrendEredmeny, String> {
    if visszaallithato {
        let egy_kukaba = |fajl: &Path| {
            kukaba(fajl)?.ok_or_else(|| "a rendszerkuka útvonala nem ismert".to_owned())
        };
        let kuka_ut = tranzakcios_kukaba(kep, kiserok, egy_kukaba, |eredeti, hely| {
            visszaallit(eredeti, hely)
        })?;
        Ok((Some(kuka_ut), kiserok.to_vec(), Vec::new()))
    } else {
        kep_elobb_kukaba(kep, kiserok, |fajl| kukaba(fajl))
    }
}

/// A kép megy előbb, a kísérők utána. Ha a kép nem törölhető, a kísérőkhöz nem nyúl; az ott maradt
/// kísérő hibája az eredményben jön. Visszaadja a kép helyét, az elvitt kísérőket és a hibákat.
fn kep_elobb_kukaba<T>(
    kep: &Path,
    kiserok: &[PathBuf],
    mut kukaba: impl FnMut(&Path) -> Result<T, String>,
) -> Result<(T, Vec<PathBuf>, Vec<String>), String> {
    let hely = kukaba(kep).map_err(|hiba| format!("{}: {hiba}", kep.display()))?;
    let mut elvitt = Vec::new();
    let mut maradtak = Vec::new();
    for kisero in kiserok {
        match kukaba(kisero) {
            Ok(_) => elvitt.push(kisero.clone()),
            Err(hiba) => maradtak.push(format!("{} ({hiba})", kisero.display())),
        }
    }
    let hibak = if maradtak.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "{}: A kép törlődött, de ezek a megőrzött változatai a helyükön maradtak: {}. \
             A fájlokat kézzel kell törölni. Ha ugyanezen a néven új kép kerül a mappába, a \
             visszaállítás egy idegen kép változatát adná vissza.",
            kep.display(),
            maradtak.join("; ")
        )]
    };
    Ok((hely, elvitt, hibak))
}

/// A kísérők mennek előbb, a kép utánuk; bármelyik hibájánál a már elvitt kísérők visszakerülnek.
fn tranzakcios_kukaba<T: AsRef<Path>>(
    kep: &Path,
    kiserok: &[PathBuf],
    mut kukaba: impl FnMut(&Path) -> Result<T, String>,
    mut visszaallit: impl FnMut(&Path, &T) -> Result<(), String>,
) -> Result<T, String> {
    let mut elhelyezett = Vec::new();
    for kisero in kiserok {
        match kukaba(kisero) {
            Ok(hely) => elhelyezett.push((kisero.as_path(), hely)),
            Err(hiba) => {
                let hiba = format!("{}: {hiba}", kisero.display());
                return Err(visszagorget(hiba, &elhelyezett, &mut visszaallit));
            }
        }
    }

    match kukaba(kep) {
        Ok(hely) => Ok(hely),
        Err(hiba) => Err(visszagorget(
            format!("{}: {hiba}", kep.display()),
            &elhelyezett,
            &mut visszaallit,
        )),
    }
}

fn visszagorget<T: AsRef<Path>>(
    eredeti_hiba: String,
    elhelyezett: &[(&Path, T)],
    visszaallit: &mut impl FnMut(&Path, &T) -> Result<(), String>,
) -> String {
    let visszaallitasi_hibak: Vec<String> = elhelyezett
        .iter()
        .rev()
        .filter_map(|(eredeti, hely)| {
            visszaallit(eredeti, hely).err().map(|hiba| {
                format!(
                    "{}: a visszaállítás sikertelen ({hiba}). A fájl a lomtárban maradt: {}. \
                         Tedd vissza ide: {}. Addig ne mentsd újra a képet, mert a mostani, \
                         szerkesztett állapot lenne az eredeti, az érintetlen változat pedig \
                         véglegesen elveszne.",
                    eredeti.display(),
                    hely.as_ref().display(),
                    eredeti.display()
                )
            })
        })
        .collect();
    let kep_hiba = format!("{eredeti_hiba}. A kép nem került a lomtárba.");
    if visszaallitasi_hibak.is_empty() {
        kep_hiba
    } else {
        format!(
            "{kep_hiba} A kísérők visszaállítása is hibás: {}",
            visszaallitasi_hibak.join("; ")
        )
    }
}

fn ini_szakasz_torles_gyujt(fajl: &Path, hibak: &mut Vec<String>) {
    let Some(szulo) = fajl.parent() else {
        return;
    };
    let Some(nev) = fajl.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    // Írni csak a `.picasa.ini`-be szabad: a régi nevű `Picasa.ini` olvasási
    // forrás marad, érintetlenül. Csak régi fájl mellett a `dokumentum_frissit`
    // annak tartalmából készíti el az újat, a törölt szakasz nélkül.
    let ini = szulo.join(".picasa.ini");
    match van_szakasz(&ini, nev) {
        Ok(true) => {
            if let Err(hiba) = dokumentum_frissit(&ini, true, |dok| dok.szakasz_torolve(nev)) {
                hibak.push(format!("{}: {hiba}", ini.display()));
            }
        }
        Ok(false) => {}
        Err(hiba) => hibak.push(format!("{}: {hiba}", ini.display())),
    }
}

fn kiserok_kukazas_utan(
    kep: &Path,
    elvitt: &[PathBuf],
    utolagos_hibak: &mut Vec<String>,
) -> Option<String> {
    ures_kisero_mappakat_torol(kep, elvitt);
    for kisero in elvitt {
        ini_szakasz_torles_gyujt(kisero, utolagos_hibak);
    }
    (!utolagos_hibak.is_empty()).then(|| utolagos_hibak.join("; "))
}

fn ures_kisero_mappakat_torol(kep: &Path, kiserok: &[PathBuf]) {
    let kep_mappa = kep.parent();
    for kisero in kiserok {
        let mut mappa = kisero.parent();
        while let Some(aktualis) = mappa {
            if Some(aktualis) == kep_mappa || fs::remove_dir(aktualis).is_err() {
                break;
            }
            mappa = aktualis.parent();
        }
    }
}

fn rendszer_kukaba(ut: &Path) -> Result<Option<PathBuf>, String> {
    #[cfg(unix)]
    {
        let kuka = freedesktop_kuka_mappa()?;
        let cel = freedesktop_kukaba(ut, &kuka).map_err(|h| h.to_string())?;
        Ok(Some(cel))
    }
    #[cfg(windows)]
    {
        rendszer_lomtarba(ut)
            .map(|_| None)
            .map_err(|hiba| hiba.to_string())
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err("a lomtár ezen a rendszeren nem támogatott".to_owned())
    }
}

fn kukabol_visszaallit(ut: &Path, kuka_ut: &Path) -> Result<(), String> {
    freedesktop_visszaallit(ut, kuka_ut).map_err(|h| h.to_string())
}

#[cfg(unix)]
fn freedesktop_kuka_mappa() -> Result<PathBuf, String> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
        return Ok(PathBuf::from(xdg).join("Trash"));
    }
    let home = std::env::var_os("HOME")
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "a HOME környezeti változó nincs beállítva".to_owned())?;
    Ok(PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("Trash"))
}

fn freedesktop_kukaba(ut: &Path, kuka_mappa: &Path) -> io::Result<PathBuf> {
    freedesktop_kukaba_mozgatassal(ut, kuka_mappa, fajl_athelyezes_kuka)
}

fn freedesktop_kukaba_mozgatassal(
    ut: &Path,
    kuka_mappa: &Path,
    mozgat: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    let files = kuka_mappa.join("files");
    let info = kuka_mappa.join("info");
    fs::create_dir_all(&files)?;
    fs::create_dir_all(&info)?;

    let eredeti_nev = ut
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "hiányzó fájlnév"))?;
    // Szándékos eltérés: a PicasaPy a feloldott utat írja (`fileops/trash.py`), de a Lomtárba maga a
    // hivatkozás kerül, ezért a visszaállításhoz a hivatkozás saját útja a helyes.
    let teljes_ut = std::path::absolute(ut).unwrap_or_else(|_| ut.to_path_buf());
    let datum = aktualis_trash_datum();
    let trashinfo_tartalom = format!(
        "[Trash Info]\nPath={}\nDeletionDate={datum}\n",
        percent_kodol_utvonal(&teljes_ut)
    );

    let (cel_fajl, info_fajl) = egyedi_kuka_hely(&files, &info, &eredeti_nev, &trashinfo_tartalom)?;
    if let Err(hiba) = mozgat(ut, &cel_fajl) {
        let _ = fs::remove_file(&info_fajl);
        return Err(hiba);
    }
    Ok(cel_fajl)
}

fn freedesktop_visszaallit(eredeti: &Path, kuka_ut: &Path) -> io::Result<()> {
    freedesktop_visszaallit_muveletekkel(eredeti, kuka_ut, &Muveletek::valodi())
}

/// A lomtárbeli példány visszahelyezése a `safe_move.py` szabályaival: hardlink nélküli meghajtón
/// (FAT, exFAT) `O_EXCL` másolat, az idő és a jogok a fájllal mennek, és ha a lomtárbeli példány
/// nem törölhető, a cél visszavonódik.
fn freedesktop_visszaallit_muveletekkel(
    eredeti: &Path,
    kuka_ut: &Path,
    muveletek: &Muveletek,
) -> io::Result<()> {
    let nev = kuka_ut
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "hiányzó lomtárfájlnév"))?;
    let kuka = kuka_ut
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "hibás lomtárútvonal"))?;
    if let Some(szulo) = eredeti.parent().filter(|ut| !ut.as_os_str().is_empty()) {
        fs::create_dir_all(szulo)?;
    }
    biztos_athelyezes(kuka_ut, eredeti, muveletek)?;
    let _ = fs::remove_file(
        kuka.join("info")
            .join(format!("{}.trashinfo", nev.to_string_lossy())),
    );
    Ok(())
}

fn egyedi_kuka_hely(
    files: &Path,
    info: &Path,
    eredeti_nev: &str,
    trashinfo_tartalom: &str,
) -> io::Result<(PathBuf, PathBuf)> {
    let (torzs, kit) = nev_bontas(eredeti_nev);
    let mut sorszam = 0_usize;
    loop {
        let jelolt_nev = if sorszam == 0 {
            eredeti_nev.to_owned()
        } else {
            format!("{torzs}_{sorszam}{kit}")
        };
        let cel_fajl = files.join(&jelolt_nev);
        if cel_fajl.symlink_metadata().is_ok() {
            sorszam += 1;
            continue;
        }
        let info_fajl = info.join(format!("{jelolt_nev}.trashinfo"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&info_fajl)
        {
            Ok(mut handle) => {
                if let Err(hiba) = handle.write_all(trashinfo_tartalom.as_bytes()) {
                    let _ = fs::remove_file(&info_fajl);
                    return Err(hiba);
                }
                return Ok((cel_fajl, info_fajl));
            }
            Err(hiba) if hiba.kind() == io::ErrorKind::AlreadyExists => {
                sorszam += 1;
            }
            Err(hiba) => return Err(hiba),
        }
    }
}

fn fajl_athelyezes_kuka(forras: &Path, cel: &Path) -> io::Result<()> {
    match fs::rename(forras, cel) {
        Ok(()) => Ok(()),
        Err(hiba) if masik_fajlrendszer_e(&hiba) => masik_fajlrendszerre_atmasol(forras, cel),
        Err(hiba) => Err(hiba),
    }
}

/// Más fájlrendszerre nincs átnevezés: másolat, majd a forrás törlése. A módosítási idő is
/// átmegy (`copy2`), mert a visszaállítás ezt a példányt másolja vissza.
fn masik_fajlrendszerre_atmasol(forras: &Path, cel: &Path) -> io::Result<()> {
    masik_fajlrendszerre_atmasol_muveletekkel(forras, cel, &Muveletek::valodi())
}

fn masik_fajlrendszerre_atmasol_muveletekkel(
    forras: &Path,
    cel: &Path,
    muveletek: &Muveletek,
) -> io::Result<()> {
    if cel.symlink_metadata().is_ok() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    if let Err(hiba) = (muveletek.masol)(forras, cel) {
        // A másolás kizárólagosan nyit; AlreadyExists esetén a cél egy másik fájl lehet.
        if hiba.kind() != io::ErrorKind::AlreadyExists {
            let _ = (muveletek.torol)(cel);
        }
        return Err(hiba);
    }
    if let Err(hiba) = (muveletek.torol)(forras) {
        let _ = (muveletek.torol)(cel);
        return Err(hiba);
    }
    Ok(())
}

fn masik_fajlrendszer_e(hiba: &io::Error) -> bool {
    hiba.kind() == io::ErrorKind::CrossesDevices || hiba.raw_os_error() == Some(18)
}

fn aktualis_trash_datum() -> String {
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i128::try_from(d.as_nanos()).ok())
        .unwrap_or(0);
    iso_datum_ns(ns).unwrap_or_else(|| "1970-01-01T00:00:00".to_owned())
}

fn percent_kodol_utvonal(ut: &Path) -> String {
    let bajtok: Vec<u8> = {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            ut.as_os_str().as_bytes().to_vec()
        }
        #[cfg(not(unix))]
        {
            ut.to_string_lossy().as_bytes().to_vec()
        }
    };
    let mut kimenet = String::with_capacity(bajtok.len());
    for b in bajtok {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            kimenet.push(char::from(b));
        } else {
            kimenet.push_str(&format!("%{b:02X}"));
        }
    }
    kimenet
}

#[cfg(test)]
#[path = "lomtar_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "lomtar_vegleges_tesztek.rs"]
mod vegleges_tesztek;
