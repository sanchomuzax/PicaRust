//! Egy teljes mappa Lomtárba helyezése (#942; a PicasaPy `fileops/folder_delete.py` és
//! `trash.py` útja). A mappa csak átnevezéssel mozog: ha ez nem megy, minden a helyén marad,
//! másolás és törlés nem történik.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Miért maradt a helyén a mappa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MappaHiba {
    Nincs,
    NemMappa,
    Gyoker,
    Nem(String),
}

impl std::fmt::Display for MappaHiba {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nincs => write!(f, "A mappa már nem található"),
            Self::NemMappa => write!(f, "Az útvonal nem mappa"),
            Self::Gyoker => write!(f, "Egy meghajtó gyökere nem törölhető"),
            Self::Nem(ok) => write!(
                f,
                "A mappa nem helyezhető a Lomtárba, a fájlok a helyükön maradtak ({ok})"
            ),
        }
    }
}

/// A mappa a Lomtárba kerül; a visszaadott út a lomtárbeli hely, ha ismert. A `teszt_kuka` a
/// próbák saját kukája.
pub(crate) fn mappa_kukaba(
    ut: &Path,
    teszt_kuka: Option<&Path>,
) -> Result<Option<PathBuf>, MappaHiba> {
    ellenoriz(ut)?;
    match teszt_kuka {
        Some(kuka) => {
            mappa_kukaba_mozgatassal(ut, kuka, |honnan, hova| fs::rename(honnan, hova)).map(Some)
        }
        None => rendszer_lomtarba_mappat(ut),
    }
}

fn ellenoriz(ut: &Path) -> Result<(), MappaHiba> {
    if ut.parent().is_none() {
        return Err(MappaHiba::Gyoker);
    }
    match fs::metadata(ut) {
        Ok(adat) if adat.is_dir() => Ok(()),
        Ok(_) => Err(MappaHiba::NemMappa),
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Err(MappaHiba::Nincs),
        Err(hiba) => Err(MappaHiba::Nem(hiba.to_string())),
    }
}

fn mappa_kukaba_mozgatassal(
    ut: &Path,
    kuka: &Path,
    mozgat: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<PathBuf, MappaHiba> {
    super::freedesktop_kukaba_mozgatassal(ut, kuka, mozgat)
        .map_err(|hiba| MappaHiba::Nem(hiba.to_string()))
}

#[cfg(windows)]
fn rendszer_lomtarba_mappat(ut: &Path) -> Result<Option<PathBuf>, MappaHiba> {
    // a végleges törlést kérő válasz is hiba: mappát a program nem töröl véglegesen
    super::rendszer_lomtarba(ut)
        .map(|_| None)
        .map_err(|hiba| MappaHiba::Nem(hiba.to_string()))
}

#[cfg(unix)]
fn rendszer_lomtarba_mappat(ut: &Path) -> Result<Option<PathBuf>, MappaHiba> {
    use std::os::unix::fs::MetadataExt;

    let otthoni = super::freedesktop_kuka_mappa().map_err(MappaHiba::Nem)?;
    let szulo = ut.parent().ok_or(MappaHiba::Gyoker)?;
    let uid = fs::metadata("/proc/self")
        .ok()
        .or_else(|| std::env::var_os("HOME").and_then(|haz| fs::metadata(haz).ok()))
        .map(|adat| adat.uid())
        .ok_or_else(|| MappaHiba::Nem("a felhasználó azonosítója nem olvasható".to_owned()))?;
    let eszkoz = |ut: &Path| fs::metadata(ut).ok().map(|adat| adat.dev());
    let kuka = meghajto_kukaja(szulo, &otthoni, uid, &eszkoz)
        .ok_or_else(|| MappaHiba::Nem("ezen a meghajtón nincs használható Lomtár".to_owned()))?;
    mappa_kukaba_mozgatassal(ut, &kuka, |honnan, hova| fs::rename(honnan, hova)).map(Some)
}

#[cfg(not(any(unix, windows)))]
fn rendszer_lomtarba_mappat(_ut: &Path) -> Result<Option<PathBuf>, MappaHiba> {
    Err(MappaHiba::Nem(
        "a Lomtár ezen a rendszeren nem támogatott".to_owned(),
    ))
}

/// A `szulo` meghajtójának Lomtára (PicasaPy `trash.py`): a saját, ha azonos meghajtón van;
/// különben a meghajtó tetején a ragadós bites `.Trash/$uid`, vagy a `.Trash-$uid`.
#[cfg(unix)]
fn meghajto_kukaja(
    szulo: &Path,
    otthoni: &Path,
    uid: u32,
    eszkoz: &dyn Fn(&Path) -> Option<u64>,
) -> Option<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    let sajat = eszkoz(szulo)?;
    // a saját Lomtár még nem biztos, hogy létezik: a legközelebbi meglévő őse számít
    if otthoni.ancestors().find_map(eszkoz) == Some(sajat) {
        return Some(otthoni.to_path_buf());
    }
    let teteje = szulo
        .ancestors()
        .take_while(|ut| eszkoz(ut) == Some(sajat))
        .last()?;
    let kozos = teteje.join(".Trash");
    if fs::symlink_metadata(&kozos)
        .is_ok_and(|adat| adat.is_dir() && adat.permissions().mode() & 0o1000 != 0)
    {
        return Some(kozos.join(uid.to_string()));
    }
    let kulon = teteje.join(format!(".Trash-{uid}"));
    (kulon.is_dir() || fs::DirBuilder::new().mode(0o700).create(&kulon).is_ok()).then_some(kulon)
}

#[cfg(test)]
#[path = "lomtar_mappa_tesztek.rs"]
mod mappa_torles_942;
