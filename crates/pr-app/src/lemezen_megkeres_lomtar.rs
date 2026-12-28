//! A kép Lomtárba helyezése: a lomtár gyökere, az info fájl és a mozgatás. A bekötés és a
//! törlés kérdései a szülő modulban vannak.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::torles_windows::TorlesHiba;

pub(super) fn mozgat(honnan: &Path, hova: &Path) -> io::Result<()> {
    if fs::rename(honnan, hova).is_ok() {
        return Ok(());
    }
    let ido = fs::metadata(honnan).and_then(|a| a.modified()).ok();
    fs::copy(honnan, hova)?;
    if let (Some(ido), Ok(fajl)) = (ido, fs::OpenOptions::new().write(true).open(hova)) {
        drop(fajl.set_modified(ido));
    }
    fs::remove_file(honnan)
}
#[cfg(unix)]
fn eszkoz(ut: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    let mut aktualis = ut;
    while fs::metadata(aktualis).is_err() {
        aktualis = aktualis.parent()?
    }
    fs::metadata(aktualis).ok().map(|adat| adat.dev())
}
#[cfg(not(unix))]
fn eszkoz(_ut: &Path) -> Option<u64> {
    None
}
#[cfg(target_os = "linux")]
pub(super) fn azonositok() -> Option<(u32, Vec<u32>)> {
    let allapot = fs::read_to_string("/proc/self/status").ok()?;
    let szam = |nev: &str| -> Option<u32> {
        let sor = allapot.lines().find(|s| s.starts_with(nev))?;
        sor.split_whitespace().nth(1)?.parse().ok()
    };
    let mut csoportok = vec![szam("Gid:")?];
    if let Some(sor) = allapot.lines().find(|s| s.starts_with("Groups:")) {
        csoportok.extend(
            sor.split_whitespace()
                .skip(1)
                .filter_map(|sz| sz.parse::<u32>().ok()),
        );
    }
    Some((szam("Uid:")?, csoportok))
}
#[cfg(all(unix, not(target_os = "linux")))]
pub(super) fn azonositok() -> Option<(u32, Vec<u32>)> {
    None
}
#[cfg(unix)]
pub(super) fn irhato(ut: &Path, u: u32, cs: &[u32]) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(adat) = fs::metadata(ut) else {
        return false;
    };
    let bit = if adat.uid() == u {
        0o200
    } else if cs.contains(&adat.gid()) {
        0o020
    } else {
        0o002
    };
    adat.mode() & bit != 0
}
pub(super) fn lomtar_gyoker(ut: &Path) -> Option<PathBuf> {
    let alap = std::env::var_os("XDG_DATA_HOME")
        .filter(|u| !u.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    let home = alap.join("Trash");
    if eszkoz(ut).is_some() && eszkoz(ut) == eszkoz(&home) {
        return Some(home);
    }
    #[cfg(not(unix))]
    return None;
    #[cfg(unix)]
    {
        let (uid, csoportok) = azonositok()?;
        let mut pont = ut.parent()?.to_path_buf();
        while pont.parent().is_some_and(|sz| eszkoz(sz) == eszkoz(&pont)) {
            pont = pont.parent()?.to_path_buf();
        }
        let megosztott = pont.join(".Trash");
        if !megosztott.is_symlink() && megosztott.is_dir() {
            use std::os::unix::fs::MetadataExt;
            if fs::metadata(&megosztott).is_ok_and(|a| a.mode() & 0o1000 != 0) {
                return Some(megosztott.join(uid.to_string()));
            }
        }
        let sajat = pont.join(format!(".Trash-{uid}"));
        (sajat.is_dir() || irhato(&pont, uid, &csoportok)).then_some(sajat)
    }
}
fn szazalek_kodolas(bajtok: &[u8]) -> String {
    bajtok
        .iter()
        .map(
            |&b| match b.is_ascii_alphanumeric() || b"_.-~/".contains(&b) {
                true => (b as char).to_string(),
                false => format!("%{b:02X}"),
            },
        )
        .collect()
}
fn torles_datuma() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let eltelt = SystemTime::now().duration_since(UNIX_EPOCH);
    let utc_mp = eltelt.map_or(0, |i| i64::try_from(i.as_secs()).unwrap_or(0));
    let mp = utc_mp + i64::from(pr_index::helyi_eltolas(utc_mp).unwrap_or(0));
    let (ev, honap, nap) = crate::oldalsav::naptar_datum(mp).unwrap_or((1970, 1, 1));
    let n = mp.rem_euclid(86_400);
    let (ora, perc, masodperc) = (n / 3600, (n % 3600) / 60, n % 60);
    format!("{ev:04}-{honap:02}-{nap:02}T{ora:02}:{perc:02}:{masodperc:02}")
}
pub fn lomtarba(ut: &Path, gyoker: Option<&Path>) -> Result<PathBuf, TorlesHiba> {
    if !ut.exists() {
        return Err(io::Error::from(io::ErrorKind::NotFound).into());
    }
    #[cfg(windows)]
    if gyoker.is_none() {
        return super::torles_windows::rendszer_lomtarba(ut);
    }
    let lomtar = match gyoker {
        Some(gyoker) => gyoker.to_path_buf(),
        None => lomtar_gyoker(ut).ok_or_else(|| {
            TorlesHiba::Uzenet(format!("Nincs elérhető lomtár: {}", ut.display()))
        })?,
    };
    let (fajlok, info_mappa) = (lomtar.join("files"), lomtar.join("info"));
    fs::create_dir_all(&fajlok).map_err(TorlesHiba::from)?;
    fs::create_dir_all(&info_mappa).map_err(TorlesHiba::from)?;
    let nev_os = ut.file_name().unwrap_or_default();
    let nev = nev_os.to_string_lossy().into_owned();
    let abszolut = ut.canonicalize().unwrap_or_else(|_| ut.to_path_buf());
    #[cfg(unix)]
    let ut_bajtok = std::os::unix::ffi::OsStrExt::as_bytes(abszolut.as_os_str()).to_vec();
    #[cfg(not(unix))]
    let ut_bajtok = abszolut.to_string_lossy().into_owned().into_bytes();
    let (kodolt, datum) = (szazalek_kodolas(&ut_bajtok), torles_datuma());
    let tartalom = format!("[Trash Info]\nPath={kodolt}\nDeletionDate={datum}\n");
    let mut sorszam = 0_u32;
    let (cel, info) = loop {
        let jelolt = match (sorszam, nev.split_once('.')) {
            (0, _) => nev.clone(),
            (_, Some((torzs, kit))) => format!("{torzs}_{sorszam}.{kit}"),
            _ => format!("{nev}_{sorszam}"),
        };
        let cel = fajlok.join(&jelolt);
        let info = info_mappa.join(format!("{jelolt}.trashinfo"));
        if cel.exists() {
            sorszam += 1;
            continue;
        }
        let mut beallitas = fs::OpenOptions::new();
        beallitas.write(true).create_new(true);
        let letrehozas = beallitas
            .open(&info)
            .and_then(|mut f| std::io::Write::write_all(&mut f, tartalom.as_bytes()));
        match letrehozas {
            Ok(()) => break (cel, info),
            Err(hiba) if hiba.kind() == io::ErrorKind::AlreadyExists => sorszam += 1,
            Err(hiba) => return Err(hiba.into()),
        }
    };
    if let Err(hiba) = mozgat(ut, &cel) {
        let _ = fs::remove_file(&cel);
        let _ = fs::remove_file(&info);
        return Err(hiba.into());
    }
    Ok(cel)
}
