use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};

use crate::Hiba;

pub(super) fn zaras_alatt<T>(
    fajl: &Path,
    muvelet: impl FnOnce() -> Result<T, Hiba>,
) -> Result<T, Hiba> {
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
    atmozgatas_visszagorgetessel(&parok, |forras, cel| std::fs::rename(forras, cel))
}

pub(super) fn felretett_regiek_torol(fajl: &Path) -> Result<(), Hiba> {
    let mut verziok = felretett_verziok(fajl)?;
    verziok.sort_by_key(|(sorszam, _)| *sorszam);
    while verziok.len() > 3 {
        let (_, regi) = verziok.remove(0);
        regi_csalad_torol(&regi)?;
    }
    Ok(())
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
    for kiegeszito in ["", "-journal", "-wal", "-shm"] {
        let ut = ut_suffixel(fajl, kiegeszito);
        if ut.exists() {
            std::fs::remove_file(ut).map_err(|hiba| Hiba::Megnyitas(hiba.to_string()))?;
        }
    }
    Ok(())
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

#[cfg(test)]
mod tesztek {
    use std::io;
    use std::path::PathBuf;

    use super::atmozgatas_visszagorgetessel;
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
}
