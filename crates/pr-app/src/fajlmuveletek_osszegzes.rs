//! Kötegösszegző és egyszeri hibaablak a fájlműveleti modellhez (#302).

use std::path::PathBuf;

use super::ut::{fajlnev_szoveg, UtSzabaly};
use super::MuveletFajta;

const MAX_HIBAOK_SOR: usize = 10;

/// Egy kötegelt művelet eredménye (összegző számításhoz).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct KotegEredmeny {
    pub kesz: Vec<(PathBuf, PathBuf)>,
    pub kihagyott: Vec<PathBuf>,
    pub hibas: Vec<(PathBuf, String)>,
    pub meg_sem_probalva: Vec<PathBuf>,
}

/// A köteg végén megjelenő összegző párbeszéd (`batchSummaryDialog`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OsszegzoParbeszed {
    pub muvelet: MuveletFajta,
    pub kesz_db: usize,
    pub kihagyott_db: usize,
    pub hibas_db: usize,
    pub hibaok: String,
    pub cim_angol: &'static str,
    pub cim_magyar: &'static str,
    pub uzenet_angol: String,
    pub uzenet_magyar: String,
}

/// Egyszeri műveleti hibaablak (`fileOpsErrorDialog`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HibaParbeszed {
    pub muvelet: &'static str,
    pub cim_angol: &'static str,
    pub cim_magyar: &'static str,
    pub uzenet: String,
}

/// Az első legfeljebb 10 hiba összegzése a `FileOpsController._first_failure_reason` szerint;
/// a fájlnév a bemenet útszabálya szerint bomlik, nem a futó platformé szerint.
#[must_use]
pub fn hibaok_szoveg(hibak: &[(PathBuf, String)], ut_szabaly: UtSzabaly) -> String {
    if hibak.is_empty() {
        return String::new();
    }
    let mut sorok: Vec<String> = hibak
        .iter()
        .take(MAX_HIBAOK_SOR)
        .map(|(forras, ok)| format!("{}: {ok}", fajlnev_szoveg(forras, ut_szabaly)))
        .collect();
    if let Some(maradek) = hibak.len().checked_sub(MAX_HIBAOK_SOR) {
        if maradek > 0 {
            sorok.push(format!("… (+{maradek})"));
        }
    }
    sorok.join("\n")
}

/// Kötegösszegző párbeszéd összeállítása a kötegeredményből (`None`, ha nincs kihagyás és hiba).
#[must_use]
pub fn osszegzes(
    muvelet: MuveletFajta,
    eredmeny: &KotegEredmeny,
    ut_szabaly: UtSzabaly,
) -> Option<OsszegzoParbeszed> {
    let hibaok = hibaok_szoveg(&eredmeny.hibas, ut_szabaly);
    osszegzes_szamokbol(
        muvelet,
        eredmeny.kesz.len(),
        eredmeny.kihagyott.len(),
        eredmeny.hibas.len(),
        &hibaok,
    )
}

/// Kötegösszegző párbeszéd összeállítása nyers darabszámokból és hibaokból.
#[must_use]
pub fn osszegzes_szamokbol(
    muvelet: MuveletFajta,
    kesz_db: usize,
    kihagyott_db: usize,
    hibas_db: usize,
    hibaok: &str,
) -> Option<OsszegzoParbeszed> {
    if kihagyott_db == 0 && hibas_db == 0 {
        return None;
    }
    let mut angol = vec![format!("{kesz_db} file(s) done.")];
    let mut magyar = vec![format!("{kesz_db} fájl kész.")];
    if kihagyott_db > 0 {
        angol.push(format!(
            "{kihagyott_db} file(s) skipped (a file with the same name already exists)."
        ));
        magyar.push(format!(
            "{kihagyott_db} fájl kimaradt (a célmappában már van ilyen nevű fájl)."
        ));
    }
    if hibas_db > 0 {
        angol.push(format!("{hibas_db} file(s) could not be processed."));
        magyar.push(format!("{hibas_db} fájlt nem sikerült feldolgozni."));
    }
    if !hibaok.is_empty() {
        angol.push(hibaok.to_owned());
        magyar.push(hibaok.to_owned());
    }
    Some(OsszegzoParbeszed {
        muvelet,
        kesz_db,
        kihagyott_db,
        hibas_db,
        hibaok: hibaok.to_owned(),
        cim_angol: "File operation finished",
        cim_magyar: "A fájlművelet befejeződött",
        uzenet_angol: angol.join("\n"),
        uzenet_magyar: magyar.join("\n"),
    })
}

/// Egyszeri műveleti hibaablak összeállítása.
#[must_use]
pub fn hiba_parbeszed(muvelet: &'static str, uzenet: impl Into<String>) -> HibaParbeszed {
    HibaParbeszed {
        muvelet,
        cim_angol: "File operation failed",
        cim_magyar: "A fájlművelet nem sikerült",
        uzenet: uzenet.into(),
    }
}
