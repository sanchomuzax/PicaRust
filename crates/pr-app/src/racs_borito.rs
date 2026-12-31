//! Mappaborító-jelöltek (legfeljebb 4 kép mappánként, a PicasaPy `FolderCoverProvider` szerint)
//! és a keresési fejlécállapot kezelése.

use std::path::Path;

use pr_scan::fajltipusok::{media_fajta, Fajta};

use crate::munkasok::Foto;
use crate::racsmodell::Allapot;

/// A PicasaPy `BORITO_FOTOK_MAXIMUMA` korlátja: legfeljebb ennyi képből próbál borítót.
pub(crate) const BORITO_JELOLTEK_MAX: usize = 4;

impl Allapot {
    /// A keresési szöveg aktiválása kompakt fejléccel (`SearchGroupHeader`).
    pub(crate) fn szoveges_kereses_beallit(&mut self, aktiv: bool) {
        self.szoveges_kereses = aktiv;
    }

    pub(crate) fn fejlec_magassag(&self) -> f32 {
        if self.szoveges_kereses {
            crate::elrendezes::KERESESI_FEJLEC_MAGASSAG
        } else {
            crate::elrendezes::FEJLEC_MAGASSAG
        }
    }

    pub(crate) fn elso_lathato(&self, gorgetes: f32, kepsor: f32) -> usize {
        crate::elrendezes::elso_lathato_sor_fejleccel(
            gorgetes,
            &self.sorok,
            kepsor,
            self.fejlec_magassag(),
        )
    }

    pub(crate) fn lista_magassag(&self, kepsor: f32) -> f32 {
        crate::elrendezes::sor_teteje_fejleccel(
            &self.sorok,
            self.sorok.len(),
            kepsor,
            self.fejlec_magassag(),
        )
    }

    pub(crate) fn atmeretez_gorgetes(
        &mut self,
        meret: u16,
        oszlop: usize,
        gorgetes: f32,
        lathato: f32,
        uj_sor_magassag: f32,
    ) -> f32 {
        let felso = self.elso_lathato(gorgetes, self.sor_magassag());
        let cel = self.meret_valaszt(meret, oszlop, felso);
        crate::elrendezes::gorgetes_sorhoz_fejleccel(
            &self.sorok,
            cel,
            lathato,
            uj_sor_magassag,
            self.fejlec_magassag(),
        )
    }

    /// A borító-jelöltek a mappa képeiből: a PicasaPy `folder_cover_provider.py` az első négy
    /// képből hagyja ki a videót (az ötödik nem pótolja), a csak videós mappának nincs borítója.
    pub(crate) fn borito_valogatas(fotok: &[Foto]) -> Vec<Foto> {
        fotok
            .iter()
            .take(BORITO_JELOLTEK_MAX)
            .filter(|foto| media_fajta(&foto.ut) != Some(Fajta::Video))
            .cloned()
            .collect()
    }

    /// Egy mappa borító-jelöltjei.
    pub(crate) fn borito_jeloltek(&self, mappa_ut: &Path) -> Vec<Foto> {
        let Some(mappa) = self.mappak.iter().find(|m| m.ut == mappa_ut) else {
            return Vec::new();
        };
        let veg = mappa.tartomany.elso.saturating_add(mappa.tartomany.db);
        let elso = mappa.tartomany.elso.min(self.fotok.len());
        let veg = veg.min(self.fotok.len());
        Self::borito_valogatas(&self.fotok[elso..veg])
    }

    /// Minden képes mappa borító-jelöltjei.
    pub(crate) fn osszes_borito_jelolt(&self) -> Vec<(&Path, Vec<Foto>)> {
        self.mappak
            .iter()
            .filter(|mappa| mappa.tartomany.db > 0)
            .map(|mappa| {
                let veg = mappa
                    .tartomany
                    .elso
                    .saturating_add(mappa.tartomany.db)
                    .min(self.fotok.len());
                let elso = mappa.tartomany.elso.min(veg);
                (
                    mappa.ut.as_path(),
                    Self::borito_valogatas(&self.fotok[elso..veg]),
                )
            })
            .collect()
    }
}
