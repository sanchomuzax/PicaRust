//! Az útvonalak összehasonlító kulcsa a PicasaPy `paths.path_key` szerint. Veszteség nélkül
//! dolgozik: a nem Unicode nevű mappák kulcsa nem eshet egybe.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::io;
#[cfg(any(windows, test))]
use std::io::Read;
use std::path::{Component, Path, PathBuf};
#[cfg(any(windows, test))]
use std::process::{Command, Stdio};
use std::sync::OnceLock;
#[cfg(any(windows, test))]
use std::time::{Duration, Instant};

/// Ennyit várunk a meghajtólista lekérdezésére; utána a meghajtó nem hálózati.
#[cfg(windows)]
const MEGHAJTO_IDOKORLAT: Duration = Duration::from_secs(2);

/// Legfeljebb ennyi szimbolikus linket követünk egy úton, utána hurok.
const LINK_KOVETESEK: u8 = 40;

const HALOZATI_FS: [&str; 16] = [
    "9p",
    "afs",
    "ceph",
    "cifs",
    "davfs",
    "glusterfs",
    "nfs",
    "nfs4",
    "smb3",
    "sshfs",
    "fuse.gvfsd-fuse",
    "fuse.sshfs",
    "fuse.rclone",
    "fuse.s3fs",
    "fuse.goofys",
    "fuse.davfs",
];

/// A hálózati felismerés bemenete.
pub(crate) struct Halozat<'a> {
    /// A Linux hálózati csatolási pontjai.
    pub mountok: &'a [PathBuf],
    /// A Windows hálózati meghajtóbetűi; `None`, ha nem sikerült lekérdezni.
    pub tavoli_meghajtok: Option<&'a HashSet<char>>,
}

pub fn halozati_utvonal_e(path: &Path) -> bool {
    let halozat = Halozat {
        mountok: halozati_mountok_gyorsitva(),
        tavoli_meghajtok: windows_tavoli_meghajtok(),
    };
    halozati_ut_e(path, cfg!(windows), &halozat)
}

pub(crate) fn path_key(path: &Path) -> PathBuf {
    let halozat = Halozat {
        mountok: halozati_mountok_gyorsitva(),
        tavoli_meghajtok: windows_tavoli_meghajtok(),
    };
    path_key_with(path, cfg!(windows), &halozat, Path::canonicalize)
}

pub(crate) fn path_key_with(
    path: &Path,
    windows_e: bool,
    halozat: &Halozat<'_>,
    feloldo: impl Fn(&Path) -> io::Result<PathBuf>,
) -> PathBuf {
    let vagott = korulvagva(path.as_os_str());
    if vagott.is_empty() {
        return PathBuf::new();
    }
    let ut = Path::new(&vagott);
    let normalized = if halozati_ut_e(ut, windows_e, halozat) {
        path_lexikalis_feloldasa(ut)
    } else {
        path_feloldasa(ut, &feloldo)
    };
    path_key_kulcs(normalized, windows_e)
}

/// A Python `str.strip()` megfelelője, veszteség nélkül.
fn korulvagva(ut: &OsStr) -> OsString {
    unicode_szakaszokat_alakit(ut, |szakasz, elso, utolso| {
        let szakasz = if elso { szakasz.trim_start() } else { szakasz };
        let szakasz = if utolso { szakasz.trim_end() } else { szakasz };
        szakasz.to_string()
    })
}

/// Az útvonal Unicode szakaszait alakítja át; a nem Unicode egységek (Linuxon nyers bájtok,
/// Windowson pár nélküli helyettesítők) változatlanok maradnak. Az `atalakit` megkapja, hogy a
/// szakasz az út elején, illetve a végén áll-e.
#[cfg(unix)]
fn unicode_szakaszokat_alakit(
    ut: &OsStr,
    atalakit: impl Fn(&str, bool, bool) -> String,
) -> OsString {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let mut ki = Vec::new();
    let mut darabok = ut.as_bytes().utf8_chunks().peekable();
    let mut elso = true;
    while let Some(darab) = darabok.next() {
        let utolso = darab.invalid().is_empty() && darabok.peek().is_none();
        ki.extend_from_slice(atalakit(darab.valid(), elso, utolso).as_bytes());
        ki.extend_from_slice(darab.invalid());
        elso = false;
    }
    OsString::from_vec(ki)
}

#[cfg(windows)]
fn unicode_szakaszokat_alakit(
    ut: &OsStr,
    atalakit: impl Fn(&str, bool, bool) -> String,
) -> OsString {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    OsString::from_wide(&szeles_szakaszokat_alakit(ut.encode_wide(), atalakit))
}

/// A Windows 16 bites egységeire: a pár nélküli helyettesítő változatlanul marad.
#[cfg(any(windows, test))]
fn szeles_szakaszokat_alakit(
    egysegek: impl IntoIterator<Item = u16>,
    atalakit: impl Fn(&str, bool, bool) -> String,
) -> Vec<u16> {
    let mut ki = Vec::new();
    let mut szakasz = String::new();
    let mut elso = true;
    for egyseg in char::decode_utf16(egysegek) {
        match egyseg {
            Ok(karakter) => szakasz.push(karakter),
            Err(hiba) => {
                ki.extend(atalakit(&szakasz, elso, false).encode_utf16());
                ki.push(hiba.unpaired_surrogate());
                szakasz.clear();
                elso = false;
            }
        }
    }
    ki.extend(atalakit(&szakasz, elso, true).encode_utf16());
    ki
}

fn abszolut(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_or_else(|_| path.to_path_buf(), |gyoker| gyoker.join(path))
    }
}

fn path_lexikalis_feloldasa(path: &Path) -> PathBuf {
    let mut feloldott = PathBuf::new();
    for komponens in abszolut(path).components() {
        match komponens {
            Component::CurDir => {}
            Component::ParentDir => {
                if feloldott.file_name().is_some() {
                    feloldott.pop();
                }
            }
            egyeb => feloldott.push(egyeb.as_os_str()),
        }
    }
    feloldott
}

fn path_feloldasa(path: &Path, feloldo: &impl Fn(&Path) -> io::Result<PathBuf>) -> PathBuf {
    if let Ok(feloldott) = feloldo(path) {
        return feloldott;
    }
    let mut hatralevo = LINK_KOVETESEK;
    reszenkent_feloldva(PathBuf::new(), &abszolut(path), feloldo, &mut hatralevo)
        .unwrap_or_else(|| path_lexikalis_feloldasa(path))
}

/// Komponensenkénti feloldás a Python `realpath` szerint: a lógó link célját is követi, a nem
/// létező rész változatlan marad. `None`, ha a linkek hurkot alkotnak.
fn reszenkent_feloldva(
    mut feloldott: PathBuf,
    ut: &Path,
    feloldo: &impl Fn(&Path) -> io::Result<PathBuf>,
    hatralevo: &mut u8,
) -> Option<PathBuf> {
    for komponens in ut.components() {
        match komponens {
            Component::CurDir => {}
            Component::ParentDir => {
                feloldott.pop();
            }
            Component::Normal(nev) => {
                let jelolt = feloldott.join(nev);
                if let Ok(cel) = feloldo(&jelolt) {
                    feloldott = cel;
                } else if let Ok(cel) = std::fs::read_link(&jelolt) {
                    *hatralevo = hatralevo.checked_sub(1)?;
                    feloldott = reszenkent_feloldva(feloldott, &cel, feloldo, hatralevo)?;
                } else {
                    feloldott.push(nev);
                }
            }
            egyeb => feloldott.push(egyeb.as_os_str()),
        }
    }
    Some(feloldott)
}

fn halozati_ut_e(path: &Path, windows_e: bool, halozat: &Halozat<'_>) -> bool {
    let szoveg = path.to_string_lossy();
    if windows_e {
        return windows_ut_halozati_e(&szoveg, halozat.tavoli_meghajtok);
    }
    if szoveg.starts_with(r"\\") {
        return true;
    }
    linux_halozati_mount(path, halozat.mountok)
}

pub(crate) fn windows_ut_halozati_e(
    szoveg: &str,
    tavoli_meghajtok: Option<&HashSet<char>>,
) -> bool {
    if szoveg.starts_with(r"\\") || szoveg.starts_with("//") {
        return true;
    }
    let bytes = szoveg.as_bytes();
    let Some(meghajto) = bytes.first().copied().filter(u8::is_ascii_alphabetic) else {
        return false;
    };
    if bytes.get(1) != Some(&b':') {
        return false;
    }
    let betu = char::from(meghajto.to_ascii_uppercase());
    // ismeretlen meghajtótípus: a PicasaPy szerint nem hálózati
    tavoli_meghajtok.is_some_and(|meghajtok| meghajtok.contains(&betu))
}

#[cfg(windows)]
fn windows_tavoli_meghajtok() -> Option<&'static HashSet<char>> {
    use std::os::windows::process::CommandExt;

    static MEGHAJTOK: OnceLock<Option<HashSet<char>>> = OnceLock::new();
    MEGHAJTOK
        .get_or_init(|| {
            const NINCS_ABLAK: u32 = 0x0800_0000;
            // A QueryDosDeviceW közvetlen hívása unsafe volna (tilos), ezért a PowerShell kérdez.
            let mut parancs = Command::new("powershell");
            parancs
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "[System.IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq 4 } | ForEach-Object { $_.Name.Substring(0, 1) }",
                ])
                .creation_flags(NINCS_ABLAK);
            tavoli_meghajtok_lekerdezese(parancs, MEGHAJTO_IDOKORLAT)
        })
        .as_ref()
}

#[cfg(not(windows))]
fn windows_tavoli_meghajtok() -> Option<&'static HashSet<char>> {
    None
}

/// A parancs kimenetének meghajtóbetűi; `None`, ha nem indul, hibával lép ki, vagy az
/// időkorláton belül nem végez (ilyenkor leállítjuk). Rövid kimenetű parancsra való.
#[cfg(any(windows, test))]
fn tavoli_meghajtok_lekerdezese(
    mut parancs: Command,
    idokorlat: Duration,
) -> Option<HashSet<char>> {
    let mut gyermek = parancs
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let hatarido = Instant::now() + idokorlat;
    let sikeres = loop {
        match gyermek.try_wait() {
            Ok(Some(allapot)) => break allapot.success(),
            Ok(None) if Instant::now() < hatarido => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                // a közben kilépett folyamat leállítása hibát ad, az itt nem számít
                let _ = gyermek.kill();
                let _ = gyermek.wait();
                return None;
            }
        }
    };
    if !sikeres {
        return None;
    }
    let mut kimenet = Vec::new();
    gyermek.stdout.take()?.read_to_end(&mut kimenet).ok()?;
    Some(
        String::from_utf8_lossy(&kimenet)
            .lines()
            .filter_map(|sor| {
                let betu = sor.trim().chars().next()?.to_ascii_uppercase();
                betu.is_ascii_alphabetic().then_some(betu)
            })
            .collect(),
    )
}

/// A `/proc/self/mounts` hálózati fájlrendszereinek csatolási pontjai.
pub(crate) fn halozati_mountok(tabla: &str) -> Vec<PathBuf> {
    tabla
        .lines()
        .filter_map(|sor| {
            let mut mezok = sor.split_whitespace();
            let _forras = mezok.next()?;
            let mountpoint = mezok.next()?;
            let fajlrendszer = mezok.next()?;
            HALOZATI_FS
                .contains(&fajlrendszer.to_ascii_lowercase().as_str())
                .then(|| {
                    PathBuf::from(
                        mountpoint
                            .replace("\\040", " ")
                            .replace("\\011", "\t")
                            .replace("\\134", "\\"),
                    )
                })
        })
        .collect()
}

fn halozati_mountok_gyorsitva() -> &'static [PathBuf] {
    static MOUNTOK: OnceLock<Vec<PathBuf>> = OnceLock::new();
    MOUNTOK.get_or_init(|| {
        if !cfg!(target_os = "linux") {
            return Vec::new();
        }
        std::fs::read_to_string("/proc/self/mounts")
            .map(|tabla| halozati_mountok(&tabla))
            .unwrap_or_default()
    })
}

/// A PicasaPy `normpath(abspath())` utáni mount-összevetése: a `..` szövegesen oldódik fel, a
/// lemezhez nem nyúl. A pontosan két kezdő perjelet a `normpath` megtartja, az nem esik mount alá.
fn linux_halozati_mount(path: &Path, mountok: &[PathBuf]) -> bool {
    let bajtok = path.as_os_str().as_encoded_bytes();
    if bajtok.starts_with(b"//") && !bajtok.starts_with(b"///") {
        return false;
    }
    let normalizalt = path_lexikalis_feloldasa(path);
    mountok
        .iter()
        .any(|mountpoint| normalizalt.starts_with(mountpoint))
}

pub(crate) fn path_key_kulcs(normalized: PathBuf, windows_e: bool) -> PathBuf {
    if !windows_e {
        return normalized;
    }
    PathBuf::from(unicode_szakaszokat_alakit(
        normalized.as_os_str(),
        windows_kulcs_szakasz,
    ))
}

/// A Windows kulcsalakja egy szakaszra: `\\?\` előtag nélkül, kisbetűvel, visszaperjellel.
fn windows_kulcs_szakasz(szakasz: &str, elso: bool, _utolso: bool) -> String {
    let szoveg = if !elso {
        szakasz.to_string()
    } else if let Some(unc) = szakasz.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        szakasz.strip_prefix(r"\\?\").unwrap_or(szakasz).to_string()
    };
    szoveg.to_lowercase().replace('/', "\\")
}

#[cfg(test)]
#[path = "pmp_utvonal_kulcs_450_tesztek.rs"]
mod pmp_utvonal_kulcs_450_tesztek;
