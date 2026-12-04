//! A régóta tartott elemek: a spec 13. darabszám-szabálya és a 4.2 felkínált ürítése.
//!
//! „Régóta tartott” az, ami már a növekedés előtt is bent volt (spec 13.). A modell
//! ezen a fel nem használt (nem kizárt) és már a megelőző pillanatfelvételkor is
//! megtartott elemet érti; a rács kijelölésének tükre sosem régi.

use super::*;

/// A függő 4.2 kérdés.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct RegiKerdes {
    /// Az ennél kevesebb pillanatfelvétel óta tartott elemek számítanak réginek.
    hatar: u32,
    /// A tartalom a kérdés pillanatában.
    pub(super) tartalom: TalcaTartalom,
}

impl TalcaElem {
    fn regi(&self, hatar: u32) -> bool {
        !self.felhasznalt && self.megtartva_ota.is_some_and(|ota| ota < hatar)
    }
}

impl KepTalca {
    /// A spec 13. darabszám-feltétele: nőtt-e a nem kizárt elemek száma.
    pub fn regi_elemek_uritesi_kerdes_kell(&self) -> bool {
        self.fel_nem_hasznalt_db() > self.megjegyzett_db
    }

    /// Pillanatfelvétel (spec 13., `0x005727e0`): megjegyzi a darabszámot, és az eddig
    /// megtartott elemek ettől fogva réginek számítanak.
    pub fn megjegyzett_darab_frissit(&mut self) {
        self.megjegyzett_db = self.fel_nem_hasznalt_db();
        self.pillanatfelvetelek = self.pillanatfelvetelek.saturating_add(1);
    }

    /// Kiértékeli a darabszám-feltételt, és a küszöböt mindkét ágon frissíti
    /// (`0x00571f97`).
    pub fn regi_elemek_uritese_ellenorzes(&mut self) -> bool {
        let nott = self.regi_elemek_uritesi_kerdes_kell();
        self.megjegyzett_darab_frissit();
        nott
    }

    /// Igaz, ha a régi elemek ürítése válaszra vár (spec 4.2).
    pub fn regi_elemek_urites_fuggoben(&self) -> bool {
        self.regi_kerdes.is_some()
    }

    /// Felteszi a 4.2 kérdést, ha a szám nőtt, és van mit felkínálni. A bináris egy
    /// második számlálót is néz (`0x00716d10`, nullánál nem kérdez, `0x00571ef8`),
    /// ennek a jelentése nincs azonosítva.
    pub(super) fn regi_elemek_kerdese(&mut self) -> bool {
        let hatar = self.pillanatfelvetelek;
        let tartalom = &self.tartalom;
        let van_regi = tartalom
            .elemek
            .iter()
            .chain(&tartalom.eltunt)
            .any(|elem| elem.regi(hatar));
        if !(self.regi_elemek_uritese_ellenorzes() && van_regi) {
            return false;
        }
        self.regi_kerdes = Some(RegiKerdes {
            hatar,
            tartalom: self.tartalom.clone(),
        });
        true
    }

    /// A 4.2 „Törlés a tálcáról” ága: a régi elemek (a szellemelemek is) kikerülnek, a
    /// növekedéssel érkezettek maradnak. Függő kérdés nélkül `None`.
    pub(super) fn regi_elemek_uritese(&mut self) -> Option<Vec<PathBuf>> {
        let hatar = self.regi_kerdes.take()?.hatar;
        let mut eltavolitottak = Vec::new();
        for lista in [&mut self.tartalom.elemek, &mut self.tartalom.eltunt] {
            lista.retain(|elem| {
                if elem.regi(hatar) {
                    eltavolitottak.push(elem.ut.clone());
                }
                !elem.regi(hatar)
            });
        }
        self.elavult_kerdesek_elvetese();
        Some(eltavolitottak)
    }

    /// A 4.2 „Törlés mellőzése” ága. Igaz, ha volt függő kérdés.
    pub(super) fn regi_elemek_mellozese(&mut self) -> bool {
        self.regi_kerdes.take().is_some()
    }
}
