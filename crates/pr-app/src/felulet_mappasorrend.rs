//! A rács mappablokkjainak sorrendje (#1066): a legutóbbi változtatások módja, különben a
//! hasáb rendezése, a hasáb dátumkulcsával. Itt él az ugyanazon az eseményen érkező
//! feliratmód-választás is.

use std::collections::HashMap;

use pr_index::mappa_rendezes::rendezett_mappa_sorok;

use super::Kezelo;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Mappa;
use crate::AppWindow;

/// A rács mappasorrendjének állapota.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum RacsSorrend {
    /// A bejárás útvonal szerinti sorrendje: rendezést még nem választottak.
    #[default]
    Bejarasi,
    /// Rendezés választása után a képtár változása is ebben a sorrendben érkezik.
    Valasztott,
    /// Betöltés közben választották: a sor kiürülése után rendez.
    SorraVar,
}

/// Igaz a rács mappablokkjait is átrendező menütételekre.
pub(super) fn rendezo_tetel(azonosito: &str) -> bool {
    matches!(
        azonosito,
        "menuFolderSortByChanged"
            | "menuViewSortByDate"
            | "menuViewSortByRecent"
            | "menuViewSortBySize"
            | "menuViewSortByName"
            | "menuViewSortReverse"
    )
}

impl Kezelo {
    /// A feliratmód és a rendezési menütételek közös eseménye: a rendezés a hasáb beállítása
    /// után a rácsot is átrendezi.
    pub(super) fn felirat_vagy_rendezes(&mut self, app: &AppWindow, azonosito: &str) {
        if !rendezo_tetel(azonosito) {
            self.belyegfelirat_mod_beallit(app, azonosito, true);
            return;
        }
        let (allapot, oldalsav) = (&self.allapot, &self.oldalsav_kezelo);
        super::oldalsav_felulet::nezet_menu_valasztas(app, allapot, oldalsav, azonosito);
        self.racs_rendezese(app);
    }

    pub(super) fn belyegfelirat_mod_beallit(
        &mut self,
        app: &AppWindow,
        mod_ertek: &str,
        mentes: bool,
    ) {
        if !self.allapot.borrow_mut().felirat_mod_beallit(mod_ertek) {
            return;
        }
        app.set_belyegfelirat_mod(mod_ertek.into());
        app.set_racs_sor_magassag(self.allapot.borrow().sor_magassag());
        self.modell.ujraepit();
        if mentes {
            if let Some(iro) = &self.oldalsav_kezelo.borrow().iro {
                iro.ment(vec![(
                    crate::belyegfelirat::BEALLITAS_KULCS,
                    TaroltErtek::Szoveg(mod_ertek.to_owned()),
                )]);
            }
        }
    }

    /// A mappákat a rács rendezése szerint teszi sorba. Rendezés választása nélkül, a
    /// legutóbbi változtatások módján kívül a lista a bejárás sorrendjében marad.
    pub(super) fn mappak_racsrendben(&self, mappak: &mut [Mappa]) {
        let oldalsav = self.oldalsav_kezelo.borrow();
        if self.racs_sorrend == RacsSorrend::Bejarasi && !oldalsav.modell.legutobbi_valtoztatasok()
        {
            return;
        }
        let (mod_nev, forditva) = oldalsav.modell.racs_rendezes();
        let helyek: HashMap<String, usize> =
            rendezett_mappa_sorok(&oldalsav.racs_sorok(mappak), mod_nev, forditva)
                .into_iter()
                .enumerate()
                .map(|(hely, sor)| (sor.ut, hely))
                .collect();
        mappak.sort_by_cached_key(|mappa| {
            helyek
                .get(mappa.ut.to_string_lossy().as_ref())
                .copied()
                .unwrap_or(usize::MAX)
        });
    }

    /// Rendezés választása: a teljes képtár az új sorrendbe kerül a rácson.
    fn racs_rendezese(&mut self, app: &AppWindow) {
        // betöltés közben a megosztott mappa folytatása a lista végére fűződne, azaz a mappa
        // kettévágva, két azonos nevű blokkban látszana
        if !self.mappa_sor.is_empty() {
            self.racs_sorrend = RacsSorrend::SorraVar;
            return;
        }
        self.racs_sorrend = RacsSorrend::Valasztott;
        let mut mappak = self.teljes_konyvtar();
        if mappak.is_empty() {
            return;
        }
        self.mappak_racsrendben(&mut mappak);
        self.konyvtarat_cserel(app, &pr_scan::Valtozasok::default(), mappak, None);
    }

    /// A betöltés közben választott rendezés a sor kiürülése után fut le.
    pub(super) fn vart_racs_rendezes(&mut self, app: &AppWindow) {
        if self.racs_sorrend == RacsSorrend::SorraVar && self.mappa_sor.is_empty() {
            self.racs_rendezese(app);
        }
    }
}
