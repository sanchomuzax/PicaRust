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

/// A megadott kép legutóbb kért tartalma. A sorszám a mappa változásakor másik képre
/// kerülhet, ezért ismert útnál csak az út egyezése számít: a sorszámra lépő kép nem
/// kaphatja meg az előző kép láncát, vágását és méretét. Sorszám csak út nélkül dönt.
pub(crate) fn utolso(id: usize, ut: &Path) -> Option<Megjelenitett> {
    UTOLSO.with(|utolso| {
        utolso.borrow().clone().filter(|m| match &m.ut {
            Some(m_ut) => m_ut == ut,
            None => m.id == id,
        })
    })
}

/// A nézett képet átnevezték: ugyanaz a tartalom, más sorszámmal és úton. Csak akkor
/// ír át, ha a tárolt tétel útja a régi név: másik kép tartalma nem kaphatja meg az
/// új nevet, és út nélküli tétel sem írható át bizonyíték nélkül.
pub(crate) fn atnevez(id: usize, regi_ut: &Path, uj_ut: &Path) {
    UTOLSO.with(|utolso| {
        let uj = utolso.borrow().clone().map(|m| {
            if m.ut.as_deref() == Some(regi_ut) {
                Megjelenitett {
                    id,
                    ut: Some(uj_ut.to_path_buf()),
                    ..m
                }
            } else {
                m
            }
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

#[cfg(test)]
mod tesztek {
    use std::path::Path;

    use super::{atnevez, feljegyez, torol, utolso, Megjelenitett};

    fn tartalom(id: usize, ut: Option<&str>) -> Megjelenitett {
        Megjelenitett {
            id,
            ut: ut.map(Into::into),
            lanc: "fill=1".to_owned(),
            crop: None,
            forras_meret: (2400, 1600),
        }
    }

    #[test]
    fn sorszamvaltas_utan_masik_kep_nem_kapja_meg_a_tartalmat() -> Result<(), String> {
        torol();
        feljegyez(tartalom(0, Some("album/a.png")));
        // a kép sorszáma eltolódott, az útja ugyanaz: a tartalom az övé marad
        let eltolt = utolso(1, Path::new("album/a.png"))
            .ok_or_else(|| "eltolt sorszámmal is megvan a tartalom".to_owned())?;
        assert_eq!(eltolt.lanc, "fill=1");
        // a régi sorszámra másik kép lépett: az előző kép tartalma nem az övé
        assert!(
            utolso(0, Path::new("album/b.png")).is_none(),
            "a sorszámra lépő kép nem kapja meg az előző tartalmát"
        );
        torol();
        Ok(())
    }

    #[test]
    fn atnevezes_csak_a_regi_utnal_ir_at() -> Result<(), String> {
        torol();
        feljegyez(tartalom(0, Some("album/a.png")));
        // másik kép átnevezése nem írja át a tárolt tételt
        atnevez(0, Path::new("album/b.png"), Path::new("album/c.png"));
        assert!(
            utolso(0, Path::new("album/a.png")).is_some(),
            "a tárolt tétel a régi útján marad"
        );
        assert!(
            utolso(0, Path::new("album/c.png")).is_none(),
            "másik kép tartalma nem kapja meg az új nevet"
        );
        // a saját régi útnál átír, az új sorszámmal és úttal
        atnevez(2, Path::new("album/a.png"), Path::new("album/c.png"));
        let atirt = utolso(2, Path::new("album/c.png"))
            .ok_or_else(|| "átnevezés után az új úton megvan a tartalom".to_owned())?;
        assert_eq!(atirt.id, 2);
        assert_eq!(atirt.lanc, "fill=1");
        // út nélküli tételt az átnevezés nem ír át
        feljegyez(tartalom(1, None));
        atnevez(1, Path::new("album/a.png"), Path::new("album/d.png"));
        assert!(
            utolso(9, Path::new("album/d.png")).is_none(),
            "az út nélküli tétel nem kapja meg az új nevet"
        );
        torol();
        Ok(())
    }

    #[test]
    fn ut_nelkul_a_sorszam_dont() -> Result<(), String> {
        torol();
        feljegyez(tartalom(2, None));
        assert!(utolso(2, Path::new("album/a.png")).is_some());
        assert!(utolso(3, Path::new("album/a.png")).is_none());
        torol();
        Ok(())
    }
}
