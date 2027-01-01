//! A rejtett mappák és képek szűrése az oldalsávban (#461).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::OldalsavKezelo;
use crate::munkasok::Mappa;
use crate::AppWindow;
use pr_scan::fajltipusok::{fajlcsoport, Csoport, CSOPORTOK};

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

/// Mappánként a kapcsolható fájltípus-csoportok képszáma, a `CSOPORTOK` sorrendjében (#1003).
pub(crate) type TipusDarabok = HashMap<PathBuf, [u64; CSOPORTOK.len()]>;

/// A mappák csoportonkénti képszáma. A képek útvonalát nem másolja le, a csak JPEG-képes
/// mappa nem is kap bejegyzést.
pub(crate) fn tipus_darabok(mappak: &[Mappa]) -> TipusDarabok {
    let mut darabok = TipusDarabok::new();
    for mappa in mappak {
        let mut db = [0; CSOPORTOK.len()];
        for csoport in mappa.fotok.iter().filter_map(|foto| fajlcsoport(&foto.ut)) {
            db[csoport as usize] += 1;
        }
        if db != [0; CSOPORTOK.len()] {
            darabok.insert(mappa.ut.clone(), db);
        }
    }
    darabok
}

/// A mappalista darabszámai egy helyen, a mindenkori mappa- és képlista alapján (#1003):
/// tárolt levonás nincs, minden frissítés újra számol. A rejtett kép nem vonódik le még
/// egyszer, a csak kikapcsolt képeket tartalmazó mappa sora kimarad.
pub(crate) fn darabszamok(
    sorok: Vec<MappaRendezesiSor>,
    darabok: &TipusDarabok,
    kikapcsolt: &[Csoport],
    rejtett_kepek: &HashSet<PathBuf>,
    rejtettek_latszanak: bool,
) -> Vec<MappaRendezesiSor> {
    if kikapcsolt.is_empty() {
        return sorok;
    }
    // a rejtett, kikapcsolt típusú képet a `rejtett_szerint` már levonta
    let mut mar_levont: HashMap<&Path, u64> = HashMap::new();
    let rejtett = rejtett_kepek.iter().filter(|_| !rejtettek_latszanak);
    for mappa in rejtett
        .filter(|kep| fajlcsoport(kep).is_some_and(|c| kikapcsolt.contains(&c)))
        .filter_map(|kep| kep.parent())
    {
        *mar_levont.entry(mappa).or_default() += 1;
    }
    sorok
        .into_iter()
        .filter_map(|mut sor| {
            let ut = Path::new(&sor.ut);
            let tiltott: u64 = darabok
                .get(ut)
                .map_or(0, |db| kikapcsolt.iter().map(|&c| db[c as usize]).sum());
            let db = tiltott.saturating_sub(mar_levont.get(ut).copied().unwrap_or(0));
            sor.kep_db = sor.kep_db.saturating_sub(db);
            (db == 0 || sor.kep_db > 0).then_some(sor)
        })
        .collect()
}

impl OldalsavKezelo {
    /// A kikapcsolt csoportok beállítása (#1003), a darabszám újra számolódik.
    pub(crate) fn fajltipusok_beallit(&mut self, kikapcsolt: Vec<Csoport>) -> bool {
        if self.kikapcsolt == kikapcsolt {
            return false;
        }
        let lista = self
            .albumok
            .albumlista
            .clone()
            .kikapcsoltakkal(kikapcsolt.clone());
        self.albumok.albumlista = lista;
        self.kikapcsolt = kikapcsolt;
        if !self.nezet_sorok.is_empty() {
            self.frissit_adatok();
        }
        true
    }

    /// Az induló mappák átvétele (#1003): a nézet adata a mappák előtt is
    /// megérkezhet, a képeket akkor is be kell olvasni, különben a
    /// darabszám szűrése indulás után nem hat.
    pub(crate) fn indulo_mappak_ha_nincs_adat(&mut self, app: &AppWindow, mappak: &[Mappa]) {
        if mappak.is_empty() {
            return;
        }
        self.kepek_beallit(mappak);
        if self.volt_nezet_adat {
            self.frissit_adatok();
            self.szinkronizal(app);
            return;
        }
        self.utolso.indulasi_lista = true;
        self.alkalmaz_mappak(app, mappak);
    }

    /// A teljes képtár csoportonkénti képszámának átvétele (#1003).
    pub(super) fn kepek_beallit(&mut self, mappak: &[Mappa]) {
        self.tipus_darabok = tipus_darabok(mappak);
    }

    /// Egy vagy több mappa képszámának cseréje (#1003).
    pub(super) fn kepek_csereje(&mut self, mappak: &[Mappa]) {
        for mappa in mappak {
            self.tipus_darabok.remove(&mappa.ut);
        }
        self.tipus_darabok.extend(tipus_darabok(mappak));
    }
}

#[cfg(test)]
mod tesztek {
    use std::rc::Rc;

    use slint::VecModel;

    use super::*;
    use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
    use crate::tipusok::Foto;
    use pr_scan::fajltipusok::Csoport;

    fn mappa(nev: &str, fotok: &[&str]) -> Mappa {
        Mappa {
            ut: PathBuf::from(nev),
            nev: nev.to_owned(),
            fotok: fotok
                .iter()
                .map(|foto| Foto {
                    ut: PathBuf::from(nev).join(foto),
                    meret: 1,
                    mtime_ns: 1,
                })
                .collect(),
        }
    }

    fn kezelo() -> OldalsavKezelo {
        OldalsavKezelo::uj(
            &TaroltBeallitas::default(),
            Rc::new(VecModel::default()),
            RendszerMappak::default(),
            Vec::new(),
            None,
        )
    }

    fn mappak_erkeztek(kezelo: &mut OldalsavKezelo, mappak: &[Mappa]) {
        kezelo.kepek_beallit(mappak);
        kezelo.nezet_sorok = crate::oldalsav::rendezesi_sorok_mappakbol(mappak);
        kezelo.frissit_adatok();
    }

    #[test]
    fn szuro_a_mappak_betoltese_elott_es_uj_kikapcsolt_kep_1003() {
        // A szűrő a mappák betöltése előtt érkezik, utána új kikapcsolt
        // típusú kép is jön: a darabszám mindkétszer helyes (#1003).
        let mut kezelo = kezelo();
        kezelo.fajltipusok_beallit(vec![Csoport::Png]);
        mappak_erkeztek(&mut kezelo, &[mappa("/keptar/vegyes", &["a.jpg", "b.png"])]);
        let sorok = kezelo.modell.lapos_sorok();
        assert_eq!(sorok.len(), 1);
        assert_eq!(sorok[0].kep_db, 1);
        mappak_erkeztek(
            &mut kezelo,
            &[mappa("/keptar/vegyes", &["a.jpg", "b.png", "c.png"])],
        );
        assert_eq!(kezelo.modell.lapos_sorok()[0].kep_db, 1);
        mappak_erkeztek(
            &mut kezelo,
            &[mappa(
                "/keptar/vegyes",
                &["a.jpg", "b.png", "c.png", "d.jpg"],
            )],
        );
        assert_eq!(kezelo.modell.lapos_sorok()[0].kep_db, 2);
        kezelo.fajltipusok_beallit(Vec::new());
        assert_eq!(kezelo.modell.lapos_sorok()[0].kep_db, 4);
    }

    #[test]
    fn utolag_kikapcsolt_fajltipus_is_szamit_es_a_rejtett_nem_vonodik_le_ketszer_1003() {
        // A mappák kikapcsolt típus nélkül érkeznek: a képútvonalak nincsenek eltárolva,
        // az utólagos kikapcsolás mégis jól számol (#1003).
        let mut kezelo = kezelo();
        kezelo.rejtett_kepek = [PathBuf::from("/keptar/vegyes/b.png")]
            .into_iter()
            .collect();
        mappak_erkeztek(
            &mut kezelo,
            &[
                mappa("/keptar/vegyes", &["a.jpg", "b.png", "c.PNG", "d.gif"]),
                mappa("/keptar/csak-jpg", &["e.jpg"]),
            ],
        );
        assert_eq!(
            kezelo.tipus_darabok.len(),
            1,
            "a csak JPEG-es mappa nem tárolódik"
        );
        kezelo.fajltipusok_beallit(vec![Csoport::Png]);
        let sorok = kezelo.modell.lapos_sorok();
        let db = |nev: &str| sorok.iter().find(|s| s.nev == nev).map(|s| s.kep_db);
        // a 4 képből a rejtett b.png és a kikapcsolt c.PNG esik ki
        assert_eq!(db("vegyes"), Some(2));
        assert_eq!(db("csak-jpg"), Some(1));
    }

    #[test]
    fn rejtett_kikapcsolt_kep_nem_vonodik_le_ketszer_1003() {
        // Egy látható JPEG és egy rejtett PNG, a PNG kikapcsolva: a mappa
        // látszik, a darabszám egy (#1003).
        let mut kezelo = kezelo();
        kezelo.rejtett_kepek = [PathBuf::from("/keptar/vegyes/b.png")]
            .into_iter()
            .collect();
        kezelo.fajltipusok_beallit(vec![Csoport::Png]);
        mappak_erkeztek(&mut kezelo, &[mappa("/keptar/vegyes", &["a.jpg", "b.png"])]);
        let sorok = kezelo.modell.lapos_sorok();
        assert_eq!(sorok.len(), 1, "a mappa sora megmarad");
        assert_eq!(sorok[0].kep_db, 1);
    }

    #[test]
    fn csak_kikapcsolt_media_mappaja_a_mappalistan_kimarad_1003() {
        let mut kezelo = kezelo();
        kezelo.fajltipusok_beallit(vec![Csoport::Raw]);
        mappak_erkeztek(
            &mut kezelo,
            &[
                mappa("/keptar/vegyes", &["a.jpg", "b.cr2"]),
                mappa("/keptar/csak-raw", &["c.cr2"]),
            ],
        );
        let sorok = kezelo.modell.lapos_sorok();
        assert_eq!(sorok.len(), 1);
        assert_eq!(sorok[0].nev, "vegyes");
        assert_eq!(sorok[0].kep_db, 1);
    }

    #[test]
    fn nezetadat_utan_erkezo_indulo_mappak_is_szurnek_1003() -> Result<(), String> {
        // Az éles induló út: a nézet adata előbb érkezik, a mappák utána.
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let mut kezelo = kezelo();
        kezelo.fajltipusok_beallit(vec![Csoport::Png]);
        let mappak = [
            mappa("/keptar/vegyes", &["a.jpg", "b.png"]),
            mappa("/keptar/csak-png", &["c.png"]),
        ];
        let sorok = crate::oldalsav::rendezesi_sorok_mappakbol(&mappak);
        kezelo.alkalmaz_nezet_adat(&app, sorok);
        kezelo.indulo_mappak_ha_nincs_adat(&app, &mappak);
        let sorok = kezelo.modell.lapos_sorok();
        assert_eq!(sorok.len(), 1);
        assert_eq!(sorok[0].kep_db, 1);
        Ok(())
    }
}
