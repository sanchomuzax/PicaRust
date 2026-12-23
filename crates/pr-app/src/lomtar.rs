//! Fájlok kukába helyezése (freedesktop.org Trash / Windows lomtár) a kísérőikkel és azok
//! `.picasa.ini` szakaszaival együtt (`fileops/trash.py`, `fileops/photo_delete.py`).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_ini::iras::{dokumentum_frissit, van_szakasz};

use crate::athelyezes::kisero;
use crate::fajlmuveletek::nev_bontas;
use crate::oldalsav::iso_datum_ns;

fn visszaallithato_sorrend(teszt_kuka: bool, windows: bool) -> bool {
    teszt_kuka || !windows
}

static VISSZAALLITASI_SORSZAM: AtomicU64 = AtomicU64::new(0);

fn visszaallit_masolo_biztosan(
    forras: &Path,
    cel: &Path,
    mut link: impl FnMut(&Path, &Path) -> io::Result<()>,
    mut masol: impl FnMut(&Path, &mut File) -> io::Result<()>,
) -> io::Result<()> {
    match link(forras, cel) {
        Ok(()) => forrast_torol(forras, cel),
        Err(hiba) if hiba.kind() == io::ErrorKind::AlreadyExists => Err(hiba),
        Err(_) => {
            let szulo = cel.parent().filter(|ut| !ut.as_os_str().is_empty());
            if let Some(szulo) = szulo {
                fs::create_dir_all(szulo)?;
            }
            let nev = cel
                .file_name()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "hiányzó célfájlnév"))?;
            let (ideiglenes_ut, mut ideiglenes) = ideiglenes_visszaallitasi_fajl(szulo, nev)?;
            let masolas = masol(forras, &mut ideiglenes).and_then(|()| ideiglenes.sync_all());
            drop(ideiglenes);
            if let Err(hiba) = masolas {
                let _ = fs::remove_file(&ideiglenes_ut);
                return Err(hiba);
            }
            // kemény link híján (például FAT) átnevezés, de csak ha a cél még szabad
            let veglegesites = link(&ideiglenes_ut, cel).or_else(|hiba| {
                if hiba.kind() != io::ErrorKind::AlreadyExists && cel.symlink_metadata().is_err() {
                    fs::rename(&ideiglenes_ut, cel)
                } else {
                    Err(hiba)
                }
            });
            let _ = fs::remove_file(&ideiglenes_ut);
            veglegesites?;
            forrast_torol(forras, cel)
        }
    }
}

/// A visszatett fájl lomtárbeli példányát törli. Ha ez nem sikerül, a célt vonja vissza, így a
/// "lomtárban maradt" üzenet igaz (`safe_move.py`).
fn forrast_torol(forras: &Path, cel: &Path) -> io::Result<()> {
    fs::remove_file(forras).inspect_err(|_| {
        let _ = fs::remove_file(cel);
    })
}

fn ideiglenes_visszaallitasi_fajl(
    szulo: Option<&Path>,
    nev: &std::ffi::OsStr,
) -> io::Result<(PathBuf, File)> {
    for _ in 0..100 {
        let sorszam = VISSZAALLITASI_SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ideiglenes_nev = format!(
            ".{}.picarust-visszaallitas-{}-{sorszam}.tmp",
            nev.to_string_lossy(),
            std::process::id()
        );
        let ideiglenes_ut = szulo.map_or_else(
            || PathBuf::from(&ideiglenes_nev),
            |mappa| mappa.join(&ideiglenes_nev),
        );
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&ideiglenes_ut)
        {
            Ok(fajl) => return Ok((ideiglenes_ut, fajl)),
            Err(hiba) if hiba.kind() == io::ErrorKind::AlreadyExists => {}
            Err(hiba) => return Err(hiba),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "nem található szabad visszaállítási ideiglenes fájlnév",
    ))
}

/// A kuka-törlés eredménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KepTorlesEredmeny {
    /// A kukába helyezett kép új útvonala (rendszer-kukánál `None`, ha nem freedesktop).
    pub kuka_ut: Option<PathBuf>,
    /// Ha a kép eltűnt, de egy kísérő vagy ini-szakasz visszamaradt, annak hibaüzenete.
    pub utolagos_hiba: Option<String>,
}

/// Egy képet és kísérőit a kukába helyezi, majd törli a kísérők `.picasa.ini` szakaszait. A kép
/// saját szakasza megmarad: visszaállításkor a csillag, a felirat és a szerkesztés is visszatér.
pub(crate) fn kep_kukaba(
    ut: &Path,
    teszt_kuka: Option<&Path>,
) -> Result<KepTorlesEredmeny, String> {
    if !ut.is_file() {
        return Err(format!("a fájl nem található: {}", ut.display()));
    }
    let kiserok: Vec<PathBuf> = kisero::kiserok(ut)
        .map_err(|h| format!("a kísérőfájlok nem olvashatók: {h}"))?
        .into_iter()
        .map(|(_, kisero_ut)| kisero_ut)
        .collect();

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

    ures_kisero_mappakat_torol(ut, &elvitt);
    for kisero in &elvitt {
        ini_szakasz_torles_gyujt(kisero, &mut utolagos_hibak);
    }

    let utolagos_hiba = if utolagos_hibak.is_empty() {
        None
    } else {
        Some(utolagos_hibak.join("; "))
    };
    Ok(KepTorlesEredmeny {
        kuka_ut,
        utolagos_hiba,
    })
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
    let mut hibak = Vec::new();
    for kisero in kiserok {
        match kukaba(kisero) {
            Ok(_) => elvitt.push(kisero.clone()),
            Err(hiba) => hibak.push(format!(
                "{}: {hiba}. A kép törlődött, de ez a megőrzött változata a helyén maradt. Ha \
                 ugyanezen a néven új kép kerül a mappába, a visszaállítás egy idegen kép \
                 változatát adná vissza, ezért érdemes kézzel törölni.",
                kisero.display()
            )),
        }
    }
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
                         Tedd vissza ide: {}. Addig ne mentsd újra a képet.",
                    eredeti.display(),
                    hely.as_ref().display(),
                    eredeti.display()
                )
            })
        })
        .collect();
    if visszaallitasi_hibak.is_empty() {
        eredeti_hiba
    } else {
        format!(
            "{eredeti_hiba}; a kísérők visszaállítása is hibás: {}",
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
    for ini_nev in [".picasa.ini", "Picasa.ini"] {
        let ini = szulo.join(ini_nev);
        if !ini.is_file() {
            continue;
        }
        match van_szakasz(&ini, nev) {
            Ok(true) => {
                if let Err(hiba) = dokumentum_frissit(&ini, false, |dok| dok.szakasz_torolve(nev)) {
                    hibak.push(format!("{}: {hiba}", ini.display()));
                }
            }
            Ok(false) => {}
            Err(hiba) => hibak.push(format!("{}: {hiba}", ini.display())),
        }
    }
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
        windows_lomtarba(ut)?;
        Ok(None)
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

#[cfg(windows)]
fn windows_lomtarba(ut: &Path) -> Result<(), String> {
    // nem `canonicalize`: annak `\\?\` előtagját a Windows lomtára nem fogadja el
    let teljes = std::path::absolute(ut).unwrap_or_else(|_| ut.to_path_buf());
    let allapot = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Add-Type -AssemblyName Microsoft.VisualBasic; \
             [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile(\
             $env:PICARUST_TRASH_UT, 'OnlyErrorDialogs', 'SendToRecycleBin')",
        ])
        .env("PICARUST_TRASH_UT", &teljes)
        .status()
        .map_err(|h| format!("a Windows lomtár nem indítható: {h}"))?;
    if allapot.success() {
        Ok(())
    } else {
        Err(format!(
            "a Windows lomtárba helyezés sikertelen ({allapot})"
        ))
    }
}

fn freedesktop_kukaba(ut: &Path, kuka_mappa: &Path) -> io::Result<PathBuf> {
    let files = kuka_mappa.join("files");
    let info = kuka_mappa.join("info");
    fs::create_dir_all(&files)?;
    fs::create_dir_all(&info)?;

    let eredeti_nev = ut
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "hiányzó fájlnév"))?;
    let teljes_ut = fs::canonicalize(ut).unwrap_or_else(|_| ut.to_path_buf());
    let datum = aktualis_trash_datum();
    let trashinfo_tartalom = format!(
        "[Trash Info]\nPath={}\nDeletionDate={datum}\n",
        percent_kodol_utvonal(&teljes_ut)
    );

    let (cel_fajl, info_fajl) = egyedi_kuka_hely(&files, &info, &eredeti_nev, &trashinfo_tartalom)?;
    if let Err(hiba) = fajl_athelyezes_kuka(ut, &cel_fajl) {
        let _ = fs::remove_file(&info_fajl);
        return Err(hiba);
    }
    Ok(cel_fajl)
}

fn freedesktop_visszaallit(eredeti: &Path, kuka_ut: &Path) -> io::Result<()> {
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
    visszaallit_masolo_biztosan(
        kuka_ut,
        eredeti,
        |forras, cel| fs::hard_link(forras, cel),
        |forras, cel| {
            let mut forras = File::open(forras)?;
            let adatok = forras.metadata()?;
            io::copy(&mut forras, cel)?;
            // a másolat megőrzi az időt és a jogokat; ahol a fájlrendszer nem tudja, ott elmarad
            let _ = cel.set_permissions(adatok.permissions());
            if let Ok(ido) = adatok.modified() {
                let _ = cel.set_modified(ido);
            }
            Ok(())
        },
    )?;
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
        Err(hiba) if masik_fajlrendszer_e(&hiba) => {
            fs::copy(forras, cel)?;
            if let Err(torles_hiba) = fs::remove_file(forras) {
                let _ = fs::remove_file(cel);
                return Err(torles_hiba);
            }
            Ok(())
        }
        Err(hiba) => Err(hiba),
    }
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
