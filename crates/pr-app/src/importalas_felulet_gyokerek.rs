//! A képtárnak szóló gyökerek és a kilépéskor bevárandó import (#777, #942).

use std::path::{Path, PathBuf};

use super::{ImportVarakozas, ImportalasKezelo};

impl ImportalasKezelo {
    /// Az induló beolvasás főgyökere: a célmappa figyelése ehhez a képtárhoz íródik.
    pub(crate) fn gyokeret_beallit(&self, gyoker: &Path) {
        self.belso.borrow_mut().gyoker = gyoker.to_path_buf();
    }

    /// Az importtal felvett külső gyökerek; `uj` megadásakor előbb lecseréli őket.
    pub(crate) fn importalt_gyokerek(&self, uj: Option<Vec<PathBuf>>) -> Vec<PathBuf> {
        let mut belso = self.belso.borrow_mut();
        if let Some(uj) = uj {
            belso.importalt_gyokerek = uj;
        }
        belso.importalt_gyokerek.clone()
    }

    pub(crate) fn kilepo_varakozas(&self) -> ImportVarakozas {
        self.belso.borrow().import_varakozas.clone()
    }
}
