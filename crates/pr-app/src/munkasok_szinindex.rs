//! A színbesorolás saját háttérmunkása (#455, PicasaPy `ColorIndexMixin`). A színkereséshez még
//! hiányzó képeket kötegenként sorolja be és menti, és köteg határán állítható le. A közös
//! indexsort (`index_sor`) csak az adatbázis-műveletek idejére fogja, a dekódolás alatt nem, ezért
//! a keresés, a mappaváltás és az albumfrissítés közben sem áll.

use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

use pr_index::{Hiba, Index, KepSor};
use pr_scan::fajltipusok::{media_fajta, Fajta};
use pr_thumbs::keresoraszter::{kep_rasztere, nyers_rasztere, RaszterHiba};

use super::Eredmeny;
use crate::{index_sor, naplo, prioritas};

/// Ennyi kép egy kör (PicasaPy `_KOTEG_MERET`): a mentés, a haladásjelzés és a leállítás lépése.
const KOTEG: usize = 25;

/// Egy kép színtokenjei; `None`, ha a fájl most nem olvasható.
pub type Besorolo = Arc<dyn Fn(&Path) -> Option<Vec<String>> + Send + Sync>;

/// A kereső és a besorolás üzenetei a felületnek.
pub enum SzinindexJel {
    /// A `sorszam`-ú színkeresés hiányos gyorsítótárral futott.
    Hiany {
        sorszam: u64,
        kesz: u64,
        osszes: u64,
    },
    Haladas {
        kesz: u64,
        osszes: u64,
    },
    /// A munkás befejezte: végzett, leállították vagy hibázott.
    Vege,
}

/// A futó munkás fogantyúja.
pub struct SzinindexMunkas {
    megallj: Arc<AtomicBool>,
}

impl SzinindexMunkas {
    /// A megkezdett köteg még végigfut és mentődik.
    pub fn megallit(&self) {
        self.megallj.store(true, Ordering::SeqCst);
    }

    pub fn megallitott(&self) -> bool {
        self.megallj.load(Ordering::SeqCst)
    }
}

/// A program besorolója: a fájl raszteréből, a PicasaPy szerint.
pub fn fajl_besorolo() -> Besorolo {
    Arc::new(szintokenek_a_fajlbol)
}

/// Elindítja a munkást; a haladás és a vég a `ki` csatornán érkezik. `None`, ha nincs szál.
pub fn indit_szinindex(
    index_ut: PathBuf,
    besorolo: Besorolo,
    ki: Sender<Eredmeny>,
) -> Option<SzinindexMunkas> {
    let megallj = Arc::new(AtomicBool::new(false));
    let szal_megallj = Arc::clone(&megallj);
    let inditas = std::thread::Builder::new()
        .name("picarust-szinindex".to_string())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let futas = catch_unwind(AssertUnwindSafe(|| {
                futtat(&index_ut, &besorolo, &szal_megallj, &ki)
            }));
            match futas {
                Ok(Ok(())) => {}
                Ok(Err(hiba)) => naplo(&format!("szinindex-hiba: {hiba}")),
                Err(_) => naplo("szinindex-hiba: a besorolas varatlanul leallt"),
            }
            let _ = ki.send(Eredmeny::Szinindex(SzinindexJel::Vege));
        });
    match inditas {
        Ok(_) => Some(SzinindexMunkas { megallj }),
        Err(hiba) => {
            naplo(&format!("a szinindex szala nem indul: {hiba}"));
            None
        }
    }
}

/// Egy rövid indexművelet a közös sorban.
fn sorban<T>(index_ut: &Path, muvelet: impl FnOnce() -> T) -> T {
    let _sor = index_sor::sorra_var(index_ut);
    muvelet()
}

fn futtat(
    index_ut: &Path,
    besorolo: &Besorolo,
    megallj: &AtomicBool,
    ki: &Sender<Eredmeny>,
) -> Result<(), Hiba> {
    let mut index = sorban(index_ut, || Index::megnyit(index_ut))?;
    // egy futásban minden kép egyszer jön sorra: az olvashatatlan nem kap sort
    let mut megprobalt = HashSet::new();
    if !haladast_kuld(index_ut, &mut index, ki)? {
        return Ok(());
    }
    loop {
        // a közben felvett vagy megváltozott képek a következő körben jönnek sorra
        let varo: Vec<KepSor> = sorban(index_ut, || index.szinindex_jeloltek())?
            .into_iter()
            .filter(|kep| !megprobalt.contains(&azonossag(kep)))
            .collect();
        if varo.is_empty() {
            return Ok(());
        }
        for koteg in varo.chunks(KOTEG) {
            if megallj.load(Ordering::SeqCst) {
                return Ok(());
            }
            let adag: Vec<(KepSor, Vec<String>)> = koteg
                .iter()
                .filter_map(|kep| besorolo(&kep.ut).map(|tokenek| (kep.clone(), tokenek)))
                .collect();
            megprobalt.extend(koteg.iter().map(azonossag));
            sorban(index_ut, || index.szintokeneket_tarol(&adag))?;
            if !haladast_kuld(index_ut, &mut index, ki)? {
                return Ok(());
            }
        }
    }
}

/// Hamis, ha már nincs, aki fogadja (a program bezárult).
fn haladast_kuld(index_ut: &Path, index: &mut Index, ki: &Sender<Eredmeny>) -> Result<bool, Hiba> {
    let (kesz, osszes) = sorban(index_ut, || index.szinindex_haladas())?;
    let jel = SzinindexJel::Haladas { kesz, osszes };
    Ok(ki.send(Eredmeny::Szinindex(jel)).is_ok())
}

fn azonossag(kep: &KepSor) -> (PathBuf, u64, i128) {
    (kep.ut.clone(), kep.meret, kep.mtime_ns)
}

/// `None`: a fájl most nem olvasható, a következő színkeresés újra próbálja. Üres lista: a
/// tartalom nem dekódolható (a PicasaPy üres sora), a fájl változásáig marad.
fn szintokenek_a_fajlbol(ut: &Path) -> Option<Vec<String>> {
    let nyers = media_fajta(ut) == Some(Fajta::Nyers);
    let raszter = if nyers {
        nyers_rasztere(ut)
    } else {
        kep_rasztere(ut)
    };
    match raszter {
        Ok(kep) => Some(
            pr_render::szintokenek(&kep)
                .into_iter()
                .map(str::to_owned)
                .collect(),
        ),
        Err(RaszterHiba::Olvasas(_)) => None,
        Err(RaszterHiba::Tartalom(hiba)) => {
            // a PicasaPy is csak a nyers fájl sikertelen dekódolását naplózza
            if nyers {
                naplo(&format!("a nyers fajl nem sorolható be: {hiba}"));
            }
            Some(Vec::new())
        }
    }
}

#[cfg(test)]
#[path = "munkasok_szinindex_tesztek.rs"]
pub(crate) mod tesztek;
