//! A PicasaPy `normalize_path` megfelelője a figyelt mappák döntéséhez.
//!
//! A PicasaPy `Path(text).resolve()` a `..` és `.` szegmenst, valamint a szimbolikus linket is
//! feloldja, a nem létező maradékot változatlanul hagyja. Ez a modul lemezt olvas, ezért csak
//! háttérszálról hívható.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Ennyi egymás utáni link után a további linket már közönséges névnek vesszük (hurokvédelem).
const LINK_HATAR: usize = 40;

#[derive(Clone)]
enum Elem {
    Gyoker,
    Fel,
    Nev(OsString),
}

fn elemek(utvonal: &Path) -> Vec<Elem> {
    utvonal
        .components()
        .filter_map(|elem| match elem {
            Component::RootDir => Some(Elem::Gyoker),
            Component::ParentDir => Some(Elem::Fel),
            Component::Normal(nev) => Some(Elem::Nev(nev.to_os_string())),
            Component::CurDir | Component::Prefix(_) => None,
        })
        .collect()
}

/// A kanonikus, tárolásra és megjelenítésre alkalmas alak; üres bemenetre üres szöveg.
///
/// Windowson csak a `.` és a `..` szegmenst oldja fel: a link feloldása ott nincs megvalósítva,
/// és ezen a gépen nem is futtatható.
pub(super) fn normalizal_utvonal(utvonal: &str, windows_e: bool) -> String {
    let szoveg = utvonal.trim();
    if szoveg.is_empty() {
        return String::new();
    }
    if windows_e {
        return windows_alak(szoveg);
    }
    posix_feloldas(Path::new(szoveg))
}

fn posix_feloldas(utvonal: &Path) -> String {
    let mut sor: VecDeque<Elem> = VecDeque::new();
    if !utvonal.is_absolute() {
        if let Ok(mappa) = std::env::current_dir() {
            sor.extend(elemek(&mappa));
        }
    }
    sor.extend(elemek(utvonal));
    let mut kesz = PathBuf::from("/");
    let mut linkek = 0_usize;
    while let Some(elem) = sor.pop_front() {
        match elem {
            Elem::Gyoker => kesz = PathBuf::from("/"),
            Elem::Fel => {
                kesz.pop();
            }
            Elem::Nev(nev) => {
                let jelolt = kesz.join(&nev);
                match link_cel(&jelolt, linkek) {
                    Some(cel) => {
                        linkek += 1;
                        for elem in elemek(&cel).into_iter().rev() {
                            sor.push_front(elem);
                        }
                    }
                    None => kesz = jelolt,
                }
            }
        }
    }
    kesz.to_string_lossy().into_owned()
}

fn link_cel(jelolt: &Path, eddigi_linkek: usize) -> Option<PathBuf> {
    if eddigi_linkek >= LINK_HATAR {
        return None;
    }
    let adat = fs::symlink_metadata(jelolt).ok()?;
    if !adat.file_type().is_symlink() {
        return None;
    }
    fs::read_link(jelolt).ok()
}

fn windows_alak(szoveg: &str) -> String {
    let unc = szoveg.starts_with(r"\\") || szoveg.starts_with("//");
    let (elotag, maradek) = if unc {
        (String::new(), szoveg.trim_start_matches(['\\', '/']))
    } else {
        match szoveg.split_once(':') {
            Some((meghajto, maradek)) if meghajto.len() == 1 => (format!("{meghajto}:"), maradek),
            _ => (String::new(), szoveg),
        }
    };
    let mut elemek: Vec<&str> = Vec::new();
    for elem in maradek.split(['\\', '/']) {
        match elem {
            "" | "." => {}
            ".." => {
                if !unc || elemek.len() > 2 {
                    elemek.pop();
                }
            }
            egyeb => elemek.push(egyeb),
        }
    }
    if unc {
        format!(r"\\{}", elemek.join("\\"))
    } else {
        format!("{elotag}\\{}", elemek.join("\\"))
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    // a POSIX-feloldás a futtató gép útvonal-szabályait követi, ezért csak unixon mérhető
    #[cfg(unix)]
    #[test]
    fn a_pontpont_es_a_pont_szegmens_feloldodik() {
        assert_eq!(normalizal_utvonal("/a/b/../c/./d/", false), "/a/c/d");
        assert_eq!(normalizal_utvonal("/../a", false), "/a");
        assert_eq!(normalizal_utvonal("  ", false), "");
    }

    #[test]
    fn a_windows_alak_a_meghajtot_megtartja() {
        assert_eq!(normalizal_utvonal("C:/Fotok/../Kepek/", true), "C:\\Kepek");
    }

    #[test]
    fn a_windows_alak_megtartja_az_unc_utvonal_ket_vezeto_perjelet() {
        assert_eq!(
            normalizal_utvonal(r"\\server\share\dir", true),
            r"\\server\share\dir"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_pontpont_a_feloldott_link_szuloje_fole_lep() -> Result<(), String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("picarust-utvonal-{}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        let cel = gyoker.join("cel/mappa");
        fs::create_dir_all(&cel).map_err(|hiba| hiba.to_string())?;
        fs::create_dir_all(gyoker.join("masik")).map_err(|hiba| hiba.to_string())?;
        std::os::unix::fs::symlink(&cel, gyoker.join("link")).map_err(|hiba| hiba.to_string())?;

        let feloldott = normalizal_utvonal(&format!("{}/link/../uj", gyoker.display()), false);

        // a PicasaPy `resolve()` a link célja fölé lép, nem a link szülője fölé
        assert_eq!(feloldott, format!("{}/cel/uj", gyoker.display()));
        let _ = fs::remove_dir_all(&gyoker);
        Ok(())
    }
}
