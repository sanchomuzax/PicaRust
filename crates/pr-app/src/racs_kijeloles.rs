//! A kijelölés a rácsmodellben: a tagság a rajzoláshoz, a sorrend a műveletekhez (#929).

use super::Allapot;
use crate::elrendezes;
use std::collections::BTreeSet;
use std::path::PathBuf;

impl Allapot {
    /// A kijelölés változását az érintett képsorokként adja vissza. A `kijelolt` a kijelölés
    /// módosításának sorrendje, ahogy a `Kijeloles` adja, ezt a modell meg is őrzi.
    pub(crate) fn kijeloles_frissit(&mut self, kijelolt: &[usize]) -> Vec<usize> {
        let sorrend: Vec<usize> = kijelolt
            .iter()
            .copied()
            .filter(|&id| id < self.fotok.len())
            .collect();
        let uj: BTreeSet<usize> = sorrend.iter().copied().collect();
        let erintett: BTreeSet<usize> = self
            .kijelolt
            .symmetric_difference(&uj)
            // a képsorok a rács helyeire mutatnak, ami szűrés közben nem az azonosító
            .filter_map(|&id| elrendezes::foto_sora(&self.sorok, self.foto_helye(id)?))
            .collect();
        self.kijelolt = uj;
        self.kijelolt_sorrend = sorrend;
        erintett.into_iter().collect()
    }

    /// A kijelölt képek útvonalai a rács látott sorrendjében; keresés közben ez nem az
    /// azonosítók sorrendje (#935). A szűréssel elrejtett kijelölt kép a végére kerül.
    pub(crate) fn kijelolt_utak(&self) -> Vec<PathBuf> {
        let mut idk: Vec<usize> = self.kijelolt.iter().copied().collect();
        idk.sort_by_key(|&id| self.latott_kulcs(id));
        self.utak(idk.into_iter())
    }

    fn latott_kulcs(&self, id: usize) -> (bool, usize) {
        self.foto_helye(id).map_or((true, id), |hely| (false, hely))
    }

    /// A kijelölt képek útvonalai a kijelölés sorrendjében, a PicasaPy `photoActionPaths`
    /// (`selection.js`) szerint: a Ctrl+kattintás a végére fűz, a tartomány és az összes
    /// kijelölése növekvő sorrendű. Aki a kijelölés "első" képét kéri (poszter #929,
    /// háttérkép #930, effektus-másolás #943), az elsőt veszi innen.
    pub(crate) fn kijelolt_utak_valasztas_szerint(&self) -> Vec<PathBuf> {
        self.utak(self.kijelolt_sorrend.iter().copied())
    }

    /// Ki van-e jelölve a kép (#1015: a Ctrl+Alt csak kijelölt képet mutat).
    pub(crate) fn kijelolt_e(&self, id: usize) -> bool {
        self.kijelolt.contains(&id)
    }

    /// A rács szerinti első kijelölt kép.
    pub(crate) fn kijelolt_elso(&self) -> Option<usize> {
        self.kijelolt
            .iter()
            .copied()
            .min_by_key(|&id| self.latott_kulcs(id))
    }

    fn utak(&self, idk: impl Iterator<Item = usize>) -> Vec<PathBuf> {
        idk.filter_map(|id| self.fotok.get(id))
            .map(|foto| foto.ut.clone())
            .collect()
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::feladat::Sorban;
    use crate::kijeloles::Kijeloles;
    use crate::tipusok::{Foto, Mappa};
    use std::sync::Arc;

    fn hat_kepes_racs() -> Allapot {
        let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
        let fotok = (0..6)
            .map(|i| Foto {
                ut: PathBuf::from(format!("album/{i}.jpg")),
                meret: 1,
                mtime_ns: 0,
            })
            .collect();
        allapot.hozzaad(
            Mappa {
                ut: PathBuf::from("album"),
                nev: "album".to_owned(),
                fotok,
            },
            6,
        );
        allapot
    }

    fn nevek(utak: &[PathBuf]) -> Vec<String> {
        utak.iter()
            .filter_map(|ut| ut.file_name())
            .map(|nev| nev.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn poszter_forrasa_a_ctrl_kattintas_a_vegere_fuz() {
        let mut allapot = hat_kepes_racs();
        let mut kijeloles = Kijeloles::uj();
        kijeloles.kattintas(4, false, false, None);
        kijeloles.kattintas(1, true, false, None);
        allapot.kijeloles_frissit(kijeloles.kijelolt());
        assert_eq!(
            nevek(&allapot.kijelolt_utak_valasztas_szerint()),
            ["4.jpg", "1.jpg"]
        );
        assert_eq!(nevek(&allapot.kijelolt_utak()), ["1.jpg", "4.jpg"]);
        // az elvett, majd újra hozzávett kép a végére kerül
        kijeloles.kattintas(4, true, false, None);
        kijeloles.kattintas(4, true, false, None);
        allapot.kijeloles_frissit(kijeloles.kijelolt());
        assert_eq!(
            nevek(&allapot.kijelolt_utak_valasztas_szerint()),
            ["1.jpg", "4.jpg"]
        );
    }

    #[test]
    fn poszter_forrasa_a_tartomany_es_az_osszes_novekvo() {
        let mut allapot = hat_kepes_racs();
        let mut kijeloles = Kijeloles::uj();
        kijeloles.kattintas(4, false, false, None);
        kijeloles.kattintas(2, false, true, None);
        allapot.kijeloles_frissit(kijeloles.kijelolt());
        assert_eq!(
            nevek(&allapot.kijelolt_utak_valasztas_szerint()),
            ["2.jpg", "3.jpg", "4.jpg"]
        );
        kijeloles.minden_kijeloles(6, None);
        allapot.kijeloles_frissit(kijeloles.kijelolt());
        assert_eq!(
            nevek(&allapot.kijelolt_utak_valasztas_szerint())[0],
            "0.jpg"
        );
    }

    #[test]
    fn poszter_forrasa_csak_a_racsban_levo_kep() {
        let mut allapot = hat_kepes_racs();
        allapot.kijeloles_frissit(&[9, 3]);
        assert_eq!(nevek(&allapot.kijelolt_utak_valasztas_szerint()), ["3.jpg"]);
    }

    #[test]
    fn keresesben_a_kijeloles_sorrendje_a_latott_sorrend_935() {
        let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
        // a mappa kézi sorrendje c, a, b; a találatok fájlnév szerint állnak
        let fotok: Vec<Foto> = ["c.jpg", "a.jpg", "b.jpg"]
            .map(|nev| Foto {
                ut: PathBuf::from("album").join(nev),
                meret: 1,
                mtime_ns: 0,
            })
            .into();
        let utak: std::collections::HashSet<PathBuf> = fotok.iter().map(|f| f.ut.clone()).collect();
        allapot.hozzaad(
            Mappa {
                ut: PathBuf::from("album"),
                nev: "album".to_owned(),
                fotok,
            },
            3,
        );
        allapot.kijeloles_frissit(&[0, 1, 2]);
        assert_eq!(nevek(&allapot.kijelolt_utak()), ["c.jpg", "a.jpg", "b.jpg"]);
        assert_eq!(allapot.kijelolt_elso(), Some(0));
        allapot.szurd(Some(utak));
        assert_eq!(nevek(&allapot.kijelolt_utak()), ["a.jpg", "b.jpg", "c.jpg"]);
        assert_eq!(allapot.kijelolt_elso(), Some(1));
    }
}
