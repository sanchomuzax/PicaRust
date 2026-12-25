//! A mentés-visszavonás és az eredeti kép visszaállítása (#873).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pr_ini::iras::{betolt_vagy_ures, dokumentum_frissit};
use pr_ini::IniDocument;

use super::{atomikusan_uj, mappa_es_nev, visszateszi, Hiba, Pont};

const EREDETIK: [&str; 2] = ["Originals", ".picasaoriginals"];
const PILLANATKEPEK: &str = ".picasapy-snapshots";
const META_VEGE: &str = ".picarust-state";
const META_KEZDET: &[u8] = b"PicaRust #873\0\x01";
const FO_KULCSOK: [&str; 10] = [
    "filters",
    "redo",
    "backuphash",
    "moddate",
    "crop",
    "rotate",
    "flipped",
    "text",
    "textactive",
    "originhash",
];
const EREDETI_KULCSOK: [&str; 6] = ["filters", "moddate", "rotate", "flipped", "text", "textactive"];
const VISSZA_KULCSOK: [&str; 8] = [
    "filters",
    "redo",
    "moddate",
    "crop",
    "rotate",
    "flipped",
    "text",
    "textactive",
];

#[derive(Debug)]
struct MentesAllapot {
    fo: Vec<Option<String>>,
    eredeti: Vec<Option<String>>,
    mentett_hash: [u8; 32],
}

fn kulcsok(dok: Option<&IniDocument>, nev: &str, kulcsok: &[&str]) -> Vec<Option<String>> {
    kulcsok
        .iter()
        .map(|kulcs| {
            dok.and_then(|dok| dok.section(nev))
                .and_then(|szakasz| szakasz.get(kulcs))
                .map(str::to_owned)
        })
        .collect()
}

fn meta_ut(snapshot: &Path) -> PathBuf {
    let nev = snapshot.file_name().unwrap_or_default().to_string_lossy();
    snapshot.with_file_name(format!("{nev}{META_VEGE}"))
}

fn u32_ir(ki: &mut Vec<u8>, ertek: u32) {
    ki.extend_from_slice(&ertek.to_be_bytes());
}

fn allapot_bajtok(allapot: &MentesAllapot) -> io::Result<Vec<u8>> {
    let mut ki = META_KEZDET.to_vec();
    for ertek in allapot.fo.iter().chain(&allapot.eredeti) {
        let Some(ertek) = ertek else {
            u32_ir(&mut ki, u32::MAX);
            continue;
        };
        let hossz = u32::try_from(ertek.len()).map_err(io::Error::other)?;
        u32_ir(&mut ki, hossz);
        ki.extend_from_slice(ertek.as_bytes());
    }
    ki.extend_from_slice(&allapot.mentett_hash);
    Ok(ki)
}

fn u32_olvas(bajtok: &[u8], hely: &mut usize) -> io::Result<u32> {
    let veg = hely
        .checked_add(4)
        .filter(|&veg| veg <= bajtok.len())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "hiányos visszaállítási állapot"))?;
    let ertek = u32::from_be_bytes(bajtok[*hely..veg].try_into().map_err(io::Error::other)?);
    *hely = veg;
    Ok(ertek)
}

fn opcionlis_olvas(bajtok: &[u8], hely: &mut usize) -> io::Result<Option<String>> {
    let hossz = u32_olvas(bajtok, hely)?;
    if hossz == u32::MAX {
        return Ok(None);
    }
    let veg = hely
        .checked_add(hossz as usize)
        .filter(|&veg| veg <= bajtok.len())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "hiányos visszaállítási állapot"))?;
    let szoveg = std::str::from_utf8(&bajtok[*hely..veg])
        .map_err(|hiba| io::Error::new(io::ErrorKind::InvalidData, hiba))?
        .to_owned();
    *hely = veg;
    Ok(Some(szoveg))
}

fn allapot_betolt(ut: &Path) -> io::Result<MentesAllapot> {
    let bajtok = fs::read(ut)?;
    if !bajtok.starts_with(META_KEZDET) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ismeretlen visszaállítási állapot",
        ));
    }
    let mut hely = META_KEZDET.len();
    let mut ertekek = Vec::new();
    for _ in 0..FO_KULCSOK.len() + EREDETI_KULCSOK.len() {
        ertekek.push(opcionlis_olvas(&bajtok, &mut hely)?);
    }
    let veg = hely
        .checked_add(32)
        .filter(|&veg| veg == bajtok.len())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "hiányos visszaállítási állapot"))?;
    let mentett_hash: [u8; 32] = bajtok[hely..veg].try_into().map_err(io::Error::other)?;
    hely = veg;
    if hely != bajtok.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "többlet a visszaállítási állapotban",
        ));
    }
    let mut ertekek = ertekek.into_iter();
    let fo = ertekek.by_ref().take(FO_KULCSOK.len()).collect();
    let eredeti = ertekek.collect();
    Ok(MentesAllapot {
        fo,
        eredeti,
        mentett_hash,
    })
}

/// A mentés előtti ini-állapotot és a kiírt kép ujjlenyomatát a pillanatkép mellé menti.
pub(super) fn mentes_meta_mentese(
    snapshot: &Path,
    foto_nev: &str,
    fo_dok: &IniDocument,
    eredeti_ini: &Path,
    kiirt_kep: &[u8],
) -> io::Result<PathBuf> {
    let regi_dok = betolt_vagy_ures(eredeti_ini)?;
    let allapot = MentesAllapot {
        fo: kulcsok(Some(fo_dok), foto_nev, &FO_KULCSOK),
        eredeti: kulcsok(Some(&regi_dok), foto_nev, &EREDETI_KULCSOK),
        mentett_hash: kep_hash(kiirt_kep),
    };
    let cel = meta_ut(snapshot);
    atomikusan_uj(&cel, &allapot_bajtok(&allapot)?, None, None)?;
    Ok(cel)
}

/// A PicasaPy saved-fingerprint mércéjével egyező SHA-256 a mentett bájtokról.
fn kep_hash(bajtok: &[u8]) -> [u8; 32] {
    crate::gyujtemeny_jelszo::sha256(bajtok)
}

fn mentesi_mappak(mappa: &Path) -> [PathBuf; 3] {
    [
        mappa.join(EREDETIK[0]),
        mappa.join(EREDETIK[1]),
        mappa.join(EREDETIK[1]).join(PILLANATKEPEK),
    ]
}

fn eredeti_ut(ut: &Path) -> Option<PathBuf> {
    let (mappa, nev) = mappa_es_nev(ut)?;
    EREDETIK
        .iter()
        .map(|dir| mappa.join(dir).join(nev))
        .find(|cel| cel.is_file())
}

fn pillanatkep_szama(ut: &Path, foto_nev: &str) -> Option<u32> {
    let foto = Path::new(foto_nev);
    let to = foto.file_stem()?.to_str()?;
    let kit = foto
        .extension()
        .map(|kit| format!(".{}", kit.to_string_lossy()))?;
    let nev = ut.file_name()?.to_str()?;
    let szam = nev.strip_prefix(&format!("{to}."))?.strip_suffix(&kit)?;
    szam.parse().ok()
}

fn pillanatkepek(ut: &Path) -> io::Result<Vec<(u32, PathBuf)>> {
    let Some((mappa, nev)) = mappa_es_nev(ut) else {
        return Ok(Vec::new());
    };
    let mut kepek = Vec::new();
    let uj_mappa = mappa.join(EREDETIK[1]).join(PILLANATKEPEK);
    for eredeti in mentesi_mappak(mappa) {
        let bejaras = match fs::read_dir(&eredeti) {
            Ok(bejaras) => bejaras,
            Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => continue,
            Err(hiba) => return Err(hiba),
        };
        for bejegyzes in bejaras {
            let bejegyzes = bejegyzes?;
            let ut = bejegyzes.path();
            if !ut.is_file() {
                continue;
            }
            let ketertelmu_legacy = eredeti != uj_mappa
                && ut
                    .file_name()
                    .is_some_and(|fajlnev| mappa.join(fajlnev).is_file());
            if !ketertelmu_legacy {
                if let Some(szam) = pillanatkep_szama(&ut, nev) {
                    kepek.push((szam, ut));
                }
            }
        }
    }
    kepek.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    Ok(kepek)
}

pub(crate) fn eredeti_elerheto(ut: &Path) -> bool {
    eredeti_ut(ut).is_some()
}

pub(crate) fn utolso_mentes_visszavonhato(ut: &Path) -> bool {
    pillanatkepek(ut).is_ok_and(|kepek| !kepek.is_empty())
}

pub(crate) fn kulso_valtozas(ut: &Path) -> bool {
    let Some((_, snapshot)) = pillanatkepek(ut).ok().and_then(|mut kepek| kepek.pop()) else {
        return false;
    };
    let meta = meta_ut(&snapshot);
    let Ok(allapot) = allapot_betolt(&meta) else {
        return meta.exists();
    };
    let Ok(bajtok) = fs::read(ut) else {
        return false;
    };
    // A Revert után a PicasaPy elfelejti a mentési ujjlenyomatot. Az eredeti
    // példány bájtra egyezése ugyanezt az állapotot jelzi, a pillanatképhez
    // tartozó Undo Save adatait pedig közben megőrizzük.
    if eredeti_ut(ut).is_some_and(|eredeti| fs::read(eredeti).is_ok_and(|b| b == bajtok)) {
        return false;
    }
    kep_hash(&bajtok) != allapot.mentett_hash
}

fn dokumentum_frissit_kulcsokat(
    ini: &Path,
    foto_nev: &str,
    kulcslista: &[&str],
    ertekek: &[Option<String>],
) -> io::Result<()> {
    dokumentum_frissit(ini, false, |dok| {
        kulcslista
            .iter()
            .zip(ertekek)
            .try_fold(dok.clone(), |dok, (kulcs, ertek)| match ertek {
                Some(ertek) => dok.ertek_beallitva(foto_nev, kulcs, ertek),
                None => dok.kulcs_torolve(foto_nev, kulcs),
            })
    })
    .map(drop)
}

fn ertekek_torolve(kulcslista: &[&str]) -> Vec<Option<String>> {
    kulcslista.iter().map(|_| None).collect()
}

fn ini_ut(ut: &Path) -> io::Result<(PathBuf, String)> {
    let Some((mappa, nev)) = mappa_es_nev(ut) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "hibás képút"));
    };
    Ok((mappa.join(".picasa.ini"), nev.to_owned()))
}

fn ini_bajtok(ut: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(ut) {
        Ok(bajtok) => Ok(Some(bajtok)),
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(hiba) => Err(hiba),
    }
}

fn visszaallitja_az_eredeti_ini(ini: &Path, foto_nev: &str) -> io::Result<()> {
    dokumentum_frissit_kulcsokat(ini, foto_nev, &EREDETI_KULCSOK, &ertekek_torolve(&EREDETI_KULCSOK))
}

fn kep_visszaallit(
    ut: &Path,
    bajtok: Option<&[u8]>,
    adatok: Option<&fs::Metadata>,
) -> io::Result<()> {
    match bajtok {
        Some(bajtok) => {
            let adatok = adatok.ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "hiányzó képállapot")
            })?;
            visszateszi(ut, bajtok, adatok, &|_| Ok(()))
        }
        None => match fs::remove_file(ut) {
            Err(hiba) if hiba.kind() != io::ErrorKind::NotFound => Err(hiba),
            _ => Ok(()),
        },
    }
}

struct VisszaallitasElotti<'a> {
    ut: &'a Path,
    kep: Option<&'a [u8]>,
    adatok: Option<&'a fs::Metadata>,
    fo_ini: &'a Path,
    fo: Option<&'a [u8]>,
    eredeti_ini: Option<&'a Path>,
    eredeti: Option<&'a [u8]>,
}

fn helyreallitasi_hiba(hiba: io::Error, elotte: VisszaallitasElotti<'_>) -> Result<(), Hiba> {
    let mut vissza_hiba = kep_visszaallit(elotte.ut, elotte.kep, elotte.adatok).err();
    vissza_hiba = super::visszaallit(elotte.fo_ini, elotte.fo).err().or(vissza_hiba);
    if let Some(eredeti_ini) = elotte.eredeti_ini {
        vissza_hiba = super::visszaallit(eredeti_ini, elotte.eredeti).err().or(vissza_hiba);
    }
    Err(vissza_hiba.unwrap_or(hiba).into())
}

fn visszaallitas_ponttal(
    ut: &Path,
    eredeti: &[u8],
    pont: impl FnMut(Pont) -> io::Result<()>,
) -> Result<(), Hiba> {
    let pont = std::cell::RefCell::new(pont);
    let pont_hivas = |p| (pont.borrow_mut())(p);
    let (fo_ini, nev) = ini_ut(ut).map_err(Hiba::from)?;
    let regi_ut = eredeti_ut(ut).ok_or(Hiba::Lemez(10))?;
    let eredeti_ini = regi_ut.with_file_name(".picasa.ini");
    let fo_elotte = ini_bajtok(&fo_ini).map_err(Hiba::from)?;
    let eredeti_elotte = ini_bajtok(&eredeti_ini).map_err(Hiba::from)?;
    let kep_elotte = ini_bajtok(ut).map_err(Hiba::from)?;
    let adatok_elotte = fs::metadata(ut).ok();

    let eredmeny = (|| -> io::Result<()> {
        visszateszi(ut, eredeti, &fs::metadata(&regi_ut)?, &pont_hivas)?;
        pont_hivas(Pont::Csere)?;
        dokumentum_frissit_kulcsokat(
            &fo_ini,
            &nev,
            &VISSZA_KULCSOK,
            &ertekek_torolve(&VISSZA_KULCSOK),
        )?;
        visszaallitja_az_eredeti_ini(&eredeti_ini, &nev)?;
        Ok(())
    })();
    if let Err(hiba) = eredmeny {
        return helyreallitasi_hiba(hiba, VisszaallitasElotti {
            ut,
            kep: kep_elotte.as_deref(),
            adatok: adatok_elotte.as_ref(),
            fo_ini: &fo_ini,
            fo: fo_elotte.as_deref(),
            eredeti_ini: Some(&eredeti_ini),
            eredeti: eredeti_elotte.as_deref(),
        });
    }
    Ok(())
}

pub(crate) fn eredeti_visszaallitasa(ut: &Path) -> Result<(), Hiba> {
    eredeti_visszaallitasa_pontokkal(ut, &|_| Ok(()))
}

fn eredeti_visszaallitasa_pontokkal(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> Result<(), Hiba> {
    let regi_ut = eredeti_ut(ut).ok_or(Hiba::Lemez(10))?;
    let eredeti = fs::read(&regi_ut)?;
    visszaallitas_ponttal(ut, &eredeti, pont)
}

fn allapot_frissitese(
    nev: &str,
    allapot: &MentesAllapot,
    fo_ini: &Path,
    eredeti_ini: Option<&Path>,
) -> io::Result<()> {
    dokumentum_frissit_kulcsokat(fo_ini, nev, &FO_KULCSOK, &allapot.fo)?;
    if let Some(eredeti_ini) = eredeti_ini {
        dokumentum_frissit_kulcsokat(eredeti_ini, nev, &EREDETI_KULCSOK, &allapot.eredeti)?;
    }
    Ok(())
}

fn visszavonas_pontokkal(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> Result<(), Hiba> {
    let (_, nev) = ini_ut(ut).map_err(Hiba::from)?;
    let mut snapshots = pillanatkepek(ut)?;
    let Some((_, snapshot)) = snapshots.pop() else {
        return Err(Hiba::Lemez(10));
    };
    let snapshot_bajtok = fs::read(&snapshot)?;
    let meta_ut = meta_ut(&snapshot);
    let allapot = match allapot_betolt(&meta_ut) {
        Ok(allapot) => Some(allapot),
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => None,
        Err(hiba) => return Err(hiba.into()),
    };
    let (fo_ini, _) = ini_ut(ut).map_err(Hiba::from)?;
    let regi_ut = eredeti_ut(ut);
    let eredeti_ini = regi_ut.as_ref().map(|regi| regi.with_file_name(".picasa.ini"));
    let fo_elotte = ini_bajtok(&fo_ini)?;
    let eredeti_elotte = eredeti_ini.as_deref().map(ini_bajtok).transpose()?.flatten();
    let kep_elotte = ini_bajtok(ut)?;
    let adatok_elotte = fs::metadata(ut).ok();
    let snapshot_adatok = fs::metadata(&snapshot)?;
    let eredeti_bajtok = regi_ut.as_deref().map(fs::read).transpose()?;
    let a_masolat_az_elso = eredeti_bajtok.as_deref() == Some(snapshot_bajtok.as_slice());

    let eredmeny = (|| -> io::Result<()> {
        visszateszi(ut, &snapshot_bajtok, &snapshot_adatok, &|p| pont(p))?;
        pont(Pont::Csere)?;
        if let Some(allapot) = &allapot {
            allapot_frissitese(
                &nev,
                allapot,
                &fo_ini,
                eredeti_ini.as_deref(),
            )?;
        } else {
            let fo_dok = betolt_vagy_ures(&fo_ini)?;
            let eredeti_dok = eredeti_ini
                .as_deref()
                .map(betolt_vagy_ures)
                .transpose()?;
            let filter = eredeti_dok
                .as_ref()
                .and_then(|dok| dok.section(&nev))
                .and_then(|szakasz| szakasz.get("filters"))
                .map(str::to_owned);
            let mut regi_fo = kulcsok(Some(&fo_dok), &nev, &FO_KULCSOK);
            regi_fo[0] = filter;
            dokumentum_frissit_kulcsokat(&fo_ini, &nev, &FO_KULCSOK, &regi_fo)?;
        }
        Ok(())
    })();
    if let Err(hiba) = eredmeny {
        return helyreallitasi_hiba(hiba, VisszaallitasElotti {
            ut,
            kep: kep_elotte.as_deref(),
            adatok: adatok_elotte.as_ref(),
            fo_ini: &fo_ini,
            fo: fo_elotte.as_deref(),
            eredeti_ini: eredeti_ini.as_deref(),
            eredeti: eredeti_elotte.as_deref(),
        });
    }

    drop(fs::remove_file(&snapshot));
    drop(fs::remove_file(&meta_ut));
    if a_masolat_az_elso {
        if let Some(regi_ut) = regi_ut {
            drop(fs::remove_file(regi_ut));
        }
    }
    Ok(())
}

pub(crate) fn utolso_mentes_visszavonasa(ut: &Path) -> Result<(), Hiba> {
    visszavonas_pontokkal(ut, &|_| Ok(()))
}

#[cfg(test)]
#[path = "mentes_eredeti_vissza_tesztek.rs"]
mod tesztek;
