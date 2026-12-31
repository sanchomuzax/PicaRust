//! A vetítő képeinek kérése és átvétele; a dekódolás háttérszálon fut (#403, #724).

use super::DiavetitesKezelo;
use crate::diavetites::{cimkartya_szurkitve, forgatott_pixelek};
use crate::munkasok;
use crate::racsmodell::kep_slintbe;
use crate::AppWindow;
use pr_thumbs::belyegkep::Pixelek;
use slint::Image;
use std::path::{Path, PathBuf};

/// Ennyi nagy felbontású kép marad a vetítő memóriájában.
const MAX_DIA_GYORSTAR: usize = 16;

impl DiavetitesKezelo {
    /// A háttérszálról megérkezett teljes felbontású kép átvétele. Csak a nyitott, aktuális
    /// vetítés képe kerül a tárba, a korábbi vetítésé elavult lehet (#724).
    pub(crate) fn kep_erkezett(
        &mut self,
        app: &AppWindow,
        ut: &Path,
        generacio: u64,
        kep: Option<Pixelek>,
    ) {
        if !self.modell.nyitva() || generacio != self.generacio {
            return;
        }
        let korszak = self.iro.korszak(ut);
        if self.kert.remove(ut).is_some_and(|kert| kert != korszak) {
            // a kérés óta forgatás indult: ami látszik és kérhető, újra kérjük (#987)
            self.aktualis_kep_frissit(app);
            return;
        }
        if let Some(pixelek) = kep {
            self.kiadott.elavult(ut);
            if !self.kepek.contains_key(ut) {
                self.kep_sorrend.push_back(ut.to_path_buf());
            }
            self.kepek.insert(ut.to_path_buf(), pixelek);
            while self.kep_sorrend.len() > MAX_DIA_GYORSTAR {
                if let Some(regi) = self.kep_sorrend.pop_front() {
                    self.kepek.remove(&regi);
                }
            }
        } else {
            self.hibas.insert(ut.to_path_buf());
        }
        if self.modell.aktualis_dia().is_some_and(|d| d.ut == ut) {
            self.aktualis_kep_frissit(app);
        }
    }

    /// Egy képet egyszerre egyszer kérünk, a sikertelent pedig nem kérjük újra. Függő
    /// forgatásírás alatt a kép nem kérhető: a lemez állapota még nem végleges (#987).
    pub(super) fn kepet_ker(&mut self, ut: &Path) {
        if self.hibas.contains(ut) || self.kert.contains_key(ut) || self.iro.forgatas_fuggoben(ut) {
            return;
        }
        self.kert.insert(ut.to_path_buf(), self.iro.korszak(ut));
        munkasok::diavetites_kep(ut.to_path_buf(), self.generacio, self.eredmeny_ki.clone());
    }

    pub(super) fn kovetkezo_ut(&self) -> Option<PathBuf> {
        let most = self.modell.aktualis_index()?;
        let kov = self.modell.kovetkezo_index(most, 1)?;
        self.modell.diak_ut(kov).map(PathBuf::from)
    }

    pub(super) fn elobetolt(&mut self) {
        let Some(ut) = self.kovetkezo_ut() else {
            return;
        };
        if !self.kepek.contains_key(&ut) {
            self.kepet_ker(&ut);
        }
    }

    /// Az Időrend-vetítés első, szürke címkártyájának képe.
    pub(super) fn cimkartya_kep(&self, elozo_kep: &Image) -> Image {
        if let Some(pix) = self.modell.aktualis_dia().and_then(|d| {
            self.kepek
                .get(&d.ut)
                .map(|p| forgatott_pixelek(p, d.forgatas))
        }) {
            return kep_slintbe(&cimkartya_szurkitve(&pix));
        }
        if let Some(rgb) = elozo_kep.to_rgb8() {
            let pix = Pixelek {
                szel: rgb.width(),
                mag: rgb.height(),
                rgb: rgb.as_bytes().to_vec(),
            };
            return kep_slintbe(&cimkartya_szurkitve(&pix));
        }
        elozo_kep.clone()
    }
}
