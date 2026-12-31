//! A Mappakezelő mentése és megnyitása utáni nézet-, kijelölés- és görgetésfrissítés (#735).

use super::super::Kezelo;
use crate::felulet::oldalsav_felulet::gorgetes_mappara;
use crate::mappakezelo_felulet::Valtozas;
use crate::munkasok;
use crate::AppWindow;
use std::collections::HashSet;
use std::path::PathBuf;

impl Kezelo {
    /// A Mappakezelő eredményének átvétele: az oldalsáv azonnal követi a beállításokat, a
    /// frissen beolvasott mappák pedig a rácsba is bekerülnek.
    pub(crate) fn mappakezelo_valtozas(&mut self, app: &AppWindow, valtozas: Valtozas) {
        match valtozas {
            Valtozas::Betoltve(figyelt, kizart, befoglalo) => {
                let valtozott = self
                    .oldalsav_kezelo
                    .borrow_mut()
                    .mappakezelo_betoltes_atvetele(app, figyelt, kizart, befoglalo);
                self.indits_kizaras_frissitest(valtozott);
            }
            Valtozas::Beallitasok(figyelt, kizart, befoglalo) => {
                self.mappakezelo_ok_utan(app, figyelt, kizart, befoglalo);
            }
            Valtozas::BeolvasottMappak(mut mappak) => {
                // a visszavett szülő beolvasása a már látható almappáit is hozza (#662)
                let ismert: HashSet<PathBuf> = self
                    .sorban_allokkal(self.teljes_konyvtar())
                    .into_iter()
                    .map(|m| m.ut)
                    .collect();
                mappak.retain(|mappa| !ismert.contains(&mappa.ut));
                self.oldalsav_kezelo
                    .borrow_mut()
                    .hozzaad_mappak(app, &mappak);
                self.mappakat_racsba_vesz(app, mappak, false);
                self.mappakezelo_gorgetes_frissites(app);
            }
        }
    }

    fn mappakezelo_ok_utan(
        &mut self,
        app: &AppWindow,
        figyelt: Vec<String>,
        kizart: Vec<String>,
        befoglalo: Vec<String>,
    ) {
        let (valtozott, elengedte, kivett, ures_kijeloles, album_aktiv) = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            let (valtozott, elengedte, kivett) =
                oldalsav.mappakezelo_beallitas_atvetele(figyelt, kizart, befoglalo);
            (
                valtozott,
                elengedte,
                kivett,
                oldalsav.modell.aktiv_ut().is_none(),
                oldalsav.albumok.aktiv_e(),
            )
        };
        if elengedte {
            self.mappanezetbe_vissza(app);
        }
        let szuro_aktiv = self.kereses.borrow().szuro_aktiv();
        let visszaallit = elengedte || (ures_kijeloles && !album_aktiv && !szuro_aktiv);
        if visszaallit {
            let cel = self
                .oldalsav_kezelo
                .borrow_mut()
                .mappakezelo_utan_visszaallit(app, &kivett);
            if let Some((cel, cel_kepes)) = cel {
                gorgetes_mappara(app, &self.allapot, &cel);
                let var_kizaras = valtozott && self.gyorstar.is_some();
                let var_racs = cel_kepes && self.allapot.borrow().mappa_index_ut(&cel).is_none();
                let kivett_a_racsban = {
                    let a = self.allapot.borrow();
                    (0..a.mappak.len())
                        .filter_map(|i| a.mappa_ut(i))
                        .any(|ut| kivett.iter().any(|g| ut.starts_with(g)))
                };
                if var_kizaras || var_racs || kivett_a_racsban {
                    self.oldalsav_kezelo
                        .borrow_mut()
                        .mappakezelo_gorgetest_jegyez(cel, var_kizaras);
                }
            }
        } else {
            self.oldalsav_kezelo.borrow().szinkronizal(app);
        }
        self.indits_kizaras_frissitest(valtozott);
    }

    fn indits_kizaras_frissitest(&self, valtozott: bool) {
        if valtozott && self.gyorstar.is_some() {
            let (kizart, befoglalo) = {
                let oldalsav = self.oldalsav_kezelo.borrow();
                (
                    oldalsav.kizart_gyokerek.clone(),
                    oldalsav.befoglalo_gyokerek.clone(),
                )
            };
            let mappak = self.teljes_konyvtar();
            munkasok::picasa::indit_kizaras_utani_frissites(
                mappak,
                kizart,
                befoglalo,
                self.eredmeny_ki.clone(),
            );
        }
    }

    fn mappanezetbe_vissza(&mut self, app: &AppWindow) {
        let album_volt = {
            let mut ok = self.oldalsav_kezelo.borrow_mut();
            let mut a = self.allapot.borrow_mut();
            ok.albumok
                .vissza_konyvtarba(app, &mut a, &mut self.kijeloles, &self.modell)
        };
        if album_volt {
            self.kijeloles_kozzetetele(app);
        }
        self.kereses.borrow_mut().kilepes_gorgetes_nelkul(app);
    }

    pub(super) fn mappakezelo_gorgetes_frissites(&self, app: &AppWindow) {
        let gorget = self
            .oldalsav_kezelo
            .borrow_mut()
            .mappakezelo_gorgetes_atvetele(&self.allapot.borrow());
        if let Some(ut) = gorget {
            gorgetes_mappara(app, &self.allapot, &ut);
            crate::felulet::oldalsav_felulet::aktiv_sorhoz_gorget(app);
        }
    }
}
