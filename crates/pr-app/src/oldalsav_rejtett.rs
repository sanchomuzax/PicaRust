//! A rejtett mappák és képek szűrése az oldalsávban (#461).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::OldalsavKezelo;
use crate::AppWindow;

/// A látható és a rejtett mappák sorai. Ha a rejtettek nem látszanak, a második lista üres, és a
/// darabszámokból a rejtett képek hiányoznak. Az Időrend is ezekből a sorokból épül.
pub(crate) fn rejtett_szerint<'a>(
    sorok: impl Iterator<Item = &'a MappaRendezesiSor>,
    rejtett_mappak: &HashSet<PathBuf>,
    rejtett_kepek: &HashSet<PathBuf>,
    latszanak: bool,
) -> (Vec<MappaRendezesiSor>, Vec<MappaRendezesiSor>) {
    let mut rejtett_db: HashMap<&Path, u64> = HashMap::new();
    for mappa in rejtett_kepek.iter().filter_map(|ut| ut.parent()) {
        *rejtett_db.entry(mappa).or_default() += 1;
    }
    sorok
        .filter(|sor| latszanak || !rejtett_mappak.contains(Path::new(&sor.ut)))
        .map(|sor| {
            let levonas = match latszanak {
                true => 0,
                false => rejtett_db.get(Path::new(&sor.ut)).copied().unwrap_or(0),
            };
            MappaRendezesiSor {
                kep_db: sor.kep_db.saturating_sub(levonas),
                ..sor.clone()
            }
        })
        .partition(|sor| !rejtett_mappak.contains(Path::new(&sor.ut)))
}

impl OldalsavKezelo {
    #[cfg(test)]
    pub(crate) fn rejtett_mappak_beallit(&mut self, app: &AppWindow, mappak: HashSet<PathBuf>) {
        self.aktiv_elrejtesnel(&mappak);
        self.rejtett_mappak = mappak;
        self.frissit_adatok();
        self.szinkronizal(app);
    }

    pub(crate) fn rejtett_adatok_beallit(
        &mut self,
        app: &AppWindow,
        mappak: HashSet<PathBuf>,
        kepek: HashSet<PathBuf>,
    ) {
        self.aktiv_elrejtesnel(&mappak);
        self.rejtett_mappak = mappak;
        self.rejtett_kepek = kepek;
        self.frissit_adatok();
        self.szinkronizal(app);
    }

    pub(crate) fn rejtettek_latszanak(&mut self, app: &AppWindow, latszanak: bool) {
        self.rejtettek_latszanak = latszanak;
        self.albumok.rejtettek_latszanak(latszanak);
        self.frissit_adatok();
        self.szinkronizal(app);
    }
}
