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
    #[cfg(windows)]
    Reszleges,
}

impl std::fmt::Display for MappaHiba {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nincs => write!(f, "A mappa már nem található"),
            Self::NemMappa => write!(f, "Az útvonal nem mappa"),
            Self::Gyoker => write!(f, "Egy meghajtó gyökere nem törölhető"),
            Self::Nem(ok) => write!(f, "A mappa nem helyezhető a Lomtárba ({ok})"),
            #[cfg(windows)]
            Self::Reszleges => write!(
                f,
                "A program a mappában lévő képeket törölte, de magát a mappát nem, mert más fájlok és/vagy mappák is vannak benne."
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
        Some(kuka) => mappa_kukaba_mozgatassal(ut, kuka, atnevez_kivarva).map(Some),
        None => rendszer_lomtarba_mappat(ut),
    }
}

/// Átnevezés a próbák kukájába. Windowson egy bejárás vagy egy bélyegképszál rövid ideig nyitva
/// tarthat egy fájlt a mappában: a hozzáférési (5) és a megosztási (32) hibát újrapróbálja.
/// A valódi Lomtárba a Windows Shell tesz, ide nem jut.
pub(crate) fn atnevez_kivarva(honnan: &Path, hova: &Path) -> io::Result<()> {
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match fs::rename(honnan, hova) {
            Err(hiba)
                if cfg!(windows)
                    && matches!(hiba.raw_os_error(), Some(5 | 32))
                    && std::time::Instant::now() < hatarido =>
            {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            eredmeny => return eredmeny,
        }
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

#[cfg(any(windows, test))]
fn utolagos_olvasasi_hiba(hiba: io::Error, shell_sikeres: bool) -> Option<MappaHiba> {
    if hiba.kind() == io::ErrorKind::NotFound && shell_sikeres {
        None
    } else {
        Some(MappaHiba::Nem(hiba.to_string()))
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
    if hosszu_utvonal_van(ut, 260).map_err(|hiba| MappaHiba::Nem(hiba.to_string()))? {
        return Err(MappaHiba::Nem(
            "a mappa vagy valamelyik eleme túl hosszú útvonalon van".to_owned(),
        ));
    }
    let elemek_elotte = mappa_alatti_utak(ut).map_err(|hiba| MappaHiba::Nem(hiba.to_string()))?;
    // a végleges törlést kérő válasz is hiba: mappát a program nem töröl véglegesen
    let eredmeny = super::rendszer_lomtarba(ut)
        .map(|_| ())
        .map_err(|hiba| hiba.to_string());
    lomtarba_eredmenyt_ellenoriz(ut, &elemek_elotte, eredmeny)
}

#[cfg(windows)]
fn lomtarba_eredmenyt_ellenoriz(
    ut: &Path,
    elemek_elotte: &[PathBuf],
    eredmeny: Result<(), String>,
) -> Result<Option<PathBuf>, MappaHiba> {
    let mappa_adat = match fs::symlink_metadata(ut) {
        Ok(adat) => adat,
        Err(hiba) => {
            // a Shell saját hibája az ok, az eltűnt mappa olvasási hibája csak a következménye
            return match utolagos_olvasasi_hiba(hiba, eredmeny.is_ok()) {
                None => Ok(None),
                Some(olvasasi) => Err(eredmeny.err().map_or(olvasasi, MappaHiba::Nem)),
            };
        }
    };
    if !mappa_adat.is_dir() {
        return match eredmeny {
            Err(hiba) => Err(MappaHiba::Nem(hiba)),
            Ok(()) => Err(MappaHiba::Nem(
                "a Windows Shell sikeres választ adott, de a mappa nem maradt mappa".to_owned(),
            )),
        };
    }
    let reszben_eltunt = elemek_elotte.iter().any(|elem| {
        fs::symlink_metadata(elem).is_err_and(|hiba| hiba.kind() == io::ErrorKind::NotFound)
    });
    match (eredmeny, reszben_eltunt) {
        (Err(_), true) | (Ok(()), true) => Err(MappaHiba::Reszleges),
        (Err(hiba), false) => Err(MappaHiba::Nem(hiba)),
        (Ok(()), false) => Err(MappaHiba::Nem(
            "a Windows Shell sikeres választ adott, de a mappa megmaradt".to_owned(),
        )),
    }
}

/// A hosszú elem útja megállítja a törlést, mielőtt a Shell véglegesen törölhetné. A csatolt mappa
/// és a szimbolikus link itt nem mappa; a OneDrive mappája az, ezért abba is belenéz.
#[cfg(windows)]
pub(crate) fn hosszu_utvonal_van(ut: &Path, kuszob: usize) -> io::Result<bool> {
    use std::os::windows::ffi::OsStrExt;

    let mut sor = vec![ut.to_path_buf()];
    while let Some(elem) = sor.pop() {
        if elem.as_os_str().encode_wide().count() >= kuszob {
            return Ok(true);
        }
        let adat = fs::symlink_metadata(&elem)?;
        if adat.is_dir() {
            sor.extend(
                fs::read_dir(elem)?
                    .map(|bejegyzes| bejegyzes.map(|ertek| ertek.path()))
                    .collect::<io::Result<Vec<_>>>()?,
            );
        }
    }
    Ok(false)
}

#[cfg(windows)]
fn mappa_alatti_utak(ut: &Path) -> io::Result<Vec<PathBuf>> {
    let mut utak = Vec::new();
    let adat = fs::symlink_metadata(ut)?;
    if adat.is_dir() {
        let mut sor: Vec<PathBuf> = fs::read_dir(ut)?
            .map(|bejegyzes| bejegyzes.map(|ertek| ertek.path()))
            .collect::<io::Result<_>>()?;
        while let Some(elem) = sor.pop() {
            let adat = fs::symlink_metadata(&elem)?;
            utak.push(elem.clone());
            if adat.is_dir() {
                sor.extend(
                    fs::read_dir(elem)?
                        .map(|bejegyzes| bejegyzes.map(|ertek| ertek.path()))
                        .collect::<io::Result<Vec<_>>>()?,
                );
            }
        }
    }
    Ok(utak)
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
