//! A rács mappablokkjainak sorrendje (#1066, #1112): a legutóbbi változtatások módja,
//! különben a hasáb rendezése, a hasáb dátumkulcsával, induláskor is, ahogy a PicasaPy
//! `_feed_records`. Itt él az ugyanazon az eseményen érkező feliratmód-választás is.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pr_index::mappa_rendezes::{rendezett_mappa_sorok, MappaRendezesiSor};

use super::{Kezelo, UtemezettMappa, MAX_KEPENKENTI_UTEM};
use crate::elrendezes::{self, SorTipus};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Mappa;
use crate::AppWindow;

/// A rács mappasorrendjének állapota.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) enum RacsSorrend {
    /// A rács a rendezés sorrendjében áll, a betöltés sora is abban érkezik.
    #[default]
    Rendben,
    /// Betöltés közben változott a sorrend: a sor kiürülése után rendez. A horgony a rács
    /// tetején látott mappa, amely a tényleges átrendezés után áll vissza a helyére, mellette
    /// a jegyzés idején látott görgetés és jelző: ha a felhasználó közben görget, a régi
    /// horgony elvész (#1112).
    SorraVar(Option<(PathBuf, f32, f32, bool)>),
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
        super::oldalsav_felulet::nezet_menu_valasztas(
            app,
            allapot,
            oldalsav,
            &self.felulet_ki,
            azonosito,
        );
        // új rendezés választásakor a betöltés végéig váró régi horgony elvész (#1112)
        if matches!(self.racs_sorrend, RacsSorrend::SorraVar(_)) {
            self.racs_sorrend = RacsSorrend::SorraVar(None);
        }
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

    /// A mappákat a rács rendezése szerint teszi sorba.
    pub(super) fn mappak_racsrendben(&self, mappak: &mut [Mappa]) {
        let oldalsav = self.oldalsav_kezelo.borrow();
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

    /// A teljes képtár a rendezés szerinti sorrendbe kerül a rácson, ha még nem abban áll.
    fn racs_rendezese(&mut self, app: &AppWindow) {
        // betöltés közben a megosztott mappa folytatása a lista végére fűződne, azaz a mappa
        // kettévágva, két azonos nevű blokkban látszana
        if !self.mappa_sor.is_empty() {
            self.racs_rendezest_ker();
            return;
        }
        let horgony = match std::mem::replace(&mut self.racs_sorrend, RacsSorrend::Rendben) {
            // a felhasználó közben görgetett: a régi horgony nem viheti vissza a nézetet
            RacsSorrend::SorraVar(Some((ut, eltolas, gorgetes, jelzo)))
                if (app.get_gorgetes() - gorgetes).abs() <= 0.5
                    && (jelzo || !app.get_racs_felhasznalo_gorgetett()) =>
            {
                Some((ut, eltolas))
            }
            _ => None,
        };
        let mut mappak = self.teljes_konyvtar();
        let elotte: Vec<_> = mappak.iter().map(|mappa| mappa.ut.clone()).collect();
        self.mappak_racsrendben(&mut mappak);
        if !mappak.iter().map(|mappa| &mappa.ut).eq(&elotte) {
            self.racsot_atrendez(app, mappak);
        }
        if let Some((ut, eltolas)) = horgony {
            self.felso_mappa_vissza(app, &ut, eltolas);
        }
    }

    /// A betöltés sorának kiürülése után rendezést kér, a már jegyzett horgonyt megtartva.
    pub(super) fn racs_rendezest_ker(&mut self) {
        if !matches!(self.racs_sorrend, RacsSorrend::SorraVar(_)) {
            self.racs_sorrend = RacsSorrend::SorraVar(None);
        }
    }

    /// Rendezés horgonnyal: betöltés közben a horgony a tényleges átrendezés előtt vár, különben
    /// a régi sorrendre állna vissza, és a későbbi rendezés horgony nélkül futna (#1112).
    fn racs_rendezese_horgonnyal(&mut self, app: &AppWindow, horgony: Option<(PathBuf, f32)>) {
        if self.mappa_sor.is_empty() {
            self.racs_rendezese(app);
            if let Some((ut, eltolas)) = horgony {
                self.felso_mappa_vissza(app, &ut, eltolas);
            }
        } else {
            let regi = match &self.racs_sorrend {
                RacsSorrend::SorraVar(regi) => regi.clone(),
                RacsSorrend::Rendben => None,
            };
            let horgony = horgony.map(|(ut, eltolas)| {
                (
                    ut,
                    eltolas,
                    app.get_gorgetes(),
                    app.get_racs_felhasznalo_gorgetett(),
                )
            });
            self.racs_sorrend = RacsSorrend::SorraVar(horgony.or(regi));
        }
    }

    /// A futás közben felvett mappák a rendezés szerinti helyükre kerülnek. Betöltés közben a
    /// sor végére állnak, hogy a félig betöltött mappa ne váljon ketté. A gyorsnézőből felvett
    /// nagy mappa darabolva töltődik (#1112): a betöltés sorába kerül, ütemenként legfeljebb
    /// egy adag kép érkezik, a rendezés a sor kiürülése után áll helyre.
    pub(super) fn mappakat_racsba_vesz(
        &mut self,
        app: &AppWindow,
        mappak: Vec<Mappa>,
        darabolva: bool,
    ) {
        if mappak.is_empty() {
            return;
        }
        let kep_db: usize = mappak.iter().map(|mappa| mappa.fotok.len()).sum();
        let utemezett = mappak.into_iter().map(UtemezettMappa::uj);
        if self.mappa_sor.is_empty() && !(darabolva && kep_db > MAX_KEPENKENTI_UTEM) {
            self.felvesz(app, utemezett.collect());
            self.racs_rendezese(app);
        } else {
            self.mappa_sor.extend(utemezett);
            self.racs_rendezest_ker();
        }
    }

    /// A figyelő indexfrissítése utáni mappadátumok: a hasáb és a rács az új dátum szerint áll.
    /// A rács tetején látott mappa a helyén marad: a most megjelent mappa a fájlideje szerint
    /// kerülhet be, és a felvétel dátuma csak ezután viszi a végleges helyére.
    pub(super) fn mappadatumok_erkeztek(&mut self, app: &AppWindow, sorok: &[MappaRendezesiSor]) {
        let valtozott = self
            .oldalsav_kezelo
            .borrow_mut()
            .datumokat_atvesz(app, sorok);
        if !valtozott {
            return;
        }
        let horgony = self.felso_mappa(app);
        self.racs_rendezese_horgonnyal(app, horgony);
    }

    /// A rács tetején álló mappa útja és a fejlécétől mért görgetés. A lista legtetején csak a
    /// program által mutatott aktív mappát követjük, különben a nézet a tetején marad.
    fn felso_mappa(&self, app: &AppWindow) -> Option<(PathBuf, f32)> {
        let allapot = self.allapot.borrow();
        let (magassag, fejlec) = (allapot.sor_magassag(), allapot.fejlec_magassag());
        let gorgetes = app.get_gorgetes();
        let elso =
            elrendezes::elso_lathato_sor_fejleccel(gorgetes, &allapot.sorok, magassag, fejlec);
        let mappa = allapot
            .sorok
            .get(..=elso)?
            .iter()
            .rev()
            .find_map(|sor| match sor {
                SorTipus::Fejlec { mappa } => Some(*mappa),
                SorTipus::Kepek { .. } => None,
            })?;
        let ut = allapot.mappa_ut(mappa)?;
        let aktiv = self.oldalsav_kezelo.borrow().modell.aktiv_ut() == ut.to_str();
        if gorgetes >= 0.0 && (!aktiv || app.get_racs_felhasznalo_gorgetett()) {
            return None;
        }
        let sor = elrendezes::mappa_sora(&allapot.sorok, mappa)?;
        let eltolas =
            gorgetes + elrendezes::sor_teteje_fejleccel(&allapot.sorok, sor, magassag, fejlec);
        Some((ut, eltolas))
    }

    /// A megjegyzett mappát az átrendezett rácsban ugyanoda görgeti.
    fn felso_mappa_vissza(&self, app: &AppWindow, ut: &Path, eltolas: f32) {
        let allapot = self.allapot.borrow();
        let (magassag, fejlec) = (allapot.sor_magassag(), allapot.fejlec_magassag());
        let sor = ut
            .to_str()
            .and_then(|ut| allapot.mappa_index_ut(ut))
            .and_then(|mappa| elrendezes::mappa_sora(&allapot.sorok, mappa));
        if let Some(sor) = sor {
            let lista_vege = elrendezes::sor_teteje_fejleccel(
                &allapot.sorok,
                allapot.sorok.len(),
                magassag,
                fejlec,
            ) - app.get_racs_magassag();
            let gorgetes =
                eltolas - elrendezes::sor_teteje_fejleccel(&allapot.sorok, sor, magassag, fejlec);
            app.set_gorgetes(gorgetes.max(-lista_vege.max(0.0)).min(0.0));
        }
    }

    /// Az index friss mappasorai: a hasáb és a rács is az új dátum szerint áll (#1112). A
    /// Mappa tulajdonságok ablakában átírt dátum és az időbélyeg átírása is ezen az úton érkezik.
    pub(in crate::felulet) fn nezet_adat_es_racs(
        &mut self,
        app: &AppWindow,
        sorok: Vec<MappaRendezesiSor>,
    ) {
        let horgony = self.felso_mappa(app);
        self.oldalsav_kezelo
            .borrow_mut()
            .alkalmaz_nezet_adat(app, sorok);
        self.racs_rendezese_horgonnyal(app, horgony);
    }

    /// A betöltés közben választott rendezés a sor kiürülése után fut le, a jegyzett
    /// horgonnyal együtt.
    pub(super) fn vart_racs_rendezes(&mut self, app: &AppWindow) {
        if matches!(self.racs_sorrend, RacsSorrend::SorraVar(_)) && self.mappa_sor.is_empty() {
            self.racs_rendezese(app);
        }
    }
}
