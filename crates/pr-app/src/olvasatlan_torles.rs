//! Az olvasatlan mappajelölés törlése az indexben, háttérszálon (#502).
//!
//! A felület szála nem végez adatbázis-műveletet, és a megnyitás nem várhat az indexre: a
//! mappa megnyitásakor a memóriabeli jelölés azonnal törlődik, az indexbeli törlés ezen a
//! szálon fut, az eredményét pedig esemény hozza vissza. A hiba csak naplóba kerül. Ugyanígy
//! tesz a PicasaPy (`_clear_unread`).

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use pr_index::Index;

use crate::munkasok::Eredmeny;
use crate::{index_sor, naplo, prioritas};

/// A háttérben futó törlések indítója és nyilvántartója.
pub(crate) struct OlvasatlanTorlo {
    index_ut: PathBuf,
    ki: Sender<Eredmeny>,
    fuggoben: usize,
}

impl OlvasatlanTorlo {
    pub(crate) fn uj(index_ut: PathBuf, ki: Sender<Eredmeny>) -> Self {
        Self {
            index_ut,
            ki,
            fuggoben: 0,
        }
    }

    /// Háttérszálon törli a mappa jelölését az indexben; az eredmény `OlvasottraAllitva`
    /// eseményként érkezik vissza.
    pub(crate) fn torol(&mut self, mappa: PathBuf) {
        let index_ut = self.index_ut.clone();
        let ki = self.ki.clone();
        let inditas = std::thread::Builder::new()
            .name("picarust-olvasottra-allitas".to_owned())
            .spawn(move || {
                prioritas::sajat_szal(prioritas::HATTER);
                let eredmeny = olvasottra_allit(&index_ut, &mappa);
                let _ = ki.send(Eredmeny::OlvasottraAllitva(eredmeny));
            });
        match inditas {
            Ok(_) => self.fuggoben += 1,
            Err(hiba) => naplo(&format!(
                "az olvasatlan jelölés törlése nem indult el: {hiba}"
            )),
        }
    }

    /// A háttérszál eredménye: a hiba naplóba kerül, a megnyitás már megtörtént.
    pub(crate) fn kesz(&mut self, eredmeny: &Result<bool, String>) {
        self.fuggoben = self.fuggoben.saturating_sub(1);
        if let Err(hiba) = eredmeny {
            naplo(&format!(
                "az olvasatlan jelölés törlése nem sikerült: {hiba}"
            ));
        }
    }

    /// Hány törlés fut még; a tesztek ezt várják ki.
    #[cfg(test)]
    pub(crate) fn fuggoben(&self) -> usize {
        self.fuggoben
    }
}

/// Az index az albumfrissítéssel és a kereséssel közös sorban dolgozik (`index_sor`).
fn olvasottra_allit(index_ut: &Path, mappa: &Path) -> Result<bool, String> {
    let _sor = index_sor::sorra_var();
    let mut index = Index::megnyit(index_ut).map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(mappa)
        .map_err(|hiba| hiba.to_string())
}
