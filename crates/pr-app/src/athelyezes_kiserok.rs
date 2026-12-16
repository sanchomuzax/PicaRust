//! A képhez megőrzött eredeti és pillanatképek felderítése (PicasaPy `originals_names.py`).

use std::path::{Path, PathBuf};

use crate::fajlmuveletek::{
    nev_bontas, tizedes_szamjegy, EredetiMappaAllapot, EredetiMappaFajta, KiseroFajl,
};

/// A megőrzött eredeti két mappaneve, a PicasaPy `ORIGINALS_DIR_NAMES` sorrendjében.
const EREDETI_MAPPAK: [(&str, EredetiMappaFajta); 2] = [
    ("Originals", EredetiMappaFajta::Originals),
    (".picasaoriginals", EredetiMappaFajta::PicasaOriginals),
];
/// A PicasaPy saját pillanatképeinek alkönyvtára.
const PILLANATKEP_MAPPA: &str = ".picasapy-snapshots";

/// A mappa közvetlen bejegyzéseinek neve; a nem olvasható vagy hiányzó mappa üres.
fn nevek(mappa: &Path) -> Vec<String> {
    let Ok(elemek) = std::fs::read_dir(mappa) else {
        return Vec::new();
    };
    let mut nevek: Vec<String> = elemek
        .filter_map(Result::ok)
        .map(|elem| elem.file_name().to_string_lossy().into_owned())
        .collect();
    nevek.sort();
    nevek
}

/// A mappa eredeti- és pillanatkép-állapota az ütközésvizsgálathoz.
pub fn mappa_allapota(mappa: &Path) -> EredetiMappaAllapot {
    let originals = mappa.join(EREDETI_MAPPAK[0].0);
    let picasa = mappa.join(EREDETI_MAPPAK[1].0);
    EredetiMappaAllapot {
        originals_nevek: nevek(&originals),
        originals_pillanatkepek: nevek(&originals.join(PILLANATKEP_MAPPA)),
        picasaoriginals_nevek: nevek(&picasa),
        picasaoriginals_pillanatkepek: nevek(&picasa.join(PILLANATKEP_MAPPA)),
    }
}

/// A `<törzs>.<sorszám><kiterjesztés>` alakú nevek, sorszám szerint.
fn pillanatkepek(mappa: &Path, kepnev: &str) -> Vec<(String, String)> {
    let (torzs, kit) = nev_bontas(kepnev);
    let elotag = format!("{torzs}.");
    let mut talalatok: Vec<(u128, String, String)> = nevek(mappa)
        .into_iter()
        .filter_map(|nev| {
            let kozep = nev.strip_prefix(&elotag)?.strip_suffix(kit)?;
            if kozep.is_empty() || !kozep.chars().all(tizedes_szamjegy) {
                return None;
            }
            let sorszam = kozep.to_owned();
            Some((sorszam.parse().unwrap_or(u128::MAX), sorszam, nev))
        })
        .collect();
    talalatok.sort();
    talalatok
        .into_iter()
        .map(|(_, sorszam, nev)| (sorszam, nev))
        .collect()
}

/// A képpel együtt költöző kísérőfájlok a jelenlegi útjukkal.
pub fn kiserok(kep: &Path) -> Vec<(KiseroFajl, PathBuf)> {
    let (Some(szulo), Some(kepnev)) = (kep.parent(), kep.file_name()) else {
        return Vec::new();
    };
    let kepnev = kepnev.to_string_lossy();
    let mut talalt = Vec::new();
    for (mappanev, mappa) in EREDETI_MAPPAK {
        let eredeti_mappa = szulo.join(mappanev);
        if !eredeti_mappa.is_dir() {
            continue;
        }
        let eredeti = eredeti_mappa.join(kepnev.as_ref());
        if eredeti.is_file() {
            talalt.push((KiseroFajl::Eredeti { mappa }, eredeti));
        }
        let uj_hely = eredeti_mappa.join(PILLANATKEP_MAPPA);
        for (sorszam, nev) in pillanatkepek(&uj_hely, &kepnev) {
            let fajta = KiseroFajl::Pillanatkep {
                mappa,
                uj_helyen: true,
                sorszam,
            };
            talalt.push((fajta, uj_hely.join(nev)));
        }
        for (sorszam, nev) in pillanatkepek(&eredeti_mappa, &kepnev) {
            // a közös helyen a névre illő, gazdás példány egy másik kép eredetije
            if szulo.join(&nev).exists() {
                continue;
            }
            let fajta = KiseroFajl::Pillanatkep {
                mappa,
                uj_helyen: false,
                sorszam,
            };
            talalt.push((fajta, eredeti_mappa.join(nev)));
        }
    }
    talalt
}

/// A kísérő helye a kép új útja mellett: ugyanabban a fajta mappában, ugyanazon a szinten.
pub fn kisero_cel(kep_cel: &Path, kisero: &KiseroFajl) -> PathBuf {
    let szulo = kep_cel.parent().unwrap_or_else(|| Path::new("."));
    let kepnev = kep_cel
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mappanev = |fajta: EredetiMappaFajta| match fajta {
        EredetiMappaFajta::Originals => EREDETI_MAPPAK[0].0,
        EredetiMappaFajta::PicasaOriginals => EREDETI_MAPPAK[1].0,
    };
    match kisero {
        KiseroFajl::Eredeti { mappa } => szulo.join(mappanev(*mappa)).join(kepnev),
        KiseroFajl::Pillanatkep {
            mappa,
            uj_helyen,
            sorszam,
        } => {
            let (torzs, kit) = nev_bontas(&kepnev);
            let mut ut = szulo.join(mappanev(*mappa));
            if *uj_helyen {
                ut.push(PILLANATKEP_MAPPA);
            }
            ut.join(format!("{torzs}.{sorszam}{kit}"))
        }
    }
}
