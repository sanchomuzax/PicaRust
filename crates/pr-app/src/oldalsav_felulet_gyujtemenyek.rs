//! A gyűjteménylista megjelenítési beállításainak mentése.

use super::*;

impl OldalsavKezelo {
    pub(super) fn gyujtemeny_csukottsagot_ment(&self) {
        if let Some(iro) = &self.iro {
            iro.ment(vec![(
                KULCS_SAJAT_GYUJTEMENY_CSUKOTT,
                TaroltErtek::Szoveg(self.modell.osszecsukott_gyujtemenyek_mentese()),
            )]);
        }
    }

    pub(super) fn gyujtemeny_sorrendet_ment(&self) {
        if let Some(iro) = &self.iro {
            iro.ment(vec![(
                KULCS_SAJAT_GYUJTEMENY_SORREND,
                TaroltErtek::Szoveg(self.modell.gyujtemeny_sorrend_mentese()),
            )]);
        }
    }
}
