//! A keresés mappára szűkítése és a zöld sáv szövege (#1115).
//!
//! A PicasaPy `selectFolderKeepSearch` útja: keresés közben a bal hasáb mappájára
//! kattintva a keresőszöveg és a szűrő megmarad, a rács viszont csak a választott
//! mappa találatait mutatja. A hasáb továbbra is minden mappát mutat, így
//! át lehet kattintani egy másik mappába is. Új gépelés vagy törlés a
//! szűkítést is eldobja, ahogy a PicasaPy `search` útja is, a szűrőgomb
//! ki- és bekapcsolása viszont megtartja.
//!
//! A zöld sáv (`filterResultsBar`) a szűrt rács fölött áll:
//! balra a „Vissza az összes megtekintéséhez” gomb, mellette a látható mappák
//! és képek száma és a méretük. A gomb ugyanazt teszi, mint a keresőmező
//! törlőgombja.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{ezres, Gomb, KeresesKezelo};
use crate::felulet::Kezelo;
use crate::racsmodell::Allapot;
use crate::AppWindow;

impl Kezelo {
    /// Mappára kattintás élő keresés közben: a kijelölés elenged, a rács a mappa találataira szűkül.
    pub(in crate::felulet) fn mappara_szukit(&mut self, app: &AppWindow, ut: &str) {
        self.kijeloles.mappa_valtas();
        self.kereses
            .borrow_mut()
            .mappaval_szukit(app, PathBuf::from(ut));
        self.kijeloles_frissites(app);
    }
}

impl KeresesKezelo {
    /// A választott mappára szűkítés aktív keresés közben: a találatok a mappára szűkülnek,
    /// a keresőszöveg marad. A válaszra váró keresésnél a szűkítés a válasz
    /// megérkezésekor lép életbe.
    pub(crate) fn mappaval_szukit(&mut self, app: &AppWindow, mappa: PathBuf) {
        if !self.szuro_aktiv() {
            return; // a keresés a kattintás óta véget ért
        }
        self.szukito_mappa = Some(mappa);
        // függő keresés alatt a kattintás csak feljegyzi a szűkítést: a régi
        // találatok nem szűkülnek, a válasz megérkezésekor lép életbe (#1115)
        if self.valaszra_var {
            return;
        }
        if let Some(utak) = self.utolso_talalatok.clone() {
            self.racsot_szur(app, Some(utak));
            app.set_gorgetes(0.0);
        }
    }

    /// Az új találatok feljegyzése és szűkítése; `None` a teljes képtár, ott a szűkítés is megszűnik.
    pub(super) fn talalatokat_szukit(
        &mut self,
        utak: Option<HashSet<PathBuf>>,
    ) -> Option<HashSet<PathBuf>> {
        if utak.is_none() {
            self.szukito_mappa = None;
        }
        self.utolso_talalatok = utak.clone();
        szukitett(utak, self.szukito_mappa.as_deref())
    }

    /// Mappára szűkítve az összes találat dönt, nem a látható rész.
    pub(super) fn nincs_talalat(&self) -> bool {
        self.kiirt_talalat_db() == 0
    }

    /// A felületre kiírt találatszám: mappára szűkítve is az összes megmutatható találaté.
    pub(super) fn kiirt_talalat_db(&self) -> i32 {
        let allapot = self.allapot.borrow();
        let db = match (&self.szukito_mappa, &self.utolso_talalatok) {
            (Some(_), Some(talalatok)) => allapot.megmutathato_db(talalatok),
            _ => allapot.lathato_db(),
        };
        i32::try_from(db).unwrap_or(i32::MAX)
    }

    /// A szűkítés és a régi találatok eldobása új szövegnél és kilépésnél. A
    /// szűrőgomb kapcsolása nem hívja: az a szűkítést megtartja (#1115).
    pub(super) fn szukites_torlese(&mut self) {
        self.szukito_mappa = None;
        self.utolso_talalatok = None;
    }
}

/// A találatok szűkítése a választott mappára, ha van ilyen. Ha a szűkített
/// mappából elfogy az utolsó találat, vagy találat nélküli mappára kattintanak,
/// a rács üres marad a zöld sávval, nem ugrik vissza az összes találatra
/// (PicasaPy `controller_sync_mixin.py`, #1115).
pub(super) fn szukitett(
    utak: Option<HashSet<PathBuf>>,
    mappa: Option<&Path>,
) -> Option<HashSet<PathBuf>> {
    match (utak, mappa) {
        (Some(utak), Some(mappa)) => Some(
            utak.iter()
                .filter(|ut| ut.parent() == Some(mappa))
                .cloned()
                .collect(),
        ),
        (utak, _) => utak,
    }
}

/// A szűkítés idejét mérő óra. A PicasaPy `selectFolderKeepSearch` útja a
/// keresés indításától a találatok megjelenéséig mér
/// (`search_controller.py`), és a mért értéket írja a sávba. A próbában az óra
/// cserélhető, így a kiírt szám forrása ellenőrizhető.
pub(super) enum Ora {
    Valodi(Instant),
    /// Mérés nélküli nézet, például a másodpéldányok nézete, ahol a PicasaPy is
    /// nulla eltelt időt ad.
    Meretlen,
    #[cfg(test)]
    Hamis(Duration),
}

impl Ora {
    pub(super) fn indit() -> Self {
        Self::Valodi(Instant::now())
    }

    /// A keresés órája; a másodpéldányok nézete nem mér, ahogy a PicasaPy sem.
    pub(super) fn kereseshez(gomb: Option<Gomb>) -> Self {
        if gomb == Some(Gomb::Masodpeldany) {
            Self::Meretlen
        } else {
            Self::indit()
        }
    }

    fn eltelt(&self) -> Duration {
        match self {
            Self::Valodi(kezdet) => kezdet.elapsed(),
            Self::Meretlen => Duration::ZERO,
            #[cfg(test)]
            Self::Hamis(eltelt) => *eltelt,
        }
    }
}

/// A zöld sáv szövege a PicasaPy `filter_status_text` szabálya szerint:
/// a látható mappák és képek száma, a mért eltelt idő és a méretük.
pub(super) fn sav_szoveg(allapot: &Allapot, ora: &Ora) -> String {
    let latszo = allapot
        .fotok
        .iter()
        .enumerate()
        .filter(|&(id, _)| allapot.foto_helye(id).is_some());
    let mut mappak = HashSet::new();
    let (mut db, mut bajt) = (0_usize, 0_u64);
    for (_, foto) in latszo {
        let adat = allapot.felirat_adatok().get(foto.ut.as_os_str());
        db += 1;
        mappak.insert(foto.ut.parent());
        bajt = bajt.saturating_add(adat.map_or(foto.meret, |adat| adat.meret));
    }
    let gb = format!("{:.1}", bajt as f64 / f64::from(1_u32 << 30)).replace('.', ",");
    let ido = format!("{:.3}", ora.eltelt().as_secs_f64()).replace('.', ",");
    format!(
        "{} mappa / {} kép látható ({ido} másodperc) {gb} GB",
        ezres(mappak.len()),
        ezres(db),
    )
}

#[cfg(test)]
mod tesztek {
    use std::sync::Arc;
    use std::time::Duration;

    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    use super::{sav_szoveg, szukitett, Ora};
    use crate::feladat::Sorban;
    use crate::racsmodell::Allapot;

    #[test]
    fn a_sav_kiirt_ideje_a_mert_ertekbol_jon_1115() {
        let allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
        let ora = Ora::Hamis(Duration::from_millis(1234));
        assert_eq!(
            sav_szoveg(&allapot, &ora),
            "0 mappa / 0 kép látható (1,234 másodperc) 0,0 GB"
        );
        let masik = Ora::Hamis(Duration::from_millis(7));
        assert_eq!(
            sav_szoveg(&allapot, &masik),
            "0 mappa / 0 kép látható (0,007 másodperc) 0,0 GB"
        );
    }

    #[test]
    fn a_zart_gyujtemeny_talalatait_a_darabszam_sem_arulja_el_1115() {
        let mappa = |nev: &str| {
            let ut = PathBuf::from("/kepek").join(nev);
            crate::munkasok::Mappa {
                nev: nev.to_owned(),
                fotok: vec![crate::munkasok::Foto {
                    ut: ut.join("tenger.png"),
                    meret: 1,
                    mtime_ns: 1,
                }],
                ut,
            }
        };
        let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
        allapot.hozzaad(mappa("nyitott"), 1);
        allapot.hozzaad(mappa("zart"), 1);
        let utak: HashSet<PathBuf> = allapot.fotok.iter().map(|f| f.ut.clone()).collect();
        assert_eq!(allapot.megmutathato_db(&utak), 2);
        allapot.zart_mappak_beallit([PathBuf::from("/kepek/zart")].into());
        assert_eq!(allapot.megmutathato_db(&utak), 1);
        allapot.szurd(szukitett(
            Some(utak.clone()),
            Some(Path::new("/kepek/nyitott")),
        ));
        assert_eq!(allapot.megmutathato_db(&utak), 1, "a szűkítés módosította");
    }

    #[test]
    fn a_talalat_nelkuli_mappa_ures_racsot_ad_1115() {
        let utak: HashSet<PathBuf> = [PathBuf::from("/kepek/nyaralas/hegy.png")].into();
        // találat nélküli mappára szűkítve a rács üres marad, nem az összes találat jön vissza
        assert_eq!(
            szukitett(Some(utak.clone()), Some(Path::new("/kepek/masik"))),
            Some(HashSet::new())
        );
        // találatos mappára a szűkítés érvényesül
        assert_eq!(
            szukitett(Some(utak.clone()), Some(Path::new("/kepek/nyaralas"))),
            Some(utak)
        );
    }
}
