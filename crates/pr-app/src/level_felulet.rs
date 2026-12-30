//! Az E-mail küldés felületi oldala (#983): mit küldünk, 20 kép fölött a kérdés, és a
//! háttérszál. A felület szála lemezt nem érint és képet nem dekódol.

use std::cell::RefCell;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;

use slint::ComponentHandle;

use super::super::{FeluletiEsemeny, Kezelo};
use crate::felulet_generalt::KeptalcaAllapot;
use crate::keptalca::felulet::{talca_megtartott_utak, talca_utak, TalcaEsemeny};
use crate::level::{Nezet, ELKESZITES, MEGEROSITES_HATAR};
use crate::{AppWindow, HibasavAllapot};

#[derive(Default)]
struct Kuldes {
    /// A 20 fölötti kérdés idejére eltett képek: azok mennek, amelyekre a kérdés szólt.
    kerdesben: Option<Vec<PathBuf>>,
    folyamatban: bool,
}

thread_local! {
    static KULDES: RefCell<Kuldes> = RefCell::new(Kuldes::default());
}

impl Kezelo {
    /// A tálca gombja, a Fájl menü és a Ctrl+E közös útja.
    pub(in crate::felulet) fn level_kerve(&mut self, app: &AppWindow) {
        let foglalt = KULDES.with(|kuldes| {
            let kuldes = kuldes.borrow();
            kuldes.folyamatban || kuldes.kerdesben.is_some()
        });
        if foglalt {
            return;
        }
        let utak = self.level_utak(app);
        if utak.is_empty() {
            return;
        }
        if utak.len() > MEGEROSITES_HATAR {
            let darab = i32::try_from(utak.len()).unwrap_or(i32::MAX);
            KULDES.with(|kuldes| kuldes.borrow_mut().kerdesben = Some(utak));
            app.global::<KeptalcaAllapot>().set_level_kerdes(darab);
            return;
        }
        self.level_kuldes(app, utak);
    }

    /// A 20 fölötti kérdés válasza; Mégsénél semmi nem készül és semmi nem indul.
    pub(in crate::felulet) fn level_valasz(&mut self, app: &AppWindow, igen: bool) {
        app.global::<KeptalcaAllapot>().set_level_kerdes(0);
        let utak = KULDES.with(|kuldes| kuldes.borrow_mut().kerdesben.take());
        if let (true, Some(utak)) = (igen, utak) {
            self.level_kuldes(app, utak);
        }
    }

    pub(in crate::felulet) fn level_kesz(&mut self, app: &AppWindow, eredmeny: Result<(), String>) {
        KULDES.with(|kuldes| kuldes.borrow_mut().folyamatban = false);
        let sav = app.global::<HibasavAllapot>();
        if sav.get_ertesites_szoveg().as_str() == ELKESZITES {
            sav.set_ertesites_szoveg("".into());
        }
        if sav.get_szoveg().as_str() == ELKESZITES {
            sav.set_szoveg("".into());
        }
        if let Err(hiba) = eredmeny {
            sav.set_szoveg(hiba.into());
        }
    }

    fn level_utak(&self, app: &AppWindow) -> Vec<PathBuf> {
        let nezo_nyitva = app.get_nezo_nyitva();
        let (nezet, van_celkep, van_kijeloles) = {
            let allapot = self.allapot.borrow();
            if nezo_nyitva {
                let nezett = allapot.nezo_celkep_ut();
                let van = nezett.is_some();
                (Nezet::Nezo { nezett }, van, false)
            } else {
                let kijelolt = allapot.kijelolt_utak();
                let van = !kijelolt.is_empty();
                (Nezet::Racs { kijelolt }, false, van)
            }
        };
        if !crate::level::engedelyezett(nezo_nyitva, van_celkep, van_kijeloles) {
            return Vec::new();
        }
        crate::level::kuldendo_utak(talca_utak(), talca_megtartott_utak(), nezet)
    }

    fn level_kuldes(&mut self, app: &AppWindow, utak: Vec<PathBuf>) {
        KULDES.with(|kuldes| kuldes.borrow_mut().folyamatban = true);
        // a sáv a `szoveg`-től látszik, az `ertesites-szoveg` csak a színét adja
        let sav = app.global::<HibasavAllapot>();
        sav.set_ertesites_szoveg(ELKESZITES.into());
        sav.set_szoveg(ELKESZITES.into());
        let ki = self.felulet_ki.clone();
        let gyorstar = self.gyorstar.clone();
        let indito = crate::level::indito();
        std::thread::spawn(move || {
            // pánik esetén is jöjjön válasz, különben a küldés örökre foglalt maradna
            let eredmeny = std::panic::catch_unwind(AssertUnwindSafe(|| {
                crate::level::elkuld(indito.as_ref(), utak, gyorstar.as_deref())
            }))
            .unwrap_or_else(|_| Err("Az e-mail küldése váratlanul megszakadt.".to_owned()));
            if ki
                .send(FeluletiEsemeny::Talca(TalcaEsemeny::LevelKesz(eredmeny)))
                .is_err()
            {
                crate::naplo("e-mail küldés: a felület már bezárult");
            }
        });
    }
}
