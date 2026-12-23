//! A Duplikátum-kereső motorja (`dedup/exact.py`, `dedup/similar.py`, `dedup/api.py`)
//! és a "Duplikátumok" alkönyvtárba rendezés szabályai (#630).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use pr_thumbs::dhash::hamming_distance;

use crate::athelyezes::kep_athelyezese_fajl;
use crate::gyujtemeny_jelszo::Sha256Folyam;

/// Alapértelmezett Hamming-távolság küszöb (`dedup/similar.py::DEFAULT_PHASH_THRESHOLD`).
pub(crate) const ALAP_PHASH_KUSZOB: u32 = 10;

/// A duplikátumok gyűjtőmappájának neve (`dedup_controller.py::DUPLICATES_SUBFOLDER_NAME`).
pub(crate) const DUPLIKATUMOK_ALMAPPA: &str = "Duplikátumok";

/// A beágyazódás elleni hibaüzenet (`dedup_controller.py::_ALREADY_IN_COLLECTOR_MESSAGE`).
pub(crate) const MAR_DUPLIKATUMOK_MAPPABAN_HIBA: &str = "Ez a kép már a „Duplikátumok” mappában van; helyben hagyva, nehogy a mappa önmagába ágyazódjon.";

const HALADAS_LEPES: usize = 25;
const HASH_BITEK: u32 = 64;
const MAX_PONTOS_TAVOLSAG_TAG: usize = 64;
/// Ekkora darabokban olvassa a fájlt a tartalomkivonat.
const OLVASO_PUFFER: usize = 64 * 1024;

/// A haladásjelzés két szakasza (`PHASE_EXACT`, `PHASE_HASH`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeresesFazis {
    Pontos,
    Phash,
}

/// Bitre azonos fájlok csoportja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PontosCsoport {
    pub tartalom_hash: String,
    pub utak: Vec<PathBuf>,
}

/// Perceptuálisan hasonló képek klasztere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HasonloCsoport {
    pub utak: Vec<PathBuf>,
    pub max_tavolsag: u32,
}

/// A keresés eredménye.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DuplikatumJelentes {
    pub pontos_csoportok: Vec<PontosCsoport>,
    pub hasonlo_csoportok: Vec<HasonloCsoport>,
    pub megszakitva: bool,
}

struct Jelento<FHalad, FMegszakit> {
    haladas: FHalad,
    megszakit: FMegszakit,
    osszes: usize,
    leallt: bool,
}

impl<FHalad, FMegszakit> Jelento<FHalad, FMegszakit>
where
    FHalad: FnMut(KeresesFazis, usize, usize) -> bool,
    FMegszakit: FnMut() -> bool,
{
    fn leallt_e(&mut self) -> bool {
        if !self.leallt && (self.megszakit)() {
            self.leallt = true;
        }
        self.leallt
    }

    fn lepes(&mut self, fazis: KeresesFazis, kesz: usize, vegso: bool) -> bool {
        if self.leallt_e() {
            return true;
        }
        if !vegso && !kesz.is_multiple_of(HALADAS_LEPES) {
            return false;
        }
        if (self.haladas)(fazis, kesz, self.osszes) {
            self.leallt = true;
        }
        self.leallt
    }
}

fn ut_kulcs(ut: &Path) -> String {
    ut.to_string_lossy().into_owned()
}

/// A fájl teljes SHA-256 lenyomata kisbetűs hexa alakban; `None`, ha a fájl nem olvasható.
/// A lemezt ez a modul olvassa, a kivonatoló (a jelszómodell része) csak bájtokat kap.
fn sha256_fajl(ut: &Path) -> Option<String> {
    let mut fajl = fs::File::open(ut).ok()?;
    let mut puffer = vec![0_u8; OLVASO_PUFFER];
    let mut folyam = Sha256Folyam::uj();
    loop {
        match fajl.read(&mut puffer) {
            Ok(0) => return Some(folyam.hexa()),
            Ok(olvasott) => folyam = folyam.bovitve(&puffer[..olvasott]),
            Err(hiba) if hiba.kind() == ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

/// Teljes duplikátum- és hasonlóság-keresés gyorsítótárazható hash-forrásokkal.
pub(crate) fn keres_duplikatumokat<FHalad, FMegszakit, FDhash, FGyors>(
    utak: &[PathBuf],
    kuszob: u32,
    haladas: FHalad,
    megszakit: FMegszakit,
    mut dhash_forras: FDhash,
    mut gyorskulcs_forras: FGyors,
) -> DuplikatumJelentes
where
    FHalad: FnMut(KeresesFazis, usize, usize) -> bool,
    FMegszakit: FnMut() -> bool,
    FDhash: FnMut(&Path) -> Option<u64>,
    FGyors: FnMut(&Path) -> Option<u64>,
{
    let mut jelento = Jelento {
        haladas,
        megszakit,
        osszes: utak.len(),
        leallt: false,
    };

    let Some(pontos_csoportok) = pontos_duplikatumok(utak, &mut jelento, &mut gyorskulcs_forras)
    else {
        return DuplikatumJelentes {
            megszakitva: true,
            ..Default::default()
        };
    };
    if jelento.lepes(KeresesFazis::Pontos, utak.len(), true) {
        return DuplikatumJelentes {
            megszakitva: true,
            ..Default::default()
        };
    }

    let pontos_halmazok: HashSet<Vec<PathBuf>> =
        pontos_csoportok.iter().map(|g| g.utak.clone()).collect();

    let mut dhashek = Vec::with_capacity(utak.len());
    for (index, ut) in utak.iter().enumerate() {
        if jelento.leallt_e() {
            return DuplikatumJelentes {
                megszakitva: true,
                ..Default::default()
            };
        }
        if let Some(ertek) = dhash_forras(ut) {
            dhashek.push((ut.clone(), ertek));
        }
        if jelento.lepes(KeresesFazis::Phash, index + 1, false) {
            return DuplikatumJelentes {
                megszakitva: true,
                ..Default::default()
            };
        }
    }
    if jelento.lepes(KeresesFazis::Phash, utak.len(), true) {
        return DuplikatumJelentes {
            megszakitva: true,
            ..Default::default()
        };
    }

    let Some(mut hasonlo_csoportok) =
        hasonlo_csoportositas(dhashek, kuszob, &mut || jelento.leallt_e())
    else {
        return DuplikatumJelentes {
            megszakitva: true,
            ..Default::default()
        };
    };
    hasonlo_csoportok.retain(|csoport| !pontos_halmazok.contains(&csoport.utak));

    DuplikatumJelentes {
        pontos_csoportok,
        hasonlo_csoportok,
        megszakitva: false,
    }
}

fn pontos_duplikatumok<FHalad, FMegszakit, FGyors>(
    utak: &[PathBuf],
    jelento: &mut Jelento<FHalad, FMegszakit>,
    gyorskulcs_forras: &mut FGyors,
) -> Option<Vec<PontosCsoport>>
where
    FHalad: FnMut(KeresesFazis, usize, usize) -> bool,
    FMegszakit: FnMut() -> bool,
    FGyors: FnMut(&Path) -> Option<u64>,
{
    let mut meret_szerint: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
    for ut in utak {
        let Ok(adat) = fs::metadata(ut) else {
            continue;
        };
        meret_szerint
            .entry(adat.len())
            .or_default()
            .push(ut.clone());
    }

    let mut tartalom_szerint: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut kesz = 0_usize;

    for (meret, jeloltek) in meret_szerint {
        if jeloltek.len() < 2 {
            kesz += jeloltek.len();
            if jelento.lepes(KeresesFazis::Pontos, kesz, false) {
                return None;
            }
            continue;
        }
        let ellenorzendok = if meret == 0 {
            jeloltek
        } else {
            let mut kulcs_szerint: HashMap<Option<u64>, Vec<PathBuf>> = HashMap::new();
            for jelolt in jeloltek {
                if jelento.leallt_e() {
                    return None;
                }
                let kulcs = gyorskulcs_forras(&jelolt);
                kulcs_szerint.entry(kulcs).or_default().push(jelolt);
            }
            let mut maradok = Vec::new();
            let mut kizart_db = 0_usize;
            for (kulcs, csoport) in kulcs_szerint {
                if kulcs.is_none() || csoport.len() >= 2 {
                    maradok.extend(csoport);
                } else {
                    kizart_db += csoport.len();
                }
            }
            kesz += kizart_db;
            if kesz > 0 && jelento.lepes(KeresesFazis::Pontos, kesz, false) {
                return None;
            }
            maradok
        };

        for jelolt in ellenorzendok {
            if jelento.leallt_e() {
                return None;
            }
            if let Some(hash) = sha256_fajl(&jelolt) {
                tartalom_szerint.entry(hash).or_default().push(jelolt);
            }
            kesz += 1;
            if jelento.lepes(KeresesFazis::Pontos, kesz, false) {
                return None;
            }
        }
    }

    let mut csoportok: Vec<PontosCsoport> = tartalom_szerint
        .into_iter()
        .filter(|(_, lista)| lista.len() >= 2)
        .map(|(tartalom_hash, mut lista)| {
            lista.sort_by_key(|ut| ut_kulcs(ut));
            PontosCsoport {
                tartalom_hash,
                utak: lista,
            }
        })
        .collect();
    csoportok.sort_by_key(|c| c.utak.first().map(|p| ut_kulcs(p)).unwrap_or_default());
    Some(csoportok)
}

fn sav_kiosztas(kuszob: u32) -> Vec<(u32, u32)> {
    let savok = kuszob.saturating_add(1);
    if savok >= HASH_BITEK {
        return vec![(0, 0)];
    }
    let szelesseg = HASH_BITEK / savok;
    let maradek = HASH_BITEK % savok;
    let mut kiosztas = Vec::with_capacity(savok as usize);
    let mut eltolas = 0_u32;
    for index in 0..savok {
        let s = szelesseg + u32::from(index < maradek);
        kiosztas.push((eltolas, s));
        eltolas += s;
    }
    kiosztas
}

fn keres_gyoker(szulo: &mut [usize], mut index: usize) -> usize {
    while szulo[index] != index {
        szulo[index] = szulo[szulo[index]];
        index = szulo[index];
    }
    index
}

fn egyesit(szulo: &mut [usize], bal: usize, jobb: usize) {
    let gy_bal = keres_gyoker(szulo, bal);
    let gy_jobb = keres_gyoker(szulo, jobb);
    if gy_bal != gy_jobb {
        szulo[gy_bal] = gy_jobb;
    }
}

fn klaszter_max_tavolsag(ertekek: &[u64], indexek: &[usize]) -> u32 {
    if indexek.len() <= MAX_PONTOS_TAVOLSAG_TAG {
        let mut legtav = 0_u32;
        for a in 0..indexek.len() {
            for b in (a + 1)..indexek.len() {
                let d = hamming_distance(ertekek[indexek[a]], ertekek[indexek[b]]);
                if d > legtav {
                    legtav = d;
                }
            }
        }
        return legtav;
    }
    let rep = ertekek[indexek[0]];
    indexek[1..]
        .iter()
        .map(|&i| hamming_distance(rep, ertekek[i]))
        .max()
        .unwrap_or(0)
}

fn hasonlo_csoportositas(
    mut dhashek: Vec<(PathBuf, u64)>,
    kuszob: u32,
    megszakit: &mut impl FnMut() -> bool,
) -> Option<Vec<HasonloCsoport>> {
    dhashek.sort_by_key(|(ut, _)| ut_kulcs(ut));
    let darab = dhashek.len();
    let ertekek: Vec<u64> = dhashek.iter().map(|(_, h)| *h).collect();
    let mut szulo: Vec<usize> = (0..darab).collect();

    let mut ertek_szerint: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (index, &ertek) in ertekek.iter().enumerate() {
        ertek_szerint.entry(ertek).or_default().push(index);
    }
    for tagok in ertek_szerint.values() {
        for &masik in &tagok[1..] {
            egyesit(&mut szulo, tagok[0], masik);
        }
    }

    let egyedi: Vec<(u64, usize)> = ertek_szerint
        .into_iter()
        .map(|(h, tagok)| (h, tagok[0]))
        .collect();

    let kiosztas = sav_kiosztas(kuszob);
    let mut vizsgalt = 0_usize;

    if kiosztas == [(0, 0)] {
        for i in 0..egyedi.len() {
            for j in (i + 1)..egyedi.len() {
                vizsgalt += 1;
                if vizsgalt.is_multiple_of(4096) && megszakit() {
                    return None;
                }
                if keres_gyoker(&mut szulo, egyedi[i].1) == keres_gyoker(&mut szulo, egyedi[j].1) {
                    continue;
                }
                if hamming_distance(egyedi[i].0, egyedi[j].0) <= kuszob {
                    egyesit(&mut szulo, egyedi[i].1, egyedi[j].1);
                }
            }
        }
    } else {
        for (eltolas, szelesseg) in kiosztas {
            let maszk = if szelesseg == 64 {
                u64::MAX
            } else {
                (1_u64 << szelesseg) - 1
            };
            let mut vodrok: HashMap<u64, Vec<usize>> = HashMap::new();
            for (egye_idx, &(ertek, _)) in egyedi.iter().enumerate() {
                let sav_kulcs = (ertek >> eltolas) & maszk;
                vodrok.entry(sav_kulcs).or_default().push(egye_idx);
            }
            for vodor in vodrok.into_values() {
                if vodor.len() < 2 {
                    continue;
                }
                for a in 0..vodor.len() {
                    for b in (a + 1)..vodor.len() {
                        vizsgalt += 1;
                        if vizsgalt.is_multiple_of(4096) && megszakit() {
                            return None;
                        }
                        let ri = egyedi[vodor[a]].1;
                        let rj = egyedi[vodor[b]].1;
                        if keres_gyoker(&mut szulo, ri) == keres_gyoker(&mut szulo, rj) {
                            continue;
                        }
                        if hamming_distance(egyedi[vodor[a]].0, egyedi[vodor[b]].0) <= kuszob {
                            egyesit(&mut szulo, ri, rj);
                        }
                    }
                }
            }
        }
    }

    if megszakit() {
        return None;
    }

    let mut klaszterek: HashMap<usize, Vec<usize>> = HashMap::new();
    for index in 0..darab {
        let gy = keres_gyoker(&mut szulo, index);
        klaszterek.entry(gy).or_default().push(index);
    }

    let mut csoportok: Vec<HasonloCsoport> = klaszterek
        .into_values()
        .filter(|indexek| indexek.len() >= 2)
        .map(|indexek| {
            let max_tavolsag = klaszter_max_tavolsag(&ertekek, &indexek);
            let mut utak: Vec<PathBuf> =
                indexek.into_iter().map(|i| dhashek[i].0.clone()).collect();
            utak.sort_by_key(|ut| ut_kulcs(ut));
            HasonloCsoport { utak, max_tavolsag }
        })
        .collect();
    csoportok.sort_by_key(|c| c.utak.first().map(|p| ut_kulcs(p)).unwrap_or_default());
    Some(csoportok)
}

/// Igaz, ha a mappa neve kis- és nagybetűtől függetlenül `Duplikátumok`.
pub(crate) fn duplikatumok_gyujtomappa_e(mappa: &Path) -> bool {
    mappa
        .file_name()
        .and_then(|nev| nev.to_str())
        .is_some_and(|nev| nev.to_lowercase() == DUPLIKATUMOK_ALMAPPA.to_lowercase())
}

/// Egy képet a saját szülőmappáján belüli `Duplikátumok` alkönyvtárba helyez át. Névütközésnél
/// a PicasaPy `move_photo` szerint hiba jön, és a fájl helyben marad.
pub(crate) fn athelyezes_duplikatumok_mappaba(forras: &Path) -> Result<PathBuf, String> {
    let szulo = forras
        .parent()
        .ok_or_else(|| format!("a fájl szülőmappája hiányzik: {}", forras.display()))?;
    if duplikatumok_gyujtomappa_e(szulo) {
        return Err(MAR_DUPLIKATUMOK_MAPPABAN_HIBA.to_owned());
    }
    let nev = forras
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("hiányzó fájlnév: {}", forras.display()))?;
    let cel_mappa = szulo.join(DUPLIKATUMOK_ALMAPPA);
    fs::create_dir_all(&cel_mappa)
        .map_err(|h| format!("a Duplikátumok mappa létrehozása sikertelen: {h}"))?;
    let cel = cel_mappa.join(&nev);
    if cel.symlink_metadata().is_ok() {
        return Err(format!("A célfájl már létezik: {}", cel.display()));
    }
    // az ini-szakasz és a megőrzött eredeti ütközését az áthelyezés maga utasítja el
    kep_athelyezese_fajl(forras, &cel)?;
    Ok(cel)
}

#[cfg(test)]
#[path = "duplikatum_tesztek.rs"]
mod tesztek;
