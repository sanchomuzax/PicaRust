//! Egy fájl áthelyezése felülírás és adatvesztés nélkül (a PicasaPy `safe_move.py` szabályai).
//!
//! Sikernél a forrás eltűnik és a cél megvan. Bukásnál a forrás megmarad, és a célban nem marad
//! félkész vagy kettőzött fájl. Létező célt semmilyen ág nem ír felül. Más fájlrendszerre
//! ellenőrzött másolat készül, és a forrás csak a bájtra egyező másolat után törlődik.

use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A három lemezművelet, amin az áthelyezés nyugszik; a próbák ezeket cserélik hibásra.
#[derive(Clone, Copy)]
pub struct Muveletek {
    /// Hardlink: atomikus, és létező célnál hibázik.
    pub kot: fn(&Path, &Path) -> io::Result<()>,
    /// Másolat még nem létező célba.
    pub masol: fn(&Path, &Path) -> io::Result<()>,
    pub torol: fn(&Path) -> io::Result<()>,
}

impl Muveletek {
    /// A valódi fájlrendszer-műveletek.
    pub fn valodi() -> Self {
        Self {
            kot: |forras, cel| fs::hard_link(forras, cel),
            masol: kizarolagos_masolat,
            torol: |ut| fs::remove_file(ut),
        }
    }
}

/// Igaz, ha a két út között csak kis- és nagybetűs változás van.
pub(crate) fn csak_betut_valt(forras: &Path, cel: &Path) -> bool {
    forras != cel
        && pr_index::casefold(&forras.to_string_lossy())
            == pr_index::casefold(&cel.to_string_lossy())
}

/// Windowson a csak betűt váltó cél maga a forrás, nem foglalt hely. A
/// rendszer átnevezése a létező célt lecserélné, ezért a két útnak ugyanarra
/// a fájlra kell mutatnia: a ß és az ẞ kisbetűs alakja azonos, a fájljuk nem.
pub(crate) fn sajat_nev(forras: &Path, cel: &Path) -> bool {
    cfg!(windows)
        && csak_betut_valt(forras, cel)
        && matches!((fs::canonicalize(forras), fs::canonicalize(cel)), (Ok(egyik), Ok(masik)) if egyik == masik)
}

/// A forrás áthelyezése a `cel` útvonalra (teljes fájlútvonal, nem mappa).
pub fn biztos_athelyezes(forras: &Path, cel: &Path, muveletek: &Muveletek) -> io::Result<()> {
    if sajat_nev(forras, cel) {
        if forras.symlink_metadata()?.is_dir() {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        return fs::rename(forras, cel);
    }
    if cel.symlink_metadata().is_ok() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    if forras.symlink_metadata()?.is_dir() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    match (muveletek.kot)(forras, cel) {
        Ok(()) => {}
        Err(hiba) if hiba.kind() == io::ErrorKind::AlreadyExists => return Err(hiba),
        // más fájlrendszer, vagy nincs hardlink: ellenőrzött másolat
        Err(_) => ellenorzott_masolat(forras, cel, muveletek)?,
    }
    mappat_rogzit(cel);
    if let Err(hiba) = (muveletek.torol)(forras) {
        // a saját, épp most létrehozott célt visszavesszük, különben a kép megkettőződne
        let _ = (muveletek.torol)(cel);
        return Err(hiba);
    }
    Ok(())
}

/// A cél mellé írt átmeneti másolat ellenőrzése, majd felülírás nélküli véglegesítése.
fn ellenorzott_masolat(forras: &Path, cel: &Path, muveletek: &Muveletek) -> io::Result<()> {
    let atmeneti = atmeneti_nev(cel);
    let eredmeny = (muveletek.masol)(forras, &atmeneti)
        .and_then(|()| egyezest_koveteli(forras, &atmeneti))
        .and_then(|()| match (muveletek.kot)(&atmeneti, cel) {
            Err(hiba) if hiba.kind() != io::ErrorKind::AlreadyExists => {
                // hardlink nélküli fájlrendszer: a másoló létező célt nem nyit meg
                (muveletek.masol)(&atmeneti, cel)
                    .and_then(|()| egyezest_koveteli(forras, cel))
                    .inspect_err(|hiba| {
                        if hiba.kind() != io::ErrorKind::AlreadyExists {
                            let _ = fs::remove_file(cel);
                        }
                    })
            }
            eredmeny => eredmeny,
        });
    let _ = fs::remove_file(&atmeneti);
    eredmeny
}

fn atmeneti_nev(cel: &Path) -> PathBuf {
    static SORSZAM: AtomicU64 = AtomicU64::new(0);
    let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
    cel.with_file_name(format!(
        ".picarust-masolat.{}.{sorszam}",
        std::process::id()
    ))
}

/// Az `O_EXCL` megnyitás miatt létező fájlt nem érint; az idő és a jogok a képpel mennek.
pub(super) fn kizarolagos_masolat(forras: &Path, cel: &Path) -> io::Result<()> {
    let mut be = File::open(forras)?;
    let adat = be.metadata()?;
    let mut ki = OpenOptions::new().write(true).create_new(true).open(cel)?;
    let eredmeny = io::copy(&mut be, &mut ki)
        .and_then(|_| ki.flush())
        .and_then(|()| {
            let mut idok = FileTimes::new().set_modified(adat.modified()?);
            if let Ok(elert) = adat.accessed() {
                idok = idok.set_accessed(elert);
            }
            ki.set_times(idok)
        })
        .and_then(|()| ki.sync_all())
        .and_then(|()| fs::set_permissions(cel, adat.permissions()));
    if eredmeny.is_err() {
        let _ = fs::remove_file(cel);
    }
    eredmeny
}

/// Hibát ad, ha a két fájl nem bájtra azonos.
pub(super) fn egyezest_koveteli(egyik: &Path, masik: &Path) -> io::Result<()> {
    let elter = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "a másolat nem egyezik a forrással",
        )
    };
    if fs::metadata(egyik)?.len() != fs::metadata(masik)?.len() {
        return Err(elter());
    }
    let mut a = BufReader::new(File::open(egyik)?);
    let mut b = BufReader::new(File::open(masik)?);
    loop {
        let (bal, jobb) = (a.fill_buf()?, b.fill_buf()?);
        let hossz = bal.len().min(jobb.len());
        if hossz == 0 {
            return if bal.len() == jobb.len() {
                Ok(())
            } else {
                Err(elter())
            };
        }
        if bal[..hossz] != jobb[..hossz] {
            return Err(elter());
        }
        a.consume(hossz);
        b.consume(hossz);
    }
}

/// A célmappa bejegyzésének lemezre írása a forrás törlése előtt; ahol a mappa nem nyitható meg
/// (Windows), nincs teendő.
fn mappat_rogzit(cel: &Path) {
    if let Some(mappa) = cel.parent() {
        mappa_lemezre(mappa);
    }
}

/// A mappa bejegyzéseinek lemezre írása, mint a `mappat_rogzit`-nél.
pub(super) fn mappa_lemezre(mappa: &Path) {
    let _ = File::open(mappa).and_then(|mappa| mappa.sync_all());
}
