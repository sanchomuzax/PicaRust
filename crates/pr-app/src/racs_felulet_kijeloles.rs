//! A rács kijelölő parancsai: csillagozottak, minden kép, megfordítás, és az ezek alapjául
//! szolgáló csoport.

use crate::AppWindow;

use super::csoport::{csoport_sorbol, csoport_tartomany, mappa_a_kepnel};
use super::Kezelo;

impl Kezelo {
    /// A fejléc ☆ gombja a PicasaPy `selectStarred()` szerint (paraméter nélkül hívódik): a
    /// csoportot a kijelölés vagy a mostani mappa adja, nem a megnyomott fejléc. Ha a csoportban
    /// nincs csillagos kép, a kijelölés üres lesz, mint a PicasaPyban.
    pub(super) fn csillagozottak_kijelolese(&mut self, app: &AppWindow) {
        let Some(mappa) = self.kijelolesi_csoport(app) else {
            return;
        };
        let idk = self.allapot.borrow().csillagos_idk_csoportban(mappa);
        let van_csillagos = !idk.is_empty();
        self.kijeloles.kijelol_listat(idk);
        if van_csillagos {
            self.valassz_mappat_gorgetes_nelkul(app, mappa);
        }
        self.kijeloles_frissites(app);
    }

    /// A PicasaPy `_currentGroup()` sorrendje: a kurzor csoportja, ennek híján a mostani
    /// (oldalsávban választott) mappa, végül a rács első csoportja.
    pub(super) fn kijelolesi_csoport(&self, app: &AppWindow) -> Option<usize> {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        // szűrés közben a találat nélküli mappa nincs a rácsban, ezért nem lehet célpont
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        self.kijeloles
            .kurzor()
            .and_then(|sor| mappa_a_kepnel(&allapot, sor))
            .or_else(|| aktiv_mappa.filter(a_racsban))
            .or_else(|| (0..allapot.mappak.len()).find(a_racsban))
    }

    pub(super) fn valassz_mappat_gorgetes_nelkul(&self, app: &AppWindow, mappa: usize) {
        let Some(ut) = self.allapot.borrow().mappa_utja(mappa) else {
            return;
        };
        self.oldalsav_kezelo.borrow_mut().kijelol(app, &ut);
    }

    pub(super) fn minden_kijeloles(&mut self, app: &AppWindow) {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        // szűrés közben a találat nélküli mappa nincs a rácsban, ezért nem lehet célpont
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        let mappa_csoportja = |mappa: usize| {
            allapot
                .mappak
                .get(mappa)
                .map(|adat| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
        };
        let csoport = aktiv_mappa
            .filter(a_racsban)
            .and_then(mappa_csoportja)
            .or_else(|| {
                self.kijeloles
                    .kurzor()
                    .and_then(|sor| csoport_sorbol(&allapot, sor))
            })
            .or_else(|| {
                (0..allapot.mappak.len())
                    .find(a_racsban)
                    .and_then(mappa_csoportja)
            });
        self.kijeloles
            .minden_kijeloles(allapot.fotok.len(), csoport);
        drop(allapot);
        self.kijeloles_frissites(app);
    }

    pub(super) fn kijeloles_megforditasa(&mut self, app: &AppWindow) {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        let mappa_csoportja = |mappa: usize| {
            allapot
                .mappak
                .get(mappa)
                .map(|adat| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
        };
        let csoport = aktiv_mappa
            .filter(a_racsban)
            .and_then(mappa_csoportja)
            .or_else(|| {
                self.kijeloles
                    .kurzor()
                    .and_then(|sor| csoport_sorbol(&allapot, sor))
            })
            .or_else(|| {
                (0..allapot.mappak.len())
                    .find(a_racsban)
                    .and_then(mappa_csoportja)
            });
        self.kijeloles
            .megfordit_kijelolest(allapot.fotok.len(), csoport);
        drop(allapot);
        self.kijeloles_frissites(app);
    }
}
