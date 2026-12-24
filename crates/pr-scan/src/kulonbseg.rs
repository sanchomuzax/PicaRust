//! Két bejárás közötti különbségek megállapítása.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::Mappa;

/// Két bejárás közötti változások listája.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Valtozasok {
    pub uj_mappak: Vec<PathBuf>,
    pub megszunt_mappak: Vec<PathBuf>,
    pub letezo_megszunt_mappak: Vec<PathBuf>,
    pub uj_kepek: Vec<PathBuf>,
    pub megszunt_kepek: Vec<PathBuf>,
    pub modosult_kepek: Vec<PathBuf>,
}

impl Valtozasok {
    /// Igaz, ha mind az öt lista üres.
    #[must_use]
    pub fn ures(&self) -> bool {
        self.uj_mappak.is_empty()
            && self.megszunt_mappak.is_empty()
            && self.uj_kepek.is_empty()
            && self.megszunt_kepek.is_empty()
            && self.modosult_kepek.is_empty()
    }

    /// Feljegyzi, mely megszűnt mappák (és őseik) vannak meg a lemezen: a kiürült, de meglevő
    /// mappa kijelölt marad (#735). Lemezt olvas, ezért csak háttérszálon hívható.
    #[must_use]
    pub fn meglet_ellenorzessel(self) -> Self {
        let letezo_megszunt_mappak = self
            .megszunt_mappak
            .iter()
            .flat_map(|ut| ut.ancestors())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|ut| ut.is_dir())
            .map(std::path::Path::to_path_buf)
            .collect();
        Self {
            letezo_megszunt_mappak,
            ..self
        }
    }
}

/// Összeveti a régi és az új bejárás eredményét.
///
/// Tiszta függvény: kizárólag a kapott memóriabeli szeletekből dolgozik,
/// sem lemezolvasást, sem lemezírást nem végez.
/// Azonos képútvonal többszöri előfordulásakor mindkét bejárásban az utolsó
/// `Foto` adatai érvényesek. Különböző útvonalak bemeneti sorrendje nem
/// befolyásolja az eredményt; a kimeneti listák növekvő `PathBuf` sorrendűek.
#[must_use]
pub fn kulonbseg(regi: &[Mappa], uj: &[Mappa]) -> Valtozasok {
    let mut regi_mappak = BTreeSet::new();
    let mut regi_kepek = BTreeMap::new();
    for mappa in regi {
        regi_mappak.insert(&mappa.ut);
        for foto in &mappa.fotok {
            regi_kepek.insert(&foto.ut, (foto.meret, foto.mtime_ns));
        }
    }

    let mut uj_mappak_halmaz = BTreeSet::new();
    let mut uj_kepek_terkep = BTreeMap::new();
    for mappa in uj {
        uj_mappak_halmaz.insert(&mappa.ut);
        for foto in &mappa.fotok {
            uj_kepek_terkep.insert(&foto.ut, (foto.meret, foto.mtime_ns));
        }
    }

    let uj_mappak = uj_mappak_halmaz
        .difference(&regi_mappak)
        .copied()
        .cloned()
        .collect();

    let megszunt_mappak = regi_mappak
        .difference(&uj_mappak_halmaz)
        .copied()
        .cloned()
        .collect();

    let mut uj_kepek = Vec::new();
    let mut modosult_kepek = Vec::new();

    for (ut, (uj_meret, uj_mtime)) in &uj_kepek_terkep {
        match regi_kepek.get(ut) {
            None => {
                uj_kepek.push((*ut).clone());
            }
            Some((regi_meret, regi_mtime)) => {
                if regi_meret != uj_meret || regi_mtime != uj_mtime {
                    modosult_kepek.push((*ut).clone());
                }
            }
        }
    }

    let mut megszunt_kepek = Vec::new();
    for ut in regi_kepek.keys() {
        if !uj_kepek_terkep.contains_key(ut) {
            megszunt_kepek.push((*ut).clone());
        }
    }

    Valtozasok {
        uj_mappak,
        letezo_megszunt_mappak: Vec::new(),
        megszunt_mappak,
        uj_kepek,
        megszunt_kepek,
        modosult_kepek,
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;
    fn mappa(ut: PathBuf) -> Mappa {
        Mappa {
            nev: String::new(),
            ut,
            fotok: Vec::new(),
        }
    }
    #[test]
    fn a_letezo_szulo_is_jelentett_a_megszunt_almappa_mellett_735() -> std::io::Result<()> {
        let gyok = std::env::temp_dir().join(format!("picarust-735-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyok);
        std::fs::create_dir_all(gyok.join("szulo/almappa"))?;
        let regi = [mappa(gyok.join("szulo/almappa")), mappa(gyok.join("nincs"))];
        let v = kulonbseg(&regi, &[]);
        assert!(
            v.letezo_megszunt_mappak.is_empty(),
            "a különbség nem olvas lemezt"
        );
        let v = v.meglet_ellenorzessel();
        assert!(v.letezo_megszunt_mappak.contains(&gyok.join("szulo")));
        assert!(v
            .letezo_megszunt_mappak
            .contains(&gyok.join("szulo/almappa")));
        assert!(!v.letezo_megszunt_mappak.contains(&gyok.join("nincs")));
        let _ = std::fs::remove_dir_all(&gyok);
        Ok(())
    }
}
