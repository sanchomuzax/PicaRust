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
    /// A `sorszam`-ú színkeresésnél csak az átlagos színek hiányoznak: a pótlás csendben fut (#935).
    Potlas {
        sorszam: u64,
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
            let potlando: Vec<KepSor> = sorban(index_ut, || index.atlagos_szin_jeloltek())?
                .into_iter()
                .filter(|kep| !megprobalt.contains(&azonossag(kep)))
                .collect();
            if potlando.is_empty() {
                return Ok(());
            }
            for koteg in potlando.chunks(KOTEG) {
                if megallj.load(Ordering::SeqCst) {
                    return Ok(());
                }
                megprobalt.extend(koteg.iter().map(azonossag));
                atlagokat_tarol(index_ut, &mut index, koteg)?;
                // a pótlás is haladást küld, zárt csatornánál megáll (#935)
                if !haladast_kuld(index_ut, &mut index, ki)? {
                    return Ok(());
                }
            }
            continue;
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
            let kepek: Vec<KepSor> = adag.iter().map(|(kep, _)| kep.clone()).collect();
            atlagokat_tarol(index_ut, &mut index, &kepek)?;
            if !haladast_kuld(index_ut, &mut index, ki)? {
                return Ok(());
            }
        }
    }
}

/// A képek indexelt átlagos színét tárolja, a nyers kép kimarad (#935).
fn atlagokat_tarol(index_ut: &Path, index: &mut Index, kepek: &[KepSor]) -> Result<(), Hiba> {
    let atlagok: Vec<(KepSor, i64)> = kepek
        .iter()
        .filter_map(|kep| atlagos_szin_a_fajlbol(&kep.ut).map(|szin| (kep.clone(), szin)))
        .collect();
    sorban(index_ut, || index.atlagos_szineket_tarol(&atlagok))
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

/// A kép indexelt átlagos színe: a csatornák egész átlaga. A dekódolhatatlan
/// kép jele a nulla, átmeneti olvasási hibánál nincs tárolás.
pub(crate) fn atlagos_szin_a_fajlbol(ut: &Path) -> Option<i64> {
    // a nyers kép nem kap átlagos színt (#935)
    if media_fajta(ut) == Some(Fajta::Nyers) {
        return None;
    }
    let raszter = kep_rasztere(ut);
    let kep = match raszter {
        Ok(kep) => kep,
        Err(RaszterHiba::Olvasas(_)) => return None,
        Err(RaszterHiba::Tartalom(_)) => return Some(0),
    };
    if kep.width() < 2 || kep.height() < 2 {
        return Some(0);
    }
    let darab = u64::from(kep.width()) * u64::from(kep.height());
    let mut osszeg = [0_u64; 3];
    for pixel in kep.pixels() {
        for (csatorna, ertek) in osszeg.iter_mut().zip(pixel.0) {
            *csatorna += u64::from(ertek);
        }
    }
    let atlag = osszeg.map(|resz| (resz / darab) as i64);
    Some((255 << 24) | (atlag[0] << 16) | (atlag[1] << 8) | atlag[2])
}

#[cfg(test)]
#[path = "munkasok_szinindex_tesztek.rs"]
pub(crate) mod tesztek;

#[cfg(test)]
mod atlag_tesztek {
    use super::*;
    #[test]
    fn az_atlagos_szin_csatornai_nem_cserelodnek_fel() -> Result<(), String> {
        // eltérő csatornaértékek: csere esetén más szám jönne ki (#935)
        let mappa = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("picarust-935-atlag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        let ut = mappa.join("kep.png");
        image::RgbImage::from_pixel(4, 4, image::Rgb([200, 30, 90]))
            .save(&ut)
            .map_err(|h| h.to_string())?;
        assert_eq!(
            atlagos_szin_a_fajlbol(&ut),
            Some((255 << 24) | (200 << 16) | (30 << 8) | 90)
        );
        Ok(())
    }
}
