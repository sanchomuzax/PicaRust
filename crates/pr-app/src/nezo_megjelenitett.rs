//! Amit a rendes néző épp mutat (#965): a szerkesztő legutóbbi előnézetkérésének lánca és
//! vágása. A nagyított nézet teljes felbontású képe és az 1:1 arány ebből készül, ezért a még
//! ki nem írt módosítás is látszik. A felület szálán él, mint a beégetett felirat állapota.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use crate::szerkeszto_vagas::rect64_dekodol;

#[derive(Clone, PartialEq)]
pub(crate) struct Megjelenitett {
    pub(crate) id: usize,
    /// A forrásfájl: a sorszám a mappa változásakor eltolódik, az út nem.
    pub(crate) ut: Option<PathBuf>,
    pub(crate) lanc: String,
    pub(crate) crop: Option<String>,
    /// A fájl teljes mérete, vágás előtt.
    pub(crate) forras_meret: (u32, u32),
}

thread_local! {
    static UTOLSO: RefCell<Option<Megjelenitett>> = const { RefCell::new(None) };
}

pub(crate) fn feljegyez(uj: Megjelenitett) {
    UTOLSO.with(|utolso| *utolso.borrow_mut() = Some(uj));
}

/// Képnyitáskor: az előző betöltés tartalma nem vonatkozik az újra.
pub(crate) fn torol() {
    UTOLSO.with(|utolso| *utolso.borrow_mut() = None);
}

/// A megadott kép legutóbb kért tartalma. Megnyitáskor a tár ürül, ezért a sorszám vagy az
/// út egyezése elég.
pub(crate) fn utolso(id: usize, ut: &Path) -> Option<Megjelenitett> {
    UTOLSO.with(|utolso| {
        utolso
            .borrow()
            .clone()
            .filter(|m| m.id == id || m.ut.as_deref() == Some(ut))
    })
}

/// A nézett képet átnevezték: ugyanaz a tartalom, más sorszámmal és úton.
pub(crate) fn atnevez(id: usize, ut: &Path) {
    UTOLSO.with(|utolso| {
        let uj = utolso.borrow().clone().map(|m| Megjelenitett {
            id,
            ut: Some(ut.to_path_buf()),
            ..m
        });
        *utolso.borrow_mut() = uj;
    });
}

thread_local! {
    static FAJL_VALTOZAT: Cell<u64> = const { Cell::new(0) };
}

/// A nézett kép fájlja megváltozott a lemezen: a belőle dekódolt kép elavult.
pub(crate) fn fajl_valtozott() {
    FAJL_VALTOZAT.with(|valtozat| valtozat.set(valtozat.get().wrapping_add(1)));
}

pub(crate) fn fajl_valtozat() -> u64 {
    FAJL_VALTOZAT.with(Cell::get)
}

impl Megjelenitett {
    /// A vágás utáni méret, dekódolás nélkül.
    pub(crate) fn vagott_meret(&self) -> (u32, u32) {
        let vag = pr_render::vagas::tenyleges_lepesek(&self.lanc, self.crop.as_deref())
            .iter()
            .any(|lepes| lepes.nev == "crop64");
        let keret = self
            .crop
            .as_deref()
            .filter(|_| vag)
            .and_then(rect64_dekodol);
        let (szel, mag) = self.forras_meret;
        let oldal = |hossz: u32, arany: f64| (f64::from(hossz) * arany).round().max(1.0) as u32;
        keret.map_or((szel, mag), |keret| {
            (oldal(szel, keret.szelesseg()), oldal(mag, keret.magassag()))
        })
    }
}
