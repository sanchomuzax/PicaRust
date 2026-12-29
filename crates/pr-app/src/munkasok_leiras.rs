//! A mappafejlécek leírása (#414): olvasás a háttérszálon, a szerkesztett leírás sorosított
//! mentése. A `.picasa.ini`-t csak a `pr-ini` írja, a felület szála nem végez lemezműveletet.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pr_ini::folder_category::{read_folder_category, FOLDER_SECTION};

use super::{Eredmeny, Mappa};
use crate::albumok_olvasas::AlbumForras;
use crate::felulet::oldalsav_felulet::gyujtemenyek::kovetes::MappaKategoriak;
use crate::{naplo, prioritas};

/// Kilépéskor ennyit vár a még függő mentések lezárására.
const LEZARASI_VARAKOZAS: Duration = Duration::from_millis(500);

/// A nem üres mappaleírások és a gyűjtemény-besorolások, mappaútvonal szerint. A hívó
/// háttérszál, mert minden mappa `.picasa.ini` fájlját megnyitja.
pub(super) fn mappa_leirasok_olvas(mappak: &[Mappa]) -> Eredmeny {
    let olvasva = Instant::now();
    let mut leirasok = HashMap::new();
    let mut ertekek = HashMap::new();
    let mut olvasott = HashSet::new();
    for mappa in mappak {
        if !olvasott.insert(&mappa.ut) {
            continue;
        }
        let ini_ut = mappa.ut.join(".picasa.ini");
        let Ok(ini) = pr_ini::iras::betolt_vagy_ures(&ini_ut) else {
            continue;
        };
        let leiras = ini
            .section(FOLDER_SECTION)
            .and_then(|szakasz| szakasz.get("description"))
            .filter(|szoveg| !szoveg.is_empty());
        if let Some(szoveg) = leiras {
            leirasok.insert(mappa.ut.clone(), szoveg.to_owned());
        }
        let kategoria = read_folder_category(&ini);
        // a közben elérhetetlenné vált mappa vagy ini besorolása nem tűnik el, csak nem ismert
        if kategoria.is_some() || (mappa.ut.is_dir() && !ini_ut.is_dir()) {
            ertekek.insert(mappa.ut.clone(), kategoria);
        }
    }
    Eredmeny::MappaLeirasok {
        leirasok,
        kategoriak: MappaKategoriak { olvasva, ertekek },
    }
}

/// A figyelő egy lépése után, ha a képek vagy az ini-fájlok változtak: a csillagok, a mappák
/// leírása és besorolása, majd az albumlista. Minden figyelő ezt küldi, így a más programmal
/// módosított ini a figyelt mappákban is látszik (#904). `None`, ha a fogadó már leállt.
pub(super) fn albumfrissites_kuldese(
    albumok: Option<&mut AlbumForras>,
    mappak: &[Mappa],
    valtozott: bool,
    ki: &Sender<Eredmeny>,
) -> Option<()> {
    let Some(forras) = albumok else {
        return Some(());
    };
    let Some(lista) = forras.frissites(mappak, valtozott) else {
        return Some(());
    };
    let index_frissult = forras.utolso_index_frissult();
    let kepek = forras.csillagos_kepek();
    ki.send(Eredmeny::Csillagok { kepek }).ok()?;
    ki.send(mappa_leirasok_olvas(mappak)).ok()?;
    if index_frissult && forras.olvasatlan_potlas_jelentendo() {
        let olvasatlan = forras.indulo_olvasatlan().clone();
        ki.send(Eredmeny::OlvasatlanMappak(olvasatlan)).ok()?;
    }
    let sorok = index_frissult.then(|| forras.mappa_rendezesi_sorok());
    if let Some(sorok) = sorok.flatten() {
        ki.send(Eredmeny::MappaDatumok(sorok)).ok()?;
    }
    let eredmeny = if index_frissult {
        Eredmeny::AlbumAdat(lista, None)
    } else {
        Eredmeny::AlbumAdatIndexNelkul(lista)
    };
    ki.send(eredmeny).ok()
}

enum LeirasUzenet {
    Ment(PathBuf, String),
    /// Nyugtát küld, ha az addig sorba állított mentések mind lefutottak.
    Szinkron(Sender<()>),
}

/// Sorosított háttérszálon író mappaleírás-mentő; az eredményt `MappaLeirasMentve` üzenet hozza.
pub(crate) struct LeirasIro {
    ki: Sender<LeirasUzenet>,
    fuggoben: Arc<AtomicUsize>,
}

impl LeirasIro {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (ki, be) = mpsc::channel::<LeirasUzenet>();
        std::thread::spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            for uzenet in be {
                match uzenet {
                    LeirasUzenet::Ment(mappa, szoveg) => {
                        let eredmeny = pr_ini::iras::mappa_leiras_ir(&mappa, &szoveg)
                            .map_err(|hiba| hiba.to_string());
                        let _ = eredmeny_ki.send(Eredmeny::MappaLeirasMentve { mappa, eredmeny });
                    }
                    LeirasUzenet::Szinkron(nyugta) => {
                        let _ = nyugta.send(());
                    }
                }
            }
        });
        Self {
            ki,
            fuggoben: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Sorba állítja a leírás mentését; a lemezt a háttérszál írja.
    pub(crate) fn ment(&self, mappa: PathBuf, szoveg: String) {
        self.fuggoben.fetch_add(1, Ordering::SeqCst);
        if self.ki.send(LeirasUzenet::Ment(mappa, szoveg)).is_err() {
            self.fuggoben.fetch_sub(1, Ordering::SeqCst);
            naplo("a mappaleiras-mento szal leallt");
        }
    }

    /// A felület szála jelzi, hogy egy mentés eredményét feldolgozta.
    pub(crate) fn befejezve(&self) {
        let _ = self
            .fuggoben
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |ertek| {
                Some(ertek.saturating_sub(1))
            });
    }

    #[cfg(test)]
    pub(crate) fn var_e(&self) -> bool {
        self.fuggoben.load(Ordering::SeqCst) > 0
    }
}

impl Drop for LeirasIro {
    /// Kilépéskor a függő mentéseket még kiírja, hogy a gyors Enter és bezárás ne vesszen el.
    fn drop(&mut self) {
        if self.fuggoben.load(Ordering::SeqCst) == 0 {
            return;
        }
        let (nyugta_ki, nyugta_be) = mpsc::channel();
        if self.ki.send(LeirasUzenet::Szinkron(nyugta_ki)).is_ok() {
            let _ = nyugta_be.recv_timeout(LEZARASI_VARAKOZAS);
        }
    }
}
