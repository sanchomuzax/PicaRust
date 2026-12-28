//! Egy kép másolása a kísérőivel és az ini-szakaszával (#988). Bukásnál csak az tűnik el, amit
//! ez a hívás hozott létre: a felhasználó meglévő mappája soha nem törlődik.

use std::io;
use std::path::{Path, PathBuf};

use pr_ini::iras::{szakasz_masol, SzakaszMasolat};

use super::{kisero, ok_szoveg, Mozgas, Muveletek, INI};

/// Amit a másolás eddig létrehozott; a visszavonás ennek alapján takarít.
#[derive(Default)]
struct Naplo {
    fajlok: Vec<PathBuf>,
    /// A létrehozott mappák, létrehozási sorrendben (a külső megelőzi a belsőt).
    mappak: Vec<PathBuf>,
    szakaszok: Vec<SzakaszMasolat>,
}

impl Naplo {
    /// Előbb a szakaszok, aztán a fájlok, végül az üresen maradt saját mappák.
    fn visszavon(&self, muveletek: &Muveletek) -> String {
        let mut ott_maradt = Vec::new();
        for szakasz in self.szakaszok.iter().rev() {
            if let Err(hiba) = szakasz.visszavon() {
                ott_maradt.push(format!("a .picasa.ini bejegyzés ({hiba})"));
            }
        }
        for fajl in self.fajlok.iter().rev() {
            match (muveletek.torol)(fajl) {
                Err(hiba) if hiba.kind() != io::ErrorKind::NotFound => {
                    ott_maradt.push(fajl.display().to_string());
                }
                _ => {}
            }
        }
        for mappa in self.mappak.iter().rev() {
            // csak üres mappát töröl; ha közben más is került bele, marad
            drop(std::fs::remove_dir(mappa));
        }
        if ott_maradt.is_empty() {
            return String::new();
        }
        format!(
            " Ezeket nem sikerült visszavonni, a helyükön maradtak: {}",
            ott_maradt.join(", ")
        )
    }

    /// A hiányzó szülőmappák létrehozása, a naplóban megjegyezve.
    fn mappat_keszit(&mut self, cel: &Path) -> io::Result<()> {
        let Some(mappa) = cel.parent() else {
            return Ok(());
        };
        let mut hianyzok: Vec<PathBuf> = mappa
            .ancestors()
            .take_while(|m| !m.as_os_str().is_empty() && m.symlink_metadata().is_err())
            .map(Path::to_path_buf)
            .collect();
        hianyzok.reverse();
        std::fs::create_dir_all(mappa)?;
        self.mappak.extend(hianyzok);
        Ok(())
    }

    fn fajlt_masol(&mut self, honnan: &Path, hova: &Path, muveletek: &Muveletek) -> io::Result<()> {
        self.mappat_keszit(hova)?;
        match (muveletek.masol)(honnan, hova) {
            Ok(()) => {
                self.fajlok.push(hova.to_path_buf());
                Ok(())
            }
            Err(hiba) => {
                // a félbemaradt célfájl is a miénk; a már létező (O_EXCL) nem az
                if hiba.kind() != io::ErrorKind::AlreadyExists {
                    self.fajlok.push(hova.to_path_buf());
                }
                Err(hiba)
            }
        }
    }

    fn szakaszt_masol(&mut self, honnan: &Path, hova: &Path) -> io::Result<()> {
        let (Some(honnan_nev), Some(hova_nev)) = (honnan.file_name(), hova.file_name()) else {
            return Ok(());
        };
        let masolat = szakasz_masol(
            &honnan.with_file_name(INI),
            &hova.with_file_name(INI),
            &honnan_nev.to_string_lossy(),
            &hova_nev.to_string_lossy(),
        )?;
        self.szakaszok.extend(masolat);
        Ok(())
    }
}

/// A másolandó fájlok: a kép, utána a megőrzött eredetik és a pillanatképek.
fn masolando(forras: &Path, cel: &Path) -> Result<Vec<Mozgas>, String> {
    let kiserok = kisero::kiserok(forras)
        .map_err(|hiba| format!("a megőrzött eredeti mappája nem olvasható: {hiba}"))?;
    let kiserok: Vec<Mozgas> = kiserok
        .into_iter()
        .map(|(fajta, ut)| (ut, kisero::kisero_cel(cel, &fajta)))
        .collect();
    if let Some((_, foglalt)) = kiserok
        .iter()
        .find(|(_, cel)| cel.symlink_metadata().is_ok())
    {
        return Err(format!(
            "a megőrzött eredeti helye foglalt: {}",
            foglalt.display()
        ));
    }
    Ok(std::iter::once((forras.to_path_buf(), cel.to_path_buf()))
        .chain(kiserok)
        .collect())
}

/// A kép, a megőrzött eredetijei és a Picasa-beállításai másolása; a forrás érintetlen marad.
pub(super) fn kep_masolasa(forras: &Path, cel: &Path, muveletek: &Muveletek) -> Result<(), String> {
    if !forras.is_file() {
        return Err("a fájl már nincs meg".to_owned());
    }
    if cel.symlink_metadata().is_ok() {
        return Err("a célban már van ilyen nevű fájl".to_owned());
    }
    let fajlok = masolando(forras, cel)?;
    let mut naplo = Naplo::default();
    for (honnan, hova) in &fajlok {
        if let Err(hiba) = naplo.fajlt_masol(honnan, hova, muveletek) {
            return Err(format!(
                "{}{}",
                ok_szoveg(&hiba),
                naplo.visszavon(muveletek)
            ));
        }
    }
    for (honnan, hova) in &fajlok {
        if let Err(hiba) = naplo.szakaszt_masol(honnan, hova) {
            return Err(format!(
                "a .picasa.ini beállításokat nem sikerült másolni: {hiba}{}",
                naplo.visszavon(muveletek)
            ));
        }
    }
    Ok(())
}
