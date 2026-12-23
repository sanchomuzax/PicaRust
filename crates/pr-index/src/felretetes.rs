use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};

use crate::Hiba;

pub(super) fn zaras_alatt<T>(
    fajl: &Path,
    muvelet: impl FnOnce() -> Result<T, Hiba>,
) -> Result<T, Hiba> {
    // A zárlap fájl szándékosan megmarad, hogy minden folyamat ugyanazt az SQLite-zárat használja.
    let zar_fajl = ut_suffixel(fajl, ".javitas-zar");
    let mut kapcsolat =
        Connection::open(zar_fajl).map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    kapcsolat
        .busy_timeout(Duration::from_secs(30))
        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    let zar = kapcsolat
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    let eredmeny = muvelet()?;
    zar.commit()
        .map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    Ok(eredmeny)
}

pub(super) fn regi_felretesz(fajl: &Path) -> Result<(), Hiba> {
    let felretettek = felretett_verziok(fajl)?;
    let kovetkezo = felretettek
        .iter()
        .map(|(sorszam, _)| *sorszam)
        .max()
        .map_or(Some(0), |sorszam| sorszam.checked_add(1))
        .ok_or_else(|| Hiba::Megnyitas("elfogytak a félretett fájlnevek".to_string()))?;
    let cel = regi_ut(fajl, kovetkezo);
    let mut parok = Vec::new();
    for kiegeszito in ["-journal", "-wal", "-shm"] {
        let eredeti = ut_suffixel(fajl, kiegeszito);
        if eredeti.exists() {
            parok.push((eredeti.clone(), ut_suffixel(&cel, kiegeszito)));
        }
    }
    if fajl.exists() {
        parok.push((fajl.to_path_buf(), cel));
    }
    atmozgatas_visszagorgetessel(&parok, atnevez_windows_megosztasi_hiba_ujraprobalassal)
}

pub(super) fn felretett_regiek_torol(fajl: &Path) -> Result<(), Hiba> {
    let mut verziok = felretett_verziok(fajl)?;
    verziok.sort_by_key(|(sorszam, _)| *sorszam);
    let mut torlesi_hibak = Vec::new();
    let torlendo_db = verziok.len().saturating_sub(3);
    for (_, regi) in verziok.into_iter().take(torlendo_db) {
        match regi_csalad_torol(&regi) {
            Ok(()) => {}
            Err(hiba) => torlesi_hibak.push(hiba.to_string()),
        }
    }
    if torlesi_hibak.is_empty() {
        Ok(())
    } else {
        Err(Hiba::Megnyitas(format!(
            "a régi indexek törlése hibázott: {}",
            torlesi_hibak.join("; ")
        )))
    }
}

pub(super) fn takaritas_figyelmeztetes(eredmeny: Result<(), Hiba>) -> Vec<String> {
    match eredmeny {
        Ok(()) => Vec::new(),
        Err(hiba) => vec![format!("A régi indexek takarítása hibázott: {hiba}")],
    }
}

pub(super) fn felretett_regiek_torol_szukseg_eseten(fajl: &Path) -> Result<(), Hiba> {
    if felretett_verziok(fajl)?.len() <= 3 {
        return Ok(());
    }
    zaras_alatt(fajl, || felretett_regiek_torol(fajl))
}

fn regi_ut(fajl: &Path, sorszam: u64) -> PathBuf {
    let mut nev = fajl.as_os_str().to_os_string();
    nev.push(".regi");
    if sorszam > 0 {
        nev.push(format!(".{sorszam}"));
    }
    PathBuf::from(nev)
}

fn felretett_verziok(fajl: &Path) -> Result<Vec<(u64, PathBuf)>, Hiba> {
    let szulo = fajl
        .parent()
        .filter(|ut| !ut.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let fajlnev = fajl
        .file_name()
        .ok_or_else(|| Hiba::Megnyitas("az index útvonalának nincs fájlneve".to_string()))?;
    let mut elotag = fajlnev.to_os_string();
    elotag.push(".regi");
    let elotag = elotag.as_encoded_bytes();
    let bejegyzesek = std::fs::read_dir(szulo).map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
    let mut verziok = Vec::new();
    for bejegyzes in bejegyzesek {
        let bejegyzes = bejegyzes.map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
        let nev = bejegyzes.file_name();
        let Some(maradek) = nev.as_encoded_bytes().strip_prefix(elotag) else {
            continue;
        };
        let sorszam = if maradek.is_empty() {
            Some(0)
        } else {
            maradek
                .strip_prefix(b".")
                .and_then(|szam| std::str::from_utf8(szam).ok())
                .and_then(|szam| szam.parse::<u64>().ok())
        };
        if let Some(sorszam) = sorszam {
            let ut = bejegyzes.path();
            if csalad_letezik(&ut) {
                verziok.push((sorszam, ut));
            }
        }
    }
    Ok(verziok)
}

fn regi_csalad_torol(fajl: &Path) -> Result<(), Hiba> {
    let mut torlesi_hibak = Vec::new();
    for kiegeszito in ["", "-journal", "-wal", "-shm"] {
        let ut = ut_suffixel(fajl, kiegeszito);
        if ut.exists() {
            if let Err(hiba) = std::fs::remove_file(&ut) {
                torlesi_hibak.push(format!("{}: {hiba}", ut.display()));
            }
        }
    }
    if torlesi_hibak.is_empty() {
        Ok(())
    } else {
        Err(Hiba::Megnyitas(torlesi_hibak.join("; ")))
    }
}

fn csalad_letezik(fajl: &Path) -> bool {
    fajl.exists()
        || ["-journal", "-wal", "-shm"]
            .iter()
            .any(|kiegeszito| ut_suffixel(fajl, kiegeszito).exists())
}

fn ut_suffixel(ut: &Path, kiegeszito: &str) -> PathBuf {
    let mut nev = ut.as_os_str().to_os_string();
    nev.push(kiegeszito);
    PathBuf::from(nev)
}

fn atmozgatas_visszagorgetessel<F>(parok: &[(PathBuf, PathBuf)], mut atnevez: F) -> Result<(), Hiba>
where
    F: FnMut(&Path, &Path) -> io::Result<()>,
{
    let mut atmozgatott: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (forras, cel) in parok {
        if let Err(hiba) = atnevez(forras, cel) {
            let mut visszagorgetesi_hibak = Vec::new();
            for (eredeti, regi) in atmozgatott.iter().rev() {
                if let Err(visszagorgetesi_hiba) = atnevez(regi, eredeti) {
                    visszagorgetesi_hibak.push(visszagorgetesi_hiba.to_string());
                }
            }
            let visszagorgetes = if visszagorgetesi_hibak.is_empty() {
                String::new()
            } else {
                format!(
                    "; a visszagörgetés hibája: {}",
                    visszagorgetesi_hibak.join("; ")
                )
            };
            return Err(Hiba::Megnyitas(format!("{hiba}{visszagorgetes}")));
        }
        atmozgatott.push((forras.clone(), cel.clone()));
    }
    Ok(())
}

fn atnevez_windows_megosztasi_hiba_ujraprobalassal(forras: &Path, cel: &Path) -> io::Result<()> {
    atnevez_ujraprobalas(
        || std::fs::rename(forras, cel),
        windows_megosztasi_hiba,
        std::thread::sleep,
    )
}

fn windows_megosztasi_hiba(hiba: &io::Error) -> bool {
    #[cfg(target_os = "windows")]
    {
        hiba.raw_os_error() == Some(32)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = hiba;
        false
    }
}

fn atnevez_ujraprobalas<F, R, V>(
    mut atnevez: F,
    ujraprobalhato: R,
    mut varakozas: V,
) -> io::Result<()>
where
    F: FnMut() -> io::Result<()>,
    R: Fn(&io::Error) -> bool,
    V: FnMut(Duration),
{
    let mut eredmeny = atnevez();
    for varakozas_ms in [25, 50, 100, 200, 400, 800] {
        let hiba = match eredmeny {
            Ok(()) => return Ok(()),
            Err(hiba) => hiba,
        };
        if !ujraprobalhato(&hiba) {
            return Err(hiba);
        }
        varakozas(Duration::from_millis(varakozas_ms));
        eredmeny = atnevez();
    }
    eredmeny
}

#[cfg(test)]
mod tesztek {
    use std::io;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::{atmozgatas_visszagorgetessel, atnevez_ujraprobalas};
    use crate::Hiba;

    #[test]
    fn a_visszagorgetesi_hibat_is_visszaadja() -> Result<(), String> {
        let parok = [
            (PathBuf::from("egy"), PathBuf::from("egy.regi")),
            (PathBuf::from("ketto"), PathBuf::from("ketto.regi")),
        ];
        let mut hivasok = 0;
        let eredmeny = atmozgatas_visszagorgetessel(&parok, |_, _| {
            hivasok += 1;
            match hivasok {
                1 => Ok(()),
                2 => Err(io::Error::other("atnevezesi hiba")),
                _ => Err(io::Error::other("visszagorgetesi hiba")),
            }
        });

        match eredmeny {
            Err(Hiba::Megnyitas(reszlet)) => {
                assert!(reszlet.contains("atnevezesi hiba"));
                assert!(reszlet.contains("visszagorgetesi hiba"));
            }
            _ => return Err("a visszagörgetés hibája nem jutott vissza".to_string()),
        }
        Ok(())
    }

    #[test]
    fn az_atnevezesi_megosztasi_hibat_ujraprobalja() -> Result<(), String> {
        let mut hivasok = 0;
        let mut varakozasok = Vec::new();
        let eredmeny = atnevez_ujraprobalas(
            || {
                hivasok += 1;
                if hivasok == 1 {
                    Err(io::Error::from_raw_os_error(32))
                } else {
                    Ok(())
                }
            },
            |hiba| hiba.raw_os_error() == Some(32),
            |varakozas| varakozasok.push(varakozas),
        );

        eredmeny.map_err(|hiba| hiba.to_string())?;
        assert_eq!(hivasok, 2);
        assert_eq!(varakozasok, [Duration::from_millis(25)]);
        Ok(())
    }

    #[test]
    fn nem_megosztasi_hibat_azonnal_visszaad() -> Result<(), String> {
        let mut hivasok = 0;
        let mut varakozasok = Vec::new();
        let eredmeny = atnevez_ujraprobalas(
            || {
                hivasok += 1;
                Err(io::Error::other("engedély megtagadva"))
            },
            |hiba| hiba.raw_os_error() == Some(32),
            |varakozas| varakozasok.push(varakozas),
        );

        assert!(eredmeny.is_err());
        assert_eq!(hivasok, 1);
        assert!(varakozasok.is_empty());
        Ok(())
    }

    #[test]
    fn a_megosztasi_hiba_ujraprobaja_idoben_korlatozott() -> Result<(), String> {
        let mut hivasok = 0;
        let mut varakozasok = Vec::new();
        let eredmeny = atnevez_ujraprobalas(
            || {
                hivasok += 1;
                Err(io::Error::from_raw_os_error(32))
            },
            |hiba| hiba.raw_os_error() == Some(32),
            |varakozas| varakozasok.push(varakozas),
        );

        match eredmeny {
            Err(hiba) if hiba.raw_os_error() == Some(32) => {}
            Err(hiba) => return Err(format!("váratlan hibakód maradt: {hiba}")),
            Ok(()) => return Err("a véges újrapróba sikeres eredményt adott".to_string()),
        }
        assert_eq!(hivasok, 7);
        assert_eq!(
            varakozasok,
            [25, 50, 100, 200, 400, 800].map(Duration::from_millis)
        );
        Ok(())
    }
}
