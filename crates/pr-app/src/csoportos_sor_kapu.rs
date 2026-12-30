//! A csoportos szerkesztési sor kiürülésének jelzője, visszavonási tára és sorindítója (#1104).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
#[cfg(test)]
use std::{cell::Cell, collections::VecDeque};

use super::{jelek, CsoportosParancs, Kesz};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::racsmodell::Allapot;

pub(super) type Korabbi = (PathBuf, [Option<String>; 2]);
pub(super) type Figyelok = Rc<RefCell<Vec<(usize, Sender<()>)>>>;
type VarakozoJelzo = Rc<dyn Fn(Sender<()>)>;
type SorbanIndito = Rc<dyn Fn(CsoportosParancs, Vec<PathBuf>, bool) -> bool>;

static KOVETKEZO_AZ: AtomicU64 = AtomicU64::new(1);

/// A rács az írás után azonnal az új állapotot mutatja: a forgatott és tükrözött kép bélyegképe
/// újra elkészül, a csillag jele a kiírt állapotot követi.
pub(super) fn sorok_frissitese(
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<FeluletiEsemeny>,
    parancs: CsoportosParancs,
    kesz: &Kesz,
) {
    use CsoportosParancs::{Csillag, Effekt, Forgatas, Szoveg, Tukrozes, Visszavonas};
    let Ok(mut allapot) = allapot.try_borrow_mut() else {
        return;
    };
    let mut sorok: Vec<usize> = match parancs {
        Forgatas(_) | Tukrozes(_) => kesz
            .utak
            .iter()
            .filter_map(|ut| allapot.belyeg_ujrakerese(ut))
            .collect(),
        Csillag(_) => jelek::csillagok_atvezetese(&mut allapot, &kesz.csillagok),
        Effekt(_) | Szoveg(_) | Visszavonas => allapot
            .fotok
            .iter()
            .enumerate()
            .filter(|(_, f)| kesz.utak.contains(&f.ut))
            .filter_map(|(id, _)| {
                allapot
                    .foto_helye(id)
                    .and_then(|h| crate::elrendezes::foto_sora(&allapot.sorok, h))
            })
            .collect(),
    };
    sorok.sort_unstable();
    sorok.dedup();
    if !sorok.is_empty() {
        let _ = ki.send(FeluletiEsemeny::SorokValtoztak(sorok));
    }
    if !kesz.csillagok.is_empty() {
        let _ = ki.send(FeluletiEsemeny::CsillagValtozott(kesz.csillagok.clone()));
    }
}

#[cfg(test)]
type TesztLassito = Box<dyn FnOnce() + Send>;

thread_local! {
    static VARAKOZO_JELZO: RefCell<Option<(u64, VarakozoJelzo)>> = const { RefCell::new(None) };
    static SORBAN_INDITO: RefCell<Option<(u64, SorbanIndito)>> = const { RefCell::new(None) };
    static FELULET_KI: RefCell<Option<(u64, Sender<FeluletiEsemeny>)>> =
        const { RefCell::new(None) };
    static VISSZAVONAS: RefCell<Option<Vec<Korabbi>>> = const { RefCell::new(None) };
    static UT_ATIRASOK: RefCell<Vec<(PathBuf, PathBuf)>> = const { RefCell::new(Vec::new()) };
    #[cfg(test)]
    static TESZT_KESZ_JELZES: Cell<u64> = const { Cell::new(0) };
    #[cfg(test)]
    static TESZT_LASSITOK: RefCell<VecDeque<TesztLassito>> = const { RefCell::new(VecDeque::new()) };
}

pub(super) fn uj_azonosito() -> u64 {
    KOVETKEZO_AZ.fetch_add(1, Ordering::Relaxed)
}

pub(super) fn regisztral(
    az: u64,
    figyelok: &Figyelok,
    aktiv: impl Fn() -> usize + 'static,
    indito: SorbanIndito,
    felulet_ki: Sender<FeluletiEsemeny>,
) {
    FELULET_KI.with(|t| *t.borrow_mut() = Some((az, felulet_ki)));
    let figyelok = Rc::clone(figyelok);
    VARAKOZO_JELZO.with(|jelzo| {
        *jelzo.borrow_mut() = Some((
            az,
            Rc::new(move |ki| {
                let db = aktiv();
                if db == 0 {
                    let _ = ki.send(());
                } else {
                    figyelok.borrow_mut().push((db, ki));
                }
            }),
        ));
    });
    SORBAN_INDITO.with(|tarolt| {
        *tarolt.borrow_mut() = Some((az, indito));
    });
}

pub(super) fn felold(az: u64, figyelok: &Figyelok) {
    VARAKOZO_JELZO.with(|jelzo| {
        if jelzo.borrow().as_ref().is_some_and(|(id, _)| *id == az) {
            *jelzo.borrow_mut() = None;
        }
    });
    SORBAN_INDITO.with(|indito| {
        if indito.borrow().as_ref().is_some_and(|(id, _)| *id == az) {
            *indito.borrow_mut() = None;
        }
    });
    FELULET_KI.with(|t| {
        if t.borrow().as_ref().is_some_and(|(id, _)| *id == az) {
            *t.borrow_mut() = None;
        }
    });
    figyelok.borrow_mut().clear();
}

pub(super) fn leptet(figyelok: &Figyelok, kesz_db: usize) {
    if kesz_db == 0 {
        return;
    }
    let mut teljesult = Vec::new();
    figyelok.borrow_mut().retain_mut(|(hatra, ki)| {
        *hatra = hatra.saturating_sub(kesz_db);
        if *hatra == 0 {
            let (uj, _) = mpsc::channel();
            teljesult.push(std::mem::replace(ki, uj));
            false
        } else {
            true
        }
    });
    for ki in teljesult {
        let _ = ki.send(());
    }
}

pub(super) fn jelzes_ha_kesz(ki: Sender<()>) {
    let f = VARAKOZO_JELZO.with(|jelzo| jelzo.borrow().as_ref().map(|(_, f)| Rc::clone(f)));
    match f {
        Some(f) => f(ki),
        None => {
            let _ = ki.send(());
        }
    }
}

pub(crate) fn mentes_sorba(ut: PathBuf, lanc: String, crop: Option<String>) -> bool {
    esemeny_sorba(FeluletiEsemeny::SzerkesztesMentesKerelem(ut, lanc, crop))
}

pub(crate) fn esemeny_sorba(esemeny: FeluletiEsemeny) -> bool {
    let ki = FELULET_KI.with(|tarolt| tarolt.borrow().as_ref().map(|(_, ki)| ki.clone()));
    ki.is_some_and(|ki| ki.send(esemeny).is_ok())
}

pub(super) fn sorbol_indit(parancs: CsoportosParancs, utak: Vec<PathBuf>, hibasav: bool) -> bool {
    let f = SORBAN_INDITO.with(|indito| indito.borrow().as_ref().map(|(_, f)| Rc::clone(f)));
    f.is_some_and(|f| f(parancs, utak, hibasav))
}

pub(super) fn visszavonas_van() -> bool {
    VISSZAVONAS.with(|t| t.borrow().as_ref().is_some_and(|k| !k.is_empty()))
}

pub(super) fn visszavonas_atvesz() -> Vec<Korabbi> {
    VISSZAVONAS.with(|t| t.borrow_mut().take().unwrap_or_default())
}

pub(super) fn visszavonas_beallit(ertek: Option<Vec<Korabbi>>) {
    VISSZAVONAS.with(|t| *t.borrow_mut() = ertek);
}

pub(crate) fn ut_atirva(ut: &Path) -> Option<PathBuf> {
    UT_ATIRASOK.with(|t| {
        t.borrow()
            .iter()
            .rev()
            .find_map(|(regi, uj)| crate::athelyezes::mappa::atirt_ut(ut, regi, uj))
    })
}

pub(super) fn visszavonas_mappat_atir(regi: &Path, uj: &Path) {
    UT_ATIRASOK.with(|t| {
        let mut t = t.borrow_mut();
        // egy áthelyezés kétszer hív ide, ugyanaz a régi és új út csak egyszer kerül az előzménybe
        if t.last().is_none_or(|(r, u)| r != regi || u != uj) {
            t.push((regi.to_path_buf(), uj.to_path_buf()));
        }
        if t.len() > 8 {
            t.remove(0);
        }
    });
    VISSZAVONAS.with(|t| {
        if let Some(korabbi) = t.borrow_mut().as_mut() {
            for (ut, _) in korabbi {
                if let Some(cel) = crate::athelyezes::mappa::atirt_ut(ut, regi, uj) {
                    *ut = cel;
                }
            }
        }
    });
}

#[cfg(test)]
pub(super) fn teszt_kesz_sorszam() -> u64 {
    TESZT_KESZ_JELZES.with(Cell::get)
}

#[cfg(test)]
pub(super) fn teszt_kesz_jelzes_novelese() {
    TESZT_KESZ_JELZES.with(|sorszam| sorszam.set(sorszam.get().saturating_add(1)));
}

#[cfg(test)]
pub(super) fn teszt_kovetkezo_munkat_lassit(indult: Sender<()>, enged: mpsc::Receiver<()>) {
    TESZT_LASSITOK.with(|lassitok| {
        lassitok.borrow_mut().push_back(Box::new(move || {
            let _ = indult.send(());
            let _ = enged.recv();
        }));
    });
}

#[cfg(test)]
pub(super) fn kovetkezo_lassito() -> Option<TesztLassito> {
    TESZT_LASSITOK.with(|lassitok| lassitok.borrow_mut().pop_front())
}

#[cfg(test)]
mod probak {
    use super::{ut_atirva, visszavonas_mappat_atir};
    use std::path::{Path, PathBuf};
    #[test]
    fn ot_egymas_utani_athelyezes_regi_utja_is_atirodik() {
        for i in 0..5 {
            let (regi, uj) = (
                PathBuf::from(format!("regi{i}")),
                PathBuf::from(format!("uj{i}")),
            );
            visszavonas_mappat_atir(&regi, &uj);
            visszavonas_mappat_atir(&regi, &uj);
        }
        assert_eq!(
            ut_atirva(Path::new("regi0/a.jpg")),
            Some(PathBuf::from("uj0/a.jpg"))
        );
        assert_eq!(
            ut_atirva(Path::new("regi4/a.jpg")),
            Some(PathBuf::from("uj4/a.jpg"))
        );
    }
}
