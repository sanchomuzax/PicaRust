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
pub(crate) fn normalizal_utvonal(utvonal: &str, windows_e: bool) -> String {
    let szoveg = utvonal.trim();
    if szoveg.is_empty() {
        return String::new();
    }
    // A választó `file:` alakban is adhatja ugyanazt a mappát, mint sima úttal:
    // a két alaknak egy gyökérre kell esnie, nem két külön sorra.
    let helyi = fajl_alak_helyi_utja(szoveg);
    let szoveg = helyi.as_deref().unwrap_or(szoveg);
    if windows_e {
        return windows_alak(szoveg);
    }
    posix_feloldas(Path::new(szoveg))
}

/// A `file:` alak helyi útja, százalékos kódolással együtt feloldva.
fn fajl_alak_helyi_utja(szoveg: &str) -> Option<String> {
    let maradek = szoveg.strip_prefix("file:")?;
    let maradek = maradek.strip_prefix("//").unwrap_or(maradek);
    let maradek = maradek
        .strip_prefix("localhost/")
        .map_or(maradek, |ut| &maradek[maradek.len() - ut.len() - 1..]);
    let mut bajtok = Vec::with_capacity(maradek.len());
    let nyers = maradek.as_bytes();
    let mut hely = 0;
    while hely < nyers.len() {
        let kodolt = nyers[hely] == b'%'
            && hely + 2 < nyers.len()
            && nyers[hely + 1].is_ascii_hexdigit()
            && nyers[hely + 2].is_ascii_hexdigit();
        if kodolt {
            let szam = |bajt: u8| -> u8 {
                match bajt {
                    b'0'..=b'9' => bajt - b'0',
                    b'a'..=b'f' => bajt - b'a' + 10,
                    _ => bajt - b'A' + 10,
                }
            };
            bajtok.push(szam(nyers[hely + 1]) * 16 + szam(nyers[hely + 2]));
            hely += 3;
        } else {
            bajtok.push(nyers[hely]);
            hely += 1;
        }
    }
    let ut = String::from_utf8_lossy(&bajtok).into_owned();
    // Windowson a meghajtó előtti per nem része az útnak.
    let bajtok = ut.as_bytes();
    if bajtok.first() == Some(&b'/')
        && bajtok.get(1).is_some_and(u8::is_ascii_alphabetic)
        && bajtok.get(2) == Some(&b':')
    {
        return Some(ut[1..].to_owned());
    }
    Some(ut)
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
    let (elotag, maradek, gyokeres) = if unc {
        (String::new(), szoveg.trim_start_matches(['\\', '/']), false)
    } else {
        let bajtok = szoveg.as_bytes();
        if bajtok.len() >= 2
            && bajtok[0].is_ascii_alphabetic()
            && bajtok[1] == b':'
            && (bajtok.len() == 2 || matches!(bajtok[2], b'\\' | b'/'))
        {
            let (meghajto, maradek) = szoveg.split_at(2);
            (
                meghajto.to_string(),
                maradek,
                maradek.starts_with(['\\', '/']),
            )
        } else {
            (String::new(), szoveg, szoveg.starts_with(['\\', '/']))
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
    } else if !elotag.is_empty() {
        if elemek.is_empty() {
            if gyokeres {
                format!("{elotag}\\")
            } else {
                elotag
            }
        } else {
            format!("{elotag}\\{}", elemek.join("\\"))
        }
    } else if gyokeres {
        format!("\\{}", elemek.join("\\"))
    } else if elemek.is_empty() {
        ".".to_string()
    } else {
        elemek.join("\\")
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

    #[cfg(unix)]
    #[test]
    fn a_fajl_alak_ugyanarra_a_mappara_esik_mint_a_sima_ut() {
        assert_eq!(normalizal_utvonal("file:///a/b/", false), "/a/b");
        assert_eq!(normalizal_utvonal("file://localhost/a/b", false), "/a/b");
        assert_eq!(
            normalizal_utvonal("file:///a/kepek%20es%20egyeb", false),
            "/a/kepek es egyeb"
        );
        assert_eq!(normalizal_utvonal("/a/b/", false), "/a/b");
    }

    #[test]
    fn a_windows_fajl_alak_a_meghajtot_megtartja() {
        assert_eq!(
            normalizal_utvonal("file:///C:/Fotok/../Kepek/", true),
            "C:\\Kepek"
        );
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

    #[test]
    fn a_windows_alak_relativ_ut_nem_kap_vezeto_visszaperjelet_es_hatar_eseteket_kezel() {
        assert_eq!(normalizal_utvonal("relativ/ut", true), r"relativ\ut");
        assert_eq!(normalizal_utvonal(r"relativ\ut", true), r"relativ\ut");
        assert_eq!(normalizal_utvonal("foo", true), "foo");
        assert_eq!(normalizal_utvonal("C:foo", true), "C:foo");
        assert_eq!(normalizal_utvonal("C:", true), "C:");
        assert_eq!(normalizal_utvonal(r"C:\", true), r"C:\");
        assert_eq!(normalizal_utvonal("C:/", true), r"C:\");
        assert_eq!(normalizal_utvonal("/gyoker/ut", true), r"\gyoker\ut");
        assert_eq!(normalizal_utvonal(r"\gyoker\ut", true), r"\gyoker\ut");
    }
}
