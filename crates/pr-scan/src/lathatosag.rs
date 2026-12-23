//! A Mappakezelő bejegyzéseiből következő mappaláthatóság közös szabálya (#662).
//!
//! A legközelebbi bejegyzés nyer (`picasa-mappakezelo.md` 4.3): a kizárt ős alatti figyelt vagy
//! egyszer beolvasott mappa látszik, a figyelt mappa alatti kizárt almappa nem. A bejárás
//! gyökereinek kijelölése, az oldalsáv, a rács és a háttérből érkező változások szűrése mind ezt
//! kérdezi, hogy a Mappakezelő listája és a képtár ne mondhasson mást.

use std::path::{Path, PathBuf};

use crate::bejaras_szabalyok::gyoker_alatt;

/// A láthatóságot eldöntő bejegyzések. Az útvonalak összevetése komponenshatáron történik,
/// Windowson a kis- és nagybetűtől függetlenül; a hívó azonos (feloldott) alakban adja őket.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lathatosag {
    befoglalo: Vec<PathBuf>,
    kizart: Vec<PathBuf>,
}

impl Lathatosag {
    /// A `befoglalo` a képtár gyökere, a figyelt mappák és a scanlist "Keresés mindig" és
    /// "Keresés egyszer" mappái; a `kizart` az "Eltávolítás" állapotú mappák. Az üres útvonal
    /// egyik listában sem bejegyzés, mert mindenre illene.
    #[must_use]
    pub fn uj<B, K>(befoglalo: B, kizart: K) -> Self
    where
        B: IntoIterator,
        B::Item: Into<PathBuf>,
        K: IntoIterator,
        K::Item: Into<PathBuf>,
    {
        fn lista<L>(utak: L) -> Vec<PathBuf>
        where
            L: IntoIterator,
            L::Item: Into<PathBuf>,
        {
            utak.into_iter()
                .map(Into::into)
                .filter(|ut: &PathBuf| !ut.as_os_str().is_empty())
                .collect()
        }
        Self {
            befoglalo: lista(befoglalo),
            kizart: lista(kizart),
        }
    }

    /// Igaz, ha egyetlen kizárás sincs: ekkor minden mappa látszik.
    #[must_use]
    pub fn nincs_kizaras(&self) -> bool {
        self.kizart.is_empty()
    }

    /// Igaz, ha a mappa látszik: nincs fölötte kizárás, vagy a legközelebbi bejegyzése befoglaló.
    /// Ugyanazon a mappán a kizárás az erősebb, mint a PicasaPy
    /// `_folder_manager_excludes_for_root` szabályában.
    #[must_use]
    pub fn latszik(&self, ut: &Path) -> bool {
        match legmelyebb(&self.kizart, ut) {
            None => true,
            Some(kizaras) => {
                legmelyebb(&self.befoglalo, ut).is_some_and(|befoglalo| befoglalo > kizaras)
            }
        }
    }

    /// Igaz, ha a `gyoker` bejárása eléri a mappát: a mappa a gyökér alatt van (vagy maga az), és
    /// a gyökértől a mappáig, mindkettőt beleértve, nincs kizárás. Amit egyik gyökér bejárása sem
    /// ér el, azt külön gyökérként kell bejárni.
    #[must_use]
    pub fn bejaras_eleri(&self, gyoker: &Path, ut: &Path) -> bool {
        alatta(ut, gyoker)
            && !self
                .kizart
                .iter()
                .any(|kizaras| alatta(kizaras, gyoker) && alatta(ut, kizaras))
    }

    /// Igaz, ha a mappa fölött az `os` mappánál mélyebben áll befoglaló bejegyzés. A háttérben,
    /// linken át kizártnak talált ős alatt csak az ilyen mappa látszik.
    #[must_use]
    pub fn befoglalo_melyebben(&self, ut: &Path, os: &Path) -> bool {
        legmelyebb(&self.befoglalo, ut).is_some_and(|befoglalo| befoglalo > melyseg(os))
    }
}

fn alatta(ut: &Path, gyoker: &Path) -> bool {
    gyoker_alatt(ut, gyoker, cfg!(windows))
}

fn melyseg(ut: &Path) -> usize {
    ut.components().count()
}

/// A mappa fölötti (vagy vele azonos) legmélyebb bejegyzés mélysége.
fn legmelyebb(bejegyzesek: &[PathBuf], ut: &Path) -> Option<usize> {
    bejegyzesek
        .iter()
        .filter(|bejegyzes| alatta(ut, bejegyzes))
        .map(|bejegyzes| melyseg(bejegyzes))
        .max()
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn szabaly(befoglalo: &[&str], kizart: &[&str]) -> Lathatosag {
        Lathatosag::uj(
            befoglalo.iter().map(PathBuf::from),
            kizart.iter().map(PathBuf::from),
        )
    }

    fn latszik(szabaly: &Lathatosag, ut: &str) -> bool {
        szabaly.latszik(Path::new(ut))
    }

    #[test]
    fn a_kizart_os_alatti_figyelt_mappa_es_az_alfaja_latszik_662() {
        let szabaly = szabaly(&["/kepek/nyaralas"], &["/kepek"]);

        assert!(latszik(&szabaly, "/kepek/nyaralas"));
        assert!(latszik(&szabaly, "/kepek/nyaralas/2024/tenger"));
        assert!(!latszik(&szabaly, "/kepek"));
        assert!(!latszik(&szabaly, "/kepek/egyeb"));
        // a névrokon mappa nem a figyelt mappa alfája
        assert!(!latszik(&szabaly, "/kepek/nyaralas-regi"));
    }

    #[test]
    fn a_figyelt_mappa_alatti_kizart_almappa_nem_latszik_662() {
        let szabaly = szabaly(&["/kepek"], &["/kepek/titkos"]);

        assert!(latszik(&szabaly, "/kepek"));
        assert!(latszik(&szabaly, "/kepek/csalad"));
        assert!(!latszik(&szabaly, "/kepek/titkos"));
        assert!(!latszik(&szabaly, "/kepek/titkos/mely"));
    }

    #[test]
    fn tobb_szinten_is_a_legkozelebbi_bejegyzes_nyer_662() {
        let szabaly = szabaly(&["/a", "/a/b/c"], &["/a/b", "/a/b/c/d"]);

        assert!(latszik(&szabaly, "/a/x"));
        assert!(!latszik(&szabaly, "/a/b/x"));
        assert!(latszik(&szabaly, "/a/b/c/x"));
        assert!(!latszik(&szabaly, "/a/b/c/d/x"));
    }

    #[test]
    fn ugyanazon_a_mappan_a_kizaras_az_erosebb_es_bejegyzes_nelkul_minden_latszik_662() {
        let szabaly = szabaly(&["/kepek"], &["/kepek"]);

        assert!(!latszik(&szabaly, "/kepek"));
        assert!(!latszik(&szabaly, "/kepek/alma"));
        assert!(latszik(&szabaly, "/mashol"));
        assert!(latszik(&Lathatosag::default(), "/barmi"));
        assert!(Lathatosag::default().nincs_kizaras());
    }

    #[test]
    fn az_ures_utvonal_nem_bejegyzes_662() {
        let szabaly = szabaly(&[""], &[""]);

        assert!(szabaly.nincs_kizaras());
        assert!(latszik(&szabaly, "/kepek"));
    }

    #[test]
    fn a_bejaras_csak_kizaras_nelkuli_uton_er_el_egy_mappat_662() {
        let szabaly = szabaly(&[], &["/kepek/regi"]);
        let eleri =
            |gyoker: &str, ut: &str| szabaly.bejaras_eleri(Path::new(gyoker), Path::new(ut));

        assert!(eleri("/kepek", "/kepek/uj"));
        assert!(eleri("/kepek", "/kepek"));
        assert!(!eleri("/kepek", "/kepek/regi"));
        assert!(!eleri("/kepek", "/kepek/regi/figyelt"));
        // a gyökér fölötti vagy melletti mappát a bejárás nem éri el
        assert!(!eleri("/kepek/uj", "/kepek"));
        assert!(!eleri("/kepek", "/mashol"));
        // a kizárt mappán belülről indított bejárást a fölötte álló kizárás nem állítja meg
        assert!(eleri("/kepek/regi/figyelt", "/kepek/regi/figyelt/2024"));
    }

    #[test]
    fn a_befoglalo_melysege_az_os_melysegehez_merve_662() {
        let szabaly = szabaly(&["/a/b/c"], &[]);
        let melyebben =
            |ut: &str, os: &str| szabaly.befoglalo_melyebben(Path::new(ut), Path::new(os));

        assert!(melyebben("/a/b/c/x", "/a/b"));
        assert!(!melyebben("/a/b/c/x", "/a/b/c"));
        assert!(!melyebben("/a/b/x", "/a"));
    }
}
